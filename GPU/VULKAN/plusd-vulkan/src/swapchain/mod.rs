//! Categoría `swapchain`: superficie nativa, formato, modo de presentación
//! y recreación por tamaño.
//!
//! Este módulo no graba comandos ni sincroniza: solo posee la superficie, la
//! swapchain y sus vistas de imagen. `present` los compone con `command`.

use ash::vk;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::core::Error;

/// Superficie creada desde el handle estándar de la ventana.
pub(crate) struct Surface {
    loader: ash::khr::surface::Instance,
    raw: vk::SurfaceKHR,
}

impl Surface {
    /// Crea la superficie compatible con los handles de la ventana.
    pub(crate) fn create(
        entry: &ash::Entry,
        instance: &ash::Instance,
        handle: RawWindowHandle,
        display: RawDisplayHandle,
    ) -> Result<Self, Error> {
        let raw = match (handle, display) {
            #[cfg(windows)]
            (RawWindowHandle::Win32(window), RawDisplayHandle::Windows(_)) => {
                let hinstance = window
                    .hinstance
                    .ok_or(Error::Unsupported("HWND sin HINSTANCE"))?;
                let info = vk::Win32SurfaceCreateInfoKHR::default()
                    .hinstance(hinstance.get())
                    .hwnd(window.hwnd.get());
                let loader = ash::khr::win32_surface::Instance::new(entry, instance);
                // SAFETY: la extensión Win32 está habilitada y la ventana se conserva.
                unsafe { loader.create_win32_surface(&info, None) }
            }
            #[cfg(target_os = "linux")]
            (RawWindowHandle::Xlib(window), RawDisplayHandle::Xlib(display)) => {
                let connection = display
                    .display
                    .ok_or(Error::Unsupported("conexión Xlib ausente"))?;
                let info = vk::XlibSurfaceCreateInfoKHR::default()
                    .dpy(connection.as_ptr().cast())
                    .window(window.window);
                let loader = ash::khr::xlib_surface::Instance::new(entry, instance);
                // SAFETY: la instancia habilitó Xlib y Present mantiene vivos ambos handles.
                unsafe { loader.create_xlib_surface(&info, None) }
            }
            _ => return Err(Error::Unsupported("una superficie Vulkan Win32 o Xlib")),
        }
        .map_err(Error::Vulkan)?;
        Ok(Self {
            loader: ash::khr::surface::Instance::new(entry, instance),
            raw,
        })
    }

    /// `true` si la familia de colas puede presentar en esta superficie.
    pub(crate) fn supports(
        &self,
        physical: vk::PhysicalDevice,
        family: u32,
    ) -> Result<bool, Error> {
        // SAFETY: la superficie y el dispositivo físico pertenecen a la misma
        // instancia que este cargador.
        unsafe {
            self.loader
                .get_physical_device_surface_support(physical, family, self.raw)
        }
        .map_err(Error::Vulkan)
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: la superficie se destruye una sola vez, después de la
        // swapchain que la usa, porque el llamador declara ese orden.
        unsafe { self.loader.destroy_surface(self.raw, None) };
    }
}

/// Swapchain con sus imágenes ya envueltas en vistas.
pub(crate) struct Swapchain {
    device: ash::Device,
    loader: ash::khr::swapchain::Device,
    raw: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    format: vk::Format,
    extent: vk::Extent2D,
    #[cfg(feature = "preview")]
    pub(crate) capture_supported: bool,
}

