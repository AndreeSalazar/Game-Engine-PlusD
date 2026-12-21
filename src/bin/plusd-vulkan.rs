//! Aplicación de escena y presentación Vulkan nativa de Game Engine PlusD.
//!
//! Abre una ventana con `plusd-window`, crea el contexto Vulkan con swapchain y
//! presenta un color sólido o el triángulo GLSL con `--features vulkan-preview`.
//!
//!   cargo run --no-default-features --features vulkan-preview --bin plusd-vulkan
//!   cargo run --no-default-features --features vulkan-preview --bin plusd-vulkan -- --costa 'projects/Costa PlusD/Assets/Paseo.scene.json'
//!
//! `PLUSD_VK_FRAMES` cierra la demostración tras presentar ese número de
//! cuadros y sale con 0; sirve para la prueba automática del carril.
// PLUSD_VK_ENTRADA_FIJA blocks input for reproducible captures.

#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/coast/mod.rs"]
mod coast;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/gpu_batch/mod.rs"]
mod gpu_batch;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/xenofall/mod.rs"]
mod xenofall;
#[cfg(feature = "vulkan-preview")]
use plusd_host_port as host_port;

#[cfg(feature = "vulkan-preview")]
#[path = "../atlas/atlas_workers.rs"]
mod atlas_workers;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/nieves/mod.rs"]
mod nieves;
#[cfg(feature = "vulkan-preview")]
#[path = "../nieves_fixture.rs"]
mod nieves_fixture;
#[cfg(feature = "vulkan-preview")]
#[path = "../atlas/paged_terrain.rs"]
mod paged_terrain;

use std::{error::Error, process::ExitCode};

