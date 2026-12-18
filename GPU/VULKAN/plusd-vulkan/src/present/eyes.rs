//! GPU-built visible index list for opaque fracture boxes. No render-time readback.
use super::CameraData;
use crate::{
    Error,
    memory::{Buffer, MemoryInfo},
    pipeline::SCENE_UNIFORM_BYTES,
    scene::Mesh,
};
use ash::vk;

const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/eyes.comp.spv"));
const WORDS: usize = 9;

#[derive(Debug, Clone, Copy)]
pub struct EyeStats {
    pub candidates: u32,
    pub visible: u32,
    pub back_facing: u32,
    pub outside: u32,
    pub occluded: u32,
    pub disabled: u32,
}
pub(super) struct Eyes {
    device: ash::Device,
    count: u32,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    bounds: Buffer,
    indices: Buffer,
    command: Buffer,
}

impl Eyes {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        poses: &Buffer,
        bounds: &[[[f32; 4]; 2]],
    ) -> Result<Self, Error> {
        let len = bounds.len();
        if len == 0
            || len > crate::pipeline::FRACTURE_PIECES
            || bounds.iter().any(|[a, b]| {
                a.iter().chain(b).any(|f| !f.is_finite()) || (0..3).any(|i| a[i] >= b[i])
            })
        {
            return Err(Error::Unsupported("invalid eye-rule box metadata"));
        }
        let out = vec![0_u32; len * 36];
        let mut this = Self {
            device: device.clone(),
            count: len as u32,
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            bounds: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(bounds),
                vk::BufferUsageFlags::STORAGE_BUFFER,
            )?,
            indices: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(&out),
                vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER,
            )?,
            command: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(&[0_u32; WORDS]),
                vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::INDIRECT_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_DST,
            )?,
        };
        let numbers = [0, 1, 2, 7];
        let kinds = [
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::UNIFORM_BUFFER,
        ];
        let bindings = std::array::from_fn::<_, 4, _>(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(numbers[i])
                .descriptor_type(kinds[i])
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let pool_sizes = [
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(3),
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1),
        ];
        let push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(80)];
        // SAFETY: descriptor writes match immutable binding types and buffer usage,
        // all resources outlive dispatch and no work uses these handles during setup.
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
            let buffers = [
                this.bounds.raw,
                this.indices.raw,
                this.command.raw,
                poses.raw,
            ];
            let infos = std::array::from_fn::<_, 4, _>(|i| {
                [vk::DescriptorBufferInfo::default()
                    .buffer(buffers[i])
                    .range(if i == 3 {
                        SCENE_UNIFORM_BYTES as u64
                    } else {
                        vk::WHOLE_SIZE
                    })]
            });
            let writes = std::array::from_fn::<_, 4, _>(|i| {
                vk::WriteDescriptorSet::default()
                    .dst_set(this.set)
                    .dst_binding(numbers[i])
                    .descriptor_type(kinds[i])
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
                .map_err(|_| Error::Unsupported("eyes SPIR-V"))?;
            let shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(Error::Vulkan)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(shader)
                .name(c"main");
            let info = vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(this.pipeline_layout);
            let result = device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None);
            device.destroy_shader_module(shader, None);
            this.pipeline = match result {
                Ok(v) => v[0],
                Err((v, e)) => {
                    for p in v.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                        device.destroy_pipeline(p, None);
                    }
                    return Err(Error::Vulkan(e));
                }
            };
        }
        Ok(this)
    }

    pub(super) fn select(&self, cmd: vk::CommandBuffer, camera: &CameraData) {
        let initial = [0_u32, 1, 0, 0, 0, 0, 0, 0, 0];
        let mut params = [0_u32; 20];
        for (dst, v) in params[..16].iter_mut().zip(camera.iter().flatten()) {
            *dst = v.to_bits();
        }
        params[16] = self.count;
        let barrier = |buffer| {
            vk::BufferMemoryBarrier2::default()
                .buffer(buffer)
                .size(vk::WHOLE_SIZE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        };
        let reset = [barrier(self.command.raw)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(
                vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
            )];
        let ready = [
            barrier(self.indices.raw)
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::INDEX_INPUT)
                .dst_access_mask(vk::AccessFlags2::INDEX_READ),
            barrier(self.command.raw)
                .src_stage_mask(
                    vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::ALL_TRANSFER,
                )
                .src_access_mask(
                    vk::AccessFlags2::SHADER_STORAGE_WRITE | vk::AccessFlags2::TRANSFER_WRITE,
                )
                .dst_stage_mask(
                    vk::PipelineStageFlags2::DRAW_INDIRECT | vk::PipelineStageFlags2::HOST,
                )
                .dst_access_mask(
                    vk::AccessFlags2::INDIRECT_COMMAND_READ | vk::AccessFlags2::HOST_READ,
                ),
        ];
        // SAFETY: this pass runs outside rendering, after waiting the frame fence
        // and publishing poses. The shader cannot emit more than count*36 indices.
        unsafe {
            self.device
                .cmd_update_buffer(cmd, self.command.raw, 0, bytemuck::cast_slice(&initial));
            self.device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().buffer_memory_barriers(&reset),
            );
            self.device
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            self.device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.pipeline_layout,
                0,
                &[self.set],
                &[],
            );
            self.device.cmd_push_constants(
                cmd,
                self.pipeline_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&params),
            );
            self.device
                .cmd_dispatch(cmd, (self.count * 6).div_ceil(64), 1, 1);
            self.device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().buffer_memory_barriers(&ready),
            );
        }
    }

    pub(super) fn draw(&self, cmd: vk::CommandBuffer, mesh: &Mesh) {
        // SAFETY: the calling graphics pipeline and its scene descriptors are
        // already bound. Selection made these index + indirect buffers visible.
        unsafe {
            self.device
                .cmd_bind_vertex_buffers(cmd, 0, &[mesh.vertices.raw], &[0]);
            self.device
                .cmd_bind_index_buffer(cmd, self.indices.raw, 0, vk::IndexType::UINT32);
            self.device
                .cmd_draw_indexed_indirect(cmd, self.command.raw, 0, 1, 20);
        }
    }

    pub(super) fn stats_after_fence(&self) -> Result<EyeStats, Error> {
        let mut data = [0_u32; WORDS];
        self.command
            .read_idle(bytemuck::cast_slice_mut(&mut data))?;
        Ok(EyeStats {
            candidates: self.count * 6,
            visible: data[0] / 6,
            back_facing: data[5],
            outside: data[6],
            occluded: data[7],
            disabled: data[8],
        })
    }
}
impl Drop for Eyes {
    fn drop(&mut self) {
        // SAFETY: null handles are permitted; live resources are retired after the
        // frame fence when replacing the layer, or after device idle on shutdown.
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
