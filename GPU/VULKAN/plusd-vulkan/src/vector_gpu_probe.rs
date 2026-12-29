//! Headless LV-GPU physical probe. The production renderer does not call this.
use crate::{
    Context, Error,
    command::Pool,
    memory::{Buffer, MemoryInfo},
};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vector-lantern.comp.spv"));
const N: usize = 128;
const ID: u64 = 0x1_0324_0104;
const CAP: u32 = N as u32 * 3;

struct Resident {
    device: ash::Device,
    header: Buffer,
    atlas: Buffer,
    output: Buffer,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl Resident {
    fn new(context: &Context, header: &[u32], groups: &[[u32; 12]]) -> Result<Self, Error> {
        let device = context.device().raw();
        // SAFETY: physical belongs to the context's live instance.
        let memory = MemoryInfo(unsafe {
            context
                .instance()
                .raw()
                .get_physical_device_memory_properties(context.device().physical())
        });
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let mut this = Self {
            device: device.clone(),
            header: Buffer::upload(device, memory, bytemuck::cast_slice(header), usage)?,
            atlas: Buffer::upload(device, memory, bytemuck::cast_slice(groups), usage)?,
            output: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(&vec![0_u32; 8 + 6 * N]),
                usage | vk::BufferUsageFlags::INDIRECT_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
            )?,
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        let bindings = [0, 1, 2].map(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i)
                .descriptor_count(1)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let pool_sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(3)];
        let push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(80)];
        // SAFETY: all descriptors are storage buffers owned by this state; pipeline
        // creation runs before any submission, handles are released with this object.
        unsafe {
            this.layout = device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .map_err(Error::Vulkan)?;
            this.pool = device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&pool_sizes),
                    None,
                )
                .map_err(Error::Vulkan)?;
            let layouts = [this.layout];
            this.set = device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(this.pool)
                        .set_layouts(&layouts),
                )
                .map_err(Error::Vulkan)?[0];
            let infos = [this.header.raw, this.atlas.raw, this.output.raw].map(|b| {
                [vk::DescriptorBufferInfo::default()
                    .buffer(b)
                    .range(vk::WHOLE_SIZE)]
            });
            let writes = std::array::from_fn::<_, 3, _>(|i| {
                vk::WriteDescriptorSet::default()
                    .dst_set(this.set)
                    .dst_binding(i as u32)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&infos[i])
            });
            device.update_descriptor_sets(&writes, &[]);
            this.pipeline_layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&layouts)
                        .push_constant_ranges(&push),
                    None,
                )
                .map_err(Error::Vulkan)?;
            let code = ash::util::read_spv(&mut std::io::Cursor::new(SPV))
                .map_err(|_| Error::Unsupported("LV-GPU SPIR-V"))?;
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
                    .layout(this.pipeline_layout)],
                None,
            );
            device.destroy_shader_module(shader, None);
            this.pipeline = match result {
                Ok(p) => p[0],
                Err((pipelines, e)) => {
                    for p in pipelines.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                        device.destroy_pipeline(p, None);
                    }
                    return Err(Error::Vulkan(e));
                }
            };
        }
        Ok(this)
    }

    fn run(&self, context: &Context, camera: [[f32; 4]; 4], id: u64) -> Result<Vec<u32>, Error> {
        let device = &self.device;
        let pool = Pool::create(device, context.graphics_queue())?;
        let cmd = pool.begin()?;
        let mut params = [0_u32; 20];
        for (dst, v) in params[..16].iter_mut().zip(camera.iter().flatten()) {
            *dst = v.to_bits();
        }
        params[17] = id as u32;
        params[18] = (id >> 32) as u32;
        params[19] = CAP;
        // SAFETY: the queue supports compute, state owns all bound resources, commands
        // have non-overlapping stages and explicit memory dependencies. The only CPU
        // wait/read is diagnostic AFTER the GPU-selected indirect dispatch completes.
        unsafe {
            device.cmd_fill_buffer(cmd, self.output.raw, 0, vk::WHOLE_SIZE, 0);
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE)],
                &[],
                &[],
            );
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline_layout,
                0,
                &[self.set],
                &[],
            );
            device.cmd_push_constants(
                cmd,
                self.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&params),
            );
            device.cmd_dispatch(cmd, (N as u32).div_ceil(64), 1, 1);
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE)],
                &[],
                &[],
            );
            params[16] = 1;
            device.cmd_push_constants(
                cmd,
                self.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&params),
            );
            device.cmd_dispatch(cmd, 1, 1, 1);
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::DRAW_INDIRECT | vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::INDIRECT_COMMAND_READ
                            | vk::AccessFlags::SHADER_READ
                            | vk::AccessFlags::SHADER_WRITE,
                    )],
                &[],
                &[],
            );
            params[16] = 2;
            device.cmd_push_constants(
                cmd,
                self.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&params),
            );
            device.cmd_dispatch_indirect(cmd, self.output.raw, 0);
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(
                        vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::TRANSFER_WRITE,
                    )
                    .dst_access_mask(vk::AccessFlags::HOST_READ)],
                &[],
                &[],
            );
            device.end_command_buffer(cmd).map_err(Error::Vulkan)?;
            let commands = [cmd];
            let submit = [vk::SubmitInfo::default().command_buffers(&commands)];
            device
                .queue_submit(context.device().queue(), &submit, vk::Fence::null())
                .map_err(Error::Vulkan)?;
            device
                .queue_wait_idle(context.device().queue())
                .map_err(Error::Vulkan)?;
        }
        let mut out = vec![0_u32; 8 + 6 * N];
        self.output.read_idle(bytemuck::cast_slice_mut(&mut out))?;
        Ok(out)
    }
}
impl Drop for Resident {
    fn drop(&mut self) {
        // SAFETY: this diagnostic waits for the owned submission before returning.
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}

fn group(i: usize) -> [u32; 12] {
    let x: f32 = if i < 64 { 0.0 } else { 20.0 };
    let mut words = [0; 12];
    for (dst, v) in words[..8]
        .iter_mut()
        .zip([x - 0.2, -0.2, 4.9, 0.0, x + 0.2, 0.2, 5.1, 0.0])
    {
        *dst = v.to_bits();
    }
    words[8] = i as u32 * 3;
    words[9] = 3;
    words[10] = 1;
    words
}
fn check(out: &[u32], expected: std::ops::Range<usize>) -> Result<(), Error> {
    let count = expected.len() as u32;
    if out[..8] != [count.div_ceil(64), 1, 1, 1, count, count, count * 3, 0] {
        eprintln!("LV output prefix {:?} expected {count}", &out[..8]);
        return Err(Error::Unsupported("LV-GPU indirect consumer mismatch"));
    }
    for i in 0..N {
        let got = &out[8 + i * 5..13 + i * 5];
        let want = if expected.contains(&i) {
            [3, 1, i as u32 * 3, 0, 0]
        } else {
            [0; 5]
        };
        if got != want {
            return Err(Error::Unsupported("LV-GPU ordered draw slots"));
        }
    }
    let mut compact = out[8 + 5 * N..8 + 5 * N + count as usize].to_vec();
    compact.sort_unstable();
    if compact != expected.map(|i| i as u32).collect::<Vec<_>>() {
        return Err(Error::Unsupported("LV-GPU compact work list"));
    }
    Ok(())
}

/// Run a bounded real-GPU test. No window and no production state is changed.
pub fn run() -> Result<String, Error> {
    let context = Context::new(crate::validation_from_env())?;
    // SAFETY: the query is for the selected physical device.
    let flags = unsafe {
        context
            .instance()
            .raw()
            .get_physical_device_queue_family_properties(context.device().physical())
    };
    if !flags[context.graphics_queue() as usize]
        .queue_flags
        .contains(vk::QueueFlags::COMPUTE)
    {
        return Err(Error::Unsupported("LV-GPU needs compute queue"));
    }
    let h = [
        u32::from_le_bytes(*b"LVH1"),
        1,
        12,
        1,
        ID as u32,
        (ID >> 32) as u32,
        CAP,
        N as u32,
        31,
        CAP,
        0,
        0,
    ];
    let groups: Vec<_> = (0..N).map(group).collect();
    let resident = Resident::new(&context, &h, &groups)?;
    let forward = [
        [0., 0., 0., 1.],
        [1., 0., 0., 1.],
        [0., 1., 0., 0.1],
        [0., 0., 1., 40.],
    ];
    let right = [
        [0., 0., 0., 1.],
        [0., 0., -1., 1.],
        [0., 1., 0., 0.1],
        [1., 0., 0., 40.],
    ];
    let back = [
        [0., 0., 0., 1.],
        [-1., 0., 0., 1.],
        [0., 1., 0., 0.1],
        [0., 0., -1., 40.],
    ];
    check(&resident.run(&context, forward, ID)?, 0..64)?;
    check(&resident.run(&context, right, ID)?, 64..128)?;
    check(&resident.run(&context, back, ID)?, 0..0)?;
    if resident
        .run(&context, forward, ID + 1)?
        .iter()
        .any(|&v| v != 0)
    {
        return Err(Error::Unsupported("LV-GPU stale generation accepted"));
    }
    let truncated = Resident::new(&context, &h[..1], &groups)?;
    if truncated
        .run(&context, forward, ID)?
        .iter()
        .any(|&v| v != 0)
    {
        return Err(Error::Unsupported("LV-GPU truncated header accepted"));
    }
    let mut broken = groups;
    broken[0][9] = CAP + 3;
    let malformed = Resident::new(&context, &h, &broken)?;
    let rejected = malformed.run(&context, forward, ID)?;
    if rejected[3] != 2 || rejected.iter().enumerate().any(|(i, &v)| i != 3 && v != 0) {
        return Err(Error::Unsupported("LV-GPU malformed packet accepted"));
    }
    Ok(format!(
        "LV-GPU {}: 128 groups, forward 64, right 64, reverse 0; 3 resident runs reused header+atlas, stale/truncated/malformed rejected; GPU indirect consumer matched exact counts and ordered slots. No draws yet.",
        context.summary()
    ))
}
