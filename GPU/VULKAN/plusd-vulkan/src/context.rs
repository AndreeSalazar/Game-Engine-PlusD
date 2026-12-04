//! Contexto raíz de la pista Vulkan.
//!
//! Un `Context` es el dueño único de la instancia y del dispositivo lógico. Los
//! cortes siguientes (`memory`, `swapchain`, `command`, …) reciben prestado el
//! contexto y nunca crean instancia ni dispositivo por su cuenta.
//!
//! `Present` toma el contexto y lo conserva hasta destruir los recursos hijos.

use crate::core::{Error, Instance};
use crate::device::{self, Device, Info};

/// Opciones de arranque del contexto.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContextOptions {
    /// Pide la capa `VK_LAYER_KHRONOS_validation` y su mensajería de depuración.
    pub validation: bool,
    /// Habilita swapchain y *dynamic rendering* para presentar en una ventana.
    pub presentation: bool,
}

/// Instancia y dispositivo listos para recibir recursos y comandos.
pub struct Context {
    // El dispositivo se declara antes que la instancia para que Rust lo destruya
    // primero: Vulkan exige destruir los hijos antes que la instancia.
    device: Device,
    instance: Instance,
}

impl Context {
    /// Crea la instancia, elige el mejor dispositivo físico y abre el lógico.
    pub fn new(options: ContextOptions) -> Result<Self, Error> {
        let instance = Instance::create(options.validation, options.presentation)?;
        let device = Device::create(&instance, options.presentation)?;
        Ok(Self { device, instance })
    }

    /// Versión de Vulkan que anuncia el cargador.
    pub fn api(&self) -> u32 {
        self.instance.api()
    }

    /// Extensiones de instancia disponibles en este equipo.
    pub fn extensions(&self) -> &[String] {
        self.instance.extensions()
    }

    /// Dispositivos físicos presentes, sin abrir uno nuevo.
    pub fn devices(&self) -> Result<Vec<Info>, Error> {
        device::list(&self.instance)
    }

    /// Dispositivo elegido.
    pub fn adapter(&self) -> &Info {
        self.device.info()
    }

    /// Índice de la familia de colas de gráficos.
    pub fn graphics_queue(&self) -> u32 {
        self.device.graphics_queue()
    }

    /// `true` si el contexto se abrió con swapchain y *dynamic rendering*.
    pub fn presentation(&self) -> bool {
        self.device.presentation()
    }

    /// Línea de diagnóstico con el dispositivo elegido.
    pub fn summary(&self) -> String {
        format!("{} · cola {}", self.adapter(), self.graphics_queue())
    }

    pub(crate) fn instance(&self) -> &Instance {
        &self.instance
    }

    pub(crate) fn device(&self) -> &Device {
        &self.device
    }
}

/// Ayuda para construir el contexto desde una variable de entorno.
pub fn validation_from_env() -> ContextOptions {
    ContextOptions {
        validation: std::env::var_os("PLUSD_VK_VALIDATION").is_some(),
        presentation: false,
    }
}

#[cfg(windows)]
impl Context {
    /// Capacidades anunciadas para muestrear RGBA8 de D3D12 y esperar un fence.
    pub fn d3d12_import_support(&self) -> (bool, bool, bool) {
        use ash::vk;
        let instance = self.instance.raw();
        let physical = self.device.physical();
        let mut fence = vk::ExternalSemaphoreProperties::default();
        let mut timeline =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        let semaphore = vk::PhysicalDeviceExternalSemaphoreInfo::default()
            .handle_type(vk::ExternalSemaphoreHandleTypeFlags::D3D12_FENCE)
            .push_next(&mut timeline);
        let mut external = vk::PhysicalDeviceExternalImageFormatInfo::default()
            .handle_type(vk::ExternalMemoryHandleTypeFlags::D3D12_RESOURCE);
        let image = vk::PhysicalDeviceImageFormatInfo2::default()
            .format(vk::Format::R8G8B8A8_UNORM)
            .ty(vk::ImageType::TYPE_2D)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::SAMPLED)
            .push_next(&mut external);
        let mut props = vk::ExternalImageFormatProperties::default();
        let mut image_props = vk::ImageFormatProperties2::default().push_next(&mut props);
        // SAFETY: physical belongs to this instance and all query chains are live.
        let compatible = unsafe {
            instance.get_physical_device_external_semaphore_properties(
                physical, &semaphore, &mut fence,
            );
            instance
                .get_physical_device_image_format_properties2(physical, &image, &mut image_props)
                .is_ok()
        };
        let features = props.external_memory_properties.external_memory_features;
        (
            compatible && features.contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE),
            compatible && features.contains(vk::ExternalMemoryFeatureFlags::DEDICATED_ONLY),
            fence
                .external_semaphore_features
                .contains(vk::ExternalSemaphoreFeatureFlags::IMPORTABLE),
        )
    }
}
