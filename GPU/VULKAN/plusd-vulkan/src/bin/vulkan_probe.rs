//! Sonda de la pista Vulkan: crea el contexto base y lo reporta.
//!
//! No abre ventana ni dibuja. Sirve para verificar en el equipo objetivo que el
//! cargador, las extensiones de superficie, el dispositivo lógico y la cola de
//! gráficos funcionan: `cargo run -p plusd-vulkan --bin vulkan-probe`.
//!
//! `PLUSD_VK_VALIDATION=1` activa la capa de validación y su mensajería.

use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vulkan-probe: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), plusd_vulkan::Error> {
    #[cfg(feature = "preview")]
    if std::env::args().nth(1).as_deref() == Some("--lv-gpu") {
        println!("{}", plusd_vulkan::vector_gpu_probe::run()?);
        return Ok(());
    }
    let context = plusd_vulkan::Context::new(plusd_vulkan::validation_from_env())?;
    println!("Vulkan loader: {}", plusd_vulkan::api_text(context.api()));
    println!("Instance extensions: {}", context.extensions().len());
    println!("Surface: ready");
    for info in context.devices()? {
        println!("Device: {info}");
    }
    println!("Selected: {}", context.summary());
    #[cfg(windows)]
    {
        let (image, dedicated, fence) = context.d3d12_import_support();
        println!(
            "D3D12 import RGBA8 sampled: {image} · dedicated: {dedicated} · timeline fence: {fence}"
        );
    }
    Ok(())
}
