//! Opt-in live RVS diagnostics. Same attachment consumed directly in compute.
use crate::{Error, memory::Buffer};
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rvs-live.comp.spv"));
pub(crate) fn enabled() -> bool {
    std::env::var("PLUSD_RVS_LIVE").as_deref() == Ok("1")
        && matches!(
            std::env::var("PLUSD_SHADOW_STAGE").as_deref(),
            Ok("rvs-live-native"
                | "rvs-live-selective"
                | "rvs-live-mask"
                | "rvs-live-raster"
                | "rvs-live-identity")
        )
}
pub(crate) struct Live {
    device: ash::Device,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    sampler: vk::Sampler,
    pipe_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    set: vk::DescriptorSet,
    probe: vk::Buffer,
}
impl Drop for Live {
    fn drop(&mut self) {
        // SAFETY: frame fence completed; null handles valid for destroy.
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.pipe_layout, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
impl Live {
    pub(crate) fn new(
        device: &ash::Device,
        raw: vk::ImageView,
        out: vk::ImageView,
        probe: &Buffer,
    ) -> Result<Self, Error> {
        let mut h = Self {
            device: device.clone(),
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            sampler: vk::Sampler::null(),
            pipe_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            set: vk::DescriptorSet::null(),
            probe: probe.raw,
        };
        let types = [
            vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
            vk::DescriptorType::STORAGE_IMAGE,
            vk::DescriptorType::UNIFORM_BUFFER,
        ];
        let bindings = std::array::from_fn::<_, 3, _>(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_type(types[i])
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let sizes = types.map(|ty| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(1));
        // SAFETY: frame owns both images and scene probe; exact formats and ranges.
        unsafe {
            h.layout = device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .map_err(Error::Vulkan)?;
            h.pool = device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )
                .map_err(Error::Vulkan)?;
            h.sampler = device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::NEAREST)
                        .min_filter(vk::Filter::NEAREST)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                    None,
                )
                .map_err(Error::Vulkan)?;
            let layouts = [h.layout];
            h.set = device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(h.pool)
                        .set_layouts(&layouts),
                )
                .map_err(Error::Vulkan)?[0];
            let input = [vk::DescriptorImageInfo::default()
                .image_view(raw)
                .sampler(h.sampler)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let output = [vk::DescriptorImageInfo::default()
                .image_view(out)
                .image_layout(vk::ImageLayout::GENERAL)];
            let uniform = [vk::DescriptorBufferInfo::default()
                .buffer(probe.raw)
                .range(crate::pipeline::SCENE_UNIFORM_BYTES as u64)];
            let writes = [
                vk::WriteDescriptorSet::default()
                    .dst_set(h.set)
                    .dst_binding(0)
                    .descriptor_type(types[0])
                    .image_info(&input),
                vk::WriteDescriptorSet::default()
                    .dst_set(h.set)
                    .dst_binding(1)
                    .descriptor_type(types[1])
                    .image_info(&output),
                vk::WriteDescriptorSet::default()
                    .dst_set(h.set)
                    .dst_binding(2)
                    .descriptor_type(types[2])
                    .buffer_info(&uniform),
            ];
            device.update_descriptor_sets(&writes, &[]);
            let push = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(68)];
            h.pipe_layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&layouts)
                        .push_constant_ranges(&push),
                    None,
                )
                .map_err(Error::Vulkan)?;
            let code = ash::util::read_spv(&mut std::io::Cursor::new(SPV))
                .map_err(|_| Error::Unsupported("RVS live SPIR-V"))?;
            let module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                .map_err(Error::Vulkan)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .module(module)
                .stage(vk::ShaderStageFlags::COMPUTE)
                .name(c"main");
            let result = device.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(h.pipe_layout)],
                None,
            );
            device.destroy_shader_module(module, None);
            h.pipeline = match result {
                Ok(p) => p[0],
                Err((p, e)) => {
                    for id in p {
                        if id != vk::Pipeline::null() {
                            device.destroy_pipeline(id, None);
                        }
                    }
                    return Err(Error::Vulkan(e));
                }
            };
        }
        Ok(h)
    }
    pub(crate) fn dispatch(
        &self,
        cmd: vk::CommandBuffer,
        extent: vk::Extent2D,
        camera: &[[f32; 4]; 4],
        view: u32,
    ) {
        let mut words = [0u32; 17];
        for (i, v) in camera.iter().flatten().enumerate() {
            words[i] = v.to_bits();
        }
        words[16] = if view == 46 {
            2
        } else {
            u32::from(view == 44 || view == 45)
        };
        // SAFETY: same single queue, scene uniform remains live; transfer/host
        // writes to the uniform are made visible to the new compute consumer.
        unsafe {
            let barrier = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(
                    vk::PipelineStageFlags2::ALL_TRANSFER | vk::PipelineStageFlags2::HOST,
                )
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE | vk::AccessFlags2::HOST_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .dst_access_mask(vk::AccessFlags2::UNIFORM_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(self.probe)
                .size(crate::pipeline::SCENE_UNIFORM_BYTES as u64)];
            self.device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
            );
            self.device
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            self.device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.pipe_layout,
                0,
                &[self.set],
                &[],
            );
            self.device.cmd_push_constants(
                cmd,
                self.pipe_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                bytemuck::cast_slice(&words),
            );
            self.device.cmd_dispatch(
                cmd,
                extent.width.div_ceil(16),
                extent.height.div_ceil(16),
                1,
            );
        }
    }
}
