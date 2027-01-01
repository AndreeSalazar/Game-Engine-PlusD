//! Isolated native RVS compute proof. Alpha zero means native-required, never final display.
use crate::{
    Context, Error,
    command::Pool,
    memory::{Buffer, MemoryInfo},
};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rvs-reconstruct.comp.spv"));
type Pixel = [f32; 4];
#[path = "rvs_probe/edge_samples.rs"]
mod edge_samples;
pub use edge_samples::{EdgeSampleResult, run_edge_samples};
struct Handles {
    device: ash::Device,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    queries: vk::QueryPool,
}
impl Drop for Handles {
    fn drop(&mut self) {
        // SAFETY: all commands using these objects have completed before release.
        unsafe {
            self.device.destroy_query_pool(self.queries, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}

fn extent(w: u32, h: u32) -> Result<usize, Error> {
    if w == 0 || h == 0 || w > 1920 || h > 1080 {
        return Err(Error::Unsupported("RVS probe extent"));
    }
    Ok((w * h) as usize)
}

pub fn run(
    w: u32,
    h: u32,
    anchors: &[Pixel],
    geo: &[Pixel],
    tags: &[[u32; 4]],
    fresh: bool,
) -> Result<(Vec<Pixel>, f64), Error> {
    let n = extent(w, h)?;
    if anchors.len() != (w.div_ceil(2) * h.div_ceil(2)) as usize
        || geo.len() != n
        || tags.len() != n
    {
        return Err(Error::Unsupported("RVS probe input dimensions"));
    }
    dispatch(
        w,
        h,
        anchors,
        geo,
        bytemuck::cast_slice(tags),
        u32::from(fresh),
        SPV,
    )
}
fn dispatch(
    w: u32,
    h: u32,
    anchors: &[Pixel],
    geo: &[Pixel],
    tags: &[u8],
    parameter: u32,
    shader_bytes: &[u8],
) -> Result<(Vec<Pixel>, f64), Error> {
    let n = extent(w, h)?;
    let context = Context::new(crate::validation_from_env())?;
    eprintln!("RVS adapter: {}", context.summary());
    let device = context.device().raw();
    let instance = context.instance().raw();
    let physical = context.device().physical();
    // SAFETY: these queries use the physical device owned by the context.
    let (memory, props, families) = unsafe {
        (
            MemoryInfo(instance.get_physical_device_memory_properties(physical)),
            instance.get_physical_device_properties(physical),
            instance.get_physical_device_queue_family_properties(physical),
        )
    };
    let family = context.graphics_queue();
    let q = families[family as usize];
    if !q.queue_flags.contains(vk::QueueFlags::COMPUTE)
        || q.timestamp_valid_bits == 0
        || (n * 16) as u64 > u64::from(props.limits.max_storage_buffer_range)
    {
        return Err(Error::Unsupported("RVS probe device limits"));
    }
    let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    let a = Buffer::upload(device, memory, bytemuck::cast_slice(anchors), usage)?;
    let b = Buffer::upload(
        device,
        memory,
        bytemuck::cast_slice(&vec![[0f32; 4]; n]),
        usage,
    )?;
    let g = Buffer::upload(device, memory, bytemuck::cast_slice(geo), usage)?;
    let m = Buffer::upload(device, memory, tags, usage)?;
    let mut handles = Handles {
        device: device.clone(),
        layout: vk::DescriptorSetLayout::null(),
        pool: vk::DescriptorPool::null(),
        pipeline_layout: vk::PipelineLayout::null(),
        pipeline: vk::Pipeline::null(),
        queries: vk::QueryPool::null(),
    };
    let bindings = [0, 1, 2, 3].map(|i| {
        vk::DescriptorSetLayoutBinding::default()
            .binding(i)
            .descriptor_count(1)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
    });
    let sizes = [vk::DescriptorPoolSize::default()
        .ty(vk::DescriptorType::STORAGE_BUFFER)
        .descriptor_count(4)];
    let push = [vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::COMPUTE)
        .size(12)];
    // SAFETY: descriptors reference live, bounded buffers; all handles are RAII-owned.
    let sets = unsafe {
        handles.layout = device
            .create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )
            .map_err(Error::Vulkan)?;
        handles.pool = device
            .create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )
            .map_err(Error::Vulkan)?;
        let layouts = [handles.layout];
        let sets = device
            .allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(handles.pool)
                    .set_layouts(&layouts),
            )
            .map_err(Error::Vulkan)?;
        let infos = [a.raw, b.raw, g.raw, m.raw].map(|raw| {
            [vk::DescriptorBufferInfo::default()
                .buffer(raw)
                .range(vk::WHOLE_SIZE)]
        });
        let writes = std::array::from_fn::<_, 4, _>(|i| {
            vk::WriteDescriptorSet::default()
                .dst_set(sets[0])
                .dst_binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(&infos[i])
        });
        device.update_descriptor_sets(&writes, &[]);
        handles.pipeline_layout = device
            .create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&push),
                None,
            )
            .map_err(Error::Vulkan)?;
        let code = ash::util::read_spv(&mut std::io::Cursor::new(shader_bytes))
            .map_err(|_| Error::Unsupported("RVS probe SPIR-V"))?;
        let shader = device
            .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
            .map_err(Error::Vulkan)?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .module(shader)
            .stage(vk::ShaderStageFlags::COMPUTE)
            .name(c"main");
        let result = device.create_compute_pipelines(
            vk::PipelineCache::null(),
            &[vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(handles.pipeline_layout)],
            None,
        );
        device.destroy_shader_module(shader, None);
        handles.pipeline = match result {
            Ok(p) => p[0],
            Err((ps, e)) => {
                for p in ps {
                    if p != vk::Pipeline::null() {
                        device.destroy_pipeline(p, None);
                    }
                }
                return Err(Error::Vulkan(e));
            }
        };
        handles.queries = device
            .create_query_pool(
                &vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(2),
                None,
            )
            .map_err(Error::Vulkan)?;
        sets
    };
    let pool = Pool::create(device, family)?;
    let cmd = pool.begin()?;
    // SAFETY: one bounded dispatch, explicit shader-write to host-read barrier,
    // and queue idle before reading the output.
    let mut ticks = [0u64; 2];
    unsafe {
        device.cmd_reset_query_pool(cmd, handles.queries, 0, 2);
        device.cmd_write_timestamp(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, handles.queries, 0);
        device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, handles.pipeline);
        device.cmd_bind_descriptor_sets(
            cmd,
            vk::PipelineBindPoint::COMPUTE,
            handles.pipeline_layout,
            0,
            &sets,
            &[],
        );
        device.cmd_push_constants(
            cmd,
            handles.pipeline_layout,
            vk::ShaderStageFlags::COMPUTE,
            0,
            bytemuck::cast_slice(&[w, h, parameter]),
        );
        device.cmd_dispatch(cmd, w.div_ceil(8), h.div_ceil(8), 1);
        device.cmd_write_timestamp(
            cmd,
            vk::PipelineStageFlags::BOTTOM_OF_PIPE,
            handles.queries,
            1,
        );
        device.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::HOST,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)],
            &[],
            &[],
        );
        device.end_command_buffer(cmd).map_err(Error::Vulkan)?;
        let commands = [cmd];
        device
            .queue_submit(
                context.device().queue(),
                &[vk::SubmitInfo::default().command_buffers(&commands)],
                vk::Fence::null(),
            )
            .map_err(Error::Vulkan)?;
        device
            .queue_wait_idle(context.device().queue())
            .map_err(Error::Vulkan)?;
        device
            .get_query_pool_results(
                handles.queries,
                0,
                &mut ticks,
                vk::QueryResultFlags::TYPE_64,
            )
            .map_err(Error::Vulkan)?;
    }
    let mut out = vec![[0f32; 4]; n];
    b.read_idle(bytemuck::cast_slice_mut(&mut out))?;
    let mask = u64::MAX >> (64 - q.timestamp_valid_bits);
    let ms = ((ticks[1].wrapping_sub(ticks[0])) & mask) as f64
        * f64::from(props.limits.timestamp_period)
        * 1e-6;
    Ok((out, ms))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_bad_packets_before_context() {
        assert!(run(0, 2, &[], &[], &[], true).is_err());
        assert!(run(1921, 1080, &[], &[], &[], true).is_err());
        assert!(run(2, 2, &[], &[[0.; 4]; 4], &[[0; 4]; 4], true).is_err());
        assert!(run(2, 2, &[[0.; 4]; 1], &[], &[[0; 4]; 4], true).is_err());
        assert!(run(2, 2, &[[0.; 4]; 1], &[[0.; 4]; 4], &[], true).is_err());
    }
}
