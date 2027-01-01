use crate::{Error, memory::Buffer};
use ash::vk;

pub(crate) const MAX_PROBES: usize = 16;
pub(crate) const MAX_PROBE_BLOCKERS: usize = 16;
pub(crate) const MAX_LOCAL_LIGHTS: usize = 8;
pub(crate) const PROBE_BLOCKER_WORD: usize = (4 + MAX_PROBES * 3) * 4;
pub(crate) const LOCAL_LIGHT_WORD: usize = PROBE_BLOCKER_WORD + MAX_PROBE_BLOCKERS * 8;
// Prior pose, field counts, irradiance probes, visibility boxes, and point lights.
pub(crate) const WINTER_WORD: usize = LOCAL_LIGHT_WORD + MAX_LOCAL_LIGHTS * 8;
pub(crate) const FOOT_WORD: usize = WINTER_WORD + 4 + 128 * 8 + 2 * 16 * 16 * 2;
pub(crate) const FRACTURE_WORD: usize = FOOT_WORD + 8 + 16 * 8 + 4 + 16;
pub(crate) const FRACTURE_PIECES: usize = 64;
pub(crate) const TORCH_WORD: usize = FRACTURE_WORD + FRACTURE_PIECES * 4;
pub(crate) const ROLL_WORD: usize = TORCH_WORD + 4;
pub(crate) const RIGID_POSE_WORD: usize = ROLL_WORD + FRACTURE_PIECES * 4;
pub(crate) const WINTER_CLOUD_WORD: usize = RIGID_POSE_WORD + FRACTURE_PIECES * 8;
pub(crate) const WINTER_GROUND_WORD: usize = WINTER_CLOUD_WORD + 4 + 16;
pub(crate) const REFUGE_WORD: usize = WINTER_GROUND_WORD + 75 * 4;
pub(crate) const WET_FOOT_WORD: usize = REFUGE_WORD + 16;
pub(crate) const WET_FOOT_MARKS: usize = 8;
pub(crate) const REFUGE_ROUTE_WORD: usize = WET_FOOT_WORD + (WET_FOOT_MARKS * 2 + 1) * 4;
pub(crate) const SERVICE_LIGHT_WORD: usize = REFUGE_ROUTE_WORD + 8;
pub(crate) const SERVICE_LIGHTS: usize = 4;
pub(crate) const WINTER_NIGHT_WORD: usize = SERVICE_LIGHT_WORD + (SERVICE_LIGHTS + 1) * 4;
pub(crate) const SHADOW_OFFSET_WORD: usize = WINTER_NIGHT_WORD + 8;
pub(crate) const LOCAL_SHADOW_WORD: usize = SHADOW_OFFSET_WORD + 12;
pub(crate) const SCENE_UNIFORM_BYTES: usize = (LOCAL_SHADOW_WORD + 8) * 4;
const _: () = assert!(SCENE_UNIFORM_BYTES == 16_384);
// Distinct descriptor range, not an oversized uniform block.
pub(crate) const AREA_LIGHT_BYTES: usize = MAX_LOCAL_LIGHTS * 32;
pub(crate) const CLUSTER_OFFSET: usize = SCENE_UNIFORM_BYTES + AREA_LIGHT_BYTES;
pub(crate) const CLUSTER_BYTES: usize = (8 + 256 * 16 + 256 * 8) * 4;
pub(crate) const SCENE_BUFFER_BYTES: usize = CLUSTER_OFFSET + CLUSTER_BYTES;
const _: () = assert!(CLUSTER_OFFSET.is_multiple_of(256) && SCENE_BUFFER_BYTES <= 65536);

pub(super) struct PaletteSet {
    device: ash::Device,
    pub(super) layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    sampler: vk::Sampler,
    bloom_sampler: vk::Sampler,
    pub(super) set: vk::DescriptorSet,
}

