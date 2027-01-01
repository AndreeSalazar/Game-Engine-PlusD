//! Physical-device VRS capabilities only. Never opens a logical device or renders.
use crate::core::{Error, Instance, api_text};
use ash::vk;
use std::ptr::null_mut;

pub fn report() -> Result<(), Error> {
    let instance = Instance::create(std::env::var_os("PLUSD_VK_VALIDATION").is_some(), false)?;
    let raw = instance.raw();
    // SAFETY: the instance outlives every handle/query below.
    let devices = unsafe { raw.enumerate_physical_devices() }.map_err(Error::Vulkan)?;
    if devices.is_empty() {
        return Err(Error::NoDevice);
    }
    if devices.len() > 16 {
        return Err(Error::Unsupported("VRS probe device limit"));
    }
    for physical in devices {
        // SAFETY: physical belongs to the live instance.
        let props = unsafe { raw.get_physical_device_properties(physical) };
        let name = props
            .device_name_as_c_str()
            .map_err(|_| Error::Unsupported("device name"))?
            .to_string_lossy();
        let extensions = unsafe { raw.enumerate_device_extension_properties(physical) }
            .map_err(Error::Vulkan)?;
        let supported = extensions.iter().any(|x| {
            x.extension_name_as_c_str()
                .is_ok_and(|n| n == vk::KHR_FRAGMENT_SHADING_RATE_NAME)
        });
        println!(
            "VRS_DEVICE name={name:?} api={} driver={} extension={supported}",
            api_text(props.api_version),
            props.driver_version
        );
        if !supported || props.api_version < vk::API_VERSION_1_2 {
            continue;
        }
        let mut features = vk::PhysicalDeviceFragmentShadingRateFeaturesKHR::default();
        let mut limits = vk::PhysicalDeviceFragmentShadingRatePropertiesKHR::default();
        // SAFETY: both output chains remain live during these physical queries.
        unsafe {
            raw.get_physical_device_features2(
                physical,
                &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut features),
            );
            raw.get_physical_device_properties2(
                physical,
                &mut vk::PhysicalDeviceProperties2::default().push_next(&mut limits),
            );
        }
        println!(
            "VRS_FEATURES pipeline={} primitive={} attachment={}",
            features.pipeline_fragment_shading_rate == vk::TRUE,
            features.primitive_fragment_shading_rate == vk::TRUE,
            features.attachment_fragment_shading_rate == vk::TRUE
        );
        println!(
            "VRS_LIMITS tile_min={}x{} tile_max={}x{} fragment_max={}x{} nontrivial={} depth_writes={} sample_mask={}",
            limits.min_fragment_shading_rate_attachment_texel_size.width,
            limits
                .min_fragment_shading_rate_attachment_texel_size
                .height,
            limits.max_fragment_shading_rate_attachment_texel_size.width,
            limits
                .max_fragment_shading_rate_attachment_texel_size
                .height,
            limits.max_fragment_size.width,
            limits.max_fragment_size.height,
            limits.fragment_shading_rate_non_trivial_combiner_ops == vk::TRUE,
            limits.fragment_shading_rate_with_shader_depth_stencil_writes == vk::TRUE,
            limits.fragment_shading_rate_with_sample_mask == vk::TRUE
        );
        let rates = enumerate(&instance, physical)?;
        for r in rates {
            println!(
                "VRS_RATE {}x{} sample_mask={}",
                r.fragment_size.width,
                r.fragment_size.height,
                r.sample_counts.as_raw()
            );
        }
    }
    println!("VRS_QUERY_ONLY logical_device=false render=false");
    Ok(())
}