use plusd_vulkan::{Context, Present};
use plusd_window::{Event, Window, WindowConfig};
#[cfg(feature = "vulkan-preview")]
use {plusd_scene::View, plusd_vulkan::TerrainView, plusd_window::Key, std::time::Instant};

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
    present: Present<Window>,
    frames: u32,
    limit: u32,
    #[cfg(feature = "vulkan-preview")]
    _feed_wakeup: Option<std::sync::mpsc::Sender<()>>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.downcast_ref::<Done>().is_some() => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plusd-vulkan: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|flag| flag == "--xenofall")
    {
        let path = std::env::args_os()
            .nth(2)
            .unwrap_or_else(|| "projects/XENOFALL".into());
        return xenofall::run(std::path::Path::new(&path));
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--cook-fracture")
    {
        return nieves::cook_fracture(std::env::args_os().skip(2));
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|flag| flag == "--nieves")
    {
        return nieves::run(std::env::args_os().skip(2));
    }
    #[cfg(feature = "vulkan-preview")]
    let command_stream = std::env::args_os()
        .nth(1)
        .is_some_and(|flag| flag == "--flujo-lotes");
    #[cfg(feature = "vulkan-preview")]
    let mut command_pipe = None;
    #[cfg(feature = "vulkan-preview")]
    let mut pending = None;
    #[cfg(feature = "vulkan-preview")]
    let (mut valley, batch, image, mut feed) = {
        let mut args = std::env::args_os().skip(1);
        match args.next() {
            Some(flag) if flag == "--costa" => {
                let path = args.next().ok_or("--costa requiere un sector JSON")?;
                let mut view = Valley::new(0);
                view.coast = Some(coast::Coast::load(std::path::Path::new(&path))?);
                if let Some(c) = &view.coast
                    && c.world_walk
                {
                    view.xz = [c.actor_position[0], c.actor_position[2]];
                    view.orbit_distance = 4.0;
                    if c.facing_water {
                        view.yaw = std::f32::consts::PI;
                        view.actor_delta[3] = view.yaw;
                    }
                }
                view.pitch = 0.3;
                if std::env::var_os("PLUSD_VK_MOSTRAR_SONDAS").is_some() {
                    view.material_view = 11;
                } else if std::env::var_os("PLUSD_VK_MOSTRAR_REBOTE").is_some() {
                    view.material_view = 9;
                } else if std::env::var_os("PLUSD_VK_SIN_REBOTE").is_some() {
                    view.material_view = 10;
                } else if std::env::var_os("PLUSD_VK_MOSTRAR_NIEBLA").is_some() {
                    view.material_view = 8;
                } else if std::env::var_os("PLUSD_VK_MOSTRAR_REFLEJOS").is_some() {
                    view.material_view = 7;
                } else if std::env::var_os("PLUSD_VK_MOSTRAR_AO").is_some() {
                    view.material_view = 6;
                } else if std::env::var_os("PLUSD_PIEL_SIN_DIFUSION").is_some() {
                    view.material_view = 5;
                }
                (Some(view), None, None, None)
            }
            Some(flag) if flag == "--lote-gpu" || flag == "--esperar-lote-gpu" => {
                let path = args.next().ok_or("el lote GPU requiere un archivo JSON")?;
                if args.next().is_some() {
                    return Err("el lote GPU solo admite un archivo".into());
                }
                let path = std::path::Path::new(&path);
                let frame = if flag == "--esperar-lote-gpu" {
                    eprintln!("plusd-vulkan: esperando al productor del lote GPU");
                    gpu_batch::await_batch(path, std::time::Duration::from_secs(120))?
                } else {
                    gpu_batch::load(path)?
                };
                (None, Some(frame), None, None)
            }
            Some(flag) if flag == "--imagen-png" => {
                let path = args.next().ok_or("--imagen-png requiere una ruta")?;
                let scene = gpu_batch::read_png(std::path::Path::new(&path))?;
                let overlay = args
                    .next()
                    .map(|path| gpu_batch::read_png(std::path::Path::new(&path)))
                    .transpose()?;
                if args.next().is_some() {
                    return Err("--imagen-png admite una escena y una interfaz opcional".into());
                }
                (None, None, Some((scene, overlay)), None)
            }
            Some(flag) if flag == "--imagen-rgba" => {
                let scene = gpu_batch::read_plane(&mut args)?;
                let overlay = if args.len() == 0 {
                    None
                } else {
                    Some(gpu_batch::read_plane(&mut args)?)
                };
                if args.next().is_some() {
                    return Err("--imagen-rgba admite una escena y una interfaz opcional".into());
                }
                (None, None, Some((scene, overlay)), None)
            }
            Some(_) if command_stream => {
                if args.next().is_some() {
                    return Err("--flujo-lotes recibe JSON por la entrada estándar".into());
                }
                (None, None, None, None)
            }
            Some(flag) if flag == "--flujo-png" => {
                let directory = args.next().ok_or("--flujo-png requiere un directorio")?;
                if args.next().is_some() {
                    return Err("--flujo-png solo admite un directorio".into());
                }
                (
                    None,
                    None,
                    None,
                    Some(gpu_batch::PngFeed::open(directory.into())?),
                )
            }
            Some(seed) => (
                Some(Valley::new(
                    seed.to_str().ok_or("semilla inválida")?.parse()?,
                )),
                None,
                None,
                None,
            ),
            None => (None, None, None, None),
        }
    };
    #[cfg(feature = "vulkan-preview")]
    let cycle: Vec<coast::daylight::Daylight> = if std::env::var_os("PLUSD_CICLO_LUZ").is_some() {
        serde_json::from_str(include_str!(
            "../../projects/Costa PlusD/Assets/Ciclo-luz.json"
        ))?
    } else {
        Vec::new()
    };
    #[cfg(feature = "vulkan-preview")]
    let mut sample = std::env::var("PLUSD_CICLO_LUZ_INDICE")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|index| *index < cycle.len())
        .unwrap_or(7);
    #[cfg(feature = "vulkan-preview")]
    let mut tone_map = true;
    #[cfg(feature = "vulkan-preview")]
    let mut composition = true;
    let limit = std::env::var("PLUSD_VK_FRAMES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    #[cfg(feature = "vulkan-preview")]
    let replay = std::env::var_os("PLUSD_COMPARAR_PASEO").is_some();
    let logical_size = if std::env::var_os("PLUSD_REFERENCIA_2X").is_some() {
        [2560, 1440]
    } else {
        [1280, 720]
    };
    #[cfg(feature = "vulkan-preview")]
    let logical_size = if batch.is_some()
        && let Some(path) = std::env::var_os("PLUSD_PRESENTACION_JSON")
    {
        gpu_batch::presentation_size(std::path::Path::new(&path))?
    } else {
        logical_size
    };
    #[cfg(feature = "vulkan-preview")]
    let logical_size = image.as_ref().map_or(logical_size, |(scene, _)| scene.size);
    let mut state: Option<State> = None;
    plusd_window::run(
        WindowConfig {
            title: "Game PlusD · Vulkan",
            logical_size,
        },
        |window, event| {
            match event {
                Event::Ready => {
                    let mut options = plusd_vulkan::validation_from_env();
                    options.presentation = true;
                    let context = Context::new(options)?;
                    let adapter = context.summary();
                    #[allow(unused_mut)]
                    let mut present =
                        Present::new(context, window.clone(), window.drawable_size())?;
                    #[cfg(feature = "vulkan-preview")]
                    if let Some(valley) = &valley {
                        present.set_material_view(valley.material_view as u32);
                        if let Some(coast) = &valley.coast {
                            coast.upload(&mut present)?;
                        } else {
                            let mesh = plusd_terrain::generate(valley.seed);
                            let end =
                                mesh.chunks.last().ok_or("valle sin terreno")?.indices.end as usize;
                            present.set_terrain(&mesh.vertices, &mesh.indices[..end])?;
                            eprintln!(
                                "plusd-vulkan: terreno indexado · semilla {} · {} vértices · {} triángulos",
                                valley.seed,
                                mesh.vertices.len(),
                                end / 3
                            );
                        }
                        window.set_title(if valley.coast.as_ref().is_some_and(|c| c.world_walk) {
                            "PlusD · Leonida · WASD: caminar · Flechas: cámara · H: mantener pose · F6: comparar"
                        } else if valley
                            .coast
                            .as_ref()
                            .and_then(|c| c.camera_target)
                            .is_some()
                        {
                            "PlusD · Actor Vulkan · Flechas: orbitar · W/S: acercar o alejar"
                        } else {
                            "Game PlusD · Vulkan nativo · WASD: mover · ←/→: girar · ↑/↓: mirar"
                        });
                    }
                    #[cfg(feature = "vulkan-preview")]
                    if let Some(light) = cycle.get(sample) {
                        present.set_daylight(light.packed(tone_map, composition));
                        window.set_title(&light.title(tone_map, composition));
                        eprintln!("{}", light.title(tone_map, composition));
                    }
                    let [width, height] = present.extent();
                    eprintln!(
                        "plusd-vulkan: {} · {width}x{height} · {}",
                        adapter,
                        present.format_name()
                    );
                    #[cfg(feature = "vulkan-preview")]
                    if let Some((scene, overlay)) = &image {
                        present.set_external_planes(
                            scene.input(),
                            overlay.as_ref().map(gpu_batch::RgbaPlane::input),
                        )?;
                        window.set_title("PlusD · Imagen externa · Vulkan");
                    } else if batch.is_some() {
                        window.set_title("PlusD · Lote externo · Vulkan");
                        eprintln!("plusd-vulkan: lote externo v1 aceptado");
                    } else if command_stream {
                        window.set_title("PlusD · HOST PORT · Vulkan");
                        let wake = window.clone();
                        command_pipe = Some(host_port::command_pipe(move || wake.request_redraw()));
                    } else if valley.is_none() && feed.is_none() {
                        eprintln!("plusd-vulkan: pipeline GLSL/SPIR-V, triángulo de diagnóstico");
                    }
                    #[cfg(feature = "vulkan-preview")]
                    let feed_wakeup = if feed.is_some() {
                        window.set_title("PlusD · Esperando fotogramas · Vulkan");
                        let (stop, receiver) = std::sync::mpsc::channel::<()>();
                        let window = window.clone();
                        std::thread::spawn(move || {
                            while matches!(
                                receiver.recv_timeout(std::time::Duration::from_millis(80)),
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                            ) {
                                window.request_redraw();
                            }
                        });
                        Some(stop)
                    } else {
                        None
                    };
                    state = Some(State {
                        present,
                        frames: 0,
                        limit,
                        #[cfg(feature = "vulkan-preview")]
                        _feed_wakeup: feed_wakeup,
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
                    #[cfg(feature = "vulkan-preview")]
                    let drawn = if let Some(receiver) = &command_pipe {
                        if pending.is_none() {
                            match receiver.try_recv() {
                                Ok(frame) => pending = Some(frame?.legacy()?),
                                Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(()),
                                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                    return Err(Box::new(Done));
                                }
                            }
                        }
                        gpu_batch::present(pending.expect("HOST PORT frame"), &mut current.present)
                    } else if let Some(feed) = &mut feed {
                        let Some((number, plane)) = feed.next()? else {
                            return Ok(());
                        };
                        current
                            .present
                            .set_external_rgba(plane.size, plane.input().1)?;
                        let result = current.present.draw(COLOR);
                        if result.is_ok() {
                            feed.mark_presented(number);
                            window.set_title(&format!("PlusD · Fotograma {number} · Vulkan"));
                            eprintln!("plusd-vulkan: fotograma externo {number} presentado");
                        }
                        result
                    } else if let Some(frame) = batch {
                        gpu_batch::present(frame, &mut current.present)
                    } else if let Some(valley) = &mut valley {
                        let view = if replay {
                            valley.held[3] = current.frames < 72;
                            valley.held[4] = (24..92).contains(&current.frames);
                            valley.advance(1.0 / 60.0)
                        } else {
                            valley.view()
                        };
                        if let Some(c) = &mut valley.coast {
                            c.stream([view.basis[0][0], view.basis[0][2]], &mut current.present)?;
                        }
                        if valley.coast.as_ref().is_some_and(|c| c.world_walk) {
                            current.present.set_actor_locomotion(
                                valley.actor_delta,
                                valley.walk_time,
                                valley.walk_weight,
                                valley.idle_time,
                            );
                        }
                        current.present.draw_terrain([0.25, 0.43, 0.62, 1.0], view)
                    } else {
                        current.present.draw(COLOR)
                    };
                    #[cfg(not(feature = "vulkan-preview"))]
                    let drawn = current.present.draw(COLOR);
                    match drawn {
                        Ok(()) => current.frames = current.frames.saturating_add(1),
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            current.present.recreate()?;
                            window.request_redraw();
                            return Ok(());
                        }
                        Err(error) => return Err(error.into()),
                    }
                    #[cfg(feature = "vulkan-preview")]
                    if pending.take().is_some() {
                        println!("host-port-presented {}", current.frames);
                    }
                    if current.limit != 0 && current.frames >= current.limit {
                        let frames = current.frames;
                        state = None;
                        println!("plusd-vulkan: {frames} frames presentados");
                        return Err(Box::new(Done));
                    }
                    #[cfg(feature = "vulkan-preview")]
                    if feed.is_some() {
                        return Ok(());
                    }
                    window.request_redraw();
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    if let Some(current) = state.as_mut() {
                        let size = window.drawable_size();
                        current.present.resize(size)?;
                        let [width, height] = current.present.extent();
                        eprintln!(
                            "plusd-vulkan: ventana {}x{} · swapchain {width}x{height}",
                            size[0], size[1]
                        );
                    }
                }
                Event::CloseRequested => state = None,
                #[cfg(feature = "vulkan-preview")]
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } => {
                    if pressed
                        && !repeat
                        && !cycle.is_empty()
                        && matches!(key, Key::F7 | Key::F8 | Key::F9 | Key::F10)
                        && let Some(current) = state.as_mut()
                    {
                        sample = if matches!(key, Key::F10) {
                            composition = !composition;
                            sample
                        } else if matches!(key, Key::F9) {
                            tone_map = !tone_map;
                            sample
                        } else if matches!(key, Key::F7) {
                            (sample + 13) % cycle.len()
                        } else {
                            sample / 13 * 13 + (sample + 1) % 13
                        };
                        let light = &cycle[sample];
                        current
                            .present
                            .set_daylight(light.packed(tone_map, composition));
                        window.set_title(&light.title(tone_map, composition));
                        eprintln!("{}", light.title(tone_map, composition));
                    }
                    if let Some(valley) = &mut valley {
                        if matches!(key, Key::F6)
                            && pressed
                            && !repeat
                            && valley.coast.as_ref().is_some_and(|c| c.world_walk)
                            && let Some(current) = state.as_mut()
                        {
                            const VIEWS: [&str; 12] = [
                                "Compuesto",
                                "Color base",
                                "Normales",
                                "Luz difusa",
                                "Reflejo especular",
                                "Piel sin difusión",
                                "Oclusión ambiental",
                                "Confianza de reflejos",
                                "Transmitancia de niebla",
                                "Rebote indirecto",
                                "Compuesto sin rebote",
                                "Sondas de irradiancia",
                            ];
                            valley.material_view = (valley.material_view + 1) % VIEWS.len();
                            current
                                .present
                                .set_material_view(valley.material_view as u32);
                            let label = VIEWS[valley.material_view];
                            window.set_title(&format!(
                                "PlusD · {label} · F6: comparar · H: mantener pose"
                            ));
                            eprintln!("Vista de material: {label}");
                        }
                        valley.key(key, pressed);
                    }
                }
                #[cfg(feature = "vulkan-preview")]
                Event::FocusLost => {
                    if let Some(valley) = &mut valley {
                        valley.held.fill(false);
                        valley.hold_pose = false;
                        valley.velocity = [0.0; 2];
                        valley.tick = None;
                    }
                }
                _ => {}
            }
            Ok(())
        },
    )
}

