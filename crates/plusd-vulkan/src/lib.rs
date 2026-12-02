//! Pista Vulkan nativa de Game PlusD.
//!
//! El plan, las decisiones y la evidencia viven en `GPU/VULKAN/`. Este crate es
//! el único del workspace con `unsafe_code = "allow"`, porque la API de Vulkan
//! crea y destruye objetos del driver con handles crudos. La superficie pública
//! es segura y cada bloque `unsafe` lleva su nota `SAFETY`.
//!
//! La organización interna sigue las categorías de
//! `GPU/VULKAN/ARQUITECTURA.md`: `core` (cargador e instancia), `device`
//! (dispositivo y colas), `swapchain` (superficie y presentación), `command`
//! (pool, fences y semáforos) y, en cortes posteriores, `memory`, `shader`,
//! `pipeline`, `frame` y `scene`.
//!
//! Hoy el crate presenta un cuadro de color sólido. No dibuja geometría ni
//! conoce la escena: eso llega con el terreno en B03.

mod command;
mod context;
mod core;
mod device;
mod present;
mod swapchain;

pub use context::{Context, ContextOptions, validation_from_env};
pub use core::{Error, REQUIRED_INSTANCE_EXTENSIONS, api_text, missing_extensions};
pub use device::Info;
pub use present::Present;
