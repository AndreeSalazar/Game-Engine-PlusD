use crate::{Error, memory::Buffer};
use ash::vk;

pub(super) struct PaletteSet {
    device: ash::Device,
    pub(super) layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    sampler: vk::Sampler,
    pub(super) set: vk::DescriptorSet,
}

impl PaletteSet {
    pub(super) fn new(
        device: &ash::Device,
        buffer: Option<&Buffer>,
        images: &[vk::ImageView],
    ) -> Result<Self, Error> {
        let (kind, count, stage) = if buffer.is_some() {
            (
                vk::DescriptorType::STORAGE_BUFFER,
                1,
                vk::ShaderStageFlags::VERTEX,
            )
        } else {
            (
                vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                images.len() as u32,
                vk::ShaderStageFlags::FRAGMENT,
            )
        };
        let binding: Vec<_> = (0..count)
            .map(|slot| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(slot)
                    .descriptor_type(kind)
                    .descriptor_count(1)
                    .stage_flags(stage)
            })
            .collect();
        // SAFETY: layout and pool descriptions reference local arrays during creation.
        let layout = unsafe {
            device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding),
                None,
            )
        }
        .map_err(Error::Vulkan)?;
        let mut result = Self {
            device: device.clone(),
            layout,
            pool: vk::DescriptorPool::null(),
            sampler: vk::Sampler::null(),
            set: vk::DescriptorSet::null(),
        };
        let sizes = [vk::DescriptorPoolSize {
            ty: kind,
            descriptor_count: count,
        }];
        // SAFETY: the pool owns one set; the terrain owns the buffer until submitted draws complete.
        unsafe {
            result.pool = device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )
                .map_err(Error::Vulkan)?;
            let layouts = [layout];
            result.set = device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(result.pool)
                        .set_layouts(&layouts),
                )
                .map_err(Error::Vulkan)?[0];
            if let Some(buffer) = buffer {
                let info = [vk::DescriptorBufferInfo::default()
                    .buffer(buffer.raw)
                    .range(vk::WHOLE_SIZE)];
                device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(result.set)
                        .dst_binding(0)
                        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                        .buffer_info(&info)],
                    &[],
                );
            } else {
                result.sampler = device
                    .create_sampler(
                        &vk::SamplerCreateInfo::default()
                            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                        None,
                    )
                    .map_err(Error::Vulkan)?;
                for (slot, view) in images.iter().enumerate() {
                    let info = [vk::DescriptorImageInfo::default()
                        .image_view(*view)
                        .sampler(result.sampler)
                        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
                    device.update_descriptor_sets(
                        &[vk::WriteDescriptorSet::default()
                            .dst_set(result.set)
                            .dst_binding(slot as u32)
                            .descriptor_type(kind)
                            .image_info(&info)],
                        &[],
                    );
                }
            }
        }
        Ok(result)
    }
}

impl Drop for PaletteSet {
    fn drop(&mut self) {
        // SAFETY: Present waits for submitted work before replacing its pipeline.
        unsafe {
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}