#[cfg(feature = "vulkan-preview")]
struct Valley {
    coast: Option<coast::Coast>,
    seed: u32,
    xz: [f32; 2],
    yaw: f32,
    pitch: f32,
    orbit_distance: f32,
    actor_delta: [f32; 4],
    walk_weight: f32,
    idle_time: f32,
    hold_pose: bool,
    material_view: usize,
    velocity: [f32; 2],
    walk_time: f32,
    held: [bool; 8],
    tick: Option<Instant>,
}

#[cfg(feature = "vulkan-preview")]
impl Valley {
    fn new(seed: u32) -> Self {
        Self {
            coast: None,
            seed,
            xz: [0.0, 9.0],
            yaw: 0.0,
            pitch: 0.11,
            orbit_distance: 3.0,
            actor_delta: [0.0; 4],
            walk_weight: 0.0,
            idle_time: 0.0,
            hold_pose: false,
            material_view: 0,
            velocity: [0.0; 2],
            walk_time: 0.0,
            held: [false; 8],
            tick: None,
        }
    }

    fn key(&mut self, key: Key, pressed: bool) {
        if std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some() {
            return;
        }
        if matches!(key, Key::H) {
            self.hold_pose = pressed;
            return;
        }
        let index = match key {
            Key::A => 0,
            Key::D => 1,
            Key::S => 2,
            Key::W => 3,
            Key::Left => 4,
            Key::Right => 5,
            Key::Up => 6,
            Key::Down => 7,
            _ => return,
        };
        if index < 4
            && self.held[index]
            && !pressed
            && let Some(c) = &self.coast
            && c.world_walk
        {
            eprintln!(
                "Leonida · posición local [{:.2}, {:.2}, {:.2}] · marcha {:.2} s",
                self.xz[0],
                c.walk_height(self.xz),
                self.xz[1],
                self.walk_time
            );
        }
        self.held[index] = pressed;
    }

