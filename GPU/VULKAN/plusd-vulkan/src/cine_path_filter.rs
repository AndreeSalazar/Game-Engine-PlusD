//! Native compute probe for RT-REC-01. Only explicit lab buffers, no render mutation.
use crate::{
    Context, Error,
    command::Pool,
    memory::{Buffer, MemoryInfo},
};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cine-path-filter.comp.spv"));
type Pixel = [f32; 4];
/// Fixed process startup policy; normal raster never allocates the extra images.
pub(crate) fn frame_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("PLUSD_CINE_FILTER").as_deref() == Ok("1")
            && std::env::var("PLUSD_CINE_EMISSION").as_deref() == Ok("4")
            && std::env::var("PLUSD_CINE_INDIRECT").as_deref() == Ok("3")
    })
}

/// Opt-in hardware experiment, independent of the validated fullscreen fallback.
pub(crate) fn frame_fused() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        frame_enabled() && std::env::var("PLUSD_CINE_FILTER_FUSED").as_deref() == Ok("1")
    })
}

/// Faster fullscreen candidate is evaluated separately from the fused memory profile.
pub(crate) fn frame_fast() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        frame_enabled()
            && !frame_fused()
            && std::env::var("PLUSD_CINE_FILTER_FAST").as_deref() == Ok("1")
    })
}

/// Compact precomputed delta. Independent of the rejected fast/fused experiments.
pub(crate) fn frame_delta() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        frame_enabled()
            && !frame_fused()
            && !frame_fast()
            && std::env::var("PLUSD_CINE_FILTER_DELTA").as_deref() == Ok("1")
    })
}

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
        return Err(Error::Unsupported("path filter extent"));
    }
    Ok((w * h) as usize)
}

fn compute(
    w: u32,
    h: u32,
    signal: &[Pixel],
    geo: &[Pixel],
    mat: &[Pixel],
) -> Result<(Vec<Pixel>, Vec<f64>), Error> {
    let n = extent(w, h)?;
    if [signal.len(), geo.len(), mat.len()] != [n; 3]
        || signal
            .iter()
            .chain(geo)
            .chain(mat)
            .flatten()
            .any(|v| !v.is_finite())
    {
        return Err(Error::Unsupported("path filter finite inputs"));
    }
    let context = Context::new(crate::validation_from_env())?;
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
        return Err(Error::Unsupported("path filter device limits"));
    }
    let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    let a = Buffer::upload(device, memory, bytemuck::cast_slice(signal), usage)?;
    let b = Buffer::upload(
        device,
        memory,
        bytemuck::cast_slice(&vec![[0f32; 4]; n]),
        usage,
    )?;
    let g = Buffer::upload(device, memory, bytemuck::cast_slice(geo), usage)?;
    let m = Buffer::upload(device, memory, bytemuck::cast_slice(mat), usage)?;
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
        .descriptor_count(8)];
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
                    .max_sets(2)
                    .pool_sizes(&sizes),
                None,
            )
            .map_err(Error::Vulkan)?;
        let layouts = [handles.layout; 2];
        let sets = device
            .allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(handles.pool)
                    .set_layouts(&layouts),
            )
            .map_err(Error::Vulkan)?;
        for (set, buffers) in sets
            .iter()
            .zip([[a.raw, b.raw, g.raw, m.raw], [b.raw, a.raw, g.raw, m.raw]])
        {
            let infos = buffers.map(|raw| {
                [vk::DescriptorBufferInfo::default()
                    .buffer(raw)
                    .range((n * 16) as u64)]
            });
            let writes = std::array::from_fn::<_, 4, _>(|i| {
                vk::WriteDescriptorSet::default()
                    .dst_set(*set)
                    .dst_binding(i as u32)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&infos[i])
            });
            device.update_descriptor_sets(&writes, &[]);
        }
        handles.pipeline_layout = device
            .create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts[..1])
                    .push_constant_ranges(&push),
                None,
            )
            .map_err(Error::Vulkan)?;
        let code = ash::util::read_spv(&mut std::io::Cursor::new(SPV))
            .map_err(|_| Error::Unsupported("path filter SPIR-V"))?;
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
                    .query_count(4),
                None,
            )
            .map_err(Error::Vulkan)?;
        sets
    };
    let pool = Pool::create(device, family)?;
    let cmd = pool.begin()?;
    // SAFETY: one command buffer, explicit compute RAW/WAR barriers, queue idle
    // before mapping final buffer. One submission for all three passes.
    let mut ticks = [0u64; 4];
    unsafe {
        device.cmd_reset_query_pool(cmd, handles.queries, 0, 4);
        device.cmd_write_timestamp(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, handles.queries, 0);
        device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, handles.pipeline);
        for (i, stride) in [1u32, 2, 4].into_iter().enumerate() {
            device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                handles.pipeline_layout,
                0,
                &[sets[i % 2]],
                &[],
            );
            device.cmd_push_constants(
                cmd,
                handles.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&[w, h, stride]),
            );
            device.cmd_dispatch(cmd, w.div_ceil(8), h.div_ceil(8), 1);
            device.cmd_write_timestamp(
                cmd,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                handles.queries,
                (i + 1) as u32,
            );
            if i < 2 {
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(
                            vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE,
                        )
                        .dst_access_mask(
                            vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE,
                        )],
                    &[],
                    &[],
                );
            }
        }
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
    let times = ticks
        .windows(2)
        .map(|t| {
            ((t[1].wrapping_sub(t[0])) & mask) as f64
                * f64::from(props.limits.timestamp_period)
                * 1e-6
        })
        .collect();
    Ok((out, times))
}

/// Execute against a caller-prepared packet: three contiguous arrays of vec4 f32 LE.
/// No file is opened by the backend.
pub fn run(w: u32, h: u32, packet: &[u8]) -> Result<(Vec<u8>, Vec<f64>), Error> {
    let n = extent(w, h)?;
    if packet.len() != n * 48 {
        return Err(Error::Unsupported("path filter packet size"));
    }
    let pixels: Vec<Pixel> = packet
        .as_chunks::<16>()
        .0
        .iter()
        .map(|p| {
            std::array::from_fn(|i| f32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap()))
        })
        .collect();
    let (out, times) = compute(w, h, &pixels[..n], &pixels[n..n * 2], &pixels[n * 2..])?;
    Ok((bytemuck::cast_slice(&out).to_vec(), times))
}

#[test]
fn rejects_extent_and_packet_before_device() {
    assert!(run(0, 12, &[]).is_err());
    assert!(run(1921, 1080, &[]).is_err());
    assert!(run(8, 8, &[0; 4]).is_err());
}
