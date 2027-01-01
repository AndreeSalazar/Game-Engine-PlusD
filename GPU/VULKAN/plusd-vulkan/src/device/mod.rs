//! Categoría `device`: elección del dispositivo físico, dispositivo lógico y colas.
//!
//! Elige el mejor dispositivo disponible, exige una familia de colas con
//! `GRAPHICS` y crea un dispositivo lógico mínimo. No asigna memoria ni graba
//! comandos: eso pertenece a `memory` y `command`.
//!
//! Cuando el contexto se abre para presentar, además habilita
//! `VK_KHR_swapchain` y la feature de *dynamic rendering* (Vulkan 1.3 o la
//! extensión promovida). Sin esos dos datos la swapchain no se puede usar.

use std::fmt;

use ash::vk;

use crate::core::{Error, Instance, api_text};

/// Un dispositivo físico con los datos que importan para elegirlo y reportarlo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub name: String,
    pub kind: &'static str,
    pub api: u32,
    pub driver: u32,
}

impl fmt::Display for Info {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} [{}] Vulkan {} driver {}",
            self.name,
            self.kind,
            api_text(self.api),
            self.driver
        )
    }
}

/// Dispositivo lógico con su cola de gráficos y las capacidades habilitadas.
pub(crate) struct Device {
    raw: ash::Device,
    physical: vk::PhysicalDevice,
    graphics: u32,
    queue: vk::Queue,
    info: Info,
    presentation: bool,
    memory_budget: bool,
    #[cfg(feature = "preview")]
    vrs_planar: bool,
    #[cfg(feature = "preview")]
    vrs_region: bool,
    #[cfg(feature = "preview")]
    indirect_limit: u32,
    #[cfg(feature = "preview")]
    indirect_count: bool,
}