impl PaletteSet {
    pub(super) fn new(
        device: &ash::Device,
        buffer: Option<&Buffer>,
        images: &[vk::ImageView],
        previous_pose: Option<&Buffer>,
        probe_binding: u32,
        ray_geometry: Option<&Buffer>,
    ) -> Result<Self, Error> {
        let first_image = u32::from(buffer.is_some());
        let mut binding = Vec::new();
        let mut sizes = Vec::new();
        if buffer.is_some() {
            binding.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(0)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::VERTEX),
            );
            sizes.push(vk::DescriptorPoolSize {
                ty: vk::DescriptorType::STORAGE_BUFFER,
                descriptor_count: 1
                    + u32::from(ray_geometry.is_some())
                    + u32::from(previous_pose.is_some()),
            });
        }
        if ray_geometry.is_some() {
            if buffer.is_none() {
                return Err(Error::Unsupported("BVH sin paleta de terreno"));
            }
            binding.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(9)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            );
        }
        if previous_pose.is_some() {
            binding.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(probe_binding)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT),
            );
            sizes.push(vk::DescriptorPoolSize {
                ty: vk::DescriptorType::UNIFORM_BUFFER,
                descriptor_count: 1,
            });
        }
        if buffer.is_some() && previous_pose.is_some() {
            binding.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(12)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            );
            binding.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(11)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            );
            sizes.push(vk::DescriptorPoolSize {
                ty: vk::DescriptorType::UNIFORM_BUFFER,
                descriptor_count: 1,
            });
        }
        let image_binding =
            |slot| image_slot(first_image, slot, previous_pose.map(|_| probe_binding));
        for i in 0..images.len() as u32 {
            binding.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(image_binding(i))
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(
                        if first_image == 0 && probe_binding == 10 && image_binding(i) == 12 {
                            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT
                        } else {
                            vk::ShaderStageFlags::FRAGMENT
                        },
                    ),
            );
        }
        if !images.is_empty() {
            sizes.push(vk::DescriptorPoolSize {
                ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                descriptor_count: images.len() as u32,
            });
        }
        validate_unique_bindings(&binding)?;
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
            bloom_sampler: vk::Sampler::null(),
            set: vk::DescriptorSet::null(),
        };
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
            }
            if let Some(ray_geometry) = ray_geometry {
                let info = [vk::DescriptorBufferInfo::default()
                    .buffer(ray_geometry.raw)
                    .range(vk::WHOLE_SIZE)];
                device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(result.set)
                        .dst_binding(9)
                        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                        .buffer_info(&info)],
                    &[],
                );
            }
            if let Some(previous_pose) = previous_pose {
                let info = [vk::DescriptorBufferInfo::default()
                    .buffer(previous_pose.raw)
                    .range(SCENE_UNIFORM_BYTES as u64)];
                device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(result.set)
                        .dst_binding(probe_binding)
                        .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                        .buffer_info(&info)],
                    &[],
                );
            }
            if let (Some(_), Some(scene)) = (buffer, previous_pose) {
                let cluster = [vk::DescriptorBufferInfo::default()
                    .buffer(scene.raw)
                    .offset(CLUSTER_OFFSET as u64)
                    .range(CLUSTER_BYTES as u64)];
                device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(result.set)
                        .dst_binding(12)
                        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                        .buffer_info(&cluster)],
                    &[],
                );
                let info = [vk::DescriptorBufferInfo::default()
                    .buffer(scene.raw)
                    .offset(SCENE_UNIFORM_BYTES as u64)
                    .range(AREA_LIGHT_BYTES as u64)];
                device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(result.set)
                        .dst_binding(11)
                        .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                        .buffer_info(&info)],
                    &[],
                );
            }
            if !images.is_empty() {
                let sampler_info = if buffer.is_some() {
                    vk::SamplerCreateInfo::default()
                        .min_filter(vk::Filter::LINEAR)
                        .mag_filter(vk::Filter::LINEAR)
                        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                        .max_lod(9.0)
                } else {
                    vk::SamplerCreateInfo::default()
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                };
                result.sampler = device
                    .create_sampler(&sampler_info, None)
                    .map_err(Error::Vulkan)?;
                for (slot, view) in images.iter().enumerate() {
                    let info = [vk::DescriptorImageInfo::default()
                        .image_view(*view)
                        .sampler(result.sampler)
                        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
                    device.update_descriptor_sets(
                        &[vk::WriteDescriptorSet::default()
                            .dst_set(result.set)
                            .dst_binding(image_binding(slot as u32))
                            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                            .image_info(&info)],
                        &[],
                    );
                }
            }
        }
        Ok(result)
    }
}

