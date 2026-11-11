use std::{error::Error, process::ExitCode};

use plusd_render::{Backend, Renderer};
use plusd_scene::{Camera, View};
use plusd_window::{Event, Key, WindowConfig};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Game PlusD: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let (backend, seed) = options()?;
    let mut camera = Camera::default();
    let title = format!("Game PlusD | Valle {seed} | Flechas: orbitar · W/S: zoom · R: reiniciar");

    let mut renderer = None;
    let mut last_presented_size = None;
    plusd_window::run(
        WindowConfig {
            title: &title,
            logical_size: [1280, 720],
        },
        |window, event| {
            match event {
                Event::Ready => {
                    let mut gpu = pollster::block_on(Renderer::new(window.clone(), backend))?;
                    eprintln!("Game PlusD GPU: {}", gpu.adapter_summary());
                    let mesh = plusd_terrain::generate(seed);
                    gpu.set_mesh(&mesh.vertices, &mesh.indices)?;
                    eprintln!(
                        "Game PlusD terrain: seed {seed}, {} m, {} vertices, {} triangles",
                        plusd_terrain::WORLD_SIZE,
                        mesh.vertices.len(),
                        mesh.indices.len() / 3,
                    );
                    renderer = Some(gpu);
                }
                Event::RedrawRequested => {
                    let size = window.drawable_size();
                    let View {
                        eye,
                        right,
                        up,
                        forward,
                    } = camera.view();
                    if let Some(gpu) = renderer.as_mut()
                        && let Some(format) = gpu.draw(size, [eye, right, up, forward], || {
                            window.pre_present_notify()
                        })?
                        && last_presented_size != Some(size)
                    {
                        eprintln!("Game PlusD presented: {}x{} {format:?}", size[0], size[1]);
                        last_presented_size = Some(size);
                    }
                }
                Event::Resized | Event::ScaleFactorChanged => last_presented_size = None,
                Event::KeyPressed(key) => {
                    match key {
                        Key::Left => camera.orbit(-0.065, 0.0),
                        Key::Right => camera.orbit(0.065, 0.0),
                        Key::Up => camera.orbit(0.0, 0.045),
                        Key::Down => camera.orbit(0.0, -0.045),
                        Key::W => camera.zoom(0.94),
                        Key::S => camera.zoom(1.065),
                        Key::R => camera = Camera::default(),
                    }
                    window.request_redraw();
                }
                Event::CloseRequested => drop(renderer.take()),
            }
            Ok(())
        },
    )
}

fn options() -> Result<(Backend, u32), Box<dyn Error>> {
    let mut backend = Backend::Dx12;
    let mut seed = 8941;
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match (argument.as_str(), args.next().as_deref()) {
            ("--backend", Some("dx12")) => backend = Backend::Dx12,
            ("--backend", Some("vulkan")) => backend = Backend::Vulkan,
            ("--seed", Some(value)) => seed = value.parse().map_err(|_| "seed must be a u32")?,
            _ => return Err("usage: sandbox [--backend dx12|vulkan] [--seed <u32>]".into()),
        }
    }
    Ok((backend, seed))
}
