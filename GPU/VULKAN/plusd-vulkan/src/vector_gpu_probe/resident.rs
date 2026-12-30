//! GPU-resident visibility resources, validated descriptor layout and submission recording.
use super::{CAP, RecordingMode, SPV, STATE_WORDS};
use crate::{
    Context, Error,
    command::Pool,
    memory::{Buffer, MemoryInfo},
    vector_occlusion::SolidBox,
};
use ash::vk;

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
    optical: Buffer,
    blockers: std::cell::RefCell<Vec<SolidBox>>,
    optical_used: std::cell::Cell<bool>,
    output: Buffer,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl Resident {
    pub(super) fn new(
        context: &Context,
        header: &[u32],
        groups: &[[u32; 12]],
    ) -> Result<Self, Error> {
        let device = context.device().raw();
        // SAFETY: physical belongs to the context's live instance.
        let memory = MemoryInfo(unsafe {
            context
                .instance()
                .raw()
                .get_physical_device_memory_properties(context.device().physical())
        });
        Self::create_impl(device, memory, header, groups, true, Vec::new())
    }

    pub(crate) fn create(
        device: &ash::Device,
        memory: MemoryInfo,
        header: &[u32],
        groups: &[[u32; 12]],
        blockers: Vec<SolidBox>,
    ) -> Result<Self, Error> {
        Self::create_impl(
            device,
            memory,
            header,
            groups,
            matches!(crate::scene::vector_mode(), 8..=12),
            blockers,
        )
    }
    pub(super) fn create_impl(
        device: &ash::Device,
        memory: MemoryInfo,
        header: &[u32],
        groups: &[[u32; 12]],
        spatial_requested: bool,
        blockers: Vec<SolidBox>,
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
        let generation = if header.len() == 12 {
            u64::from(header[4]) | (u64::from(header[5]) << 32)
        } else {
            0
        };
        let optical = crate::vector_occlusion::packet(&blockers, generation);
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
            optical: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(&optical),
                usage | vk::BufferUsageFlags::TRANSFER_DST,
            )?,
            blockers: std::cell::RefCell::new(blockers),
            optical_used: std::cell::Cell::new(false),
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
        let bindings = [0, 1, 2, 3, 4].map(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i)
                .descriptor_count(1)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let pool_sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(5)];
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
                this.optical.raw,
            ]
            .map(|b| {
                [vk::DescriptorBufferInfo::default()
                    .buffer(b)
                    .range(vk::WHOLE_SIZE)]
            });
            let writes = std::array::from_fn::<_, 5, _>(|i| {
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
                    RecordingMode::Optical => 12,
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
                    RecordingMode::Spatial
                        | RecordingMode::SpatialAdaptive
                        | RecordingMode::Optical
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
                RecordingMode::Compact
                    | RecordingMode::Spatial
                    | RecordingMode::SpatialAdaptive
                    | RecordingMode::Optical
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
                RecordingMode::Compact
                    | RecordingMode::Spatial
                    | RecordingMode::SpatialAdaptive
                    | RecordingMode::Optical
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

    /// Changes in physical blocker geometry invalidate the GPU key even if
    /// the camera remains completely unchanged.
    pub(crate) fn update_optical(&self, cmd: vk::CommandBuffer, id: u64, blockers: &[SolidBox]) {
        if self.blockers.borrow().as_slice() == blockers {
            return;
        }
        let packet = crate::vector_occlusion::packet(blockers, id);
        let state_valid = u64::from(8 + 6 * self.count + 3) * 4;
        // SAFETY: owned buffers, aligned bounded packet and state word.
        // The frame fence and barriers order previous readers and next producer.
        unsafe {
            let stage =
                vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::DRAW_INDIRECT;
            self.device.cmd_pipeline_barrier(
                cmd,
                stage,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(
                        vk::AccessFlags::SHADER_READ
                            | vk::AccessFlags::SHADER_WRITE
                            | vk::AccessFlags::INDIRECT_COMMAND_READ,
                    )
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)],
                &[],
                &[],
            );
            self.device
                .cmd_update_buffer(cmd, self.optical.raw, 0, bytemuck::cast_slice(&packet));
            self.device
                .cmd_fill_buffer(cmd, self.output.raw, state_valid, 4, 0);
            self.device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                stage,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::SHADER_READ
                            | vk::AccessFlags::SHADER_WRITE
                            | vk::AccessFlags::INDIRECT_COMMAND_READ,
                    )],
                &[],
                &[],
            );
        }
        self.blockers.replace(blockers.to_vec());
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
            10..=12
                if supports_count
                    && limit >= self.count
                    && self.spatial_valid
                    && !self.blockers.borrow().is_empty() =>
            {
                RecordingMode::Optical
            }
            9..=12 if supports_count && limit >= self.count && self.spatial_valid => {
                RecordingMode::SpatialAdaptive
            }
            8 if supports_count && limit >= self.count && self.spatial_valid => {
                RecordingMode::Spatial
            }
            7..=12 if supports_count && limit >= self.count => RecordingMode::Compact,
            6..=12 => RecordingMode::Remembered,
            _ => RecordingMode::Direct,
        };
        self.compacted.set(matches!(
            mode,
            RecordingMode::Compact
                | RecordingMode::Spatial
                | RecordingMode::SpatialAdaptive
                | RecordingMode::Optical
        ));
        self.optical_used.set(mode == RecordingMode::Optical);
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

    pub(crate) fn optical_blockers(&self) -> Option<Vec<SolidBox>> {
        self.optical_used
            .get()
            .then(|| self.blockers.borrow().clone())
    }

    pub(crate) fn diagnostic_camera(&self) -> Option<[[f32; 4]; 4]> {
        self.diagnostic_camera.get()
    }

    pub(crate) fn diagnostic_idle(
        &self,
        expected: &[(u32, u32)],
        minimum: Option<&[(u32, u32)]>,
    ) -> Result<(u32, u32, u64, u32), Error> {
        let mut words = vec![0_u32; 8 + 6 * self.count as usize + STATE_WORDS];
        self.output
            .read_idle(bytemuck::cast_slice_mut(&mut words))?;
        let state = 8 + 6 * self.count as usize;
        if matches!(crate::scene::vector_mode(), 6..=12) {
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
        fn includes(hay: &[(u32, u32)], needles: &[(u32, u32)]) -> bool {
            let mut j = 0;
            for &(first, count) in needles {
                while j < hay.len() && hay[j].0 + hay[j].1 <= first {
                    j += 1;
                }
                if j == hay.len() || hay[j].0 > first || hay[j].0 + hay[j].1 < first + count {
                    return false;
                }
            }
            true
        }
        if let Some(minimum) = minimum {
            if !includes(expected, &actual) || !includes(&actual, minimum) {
                eprintln!(
                    "LV-GPU optical actual {:?} max {:?} min {:?}",
                    actual, expected, minimum
                );
                return Err(Error::Unsupported(
                    "LV-GPU optical discards beyond CPU certificate",
                ));
            }
            eprintln!(
                "PlusD LV-GPU optical: tests={} leaf_rejects={} parent_rejects={} covered_groups={} certified_subset=ok",
                words[state + 36],
                words[state + 37],
                words[state + 38],
                words[state + 39]
            );
        } else if actual != expected {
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
        if words[state + 27] >= 3 {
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

    pub(super) fn run(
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

    pub(super) fn run_mode(
        &self,
        context: &Context,
        camera: [[f32; 4]; 4],
        id: u64,
        mode: RecordingMode,
    ) -> Result<Vec<u32>, Error> {
        self.run_mode_with_optical(context, camera, id, mode, None)
    }

    pub(super) fn run_mode_with_optical(
        &self,
        context: &Context,
        camera: [[f32; 4]; 4],
        id: u64,
        mode: RecordingMode,
        blockers: Option<&[SolidBox]>,
    ) -> Result<Vec<u32>, Error> {
        let device = &self.device;
        let pool = Pool::create(device, context.graphics_queue())?;
        let cmd = pool.begin()?;
        if let Some(blockers) = blockers {
            self.update_optical(cmd, id, blockers);
        }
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