impl Device {
    /// Crea el dispositivo lógico sobre el mejor dispositivo físico disponible.
    ///
    /// Con `presentation` habilitado exige el perfil Vulkan elegido, `VK_KHR_swapchain` y
    /// *dynamic rendering*. Si falta algo devuelve `Error::Unsupported` en lugar
    /// de crear un dispositivo que después no podría presentar.
    pub(crate) fn create(instance: &Instance, presentation: bool) -> Result<Self, Error> {
        let raw_instance = instance.raw();
        // SAFETY: la instancia está viva y no se destruye mientras exista `Self`.
        let physical_devices =
            unsafe { raw_instance.enumerate_physical_devices() }.map_err(Error::Vulkan)?;
        let minimum = crate::core::presentation_api_minimum();
        let mut best: Option<(vk::PhysicalDevice, Info, u32, u8)> = None;
        for physical in physical_devices {
            // SAFETY: `physical` salió de esta instancia y sigue siendo válido.
            let properties = unsafe { raw_instance.get_physical_device_properties(physical) };
            if presentation && properties.api_version < minimum {
                continue;
            }
            // SAFETY: misma instancia y mismo dispositivo físico.
            let families =
                unsafe { raw_instance.get_physical_device_queue_family_properties(physical) };
            let Some(graphics) = families
                .iter()
                .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            else {
                continue;
            };
            let score = rank(properties.device_type);
            let better = best
                .as_ref()
                .is_none_or(|(_, _, _, current)| score > *current);
            if better {
                best = Some((physical, info_of(&properties), graphics as u32, score));
            }
        }
        let Some((physical, info, graphics, _)) = best else {
            return Err(if presentation {
                Error::Unsupported("dispositivo compatible con el perfil Vulkan de presentación")
            } else {
                Error::NoDevice
            });
        };

        let mut memory_budget = false;
        let mut extension_names: Vec<&std::ffi::CStr> = Vec::new();
        let mut features = vk::PhysicalDeviceVulkan13Features::default();
        if presentation {
            let available = unsafe { raw_instance.enumerate_device_extension_properties(physical) }
                .map_err(Error::Vulkan)?;
            let has_swapchain = available.iter().any(|extension| {
                extension
                    .extension_name_as_c_str()
                    .map(|name| name == vk::KHR_SWAPCHAIN_NAME)
                    .unwrap_or(false)
            });
            if !has_swapchain {
                return Err(Error::Unsupported("VK_KHR_swapchain"));
            }
            // SAFETY: la consulta escribe solo en las estructuras encadenadas.
            unsafe {
                let mut query = vk::PhysicalDeviceFeatures2::default().push_next(&mut features);
                raw_instance.get_physical_device_features2(physical, &mut query);
            }
            if features.dynamic_rendering != vk::TRUE {
                return Err(Error::Unsupported("dynamic rendering"));
            }
            if features.synchronization2 != vk::TRUE {
                return Err(Error::Unsupported("synchronization2"));
            }
            if features.shader_demote_to_helper_invocation != vk::TRUE {
                return Err(Error::Unsupported("shader demote to helper invocation"));
            }
            extension_names.push(vk::KHR_SWAPCHAIN_NAME);
            if std::env::var_os("PLUSD_VK_BUDGET_TRACE").is_some()
                || std::env::var("PLUSD_LOADING_GPU_STAGE").as_deref() == Ok("1")
                || std::env::var("PLUSD_LVC").as_deref() == Ok("1")
            {
                memory_budget = info.api >= vk::API_VERSION_1_1
                    && available.iter().any(|extension| {
                        extension
                            .extension_name_as_c_str()
                            .is_ok_and(|name| name == vk::EXT_MEMORY_BUDGET_NAME)
                    });
                if memory_budget {
                    extension_names.push(vk::EXT_MEMORY_BUDGET_NAME);
                } else {
                    eprintln!("PlusD budget trace: VK_EXT_memory_budget unavailable");
                }
            }
            features = vk::PhysicalDeviceVulkan13Features::default()
                .dynamic_rendering(true)
                .synchronization2(true)
                .shader_demote_to_helper_invocation(true);
        }

        #[cfg(feature = "preview")]
        let (vrs_planar, vrs_region) = if presentation {
            let mode = std::env::var("PLUSD_VRS_PLANAR").unwrap_or_default();
            let static_rate = mode == "1"
                && crate::vrs_probe::supports_planar(instance, physical).unwrap_or(false);
            let compose_region = mode.is_empty()
                && std::env::var("PLUSD_PIXEL_VRS").as_deref() == Ok("1")
                && crate::vrs_probe::supports_rate_color(instance, physical);
            let region = (mode == "region" || compose_region)
                && crate::vrs_probe::supports_region(instance, physical).unwrap_or(false);
            if static_rate || region {
                extension_names.push(vk::KHR_FRAGMENT_SHADING_RATE_NAME);
                if region {
                    eprintln!("VRS_REGION negotiated attachment 16x16 2x2 sample1");
                } else {
                    eprintln!("VRS_PLANAR negotiated pipeline 2x2 sample1");
                }
            } else if mode == "1"
                || mode == "region"
                || std::env::var("PLUSD_PIXEL_VRS").as_deref() == Ok("1")
            {
                eprintln!("VRS_PLANAR fallback 1x1: unsupported or query failed");
            }
            (static_rate, region)
        } else {
            (false, false)
        };
        #[cfg(feature = "preview")]
        let mut vrs_features = vk::PhysicalDeviceFragmentShadingRateFeaturesKHR::default()
            .pipeline_fragment_shading_rate(vrs_planar || vrs_region)
            .attachment_fragment_shading_rate(vrs_region);
        let priorities = [1.0f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(graphics)
            .queue_priorities(&priorities)];
        let extension_pointers: Vec<*const std::ffi::c_char> =
            extension_names.iter().map(|name| name.as_ptr()).collect();
        // LV-GPU is opt-in; query the chosen queue and feature before enabling multi-draw.
        let lv_gpu = cfg!(feature = "preview")
            && matches!(
                std::env::var("PLUSD_VECTOR_LANTERN").as_deref(),
                Ok("5" | "6" | "7" | "8" | "9" | "10" | "11" | "12")
            );
        let queue_compute =
            unsafe { raw_instance.get_physical_device_queue_family_properties(physical) }
                [graphics as usize]
                .queue_flags
                .contains(vk::QueueFlags::COMPUTE);
        #[cfg(feature = "preview")]
        let properties = unsafe { raw_instance.get_physical_device_properties(physical) };
        let supported = unsafe { raw_instance.get_physical_device_features(physical) };
        let multi_draw = lv_gpu && queue_compute && supported.multi_draw_indirect == vk::TRUE;
        #[cfg(feature = "preview")]
        let indirect_limit = if !lv_gpu || !queue_compute {
            0
        } else if multi_draw {
            properties.limits.max_draw_indirect_count.max(1)
        } else {
            1
        };
        let want_count = lv_gpu
            && multi_draw
            && info.api >= vk::API_VERSION_1_2
            && matches!(
                std::env::var("PLUSD_VECTOR_LANTERN").as_deref(),
                Ok("7" | "8" | "9" | "10" | "11" | "12")
            );
        let mut supported12 = vk::PhysicalDeviceVulkan12Features::default();
        if want_count {
            // SAFETY: query structure is live and belongs to the selected physical adapter.
            unsafe {
                let mut query = vk::PhysicalDeviceFeatures2::default().push_next(&mut supported12);
                raw_instance.get_physical_device_features2(physical, &mut query);
            }
        }
        let indirect_count = want_count && supported12.draw_indirect_count == vk::TRUE;
        let mut enabled12 =
            vk::PhysicalDeviceVulkan12Features::default().draw_indirect_count(indirect_count);
        #[cfg(feature = "preview")]
        let fused = presentation && crate::cine_path_filter::frame_fused();
        #[cfg(not(feature = "preview"))]
        let fused = false;
        #[cfg(feature = "preview")]
        if fused {
            // SAFETY: selected physical device and format are live.
            let format = unsafe {
                raw_instance.get_physical_device_format_properties(
                    physical,
                    vk::Format::R16G16B16A16_SFLOAT,
                )
            };
            let l = properties.limits;
            if !queue_compute
                || supported.shader_storage_image_extended_formats != vk::TRUE
                || !format.optimal_tiling_features.contains(
                    vk::FormatFeatureFlags::STORAGE_IMAGE | vk::FormatFeatureFlags::SAMPLED_IMAGE,
                )
                || l.max_compute_shared_memory_size < 43_200
                || l.max_compute_work_group_invocations < 256
                || l.max_compute_work_group_size[0] < 16
                || l.max_compute_work_group_size[1] < 16
            {
                return Err(Error::Unsupported("CINE fused compute capabilities"));
            }
        }
        #[cfg(feature = "preview")]
        if presentation && crate::memory::geometry_format() == vk::Format::R32G32B32A32_SFLOAT {
            if crate::rvs_live::enabled() || crate::cine_path_filter::frame_enabled() {
                return Err(Error::Unsupported(
                    "large-world geometry excluded from RVS/CINE diagnostics",
                ));
            }
            // SAFETY: selected physical and format are live.
            let format = unsafe {
                raw_instance.get_physical_device_format_properties(
                    physical,
                    vk::Format::R32G32B32A32_SFLOAT,
                )
            };
            let required = vk::FormatFeatureFlags::COLOR_ATTACHMENT
                | vk::FormatFeatureFlags::SAMPLED_IMAGE
                | vk::FormatFeatureFlags::TRANSFER_SRC
                | vk::FormatFeatureFlags::TRANSFER_DST;
            if !format.optimal_tiling_features.contains(required) {
                return Err(Error::Unsupported("float32 world geometry attachment"));
            }
            eprintln!("LVC_WORLD_GEOMETRY RGBA32F");
        }
        let enabled = vk::PhysicalDeviceFeatures::default()
            .multi_draw_indirect(multi_draw)
            .shader_storage_image_extended_formats(fused);
        let mut create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_features(&enabled);
        if indirect_count {
            create_info = create_info.push_next(&mut enabled12);
        }
        if presentation {
            create_info = create_info
                .enabled_extension_names(&extension_pointers)
                .push_next(&mut features);
        }
        #[cfg(feature = "preview")]
        if vrs_planar || vrs_region {
            create_info = create_info.push_next(&mut vrs_features);
        }
        // SAFETY: la instancia está viva, los punteros de `create_info` y
        // `priorities` la sobreviven, y el dispositivo se destruye en `Drop`.
        let raw = unsafe { raw_instance.create_device(physical, &create_info, None) }
            .map_err(Error::Vulkan)?;
        // SAFETY: la cola 0 de la familia elegida se creó con prioridad 1.0.
        let queue = unsafe { raw.get_device_queue(graphics, 0) };

        Ok(Self {
            raw,
            physical,
            graphics,
            queue,
            info,
            presentation,
            memory_budget,
            #[cfg(feature = "preview")]
            vrs_planar,
            #[cfg(feature = "preview")]
            vrs_region,
            #[cfg(feature = "preview")]
            indirect_limit,
            #[cfg(feature = "preview")]
            indirect_count,
        })
    }

