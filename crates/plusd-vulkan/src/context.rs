//! Contexto raíz de la pista Vulkan.
//!
//! Un `Context` es el dueño único de la instancia y del dispositivo lógico. Los
//! cortes siguientes (`memory`, `swapchain`, `command`, …) reciben prestado el
//! contexto y nunca crean instancia ni dispositivo por su cuenta.
//!
//! `Context` debe declararse antes que cualquier objeto que use sus handles
//! (`Present`, por ejemplo) para que esos objetos se destruyan primero.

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
        let instance = Instance::create(options.validation)?;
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