impl Swapchain {
    /// Consulta capacidades y crea la swapchain para `size` píxeles físicos.
    ///
    /// La superficie debe admitir presentación en la familia de gráficos; eso se
    /// comprueba antes, en `Surface::supports`. Al recrear se pasa la swapchain
    /// anterior en `old`: Vulkan rechaza una segunda swapchain sobre la misma
    /// superficie (`ERROR_NATIVE_WINDOW_IN_USE_KHR`) si no se retira la vieja.
    /// La anterior sigue siendo válida mientras esta llamada no tenga éxito.
    pub(crate) fn create(
        instance: &ash::Instance,
        device: &ash::Device,
        physical: vk::PhysicalDevice,
        surface: &Surface,
        size: [u32; 2],
        old: vk::SwapchainKHR,
    ) -> Result<Self, Error> {
        // SAFETY: superficie y dispositivo físico son válidos y de esta instancia.
        let capabilities = unsafe {
            surface
                .loader
                .get_physical_device_surface_capabilities(physical, surface.raw)
        }
        .map_err(Error::Vulkan)?;
        // SAFETY: misma superficie y dispositivo físico.
        let formats = unsafe {
            surface
                .loader
                .get_physical_device_surface_formats(physical, surface.raw)
        }
        .map_err(Error::Vulkan)?;
        // SAFETY: misma superficie y dispositivo físico.
        let modes = unsafe {
            surface
                .loader
                .get_physical_device_surface_present_modes(physical, surface.raw)
        }
        .map_err(Error::Vulkan)?;

        let Some((format, color_space)) = choose_format(&formats) else {
            return Err(Error::Unsupported("un formato de swapchain"));
        };
        let uncapped_exam = matches!(
            std::env::var("PLUSD_UNCAPPED_EXAM").as_deref(),
            Ok("measure" | "profile" | "validate")
        );
        let present_mode = choose_present_mode_for(&modes, uncapped_exam);
        if uncapped_exam {
            eprintln!(
                "PlusD UNCAPPED: available={modes:?} chosen={present_mode:?} immediate_supported={} fallback={}",
                modes.contains(&vk::PresentModeKHR::IMMEDIATE),
                present_mode != vk::PresentModeKHR::IMMEDIATE
            );
        }
        let extent = choose_extent(&capabilities, size);
        if extent.width == 0 || extent.height == 0 {
            return Err(Error::Unsupported(
                "un tamaño de swapchain distinto de cero",
            ));
        }
        let count = image_count(&capabilities);
        let composite_alpha = if capabilities
            .supported_composite_alpha
            .contains(vk::CompositeAlphaFlagsKHR::OPAQUE)
        {
            vk::CompositeAlphaFlagsKHR::OPAQUE
        } else {
            capabilities.supported_composite_alpha
        };

        #[cfg(feature = "preview")]
        let capture_supported = capabilities
            .supported_usage_flags
            .contains(vk::ImageUsageFlags::TRANSFER_SRC)
            && matches!(
                format,
                vk::Format::B8G8R8A8_SRGB | vk::Format::R8G8B8A8_SRGB
            );
        #[cfg(feature = "preview")]
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
            | if capture_supported {
                vk::ImageUsageFlags::TRANSFER_SRC
            } else {
                vk::ImageUsageFlags::empty()
            };
        #[cfg(not(feature = "preview"))]
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface.raw)
            .min_image_count(count)
            .image_format(format)
            .image_color_space(color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(capabilities.current_transform)
            .composite_alpha(composite_alpha)
            .present_mode(present_mode)
            .old_swapchain(old)
            .clipped(true);
        let loader = ash::khr::swapchain::Device::new(instance, device);
        // SAFETY: `info` es válido durante la llamada y la extensión
        // `VK_KHR_swapchain` está habilitada en el dispositivo.
        let raw = unsafe { loader.create_swapchain(&info, None) }.map_err(Error::Vulkan)?;
        // SAFETY: la swapchain acaba de crearse con este dispositivo.
        let images = match unsafe { loader.get_swapchain_images(raw) } {
            Ok(images) => images,
            Err(error) => {
                // SAFETY: la swapchain nueva no llegó a tener vistas.
                unsafe { loader.destroy_swapchain(raw, None) };
                return Err(Error::Vulkan(error));
            }
        };
        let mut views = Vec::with_capacity(images.len());
        for image in &images {
            match create_view(device, *image, format) {
                Ok(view) => views.push(view),
                Err(error) => {
                    // SAFETY: se libera lo creado en esta llamada antes de
                    // devolver el error; la swapchain anterior no se toca.
                    unsafe {
                        for view in views {
                            device.destroy_image_view(view, None);
                        }
                        loader.destroy_swapchain(raw, None);
                    }
                    return Err(error);
                }
            }
        }

        Ok(Self {
            device: device.clone(),
            loader,
            raw,
            images,
            views,
            format,
            extent,
            #[cfg(feature = "preview")]
            capture_supported,
        })
    }

    pub(crate) fn raw(&self) -> vk::SwapchainKHR {
        self.raw
    }