    fn view(&mut self) -> TerrainView {
        let now = Instant::now();
        let dt = self
            .tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.05));
        self.advance(dt)
    }

    fn advance(&mut self, dt: f32) -> TerrainView {
        let axis = |positive: usize, negative: usize| {
            f32::from(u8::from(self.held[positive])) - f32::from(u8::from(self.held[negative]))
        };
        self.yaw = (self.yaw + axis(4, 5) * dt * 1.6).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + axis(7, 6) * dt * 1.6).clamp(-1.52, 1.52);
        if let Some(c) = &self.coast
            && c.world_walk
        {
            let dt = if self.hold_pose { 0.0 } else { dt };
            self.idle_time += dt;
            let flat = View::from_eye([0.0; 3], self.yaw, 0.0);
            let (side, front) = (axis(1, 0), axis(3, 2));
            let norm = side.hypot(front).max(1.0);
            let dx = (flat.right[0] * side + flat.forward[0] * front) / norm;
            let dz = (flat.right[2] * side + flat.forward[2] * front) / norm;
            // Ease acceleration, braking and changes of direction in world space.
            let response = 1.0 - (-10.0 * dt).exp();
            for (speed, target) in self.velocity.iter_mut().zip([dx * 1.8, dz * 1.8]) {
                *speed += (target - *speed) * response;
                if target == 0.0 && speed.abs() < 0.01 {
                    *speed = 0.0;
                }
            }
            let previous = self.xz;
            self.xz[0] =
                (self.xz[0] + self.velocity[0] * dt).clamp(-c.half_extent(0), c.half_extent(0));
            self.xz[1] =
                (self.xz[1] + self.velocity[1] * dt).clamp(-c.half_extent(1), c.half_extent(1));
            if !c.can_step(previous, [self.xz[0], previous[1]]) {
                self.xz[0] = previous[0];
            }
            if !c.can_step([self.xz[0], previous[1]], self.xz) {
                self.xz[1] = previous[1];
            }
            let distance = (self.xz[0] - previous[0]).hypot(self.xz[1] - previous[1]);
            if dt > 0.0 {
                self.walk_weight = (distance / (1.8 * dt)).min(1.0);
            }
            if distance > 0.0 {
                self.walk_time += distance / 1.8;
                let heading = (-self.velocity[0]).atan2(-self.velocity[1]);
                let difference = heading - self.actor_delta[3];
                let shortest = difference.sin().atan2(difference.cos());
                self.actor_delta[3] += shortest * (1.0 - (-12.0 * dt).exp());
            }
            let y = c.walk_height(self.xz);
            self.actor_delta[..3].copy_from_slice(&[
                self.xz[0] - c.actor_position[0],
                y - c.actor_position[1],
                self.xz[1] - c.actor_position[2],
            ]);
            let target = [self.xz[0], y + 1.15, self.xz[1]];
            let mut view = View::from_eye([0.0; 3], self.yaw, self.pitch);
            view.eye = core::array::from_fn(|i| target[i] - view.forward[i] * self.orbit_distance);
            for i in 1..=16 {
                let k = i as f32 / 16.0;
                let probe: [f32; 3] =
                    core::array::from_fn(|j| target[j] + k * (view.eye[j] - target[j]));
                if c.occupied([probe[0], probe[2]], 0.08) {
                    view.eye = core::array::from_fn(|j| {
                        target[j] + (k - 0.0625) * (view.eye[j] - target[j])
                    });
                    break;
                }
            }
            view.eye[1] = view.eye[1].max(c.walk_height([view.eye[0], view.eye[2]]) + 0.3);
            return TerrainView {
                basis: [view.eye, view.right, view.up, view.forward],
                focal: 1.73,
                near: 0.08,
                far: 3000.0,
            };
        }
        if let Some(target) = self.coast.as_ref().and_then(|c| c.camera_target) {
            self.orbit_distance = (self.orbit_distance - axis(3, 2) * dt * 2.0).clamp(0.45, 12.0);
            let mut view = View::from_eye([0.0; 3], self.yaw, self.pitch);
            view.eye = core::array::from_fn(|i| target[i] - view.forward[i] * self.orbit_distance);
            return TerrainView {
                basis: [view.eye, view.right, view.up, view.forward],
                focal: 1.73,
                near: 0.05,
                far: 750.0,
            };
        }
        let plan = View::from_eye([0.0; 3], self.yaw, 0.0);
        let (side, front) = (axis(1, 0), axis(3, 2));
        let speed = dt * 6.0 / side.hypot(front).max(1.0);

        for (axis, component) in [0, 2].into_iter().enumerate() {
            let limit = self
                .coast
                .as_ref()
                .map_or(plusd_terrain::WORLD_SIZE as f32 * 0.5 - 1.0, |c| {
                    c.half_extent(axis)
                });
            self.xz[axis] = (self.xz[axis]
                + speed * (plan.right[component] * side + plan.forward[component] * front))
                .clamp(-limit, limit);
        }
        let [x, z] = self.xz;
        let y = self.coast.as_ref().map_or_else(
            || plusd_terrain::ground_at(self.seed, x, z).unwrap_or(0.0),
            |c| c.eye_height(self.xz),
        ) + 1.75;
        let View {
            eye,
            right,
            up,
            forward,
        } = View::from_eye([x, y, z], self.yaw, self.pitch);
        TerrainView {
            basis: [eye, right, up, forward],
            focal: 1.73,
            near: 0.10,
            far: 750.0,
        }
    }
}

#[cfg(all(test, feature = "vulkan-preview"))]
#[test]
fn coastal_walk_reaches_the_pier_and_stops_at_the_drop() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("projects/Costa PlusD/Assets/Paseo.scene.json");
    let coast = coast::Coast::load(&file).unwrap();
    assert!(coast.occupied([-17.0, -50.0], 0.18)); // Mirador
    let mut v = Valley::new(0);
    v.xz = [coast.actor_position[0], coast.actor_position[2]];
    v.yaw = std::f32::consts::PI;
    v.coast = Some(coast);
    v.key(Key::W, true);
    for _ in 0..1800 {
        v.tick = Some(Instant::now() - std::time::Duration::from_secs_f32(1.0 / 60.0));
        v.view();
    }
    assert!((-10.0..-9.63).contains(&v.xz[1]), "pier end at {:?}", v.xz);
    assert!((v.coast.as_ref().unwrap().walk_height(v.xz) - 11.01).abs() < 0.001);
    assert_eq!(v.walk_weight, 0.0);
}