    pub(crate) fn raw(&self) -> &ash::Device {
        &self.raw
    }

    pub(crate) fn physical(&self) -> vk::PhysicalDevice {
        self.physical
    }

    pub(crate) fn queue(&self) -> vk::Queue {
        self.queue
    }

    #[cfg(feature = "preview")]
    pub(crate) fn indirect_count(&self) -> bool {
        self.indirect_count
    }
    #[cfg(feature = "preview")]
    pub(crate) fn indirect_limit(&self) -> u32 {
        self.indirect_limit
    }

    #[cfg(feature = "preview")]
    pub(crate) fn vrs_planar(&self) -> bool {
        self.vrs_planar
    }

    #[cfg(feature = "preview")]
    pub(crate) fn vrs_region(&self) -> bool {
        self.vrs_region
    }

    pub(crate) fn graphics_queue(&self) -> u32 {
        self.graphics
    }

    pub(crate) fn info(&self) -> &Info {
        &self.info
    }

    /// `true` si el dispositivo se abrió con swapchain y dynamic rendering.
    pub(crate) fn memory_budget(&self) -> bool {
        self.memory_budget
    }

    pub(crate) fn presentation(&self) -> bool {
        self.presentation
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: no queda ningún objeto hijo del dispositivo y se destruye una
        // sola vez. La instancia se destruye después porque `Context` la declara
        // más tarde.
        unsafe { self.raw.destroy_device(None) };
    }
}