fn enumerate(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Result<Vec<vk::PhysicalDeviceFragmentShadingRateKHR<'static>>, Error> {
    let raw = instance.raw();
    let ext = ash::khr::fragment_shading_rate::Instance::new(instance.entry(), raw);
    let get = ext.fp().get_physical_device_fragment_shading_rates_khr;
    // SAFETY: extension is advertised; count query with null array, then
    // preinitialize each sType and pass the exact capacity. Bounded retry.
    let mut complete = None;
    for _ in 0..3 {
        let mut count = 0;
        let rc = unsafe { get(physical, &mut count, null_mut()) };
        if rc != vk::Result::SUCCESS {
            return Err(Error::Vulkan(rc));
        }
        if !(1..=64).contains(&count) {
            return Err(Error::Unsupported("VRS rates count"));
        }
        let mut rates = vec![vk::PhysicalDeviceFragmentShadingRateKHR::default(); count as usize];
        let rc = unsafe { get(physical, &mut count, rates.as_mut_ptr()) };
        if rc == vk::Result::INCOMPLETE {
            continue;
        }
        if rc != vk::Result::SUCCESS {
            return Err(Error::Vulkan(rc));
        }
        if count as usize > rates.len() {
            return Err(Error::Unsupported("VRS returned count"));
        }
        rates.truncate(count as usize);
        complete = Some(rates);
        break;
    }
    complete.ok_or(Error::Unsupported("VRS unstable enumeration"))
}

/// Only opt in if the current graphics device really supports 2x2 with one sample.
#[cfg(feature = "preview")]
pub(crate) fn supports_planar(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Result<bool, Error> {
    let raw = instance.raw();
    // SAFETY: same live physical adapter and instance.
    let ext =
        unsafe { raw.enumerate_device_extension_properties(physical) }.map_err(Error::Vulkan)?;
    if !ext.iter().any(|x| {
        x.extension_name_as_c_str()
            .is_ok_and(|n| n == vk::KHR_FRAGMENT_SHADING_RATE_NAME)
    }) {
        return Ok(false);
    }
    let mut f = vk::PhysicalDeviceFragmentShadingRateFeaturesKHR::default();
    // SAFETY: initialized feature pNext is writable for the duration of the query.
    unsafe {
        raw.get_physical_device_features2(
            physical,
            &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut f),
        );
    }
    if f.pipeline_fragment_shading_rate != vk::TRUE {
        return Ok(false);
    }
    Ok(enumerate(instance, physical)?.iter().any(|r| {
        r.fragment_size.width == 2
            && r.fragment_size.height == 2
            && r.sample_counts.contains(vk::SampleCountFlags::TYPE_1)
    }))
}

#[cfg(feature = "preview")]
pub(crate) fn supports_region(
    instance: &Instance,
    physical: vk::PhysicalDevice,
) -> Result<bool, Error> {
    if !supports_planar(instance, physical)? {
        return Ok(false);
    }
    let raw = instance.raw();
    let mut f = vk::PhysicalDeviceFragmentShadingRateFeaturesKHR::default();
    let mut l = vk::PhysicalDeviceFragmentShadingRatePropertiesKHR::default();
    // SAFETY: queried physical device and initialized output structures are live.
    unsafe {
        raw.get_physical_device_features2(
            physical,
            &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut f),
        );
        raw.get_physical_device_properties2(
            physical,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut l),
        );
    }
    // SAFETY: format property query has no submitted work.
    let format =
        unsafe { raw.get_physical_device_format_properties(physical, vk::Format::R8_UINT) };
    let min = l.min_fragment_shading_rate_attachment_texel_size;
    let max = l.max_fragment_shading_rate_attachment_texel_size;
    Ok(f.attachment_fragment_shading_rate == vk::TRUE
        && min.width <= 16
        && min.height <= 16
        && max.width >= 16
        && max.height >= 16
        && l.max_fragment_shading_rate_attachment_texel_size_aspect_ratio >= 1
        && format
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR))
}

#[cfg(feature = "preview")]
pub(crate) fn supports_rate_color(instance: &Instance, physical: vk::PhysicalDevice) -> bool {
    let raw = instance.raw();
    // SAFETY: feature/image format queries do not submit work.
    let f = unsafe { raw.get_physical_device_format_properties(physical, vk::Format::R8_UINT) }
        .optimal_tiling_features;
    if !f.contains(
        vk::FormatFeatureFlags::COLOR_ATTACHMENT
            | vk::FormatFeatureFlags::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR
            | vk::FormatFeatureFlags::TRANSFER_SRC,
    ) {
        return false;
    }
    unsafe {
        raw.get_physical_device_image_format_properties(
            physical,
            vk::Format::R8_UINT,
            vk::ImageType::TYPE_2D,
            vk::ImageTiling::OPTIMAL,
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR
                | vk::ImageUsageFlags::TRANSFER_SRC,
            vk::ImageCreateFlags::empty(),
        )
    }
    .is_ok()
}
