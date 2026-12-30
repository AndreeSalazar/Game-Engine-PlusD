//! Optional fused reconstruction: 16x16 outputs plus seven-pixel halo.
use crate::Error;
use ash::vk;
const SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cine-path-fused.comp.spv"));

pub(super) struct Fused {
    device: ash::Device,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    sampler: vk::Sampler,
    pipe_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    set: vk::DescriptorSet,
}
impl Drop for Fused {
    fn drop(&mut self) {
        // SAFETY: frame resources retire only after GPU completion; null handles are valid for destroy.
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.pipe_layout, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
impl Fused {
    pub(super) fn new(device: &ash::Device, images: [vk::ImageView; 4]) -> Result<Self, Error> {
        let mut h = Self {
            device: device.clone(),
            layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            sampler: vk::Sampler::null(),
            pipe_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            set: vk::DescriptorSet::null(),
        };
        let types = [vk::DescriptorType::COMBINED_IMAGE_SAMPLER; 3]
            .into_iter()
            .chain([vk::DescriptorType::STORAGE_IMAGE])
            .collect::<Vec<_>>();
        let bindings = std::array::from_fn::<_, 4, _>(|i| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_type(types[i])
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let sizes = [
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(3),
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(1),
        ];
        // SAFETY: resources are owned by PathFrame and descriptors have the declared layout.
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
            let infos = std::array::from_fn::<_, 4, _>(|i| {
                [vk::DescriptorImageInfo::default()
                    .image_view(images[i])
                    .sampler(if i == 3 {
                        vk::Sampler::null()
                    } else {
                        h.sampler
                    })
                    .image_layout(if i == 3 {
                        vk::ImageLayout::GENERAL
                    } else {
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                    })]
            });
            let writes = std::array::from_fn::<_, 4, _>(|i| {
                vk::WriteDescriptorSet::default()
                    .dst_set(h.set)
                    .dst_binding(i as u32)
                    .descriptor_type(types[i])
                    .image_info(&infos[i])
            });
            device.update_descriptor_sets(&writes, &[]);
            h.pipe_layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts),
                    None,
                )
                .map_err(Error::Vulkan)?;
            let code = ash::util::read_spv(&mut std::io::Cursor::new(SPV))
                .map_err(|_| Error::Unsupported("CINE fused SPIR-V"))?;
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
    pub(super) fn dispatch(&self, cmd: vk::CommandBuffer, extent: vk::Extent2D) {
        // SAFETY: inputs are transitioned by the frame, output is GENERAL and distinct.
        unsafe {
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
            self.device.cmd_dispatch(
                cmd,
                extent.width.div_ceil(16),
                extent.height.div_ceil(16),
                1,
            );
        }
    }
}

#[test]
fn tile_halo_covers_all_three_stencil_steps() {
    const SIDE: i32 = 30;
    for (previous, current, stride) in [(0, 1, 1), (1, 3, 2), (3, 7, 4)] {
        for y in current..SIDE - current {
            for x in current..SIDE - current {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (sx, sy) = (x + dx * stride, y + dy * stride);
                        assert!(
                            sx >= previous
                                && sy >= previous
                                && sx < SIDE - previous
                                && sy < SIDE - previous
                        );
                    }
                }
            }
        }
    }
    assert_eq!(SIDE - 2 * 7, 16);
    assert_eq!(SIDE * SIDE * (8 + 8 + 16 + 16), 43_200);
}