    pub(crate) fn loader(&self) -> &ash::khr::swapchain::Device {
        &self.loader
    }

    pub(crate) fn view(&self, index: u32) -> vk::ImageView {
        self.views[index as usize]
    }

    pub(crate) fn image(&self, index: u32) -> vk::Image {
        self.images[index as usize]
    }

    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.extent
    }

    pub(crate) fn image_count(&self) -> u32 {
        self.images.len() as u32
    }

    pub(crate) fn format(&self) -> vk::Format {
        self.format
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // SAFETY: las vistas se crearon con este dispositivo y se destruyen
        // antes que la swapchain que las posee. El llamador ya esperó al
        // dispositivo, porque `Present` lo hace antes de soltar la swapchain.
        unsafe {
            for view in self.views.drain(..) {
                self.device.destroy_image_view(view, None);
            }
            self.loader.destroy_swapchain(self.raw, None);
        }
    }
}

fn create_view(
    device: &ash::Device,
    image: vk::Image,
    format: vk::Format,
) -> Result<vk::ImageView, Error> {
    let info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .components(vk::ComponentMapping::default())
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(0)
                .level_count(1)
                .base_array_layer(0)
                .layer_count(1),
        );
    // SAFETY: la imagen pertenece a la swapchain y `info` es válido.
    unsafe { device.create_image_view(&info, None) }.map_err(Error::Vulkan)
}

/// Prefiere un formato sRGB de 8 bits; si no hay, usa el primero que ofrezca la
/// superficie. `UNDEFINED` significa que la superficie acepta cualquiera.
pub(crate) fn choose_format(
    formats: &[vk::SurfaceFormatKHR],
) -> Option<(vk::Format, vk::ColorSpaceKHR)> {
    let first = formats.first()?;
    if formats.len() == 1 && first.format == vk::Format::UNDEFINED {
        return Some((vk::Format::B8G8R8A8_SRGB, vk::ColorSpaceKHR::SRGB_NONLINEAR));
    }
    for wanted in [vk::Format::B8G8R8A8_SRGB, vk::Format::R8G8B8A8_SRGB] {
        if let Some(found) = formats.iter().find(|format| format.format == wanted) {
            return Some((found.format, found.color_space));
        }
    }
    Some((first.format, first.color_space))
}

/// Prefiere `MAILBOX` (sin cola de espera) y cae a `FIFO`, que es obligatorio.
pub(crate) fn choose_present_mode(modes: &[vk::PresentModeKHR]) -> vk::PresentModeKHR {
    if modes.contains(&vk::PresentModeKHR::MAILBOX) {
        return vk::PresentModeKHR::MAILBOX;
    }
    vk::PresentModeKHR::FIFO
}

/// Opt-in examination only. Never request an unsupported mode, and never
/// silently change the preference used by ordinary gameplay.
fn choose_present_mode_for(
    modes: &[vk::PresentModeKHR],
    uncapped_exam: bool,
) -> vk::PresentModeKHR {
    if uncapped_exam && modes.contains(&vk::PresentModeKHR::IMMEDIATE) {
        vk::PresentModeKHR::IMMEDIATE
    } else {
        choose_present_mode(modes)
    }
}

/// Usa el tamaño que fija la superficie; si es `u32::MAX`, acota el deseado.
pub(crate) fn choose_extent(
    capabilities: &vk::SurfaceCapabilitiesKHR,
    size: [u32; 2],
) -> vk::Extent2D {
    if capabilities.current_extent.width != u32::MAX {
        return capabilities.current_extent;
    }
    let min = capabilities.min_image_extent;
    let max = capabilities.max_image_extent;
    vk::Extent2D {
        width: size[0].clamp(min.width.max(1), max.width.max(min.width.max(1))),
        height: size[1].clamp(min.height.max(1), max.height.max(min.height.max(1))),
    }
}

