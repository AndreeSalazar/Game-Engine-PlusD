use std::{error::Error, path::PathBuf, process::ExitCode};

use plusd_render::{Backend, Renderer};
use plusd_scene::View;
use plusd_window::{Event, WindowConfig};

mod animated_prop;
mod model_asset;
mod play;
mod project;

use project::Project;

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
    let options = options()?;
    let project = match &options.project_path {
        Some(path) => {
            let project = Project::load(path)?;
            eprintln!("Game PlusD project: {} ({})", project.name, path.display());
            project
        }
        None => Project::default(),
    };
    let seed = options.seed.unwrap_or(project.seed);
    let layout = project.layout;
    let model_path = options.model_path.or(project.pup_model);
    let prop_path = options.prop_path.or(project.prop_model);
    let mut play = play::Play::new(seed, layout).ok_or("playtest layout is outside the valley")?;
    let asset = match &model_path {
        Some(path) => plusd_assets::load_glb(path)?,
        None => plusd_assets::decode_glb(include_bytes!("../assets/demo/pup.glb"))?,
    };
    let (mut pup, upload) =
        animated_prop::AnimatedProp::new(asset).map_err(|error| match &model_path {
            Some(path) => format!("{}: {error}", path.display()),
            None => format!("built-in pup: {error}"),
        })?;
    let mut upload = Some(upload);
    let prop = match &prop_path {
        Some(path) => plusd_assets::load_glb(path)?,
        None => plusd_assets::decode_glb(include_bytes!("../assets/demo/log.glb"))?,
    };
    let (prop_nodes, _, prop_upload) = model_asset::split(prop);
    let prop_pose = plusd_animation::rest_pose(&prop_nodes).map_err(|error| match &prop_path {
        Some(path) => format!("{}: {error}", path.display()),
        None => format!("built-in log: {error}"),
    })?;
    let mut prop_upload = Some(prop_upload);
    let [log_x, log_z] = project.prop_position;
    let log_origin = [
        log_x,
        plusd_terrain::ground_at(seed, log_x, log_z).ok_or("prop is outside the valley")?,
        log_z,
    ];
    let [x, z] = layout.pup;
    let pup_origin = [
        x,
        plusd_terrain::ground_at(seed, x, z).ok_or("pup is outside the valley")?,
        z,
    ];
    let title = play.title(&project.name);
    let mut current_title = title.clone();

    let mut renderer = None;
    let mut last_presented_size = None;
    plusd_window::run(
        WindowConfig {
            title: &title,
            logical_size: project.window_size,
        },
        |window, event| {
            match event {
                Event::Ready => {
                    let mut gpu =
                        pollster::block_on(Renderer::new(window.clone(), options.backend))?;
                    eprintln!("Game PlusD GPU: {}", gpu.adapter_summary());
                    let mesh = plusd_terrain::generate(seed);
                    gpu.set_mesh(&mesh.vertices, &mesh.indices)?;
                    let pup_id = upload
                        .take()
                        .ok_or("model was already uploaded")?
                        .submit(|data| gpu.add_model(data))?;
                    let log_id = prop_upload
                        .take()
                        .ok_or("prop was already uploaded")?
                        .submit(|data| gpu.add_model(data))?;
                    gpu.set_model_pose(log_id, &prop_pose, log_origin)?;
                    eprintln!(
                        "Game PlusD terrain: seed {seed}, {} m, {} vertices, {} triangles",
                        plusd_terrain::WORLD_SIZE,
                        mesh.vertices.len(),
                        mesh.indices.len() / 3,
                    );
                    renderer = Some((gpu, pup_id));
                }
                Event::RedrawRequested => {
                    let size = window.drawable_size();
                    if size.contains(&0) {
                        play.clear_input();
                        pup.pause();
                        return Ok(());
                    }
                    play.tick();
                    let View {
                        eye,
                        right,
                        up,
                        forward,
                    } = play.view();
                    if let Some((gpu, pup_id)) = renderer.as_mut() {
                        gpu.set_model_pose(*pup_id, pup.advance(play.fed())?, pup_origin)?;
                        if let Some(format) =
                            gpu.draw(size, [eye, right, up, forward], play.food_markers(), || {
                                window.pre_present_notify()
                            })?
                            && last_presented_size != Some(size)
                        {
                            eprintln!("Game PlusD presented: {}x{} {format:?}", size[0], size[1]);
                            last_presented_size = Some(size);
                        }
                        window.request_redraw();
                    }
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    last_presented_size = None;
                    if window.drawable_size().contains(&0) {
                        play.clear_input();
                        pup.pause();
                    }
                }
                Event::FocusLost => play.clear_input(),
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } => {
                    play.key(key, pressed, repeat);
                    let next_title = play.title(&project.name);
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

struct Options {
    backend: Backend,
    seed: Option<u32>,
    project_path: Option<PathBuf>,
    model_path: Option<PathBuf>,
    prop_path: Option<PathBuf>,
}

fn options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        backend: Backend::Dx12,
        seed: None,
        project_path: None,
        model_path: None,
        prop_path: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match (argument.as_str(), args.next().as_deref()) {
            ("--backend", Some("dx12")) => options.backend = Backend::Dx12,
            ("--backend", Some("vulkan")) => options.backend = Backend::Vulkan,
            ("--seed", Some(value)) => {
                options.seed = Some(value.parse().map_err(|_| "seed must be a u32")?)
            }
            ("--project", Some(path)) => options.project_path = Some(PathBuf::from(path)),
            ("--model", Some(path)) => options.model_path = Some(PathBuf::from(path)),
            ("--prop", Some(path)) => options.prop_path = Some(PathBuf::from(path)),
            _ => {
                return Err(
                    "usage: sandbox [--project <directory>] [--backend dx12|vulkan] [--seed <u32>] [--model <glb>] [--prop <glb>]".into(),
                );
            }
        }
    }
    Ok(options)
}
