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
    if std::env::args().nth(1).as_deref() == Some("--vrs") {
        return plusd_vulkan::vrs_probe::report();
    }
    #[cfg(feature = "preview")]
    if std::env::args().nth(1).as_deref() == Some("--lv-gpu") {
        println!("{}", plusd_vulkan::vector_gpu_probe::run()?);
        return Ok(());
    }
    #[cfg(feature = "preview")]
    if std::env::args().nth(1).as_deref() == Some("--path-filter") {
        use std::io::{Read, Write};
        let args: Vec<_> = std::env::args().collect();
        if args.len() != 5 {
            return Err(plusd_vulkan::Error::Unsupported(
                "path filter args: width height input",
            ));
        }
        let invalid = || plusd_vulkan::Error::Unsupported("path filter packet or stdout");
        let w: u32 = args[2].parse().map_err(|_| invalid())?;
        let h: u32 = args[3].parse().map_err(|_| invalid())?;
        if w == 0 || h == 0 || w > 1920 || h > 1080 {
            return Err(invalid());
        }
        let expected = u64::from(w) * u64::from(h) * 48;
        let file = std::fs::File::open(&args[4]).map_err(|_| invalid())?;
        if file.metadata().map_err(|_| invalid())?.len() != expected {
            return Err(invalid());
        }
        let mut packet = Vec::new();
        file.take(expected + 1)
            .read_to_end(&mut packet)
            .map_err(|_| invalid())?;
        let (out, ms) = plusd_vulkan::cine_path_filter::run(w, h, &packet)?;
        std::io::stdout()
            .lock()
            .write_all(&out)
            .map_err(|_| invalid())?;
        eprintln!(
            "CINE_PATH_FILTER {}x{} bytes={} GPU_MS={:?} total={:.6}",
            w,
            h,
            out.len(),
            ms,
            ms.iter().sum::<f64>()
        );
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
