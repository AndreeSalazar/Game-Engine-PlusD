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
//! Presenta un cuadro de color sólido y, con la feature `preview`, un triángulo
//! de diagnóstico con los shaders GLSL compilados en el build.

#[cfg(feature = "preview")]
pub mod cine_path_filter;
mod command;
mod context;
mod core;
mod device;
#[cfg(feature = "preview")]
mod memory;
#[cfg(test)]
mod pbr_energy_reference;
#[cfg(feature = "preview")]
mod pipeline;
mod present;
#[cfg(feature = "preview")]
mod ribbons;
#[cfg(feature = "preview")]
mod rvs_live;
#[cfg(feature = "preview")]
pub mod rvs_probe;
#[cfg(feature = "preview")]
pub mod rvs_resident;
#[cfg(feature = "preview")]
mod scene;
mod swapchain;
#[cfg(feature = "preview")]
pub mod vector_gpu_probe;
#[cfg(feature = "preview")]
mod vector_gpu_spatial;
#[cfg(feature = "preview")]
pub mod vector_occlusion;
pub mod vrs_probe;

pub use context::{Context, ContextOptions, validation_from_env};
pub use core::{Error, REQUIRED_INSTANCE_EXTENSIONS, api_text, missing_extensions};
pub use device::Info;
pub use present::Present;
#[cfg(feature = "preview")]
pub use present::{
    EyeStats, FractureBurst, GlassPane, LocalSpotShadow, SmokeTrail, WinterContact, WinterLook,
    WorldBurst, reserve_director_palette, storm_slots,
};
#[cfg(feature = "preview")]
pub use scene::TerrainView;