/// Una imagen más que el mínimo, sin pasarse del máximo (0 significa sin límite).
pub(crate) fn image_count(capabilities: &vk::SurfaceCapabilitiesKHR) -> u32 {
    let wanted = capabilities.min_image_count.saturating_add(1).max(1);
    if capabilities.max_image_count == 0 {
        wanted
    } else {
        wanted
            .min(capabilities.max_image_count)
            .max(capabilities.min_image_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(format: vk::Format) -> vk::SurfaceFormatKHR {
        vk::SurfaceFormatKHR {
            format,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
        }
    }

    #[test]
    fn format_prefers_bgra_srgb_then_rgba_srgb() {
        let offered = [
            format(vk::Format::R8G8B8A8_UNORM),
            format(vk::Format::R8G8B8A8_SRGB),
        ];
        assert_eq!(
            choose_format(&offered),
            Some((vk::Format::R8G8B8A8_SRGB, vk::ColorSpaceKHR::SRGB_NONLINEAR))
        );
        let offered = [
            format(vk::Format::R8G8B8A8_UNORM),
            format(vk::Format::B8G8R8A8_SRGB),
            format(vk::Format::R8G8B8A8_SRGB),
        ];
        assert_eq!(
            choose_format(&offered).map(|pair| pair.0),
            Some(vk::Format::B8G8R8A8_SRGB)
        );
        assert_eq!(choose_format(&[]), None);
    }

    #[test]
    fn undefined_format_accepts_the_preferred_pair() {
        let offered = [format(vk::Format::UNDEFINED)];
        assert_eq!(
            choose_format(&offered),
            Some((vk::Format::B8G8R8A8_SRGB, vk::ColorSpaceKHR::SRGB_NONLINEAR))
        );
    }

    #[test]
    fn present_mode_prefers_mailbox_and_falls_back_to_fifo() {
        assert_eq!(
            choose_present_mode(&[vk::PresentModeKHR::FIFO, vk::PresentModeKHR::MAILBOX]),
            vk::PresentModeKHR::MAILBOX
        );
        assert_eq!(
            choose_present_mode(&[vk::PresentModeKHR::IMMEDIATE]),
            vk::PresentModeKHR::FIFO
        );
    }

    #[test]
    fn uncapped_prefers_supported_immediate_but_preserves_normal_and_fallback() {
        let modes = [
            vk::PresentModeKHR::FIFO,
            vk::PresentModeKHR::MAILBOX,
            vk::PresentModeKHR::IMMEDIATE,
        ];
        assert_eq!(
            choose_present_mode_for(&modes, false),
            vk::PresentModeKHR::MAILBOX
        );
        assert_eq!(
            choose_present_mode_for(&modes, true),
            vk::PresentModeKHR::IMMEDIATE
        );
        assert_eq!(
            choose_present_mode_for(&modes[..2], true),
            vk::PresentModeKHR::MAILBOX
        );
        assert_eq!(
            choose_present_mode_for(&modes[..1], true),
            vk::PresentModeKHR::FIFO
        );
    }

    #[test]
    fn extent_uses_the_current_size_or_clamps_the_request() {
        let capabilities = vk::SurfaceCapabilitiesKHR {
            current_extent: vk::Extent2D {
                width: 800,
                height: 600,
            },
            ..Default::default()
        };
        assert_eq!(
            choose_extent(&capabilities, [1920, 1080]),
            vk::Extent2D {
                width: 800,
                height: 600
            }
        );
        let capabilities = vk::SurfaceCapabilitiesKHR {
            current_extent: vk::Extent2D {
                width: u32::MAX,
                height: u32::MAX,
            },
            min_image_extent: vk::Extent2D {
                width: 320,
                height: 240,
            },
            max_image_extent: vk::Extent2D {
                width: 1600,
                height: 900,
            },
            ..Default::default()
        };
        assert_eq!(
            choose_extent(&capabilities, [2000, 100]),
            vk::Extent2D {
                width: 1600,
                height: 240
            }
        );
    }

    #[test]
    fn image_count_adds_one_and_respects_the_maximum() {
        let capabilities = vk::SurfaceCapabilitiesKHR {
            min_image_count: 2,
            ..Default::default()
        };
        assert_eq!(image_count(&capabilities), 3);
        let capabilities = vk::SurfaceCapabilitiesKHR {
            min_image_count: 2,
            max_image_count: 2,
            ..Default::default()
        };
        assert_eq!(image_count(&capabilities), 2);
        let capabilities = vk::SurfaceCapabilitiesKHR {
            min_image_count: 2,
            max_image_count: 0,
            ..Default::default()
        };
        assert_eq!(image_count(&capabilities), 3);
    }
}
