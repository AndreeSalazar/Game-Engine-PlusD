//! Headless LV-GPU physical probe. The production renderer does not call this.
use crate::{
    Context, Error,
    command::Pool,
    memory::{Buffer, MemoryInfo},
};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vector-lantern.comp.spv"));
const N: usize = 128;
const STATE_WORDS: usize = 36;
#[derive(Clone, Copy, PartialEq, Eq)]
enum RecordingMode {
    Direct,
    Remembered,
    Compact,
    Spatial,
    SpatialAdaptive,
}

const ID: u64 = 0x1_0324_0104;
const CAP: u32 = N as u32 * 3;

pub(crate) struct Resident {
    count: u32,
    prepared: std::cell::Cell<u32>,
    compacted: std::cell::Cell<bool>,
    diagnostic_camera: std::cell::Cell<Option<[[f32; 4]; 4]>>,
    device: ash::Device,
    header: Buffer,
    atlas: Buffer,
    spatial: Buffer,
    spatial_valid: bool,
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
        Self::create_impl(device, memory, header, groups, true)
    }

    pub(crate) fn create(
        device: &ash::Device,
        memory: MemoryInfo,
        header: &[u32],
        groups: &[[u32; 12]],
    ) -> Result<Self, Error> {
        Self::create_impl(
            device,
            memory,
            header,
            groups,
            matches!(crate::scene::vector_mode(), 8 | 9),
        )
    }
    fn create_impl(
        device: &ash::Device,
        memory: MemoryInfo,
        header: &[u32],
        groups: &[[u32; 12]],
        spatial_requested: bool,
    ) -> Result<Self, Error> {
        let count =
            u32::try_from(groups.len()).map_err(|_| Error::Unsupported("LV-GPU group count"))?;
        if !(128..=4096).contains(&count) {
            return Err(Error::Unsupported("LV-GPU group count"));
        }
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let spatial = if spatial_requested && header.len() == 12 {
            crate::vector_gpu_spatial::build(
                groups,
                u64::from(header[4]) | (u64::from(header[5]) << 32),
            )
        } else {
            None
        };
        let spatial_valid = spatial.is_some();
        let spatial = spatial.unwrap_or_else(|| vec![0]);
        let mut this = Self {
            count,
            prepared: std::cell::Cell::new(0),
            compacted: std::cell::Cell::new(false),
            diagnostic_camera: std::cell::Cell::new(None),
            device: device.clone(),
            header: Buffer::upload(device, memory, bytemuck::cast_slice(header), usage)?,
            atlas: Buffer::upload(device, memory, bytemuck::cast_slice(groups), usage)?,
            spatial: Buffer::upload(device, memory, bytemuck::cast_slice(&spatial), usage)?,
            spatial_valid,
            output: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(&vec![0_u32; 8 + 6 * groups.len() + STATE_WORDS]),
                usage | vk::BufferUsageFlags::INDIRECT_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
            )?,
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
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
            let infos = [
                this.header.raw,
                this.atlas.raw,
                this.output.raw,
                this.spatial.raw,
            ]
            .map(|b| {
                [vk::DescriptorBufferInfo::default()
                    .buffer(b)
                    .range(vk::WHOLE_SIZE)]
            });
            let writes = std::array::from_fn::<_, 4, _>(|i| {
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

    fn record(
        &self,
        cmd: vk::CommandBuffer,
        camera: [[f32; 4]; 4],
        id: u64,
        capacity: u32,
        diagnostic: bool,
        mode: RecordingMode,
    ) {
        let remembered = mode != RecordingMode::Direct;
        let device = &self.device;
        let mut params = [0_u32; 20];
        for (dst, v) in params[..16].iter_mut().zip(camera.iter().flatten()) {
            *dst = v.to_bits();
        }
        params[17] = id as u32;
        params[18] = (id >> 32) as u32;
        params[19] = capacity;
        // SAFETY: the queue supports compute, state owns all bound resources, commands
        // have non-overlapping stages and explicit memory dependencies. The only CPU
        // wait/read is diagnostic AFTER the GPU-selected indirect dispatch completes.
        unsafe {
            if remembered {
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::DRAW_INDIRECT | vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(
                            vk::AccessFlags::INDIRECT_COMMAND_READ
                                | vk::AccessFlags::SHADER_READ
                                | vk::AccessFlags::SHADER_WRITE,
                        )
                        .dst_access_mask(
                            vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE,
                        )],
                    &[],
                    &[],
                );
            } else {
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::DRAW_INDIRECT | vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(
                            vk::AccessFlags::INDIRECT_COMMAND_READ
                                | vk::AccessFlags::SHADER_READ
                                | vk::AccessFlags::SHADER_WRITE,
                        )
                        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)],
                    &[],
                    &[],
                );
                device.cmd_fill_buffer(cmd, self.output.raw, 0, vk::WHOLE_SIZE, 0);
                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::DependencyFlags::empty(),
                    &[vk::MemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .dst_access_mask(
                            vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE,
                        )],
                    &[],
                    &[],
                );
            }
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline_layout,
                0,
                &[self.set],
                &[],
            );
            if remembered {
                params[16] = match mode {
                    RecordingMode::Spatial => 9,
                    RecordingMode::SpatialAdaptive => 11,
                    RecordingMode::Compact => 6,
                    _ => 3,
                };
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
                params[16] = if matches!(
                    mode,
                    RecordingMode::Spatial | RecordingMode::SpatialAdaptive
                ) {
                    if diagnostic || std::env::var_os("PLUSD_VECTOR_GPU_READBACK").is_some() {
                        10
                    } else {
                        8
                    }
                } else {
                    0
                };
                device.cmd_push_constants(
                    cmd,
                    self.pipeline_layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    bytemuck::cast_slice(&params),
                );
                device.cmd_dispatch_indirect(
                    cmd,
                    self.output.raw,
                    u64::from(8 + 6 * self.count) * 4,
                );
            } else {
                device.cmd_push_constants(
                    cmd,
                    self.pipeline_layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    bytemuck::cast_slice(&params),
                );
                device.cmd_dispatch(cmd, self.count.div_ceil(64), 1, 1);
            }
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
            params[16] = if matches!(
                mode,
                RecordingMode::Compact | RecordingMode::Spatial | RecordingMode::SpatialAdaptive
            ) {
                4
            } else {
                1
            };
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
            if !diagnostic {
                if std::env::var_os("PLUSD_VECTOR_GPU_READBACK").is_some() {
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
                }
                return;
            }
            params[16] = if matches!(
                mode,
                RecordingMode::Compact | RecordingMode::Spatial | RecordingMode::SpatialAdaptive
            ) {
                5
            } else {
                2
            };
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
        }
    }

    pub(crate) fn prepare_draw(
        &self,
        cmd: vk::CommandBuffer,
        camera: [[f32; 4]; 4],
        id: u64,
        capacity: u32,
        limit: u32,
        supports_count: bool,
    ) {
        self.prepared.set(0);
        if limit == 0 {
            return;
        }
        let mode = match crate::scene::vector_mode() {
            9 if supports_count && limit >= self.count && self.spatial_valid => {
                RecordingMode::SpatialAdaptive
            }
            8 if supports_count && limit >= self.count && self.spatial_valid => {
                RecordingMode::Spatial
            }
            7..=9 if supports_count && limit >= self.count => RecordingMode::Compact,
            6..=9 => RecordingMode::Remembered,
            _ => RecordingMode::Direct,
        };
        self.compacted.set(matches!(
            mode,
            RecordingMode::Compact | RecordingMode::Spatial | RecordingMode::SpatialAdaptive
        ));
        self.record(cmd, camera, id, capacity, false, mode);
        if std::env::var_os("PLUSD_VECTOR_GPU_READBACK").is_some() {
            self.diagnostic_camera.set(Some(camera));
        }
        self.prepared.set(limit.min(self.count));
    }

    pub(crate) fn reset_draw(&self) {
        self.prepared.set(0);
    }

    pub(crate) fn prepared(&self) -> bool {
        self.prepared.get() != 0
    }

    pub(crate) fn diagnostic_camera(&self) -> Option<[[f32; 4]; 4]> {
        self.diagnostic_camera.get()
    }

    pub(crate) fn diagnostic_idle(
        &self,
        expected: &[(u32, u32)],
    ) -> Result<(u32, u32, u64, u32), Error> {
        let mut words = vec![0_u32; 8 + 6 * self.count as usize + STATE_WORDS];
        self.output
            .read_idle(bytemuck::cast_slice_mut(&mut words))?;
        let state = 8 + 6 * self.count as usize;
        if matches!(crate::scene::vector_mode(), 6..=9) {
            eprintln!(
                "PlusD LV-GPU memory: checks={} rebuilds={} reuse={} producer_groups_last={}",
                words[state + 5] + words[state + 6],
                words[state + 5],
                words[state + 6],
                words[state]
            );
        }
        if words[3] != 1 {
            return Err(Error::Unsupported("LV-GPU draw header/ranges rejected"));
        }
        let mut actual: Vec<(u32, u32)> = Vec::new();
        for i in 0..self.count as usize {
            let count = words[8 + 5 * i];
            if count == 0 {
                continue;
            }
            let first = words[10 + 5 * i];
            if words[9 + 5 * i] != 1 || words[11 + 5 * i] != 0 || words[12 + 5 * i] != 0 {
                return Err(Error::Unsupported("LV-GPU indirect draw fields"));
            }
            if let Some((old_first, old_count)) = actual.last_mut()
                && *old_first + *old_count == first
            {
                *old_count += count;
            } else {
                actual.push((first, count));
            }
        }
        if actual != expected {
            eprintln!("LV-GPU actual {:?} CPU {:?}", actual, expected);
            return Err(Error::Unsupported(
                "LV-GPU selection differs from CPU oracle",
            ));
        }
        if words[state + 27] >= 2 {
            eprintln!(
                "PlusD LV-GPU spatial: parent_tests={} leaf_tests={} accepted_by_parent={} rejected_by_parent={}",
                words[state + 28],
                words[state + 29],
                words[state + 30],
                words[state + 31]
            );
        }
        if words[state + 27] == 3 {
            eprintln!(
                "PlusD LV-GPU spatial adaptive: flat_rebuilds={} cost_last={} cooldown={} route_spatial={}",
                words[state + 35],
                words[state + 32],
                words[state + 33],
                words[state + 34]
            );
        }
        if self.compacted.get() {
            if words[7] as usize != actual.len() {
                return Err(Error::Unsupported("LV-GPU compact draw count"));
            }
            eprintln!(
                "PlusD LV-GPU compact: slots={} real_commands={} mode=resident_count",
                self.count, words[7]
            );
        }
        let indices = (0..self.count as usize)
            .map(|i| u64::from(words[8 + 5 * i]))
            .sum();
        Ok((
            self.count,
            words[4],
            indices,
            self.count.div_ceil(self.prepared.get().max(1)),
        ))
    }

    pub(crate) fn draw(&self, cmd: vk::CommandBuffer) {
        let limit = self.prepared.get();
        if limit == 0 {
            return;
        }
        if self.compacted.get() {
            // SAFETY: the selected device enabled drawIndirectCount and multiDrawIndirect;
            // count and draw buffer ranges were bounded to self.count by the producer.
            unsafe {
                self.device.cmd_draw_indexed_indirect_count(
                    cmd,
                    self.output.raw,
                    32,
                    self.output.raw,
                    28,
                    self.count,
                    20,
                );
            }
            return;
        }
        let mut first = 0;
        // SAFETY: producer and barrier precede the rendering pass, buffer has
        // INDIRECT_BUFFER usage, every slot has five uints in original order.
        // The caller binds the mesh's vertex and index buffers before this call.
        unsafe {
            while first < self.count {
                let n = limit.min(self.count - first);
                self.device.cmd_draw_indexed_indirect(
                    cmd,
                    self.output.raw,
                    32 + u64::from(first) * 20,
                    n,
                    20,
                );
                first += n;
            }
        }
    }

    fn run(
        &self,
        context: &Context,
        camera: [[f32; 4]; 4],
        id: u64,
        remembered: bool,
    ) -> Result<Vec<u32>, Error> {
        self.run_mode(
            context,
            camera,
            id,
            if remembered {
                RecordingMode::Remembered
            } else {
                RecordingMode::Direct
            },
        )
    }

    fn run_mode(
        &self,
        context: &Context,
        camera: [[f32; 4]; 4],
        id: u64,
        mode: RecordingMode,
    ) -> Result<Vec<u32>, Error> {
        let device = &self.device;
        let pool = Pool::create(device, context.graphics_queue())?;
        let cmd = pool.begin()?;
        self.record(cmd, camera, id, CAP, true, mode);
        // SAFETY: diagnostic waits after all recorded compute, no mid-chain readback.
        unsafe {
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
        let mut out = vec![0_u32; 8 + 6 * self.count as usize + STATE_WORDS];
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
    check(&resident.run(&context, forward, ID, false)?, 0..64)?;
    check(&resident.run(&context, right, ID, false)?, 64..128)?;
    check(&resident.run(&context, back, ID, false)?, 0..0)?;
    if resident
        .run(&context, forward, ID + 1, false)?
        .iter()
        .any(|&v| v != 0)
    {
        return Err(Error::Unsupported("LV-GPU stale generation accepted"));
    }
    let memory = Resident::new(&context, &h, &groups)?;
    let state = 8 + 6 * N;
    for (camera, expected, rebuild, reuse, dispatch) in [
        (forward, 0..64, 1, 0, 2),
        (forward, 0..64, 1, 1, 0),
        (right, 64..128, 2, 1, 2),
        (right, 64..128, 2, 2, 0),
        (back, 0..0, 3, 2, 2),
        (back, 0..0, 3, 3, 0),
    ] {
        let out = memory.run(&context, camera, ID, true)?;
        check(&out, expected)?;
        if out[state] != dispatch
            || out[state + 5] != rebuild
            || out[state + 6] != reuse
            || out[state + 3] != 1
        {
            eprintln!("LV-GPU memory state {:?}", &out[state..state + 8]);
            return Err(Error::Unsupported(
                "LV-GPU resident key did not reuse/rebuild",
            ));
        }
    }
    let stale = memory.run(&context, back, ID + 1, true)?;
    if stale[..state].iter().any(|&v| v != 0) || stale[state] != 0 || stale[state + 3] != 0 {
        return Err(Error::Unsupported(
            "LV-GPU cached generation survived invalidation",
        ));
    }
    let restored = memory.run(&context, back, ID, true)?;
    check(&restored, 0..0)?;
    if restored[state] != 2 || restored[state + 5] != 4 {
        return Err(Error::Unsupported("LV-GPU did not recover after denial"));
    }
    let compact = Resident::new(&context, &h, &groups)?;
    for (camera, first, amount, visible) in [
        (forward, 0u32, 192u32, 64u32),
        (forward, 0, 192, 64),
        (right, 192, 192, 64),
        (back, 0, 0, 0),
    ] {
        let out = compact.run_mode(&context, camera, ID, RecordingMode::Compact)?;
        let calls = u32::from(amount != 0);
        if out[..8] != [calls, 1, 1, 1, visible, calls, amount, calls]
            || (amount != 0 && out[8..13] != [amount, 1, first, 0, 0])
            || out[(8 + 5 * calls as usize)..8 + 5 * N]
                .iter()
                .any(|&v| v != 0)
        {
            eprintln!("LV compact prefix {:?}", &out[..13]);
            return Err(Error::Unsupported("LV-GPU compact ordered draw mismatch"));
        }
    }
    // Interleaved group positions require 64 disjoint commands, not one merged range.
    let alternate: Vec<_> = (0..N)
        .map(|i| {
            let mut g = group(if i % 2 == 0 { 0 } else { 64 });
            g[8] = i as u32 * 3;
            g
        })
        .collect();
    let separate = Resident::new(&context, &h, &alternate)?;
    let out = separate.run_mode(&context, forward, ID, RecordingMode::Compact)?;
    if out[..8] != [1, 1, 1, 1, 64, 64, 192, 64]
        || (0..64).any(|i| out[8 + 5 * i..13 + 5 * i] != [3, 1, (6 * i) as u32, 0, 0])
    {
        return Err(Error::Unsupported("LV-GPU compact merged disjoint ranges"));
    }
    let spatial = Resident::new(&context, &h, &alternate)?;
    let data = spatial.run_mode(&context, forward, ID, RecordingMode::Spatial)?;
    if data[..8] != [1, 1, 1, 1, 64, 64, 192, 64]
        || data[state + 28] != 8
        || data[state + 29] != 0
        || data[state + 30] != 64
        || data[state + 31] != 64
        || (0..64).any(|i| data[8 + 5 * i..13 + 5 * i] != [3, 1, (6 * i) as u32, 0, 0])
    {
        eprintln!(
            "LV spatial prefix {:?} state {:?}",
            &data[..8],
            &data[state + 28..]
        );
        return Err(Error::Unsupported("LV-GPU spatial parent or ordered slots"));
    }
    let reuse = spatial.run_mode(&context, forward, ID, RecordingMode::Spatial)?;
    if reuse[state] != 0
        || reuse[state + 28] != 8
        || reuse[state + 29] != 0
        || reuse[..8] != data[..8]
    {
        return Err(Error::Unsupported(
            "LV-GPU spatial memory reused incorrectly",
        ));
    }
    let partial: Vec<_> = (0..N)
        .map(|i| {
            let mut g = group(i);
            g[0] = (-20f32).to_bits();
            g[4] = 20f32.to_bits();
            g
        })
        .collect();
    let adaptive = Resident::new(&context, &h, &partial)?;
    let initial = adaptive.run_mode(&context, forward, ID, RecordingMode::SpatialAdaptive)?;
    if initial[state + 32] != 136
        || initial[state + 33] != 8
        || initial[state + 34] != 1
        || initial[..8] != [1, 1, 1, 1, 128, 1, 384, 1]
    {
        return Err(Error::Unsupported(
            "LV-GPU expensive spatial route not rejected",
        ));
    }
    let mut changed = forward;
    changed[0][0] = 0.1;
    let flat = adaptive.run_mode(&context, changed, ID, RecordingMode::SpatialAdaptive)?;
    if flat[state + 35] != 1
        || flat[state + 33] != 7
        || flat[state + 34] != 0
        || flat[..8] != initial[..8]
    {
        return Err(Error::Unsupported("LV-GPU did not choose flat path"));
    }
    let flat_reused = adaptive.run_mode(&context, changed, ID, RecordingMode::SpatialAdaptive)?;
    if flat_reused[state] != 0 || flat_reused[state + 35] != 1 || flat_reused[state + 33] != 7 {
        return Err(Error::Unsupported("LV-GPU flat path reuse"));
    }
    let truncated = Resident::new(&context, &h[..1], &groups)?;
    if truncated
        .run(&context, forward, ID, false)?
        .iter()
        .any(|&v| v != 0)
    {
        return Err(Error::Unsupported("LV-GPU truncated header accepted"));
    }
    let mut broken = groups;
    broken[0][9] = CAP + 3;
    let malformed = Resident::new(&context, &h, &broken)?;
    let rejected = malformed.run(&context, forward, ID, false)?;
    if rejected[3] != 2 || rejected.iter().enumerate().any(|(i, &v)| i != 3 && v != 0) {
        return Err(Error::Unsupported("LV-GPU malformed packet accepted"));
    }
    Ok(format!(
        "LV-GPU {}: 128 groups, forward 64, right 64, reverse 0; 3 resident runs reused header+atlas, stale/truncated/malformed rejected; GPU indirect consumer matched exact counts and ordered slots. Resident GPU key: 3 reuses with zero producer groups, 4 rebuilds including recovery after denial. Compact GPU counts 64 adjacent groups -> 1 command; 64 disjoint groups -> 64. Spatial atlas: 128 groups, 8 parent tests, 0 leaf tests, 64 accepted and 64 rejected in grouped bank. Adaptive spatial: 136 tests vs128 groups triggers GPU-only flat fallback; identical commands, cooldown preserved on exact reuse.",
        context.summary()
    ))
}
