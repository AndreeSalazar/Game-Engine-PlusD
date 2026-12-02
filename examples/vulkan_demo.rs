//! Demostración de presentación Vulkan nativa (corte B02).
//!
//! Abre una ventana con `plusd-window`, crea el contexto Vulkan con swapchain y
//! dibuja un color sólido hasta que se cierre la ventana.
//!
//!   cargo run --example vulkan-demo
//!   $env:PLUSD_VK_VALIDATION='1'; cargo run --example vulkan-demo
//!   $env:PLUSD_VK_FRAMES='120'; cargo run --example vulkan-demo
//!
//! `PLUSD_VK_FRAMES` cierra la demostración tras presentar ese número de
//! cuadros y sale con 0; sirve para la prueba automática del carril.

use std::{error::Error, process::ExitCode};

use plusd_vulkan::{Context, Present};
use plusd_window::{Event, WindowConfig};

/// Color sólido de la prueba: azul noche, distinto del fondo de wgpu.
const COLOR: [f32; 4] = [0.055, 0.085, 0.14, 1.0];

/// Señal interna para detener el bucle sin imprimir un error.
#[derive(Debug)]
struct Done;

impl std::fmt::Display for Done {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("demostración completada")
    }
}

impl Error for Done {}

struct State {
    // El orden importa: `present` se destruye antes que `_context`, porque sus
    // handles salen del dispositivo del contexto. Los campos de un struct se
    // sueltan en el orden en que se declaran.
    present: Present,
    _context: Context,
    frames: u32,
    limit: u32,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.downcast_ref::<Done>().is_some() => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vulkan-demo: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let limit = std::env::var("PLUSD_VK_FRAMES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut state: Option<State> = None;
    plusd_window::run(
        WindowConfig {
            title: "Game PlusD · Vulkan",
            logical_size: [1280, 720],
        },
        |window, event| {
            match event {
                Event::Ready => {
                    // El contexto debe vivir más que `Present`: se guardan en el
                    // mismo `State` con el contexto primero.
                    let mut options = plusd_vulkan::validation_from_env();
                    options.presentation = true;
                    let context = Context::new(options)?;
                    let present =
                        Present::new(&context, window.raw_handle()?, window.drawable_size())?;
                    let [width, height] = present.extent();
                    eprintln!(
                        "vulkan-demo: {} · {width}x{height} · {}",
                        context.summary(),
                        present.format_name()
                    );
                    state = Some(State {
                        present,
                        _context: context,
                        frames: 0,
                        limit,
                    });
                    window.request_redraw();
                }
                Event::RedrawRequested => {
                    let Some(current) = state.as_mut() else {
                        return Ok(());
                    };
                    if window.drawable_size().contains(&0) {
                        return Ok(());
                    }
                    match current.present.draw(COLOR) {
                        Ok(()) => current.frames += 1,
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            current.present.recreate()?;
                            window.request_redraw();
                            return Ok(());
                        }
                        Err(error) => return Err(error.into()),
                    }
                    if current.limit != 0 && current.frames >= current.limit {
                        let frames = current.frames;
                        state = None;
                        println!("vulkan-demo: {frames} frames presentados");
                        return Err(Box::new(Done));
                    }
                    window.request_redraw();
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    if let Some(current) = state.as_mut() {
                        let size = window.drawable_size();
                        current.present.resize(size)?;
                        let [width, height] = current.present.extent();
                        eprintln!(
                            "vulkan-demo: ventana {}x{} · swapchain {width}x{height}",
                            size[0], size[1]
                        );
                    }
                }
                Event::CloseRequested => state = None,
                _ => {}
            }
            Ok(())
        },
    )
}
