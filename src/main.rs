use std::{error::Error, process::ExitCode};

use plusd_game::TrialLayout;
use plusd_render::{Backend, Renderer};
use plusd_scene::View;
use plusd_window::{Event, WindowConfig};

mod play;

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
    let layout = TrialLayout {
        spawn: [0.0, 9.0],
        food: [0.0, 3.0],
        pup: [0.0, -5.0],
    };
    let mut play = play::Play::new(seed, layout).ok_or("playtest layout is outside the valley")?;
    let title = play.title();
    let mut current_title = title.clone();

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
                    if size.contains(&0) {
                        play.clear_input();
                    }
                    play.tick();
                    let View {
                        eye,
                        right,
                        up,
                        forward,
                    } = play.view();
                    let (markers, first) = play.markers();
                    if let Some(gpu) = renderer.as_mut()
                        && let Some(format) =
                            gpu.draw(size, [eye, right, up, forward], &markers[first..], || {
                                window.pre_present_notify()
                            })?
                        && last_presented_size != Some(size)
                    {
                        eprintln!("Game PlusD presented: {}x{} {format:?}", size[0], size[1]);
                        last_presented_size = Some(size);
                    }
                    if play.moving() && !size.contains(&0) {
                        window.request_redraw();
                    }
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    last_presented_size = None;
                    if window.drawable_size().contains(&0) {
                        play.clear_input();
                    }
                }
                Event::FocusLost => play.clear_input(),
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } => {
                    play.key(key, pressed, repeat);
                    let next_title = play.title();
                    if next_title != current_title {
                        window.set_title(&next_title);
                        current_title = next_title;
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
