//! Resident native Vulkan lab: full versus anchor+reconstruct+native fallback.
use crate::{
    Context, Error,
    command::Pool,
    memory::{Buffer, MemoryInfo},
};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rvs-shade.comp.spv"));
const TILE_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rvs-shade-tile.comp.spv"));
mod compact;
const COMPACT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rvs-shade-compact.comp.spv"));
type Pixel = [f32; 4];
pub struct Report {
    pub base: Vec<Pixel>,
    pub selective: Vec<Pixel>,
    pub native_ms: Vec<f64>,
    pub selective_ms: Vec<f64>,
    pub local_bytes: u64,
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
        return Err(Error::Unsupported("RVS probe extent"));
    }
    Ok((w * h) as usize)
}

pub fn run(
    w: u32,
    h: u32,
    guides: &[[u32; 12]],
    lights: &[[f32; 4]],
    tiled: bool,
    compacted: bool,
) -> Result<Report, Error> {
    if compacted && !tiled {
        return Err(Error::Unsupported("RVS compact requires tile"));
    }
    let packed = if compacted {
        Some(compact::pack(guides)?)
    } else {
        None
    };
    let guide_bytes = packed.as_ref().map_or_else(
        || bytemuck::cast_slice(guides),
        |p| bytemuck::cast_slice(p.as_slice()),
    );

    let n = extent(w, h)?;
    if guides.len() != n
        || lights.is_empty()
        || lights.len() > 16
        || !lights.len().is_multiple_of(2)
        || lights.iter().flatten().any(|v| !v.is_finite())
    {
        return Err(Error::Unsupported("RVS resident packet"));
    }
    let light_count = (lights.len() / 2) as u32;
    for light in lights.as_chunks::<2>().0 {
        if light[0][3] <= 0. || light[1].iter().any(|v| *v < 0.) {
            return Err(Error::Unsupported("RVS resident light"));
        }
    }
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
    let limit = u64::from(props.limits.max_storage_buffer_range);
    if !q.queue_flags.contains(vk::QueueFlags::COMPUTE)
        || q.timestamp_valid_bits == 0
        || guide_bytes.len() as u64 > limit
    {
        return Err(Error::Unsupported("RVS resident limits"));
    }
    let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
    let sw = w.div_ceil(2);
    let sh = h.div_ceil(2);
    let sizes = [
        if tiled { 16 } else { u64::from(sw * sh) * 16 },
        n as u64 * 16,
        guide_bytes.len() as u64,
        lights.len() as u64 * 16,
    ];
    let a = Buffer::rvs_local(device, memory, sizes[0], usage)?;
    let b = Buffer::rvs_local(
        device,
        memory,
        sizes[1],
        usage | vk::BufferUsageFlags::TRANSFER_SRC,
    )?;
    let g = Buffer::rvs_local(
        device,
        memory,
        sizes[2],
        usage | vk::BufferUsageFlags::TRANSFER_DST,
    )?;
    let m = Buffer::rvs_local(
        device,
        memory,
        sizes[3],
        usage | vk::BufferUsageFlags::TRANSFER_DST,
    )?;
    let staging_g = Buffer::upload(
        device,
        memory,
        guide_bytes,
        vk::BufferUsageFlags::TRANSFER_SRC,
    )?;
    let staging_m = Buffer::upload(
        device,
        memory,
        bytemuck::cast_slice(lights),
        vk::BufferUsageFlags::TRANSFER_SRC,
    )?;
    let readback = Buffer::upload(
        device,
        memory,
        &vec![0u8; n * 16],
        vk::BufferUsageFlags::TRANSFER_DST,
    )?;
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
    let pool_sizes = [vk::DescriptorPoolSize::default()
        .ty(vk::DescriptorType::STORAGE_BUFFER)
        .descriptor_count(4)];
    let push = [vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::COMPUTE)
        .size(16)];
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
                    .pool_sizes(&pool_sizes),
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
        let code = ash::util::read_spv(&mut std::io::Cursor::new(if compacted {
            COMPACT_SPV
        } else if tiled {
            TILE_SPV
        } else {
            SPV
        }))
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
    let queue = context.device().queue();
    let submit = |cmd| -> Result<(), Error> {
        // SAFETY: all recording uses the single pool; queue idle before reuse.
        unsafe {
            device.end_command_buffer(cmd).map_err(Error::Vulkan)?;
            device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&[cmd])],
                    vk::Fence::null(),
                )
                .map_err(Error::Vulkan)?;
            device.queue_wait_idle(queue).map_err(Error::Vulkan)?;
        }
        Ok(())
    };
    let cmd = pool.begin()?;
    // SAFETY: disjoint staging and device-local buffers, valid exact copy ranges.
    unsafe {
        device.cmd_copy_buffer(
            cmd,
            staging_g.raw,
            g.raw,
            &[vk::BufferCopy::default().size(sizes[2])],
        );
        device.cmd_copy_buffer(
            cmd,
            staging_m.raw,
            m.raw,
            &[vk::BufferCopy::default().size(sizes[3])],
        );
        device.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ)],
            &[],
            &[],
        );
    }
    submit(cmd)?;
    drop(staging_g);
    drop(staging_m);
    let iteration = |selective: bool, read: bool| -> Result<(f64, Vec<Pixel>), Error> {
        let cmd = pool.begin()?;
        let mut ticks = [0u64; 2];
        // SAFETY: dispatch dimensions and descriptor ranges validated; all GPU
        // intermediate dependencies explicit, no CPU work between passes.
        unsafe {
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::MEMORY_WRITE | vk::AccessFlags::MEMORY_READ)
                    .dst_access_mask(vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::SHADER_READ)],
                &[],
                &[],
            );
            device.cmd_reset_query_pool(cmd, handles.queries, 0, 2);
            device.cmd_write_timestamp(
                cmd,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                handles.queries,
                0,
            );
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, handles.pipeline);
            device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                handles.pipeline_layout,
                0,
                &sets,
                &[],
            );
            if selective && !tiled {
                device.cmd_push_constants(
                    cmd,
                    handles.pipeline_layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    bytemuck::cast_slice(&[w, h, 1, light_count]),
                );
                device.cmd_dispatch(cmd, sw.div_ceil(8), sh.div_ceil(8), 1);
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                        .dst_access_mask(vk::AccessFlags::SHADER_READ)],
                    &[],
                    &[],
                );
            }
            device.cmd_push_constants(
                cmd,
                handles.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&[
                    w,
                    h,
                    if selective {
                        if tiled { 3 } else { 2 }
                    } else {
                        0
                    },
                    light_count,
                ]),
            );
            let wg = if tiled { 16 } else { 8 };
            device.cmd_dispatch(cmd, w.div_ceil(wg), h.div_ceil(wg), 1);
            device.cmd_write_timestamp(
                cmd,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                handles.queries,
                1,
            );
            if read {
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                        .dst_access_mask(vk::AccessFlags::TRANSFER_READ)],
                    &[],
                    &[],
                );
                device.cmd_copy_buffer(
                    cmd,
                    b.raw,
                    readback.raw,
                    &[vk::BufferCopy::default().size(sizes[1])],
                );
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .dst_access_mask(vk::AccessFlags::HOST_READ)],
                    &[],
                    &[],
                );
            }
        }
        submit(cmd)?;
        // SAFETY: query completed before read.
        unsafe {
            device
                .get_query_pool_results(
                    handles.queries,
                    0,
                    &mut ticks,
                    vk::QueryResultFlags::TYPE_64,
                )
                .map_err(Error::Vulkan)?;
        }
        let mask = u64::MAX >> (64 - q.timestamp_valid_bits);
        let ms = ((ticks[1].wrapping_sub(ticks[0])) & mask) as f64
            * f64::from(props.limits.timestamp_period)
            * 1e-6;
        let mut out = Vec::new();
        if read {
            out.resize(n, [0.; 4]);
            readback.read_idle(bytemuck::cast_slice_mut(&mut out))?;
        }
        Ok((ms, out))
    };
    let (_, base) = iteration(false, true)?;
    let (_, base_repeat) = iteration(false, true)?;
    let (_, selective) = iteration(true, true)?;
    let (_, selective_repeat) = iteration(true, true)?;
    if base != base_repeat || selective != selective_repeat {
        return Err(Error::Unsupported("RVS resident A/A B/B mismatch"));
    }
    let (mut native_ms, mut selective_ms) = (Vec::new(), Vec::new());
    // Resident alternation, 4 warmups per mode; 20 measured per mode.
    for cycle in 0..12 {
        for mode in [false, true, true, false] {
            let (ms, _) = iteration(mode, false)?;
            if cycle >= 2 {
                if mode {
                    selective_ms.push(ms);
                } else {
                    native_ms.push(ms);
                }
            }
        }
    }
    Ok(Report {
        base,
        selective,
        native_ms,
        selective_ms,
        local_bytes: sizes.iter().sum(),
    })
}

#[test]
fn reject_shapes_before_driver() {
    assert!(run(0, 1, &[], &[], false, false).is_err());
    assert!(run(2, 2, &[[0; 12]; 4], &[], false, false).is_err());
    assert!(run(2, 2, &[[0; 12]; 4], &[[0.; 4]; 2], false, false).is_err());
}