/// Enumera los dispositivos físicos sin crear un dispositivo lógico.
pub(crate) fn list(instance: &Instance) -> Result<Vec<Info>, Error> {
    let raw_instance = instance.raw();
    // SAFETY: la instancia está viva durante la llamada.
    let physical_devices =
        unsafe { raw_instance.enumerate_physical_devices() }.map_err(Error::Vulkan)?;
    Ok(physical_devices
        .into_iter()
        .map(|physical| {
            // SAFETY: `physical` salió de esta instancia y sigue siendo válido.
            let properties = unsafe { raw_instance.get_physical_device_properties(physical) };
            info_of(&properties)
        })
        .collect())
}

fn info_of(properties: &vk::PhysicalDeviceProperties) -> Info {
    Info {
        name: match properties.device_name_as_c_str() {
            Ok(name) => name.to_string_lossy().into_owned(),
            Err(_) => String::from("<sin nombre>"),
        },
        kind: kind_text(properties.device_type),
        api: properties.api_version,
        driver: properties.driver_version,
    }
}

fn kind_text(kind: vk::PhysicalDeviceType) -> &'static str {
    match kind {
        vk::PhysicalDeviceType::DISCRETE_GPU => "discreta",
        vk::PhysicalDeviceType::INTEGRATED_GPU => "integrada",
        vk::PhysicalDeviceType::VIRTUAL_GPU => "virtual",
        vk::PhysicalDeviceType::CPU => "cpu",
        _ => "otra",
    }
}

/// Preferencia de dispositivo. Más alto es mejor.
fn rank(kind: vk::PhysicalDeviceType) -> u8 {
    match kind {
        vk::PhysicalDeviceType::DISCRETE_GPU => 4,
        vk::PhysicalDeviceType::INTEGRATED_GPU => 3,
        vk::PhysicalDeviceType::VIRTUAL_GPU => 2,
        vk::PhysicalDeviceType::CPU => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_prefers_discrete_then_integrated() {
        assert!(
            rank(vk::PhysicalDeviceType::DISCRETE_GPU)
                > rank(vk::PhysicalDeviceType::INTEGRATED_GPU)
        );
        assert!(
            rank(vk::PhysicalDeviceType::INTEGRATED_GPU)
                > rank(vk::PhysicalDeviceType::VIRTUAL_GPU)
        );
        assert!(rank(vk::PhysicalDeviceType::VIRTUAL_GPU) > rank(vk::PhysicalDeviceType::CPU));
        assert_eq!(rank(vk::PhysicalDeviceType::OTHER), 0);
    }

    #[test]
    fn info_display_names_kind_and_versions() {
        let info = Info {
            name: "GPU".to_owned(),
            kind: "discreta",
            api: vk::API_VERSION_1_3,
            driver: 7,
        };
        assert_eq!(info.to_string(), "GPU [discreta] Vulkan 1.3.0 driver 7");
    }
}