impl PaletteSet {
    // Only composition's two explicit bloom pyramid slots use linear filtering.
    // The caller checked format features and owns these live image views.
    fn bloom_linear(&mut self, views: [vk::ImageView; 2]) -> Result<(), Error> {
        if self.bloom_sampler != vk::Sampler::null() {
            return Err(Error::Unsupported("duplicate bloom sampler"));
        }
        // SAFETY: new sampler and descriptor set are initialized before any submit.
        unsafe {
            self.bloom_sampler = self
                .device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .min_filter(vk::Filter::LINEAR)
                        .mag_filter(vk::Filter::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                    None,
                )
                .map_err(Error::Vulkan)?;
            for (i, view) in views.into_iter().enumerate() {
                let info = [vk::DescriptorImageInfo::default()
                    .image_view(view)
                    .sampler(self.bloom_sampler)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
                self.device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(self.set)
                        .dst_binding(11 + i as u32)
                        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                        .image_info(&info)],
                    &[],
                );
            }
        }
        Ok(())
    }
}
impl super::Pipeline {
    pub(crate) fn new_pixel_rate(
        device: &ash::Device,
        images: &[vk::ImageView; 2],
    ) -> Result<Self, Error> {
        Self::create(
            device,
            vk::Format::R8_UINT,
            None,
            images,
            None,
            None,
            super::Flavor::PixelRateClassifier,
        )
    }
    pub(crate) fn new_composition_region(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView],
        probe: &Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            Some(probe),
            None,
            super::Flavor::CompositionRegion,
        )
    }
    pub(crate) fn new_spatial_upscale(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView; 2],
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            None,
            None,
            super::Flavor::SpatialUpscale,
        )
    }

    pub(crate) fn new_bloom_prefilter(
        device: &ash::Device,
        format: vk::Format,
        images: &[vk::ImageView],
        probe: &Buffer,
    ) -> Result<Self, Error> {
        Self::create(
            device,
            format,
            None,
            images,
            Some(probe),
            None,
            super::Flavor::BloomPrefilter,
        )
    }
    pub(crate) fn enable_bloom_linear(&mut self, views: [vk::ImageView; 2]) -> Result<(), Error> {
        if self.flavor != super::Flavor::Composition || self.history_palette.is_some() {
            return Err(Error::Unsupported("bloom composition sampler contract"));
        }
        self.palette
            .as_mut()
            .ok_or(Error::Unsupported("missing bloom palette"))?
            .bloom_linear(views)
    }
}
impl Drop for PaletteSet {
    fn drop(&mut self) {
        // SAFETY: Present waits for submitted work before replacing its pipeline.
        unsafe {
            self.device.destroy_sampler(self.bloom_sampler, None);
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_descriptor_set_layout(self.layout, None);
        }
    }
}

/// Images after the uniform binding skip its reserved slot.
fn image_slot(first: u32, slot: u32, uniform: Option<u32>) -> u32 {
    let index = first + slot;
    index + u32::from(uniform.is_some_and(|binding| index >= binding))
}

fn validate_unique_bindings(bindings: &[vk::DescriptorSetLayoutBinding<'_>]) -> Result<(), Error> {
    for (i, current) in bindings.iter().enumerate() {
        if bindings[..i]
            .iter()
            .any(|other| other.binding == current.binding)
        {
            return Err(Error::Unsupported("binding Vulkan duplicado"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_shadow_image_skips_scene_uniform() {
        assert_eq!(
            (0..7)
                .map(|slot| image_slot(1, slot, Some(7)))
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6, 8]
        );
        assert_eq!(
            (0..12)
                .map(|slot| image_slot(0, slot, Some(10)))
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12]
        );
    }

    #[test]
    fn composition_rejects_probe_collision_before_driver() {
        let mut bindings: Vec<_> = (0..super::super::COMPOSITION_IMAGES as u32)
            .map(|slot| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(image_slot(
                        0,
                        slot,
                        Some(super::super::COMPOSITION_PROBE_BINDING),
                    ))
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            })
            .collect();
        bindings.push(
            vk::DescriptorSetLayoutBinding::default()
                .binding(9)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER),
        );
        assert!(validate_unique_bindings(&bindings).is_err());
        bindings.last_mut().unwrap().binding = super::super::COMPOSITION_PROBE_BINDING;
        assert!(validate_unique_bindings(&bindings).is_ok());
    }
}
