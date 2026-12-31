//! Aplicación de escena y presentación Vulkan nativa de Game Engine PlusD.
//!
//! Abre una ventana con `plusd-window`, crea el contexto Vulkan con swapchain y
//! entrega la escena a la sesión, al visor o a la ruta de diagnóstico elegida.
//!
//!   cargo run --no-default-features --features vulkan-preview --bin plusd-vulkan
//!   cargo run --no-default-features --features vulkan-preview --bin plusd-vulkan -- --costa 'projects/Costa PlusD/Assets/Paseo.scene.json'
//!
//! `PLUSD_VK_FRAMES` cierra la demostración tras presentar ese número de
//! cuadros y sale con 0; sirve para la prueba automática del carril.
// PLUSD_VK_ENTRADA_FIJA blocks input for reproducible captures.

#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/cine_temporal_qa.rs"]
mod cine_temporal_qa;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/coast/mod.rs"]
mod coast;
#[path = "../vulkan/frame_pacing.rs"]
mod frame_pacing;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/gpu_batch/mod.rs"]
mod gpu_batch;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/load_audit.rs"]
mod load_audit;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/lv_lifecycle_qa.rs"]
mod lv_lifecycle_qa;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/lvc_field_qa.rs"]
mod lvc_field_qa;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/lvc_kilo_qa.rs"]
mod lvc_kilo_qa;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/master_telemetry.rs"]
mod master_telemetry;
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
#[cfg(feature = "vulkan-preview")]
#[path = "../scene_service.rs"]
mod scene_service;

#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/rvs_capture_exam.rs"]
mod rvs_capture_exam;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/rvs_exam.rs"]
mod rvs_exam;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/rvs_resident_exam.rs"]
mod rvs_resident_exam;

use std::{
    error::Error,
    process::ExitCode,
    time::{Duration, Instant},
};

use plusd_vulkan::{Context, Present};
use plusd_window::{Event, Window, WindowConfig};
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/night_vision.rs"]
mod night_vision;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/project.rs"]
mod project;
#[cfg(feature = "vulkan-preview")]
#[path = "../vulkan/session.rs"]
mod session;
#[cfg(feature = "vulkan-preview")]
use {plusd_window::Key, session::Session};

#[cfg(feature = "vulkan-preview")]
fn shadow_stage(stage: &str) -> Result<u32, Box<dyn Error>> {
    match stage {
        "directional" => Ok(13),
        "ambient" => Ok(6),
        "no-ambient" => Ok(14),
        "local-direct" => Ok(15),
        "precompose" => Ok(16),
        "local-shadow" => Ok(17),
        "cascades" => Ok(25),
        "volume" => Ok(26),
        "reflections" => Ok(27),
        "history" => Ok(28),
        "reflections-atlas" => Ok(47),
        "reflections-atlas-mask" => Ok(48),
        "bounce" => Ok(9),
        "ray-hit" => Ok(29),
        "cine-path-signal" => Ok(32),
        "cine-path-normal" => Ok(33),
        "cine-path-depth" => Ok(34),
        "cine-path-diffuse" => Ok(35),
        "rvs-direct" => Ok(36),
        "rvs-face" => Ok(37),
        "rvs-normal" => Ok(38),
        "rvs-depth" => Ok(39),
        "rvs-direct-r18" => Ok(40),
        "rvs-direct-g18" => Ok(41),
        "rvs-direct-b18" => Ok(42),
        "rvs-live-native" => Ok(43),
        "rvs-live-selective" => Ok(44),
        "rvs-live-mask" => Ok(45),
        "rvs-live-identity" => Ok(46),
        "rvs-live-raster" => Ok(0),
        _ => Err(format!("unknown shadow diagnostic stage: {stage}").into()),
    }
}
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
    next_frame: Option<Instant>,
    first_frame: Option<Instant>,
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
    let mut load_audit = load_audit::Audit::new(Instant::now());
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--rvs-resident-exam")
    {
        let mut args = std::env::args_os().skip(2);
        let packet = args.next().ok_or("RVS packet missing")?;
        let fixture = args.next().ok_or("RVS fixture missing")?;
        let (tiled, stress_count, compacted) = match args.next() {
            None => (false, 0, false),
            Some(v) if v == "tile" => (true, 0, false),
            Some(v) if v == "tile4" => (true, 4, false),
            Some(v) if v == "tile8" => (true, 8, false),
            Some(v) if v == "compact" => (true, 0, true),
            Some(v) if v == "compact8" => (true, 8, true),
            _ => return Err("RVS optional tile mode".into()),
        };
        if args.next().is_some() {
            return Err("RVS extra args".into());
        }
        println!(
            "{}",
            rvs_resident_exam::run(
                std::path::Path::new(&packet),
                std::path::Path::new(&fixture),
                tiled,
                stress_count,
                compacted
            )?
        );
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--rvs-face-exam")
    {
        let mut args = std::env::args().skip(2);
        let w = args.next().ok_or("RVS width missing")?.parse()?;
        let h = args.next().ok_or("RVS height missing")?.parse()?;
        let path = args.next().ok_or("RVS capture missing")?;
        if args.next().is_some() {
            return Err("RVS unexpected args".into());
        }
        println!(
            "{}",
            rvs_capture_exam::run_face(w, h, std::path::Path::new(&path))?
        );
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--rvs-capture-exam")
    {
        let mut args = std::env::args().skip(2);
        let w = args.next().ok_or("RVS width missing")?.parse()?;
        let h = args.next().ok_or("RVS height missing")?.parse()?;
        let path = args.next().ok_or("RVS capture missing")?;
        if args.next().is_some() {
            return Err("RVS unexpected args".into());
        }
        println!(
            "{}",
            rvs_capture_exam::run(w, h, std::path::Path::new(&path))?
        );
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--rvs-gpu-exam")
    {
        println!("{}", rvs_exam::run_gpu()?);
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--rvs-exam")
    {
        println!("{}", rvs_exam::run()?);
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--plan-assets" || s == "--plan-asset-costs" || s == "--validate-lvc")
    {
        let path = std::env::args_os()
            .nth(2)
            .ok_or("falta carpeta del proyecto")?;
        println!(
            "{}",
            if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--validate-lvc"))
            {
                project::asset_plan::verify_lvc(std::path::Path::new(&path))?
            } else if std::env::args_os().nth(1).as_deref()
                == Some(std::ffi::OsStr::new("--plan-asset-costs"))
            {
                project::asset_plan::report_costs(std::path::Path::new(&path))?
            } else {
                project::asset_plan::report(std::path::Path::new(&path))?
            }
        );
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--inspect-project")
    {
        let mut args = std::env::args_os().skip(2);
        let path = args.next().ok_or("falta la carpeta del proyecto")?;
        let graphics = project::graphics::Settings::parse(args)?;
        let report = project::Project::inspect(std::path::Path::new(&path), graphics)?;
        println!("{report}");
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--inspect-infected")
    {
        let mut args = std::env::args_os().skip(2);
        let directory = args
            .next()
            .ok_or("inspect-infected requiere directorio y pares ASH1 VZR1")?;
        let report = coast::Coast::inspect_infected(std::path::Path::new(&directory), args)?;
        println!("{report}");
        return Ok(());
    }
    #[cfg(feature = "vulkan-preview")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--visor-glb")
    {
        return nieves::view_glb(std::env::args_os().skip(2));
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
    let (mut session, batch, image, mut feed) = {
        let mut args = std::env::args_os().skip(1);
        match args.next() {
            Some(flag) if flag == "--project" || flag == "--costa" => {
                let path = args
                    .next()
                    .ok_or("falta la carpeta de proyecto o el sector JSON")?;
                let path = std::path::Path::new(&path);
                let scene = if flag == "--project" {
                    Session::project(path, project::graphics::Settings::parse(args)?)?
                } else {
                    if args.next().is_some() {
                        return Err("se esperaba una sola ruta".into());
                    }
                    Session::sector(path)?
                };
                (Some(scene), None, None, None)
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
                Some(Session::new(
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
    let project = session.as_ref().and_then(Session::settings);
    #[cfg(feature = "vulkan-preview")]
    load_audit.mark("project_session_loaded");
    #[cfg(feature = "vulkan-preview")]
    let cycle: Vec<coast::daylight::Daylight> =
        if project.is_none() && std::env::var_os("PLUSD_CICLO_LUZ").is_some() {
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
    let mut pacing = frame_pacing::Probe::from_env(limit)?;
    #[cfg(feature = "vulkan-preview")]
    let capture = std::env::var_os("PLUSD_VK_CAPTURA_PNG").map(std::path::PathBuf::from);
    #[cfg(feature = "vulkan-preview")]
    let sequence = std::env::var_os("PLUSD_VK_SECUENCIA").map(std::path::PathBuf::from);
    #[cfg(feature = "vulkan-preview")]
    let replay = if project.is_some() {
        limit > 0 && std::env::var_os("PLUSD_VK_ENCUENTRO").is_some()
    } else {
        std::env::var_os("PLUSD_COMPARAR_PASEO").is_some()
    };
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
    #[cfg(feature = "vulkan-preview")]
    let logical_size = project.map_or(logical_size, |p| p.window_size);
    let title = "Game PlusD · Vulkan";
    #[cfg(feature = "vulkan-preview")]
    let title = project.map_or(title, |p| p.name.as_str()).to_owned();
    #[cfg(feature = "vulkan-preview")]
    let mut lv_lifecycle = lv_lifecycle_qa::Lifecycle::from_env(&title, limit)?;
    #[cfg(feature = "vulkan-preview")]
    let lvc_qa = if std::env::var("PLUSD_LVC_QA").as_deref() == Ok("1") {
        if !matches!(
            title.as_str(),
            "QA-LVC-V3" | "QA-LVC-Multi" | "QA-LVC-Field" | "QA-LVC-Kilo"
        ) || limit
            != match title.as_str() {
                "QA-LVC-Field" => lvc_field_qa::frame_limit(limit),
                "QA-LVC-Kilo" => 320,
                _ => 240,
            }
            || std::env::var("PLUSD_LVC").as_deref() != Ok("1")
            || std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_none()
        {
            return Err("invalid LVC hardware QA invocation".into());
        }
        Some(std::path::PathBuf::from(
            std::env::var_os("PLUSD_LVC_QA_OUTPUT").ok_or("missing LVC QA output")?,
        ))
    } else {
        None
    };
    #[cfg(feature = "vulkan-preview")]
    let cine_temporal = cine_temporal_qa::TemporalQa::from_env(&title, limit)?;
    #[cfg(feature = "vulkan-preview")]
    let configured_fps = project.map_or(0, |p| p.max_fps);
    #[cfg(not(feature = "vulkan-preview"))]
    let configured_fps = 0;
    let max_fps = match std::env::var("PLUSD_MAX_FPS") {
        Ok(value) => value.parse::<u16>()?,
        Err(std::env::VarError::NotPresent) => configured_fps,
        Err(error) => return Err(error.into()),
    };
    if max_fps != 0 && !(15..=240).contains(&max_fps) {
        return Err("PLUSD_MAX_FPS debe ser 0 o 15..=240".into());
    }
    frame_pacing::validate_uncapped(max_fps, limit, pacing.is_some())?;
    #[cfg(feature = "vulkan-preview")]
    let mut master_probe = if std::env::var("PLUSD_MASTER_TELEMETRY").as_deref() == Ok("1") {
        if std::env::var("PLUSD_UNCAPPED_EXAM").as_deref() != Ok("profile")
            || session.is_none()
            || capture.is_some()
            || sequence.is_some()
            || limit < 241
        {
            return Err("MASTER telemetry requires terrain session, uncapped profile, >=241 frames and no captures".into());
        }
        let hz = std::env::var("PLUSD_MASTER_TARGET_HZ")
            .ok()
            .map(|s| s.parse::<u16>())
            .transpose()?
            .unwrap_or(60);
        let p = master_telemetry::HostProbe::new(hz).ok_or("MASTER target must be 30..240 Hz")?;
        eprintln!(
            "PlusD MASTER telemetry observation-only target_hz={hz} deadline_us={} (CPU preparation excluding fence; GPU passes; no cause inferred)",
            p.deadline_us()
        );
        Some(p)
    } else {
        None
    };
    let frame_period = (max_fps != 0).then(|| Duration::from_secs_f64(1.0 / f64::from(max_fps)));
    let phase_locked = std::env::var("PLUSD_PHASE_PACING").as_deref() == Ok("1");
    if phase_locked && frame_period.is_some() {
        eprintln!("PlusD phase-locked pacing candidate active");
    }
    eprintln!("PlusD: max_fps={max_fps} (0 = sin limite del motor)");
    let mut state: Option<State> = None;
    use plusd_window::WindowMode;
    #[cfg(not(feature = "vulkan-preview"))]
    let borderless = false;
    #[cfg(feature = "vulkan-preview")]
    let borderless = project.is_some() && std::env::var_os("PLUSD_BORDERLESS").is_some();
    let mode = if pacing.is_some() {
        WindowMode::Capture
    } else if borderless {
        WindowMode::Borderless
    } else {
        WindowMode::Resizable
    };
    plusd_window::run_with_mode(
        WindowConfig {
            title: title.as_ref(),
            logical_size,
        },
        mode,
        |window, event| {
            match event {
                Event::Ready => {
                    #[cfg(feature = "vulkan-preview")]
                    if let Some(p) = &mut master_probe {
                        p.reset();
                    }
                    #[cfg(feature = "vulkan-preview")]
                    load_audit.mark("window_ready");
                    let mut options = plusd_vulkan::validation_from_env();
                    options.presentation = true;
                    let context = Context::new(options)?;
                    #[cfg(feature = "vulkan-preview")]
                    load_audit.mark("vulkan_context_ready");
                    let adapter = context.summary();
                    #[allow(unused_mut)]
                    let mut present =
                        Present::new(context, window.clone(), window.drawable_size())?;
                    #[cfg(feature = "vulkan-preview")]
                    load_audit.mark("present_resources_ready");
                    #[cfg(feature = "vulkan-preview")]
                    if let Some(session) = &session {
                        session.upload(&mut present, window)?;
                    }
                    #[cfg(feature = "vulkan-preview")]
                    load_audit.mark("scene_upload_returned");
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
                    } else if session.is_none() && feed.is_none() {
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
                        next_frame: None,
                        first_frame: None,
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
                        #[cfg(feature = "vulkan-preview")]
                        if let Some(p) = &mut master_probe {
                            p.reset();
                        }
                        current.next_frame = None;
                        return Ok(());
                    }
                    let frame_start = Instant::now();
                    if let Some(deadline) = current.next_frame
                        && frame_start < deadline
                    {
                        window.request_redraw_at(deadline);
                        return Ok(());
                    }
                    current.next_frame = frame_period.map(|period| {
                        frame_pacing::next_deadline(
                            frame_start,
                            current.next_frame,
                            period,
                            phase_locked,
                        )
                    });
                    current.first_frame.get_or_insert(frame_start);
                    if let Some(probe) = &mut pacing {
                        probe.begin(frame_start);
                        current.present.take_frame_fence_wait();
                    }
                    #[cfg(feature = "vulkan-preview")]
                    let mut master_prepare = None;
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
                    } else if let Some(session) = &mut session {
                        let before = if load_audit.enabled() {
                            session.audit_position()
                        } else {
                            None
                        };
                        let mut view = session.prepare_frame(
                            &mut current.present,
                            window,
                            replay.then_some(current.frames),
                            lv_lifecycle.is_some() || cine_temporal.is_some(),
                        )?;
                        if load_audit.enabled() {
                            load_audit.prepared(
                                current.frames,
                                before,
                                session.audit_position(),
                                replay,
                            );
                        }
                        let lifecycle_capture = if let Some(qa) = &mut lv_lifecycle {
                            qa.prepare(&mut current.present, current.frames, &mut view)?
                        } else if let Some(out) = &lvc_qa
                            && title == "QA-LVC-Kilo"
                        {
                            lvc_kilo_qa::prepare(
                                &mut current.present,
                                current.frames,
                                &mut view,
                                out,
                            )?
                        } else if let Some(out) = &lvc_qa
                            && title == "QA-LVC-Field"
                        {
                            lvc_field_qa::prepare(&current.present, current.frames, &mut view, out)?
                        } else if let Some(out) = &lvc_qa
                            && title == "QA-LVC-Multi"
                        {
                            let turn = current.frames >= 120;
                            let sign = if turn { -1. } else { 1. };
                            view.basis =
                                [[0., 1., 0.], [sign, 0., 0.], [0., 1., 0.], [0., 0., -sign]];
                            view.focal = 1.;
                            view.near = 0.03;
                            view.far = 2000.;
                            let mut counts = [0usize; 3];
                            for (id, n) in counts.iter_mut().enumerate() {
                                *n = current
                                    .present
                                    .world_layer_indices(id)
                                    .ok_or("LVC multi missing base")?;
                                if ![96, 384, 1536].contains(n) {
                                    return Err("LVC multi invalid representation".into());
                                }
                            }
                            if current.frames == 119 || current.frames == 239 {
                                eprintln!(
                                    "LVC_MULTI_QA frame={} indices={} {} {}",
                                    current.frames, counts[0], counts[1], counts[2]
                                );
                                Some(out.join(format!("multi-{:03}.png", current.frames)))
                            } else {
                                None
                            }
                        } else if let Some(out) = &lvc_qa {
                            let phase = current.frames / 60;
                            let depths = [1000., 120., 20., 1000.];
                            let depth = if phase > 0
                                && std::env::var_os("PLUSD_LVC_QA_GRADUAL").is_some()
                            {
                                let t = ((current.frames % 60) as f32 / 25.).min(1.);
                                depths[phase as usize - 1] * (1. - t) + depths[phase as usize] * t
                            } else {
                                depths[phase as usize]
                            };
                            view.basis =
                                [[0., 15., depth], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]];
                            view.focal = 1.;
                            view.near = 0.03;
                            view.far = 2000.;
                            let n = current
                                .present
                                .world_layer_indices(0)
                                .ok_or("LVC missing representation")?;
                            if ![96, 384, 1536].contains(&n) {
                                return Err("LVC unknown representation".into());
                            }
                            if current.frames % 60 == 59 {
                                eprintln!("LVC_QA frame={} indices={n}", current.frames);
                                Some(out.join(format!("frame-{:03}.png", current.frames)))
                            } else if let Some((q, old, new)) = current.present.world_lvc_pair(0) {
                                eprintln!(
                                    "LVC_QA_BLEND frame={} q={q} old={old} new={new}",
                                    current.frames
                                );
                                Some(out.join(format!("blend-{:03}-{q:02}.png", current.frames)))
                            } else {
                                None
                            }
                        } else if let Some(qa) = &cine_temporal {
                            qa.prepare(&mut current.present, current.frames, &mut view)?
                        } else {
                            None
                        };
                        if let Some(probe) = &mut pacing {
                            let waited = current.present.take_frame_fence_wait();
                            if master_probe.is_some() {
                                master_prepare = Some(frame_start.elapsed().saturating_sub(waited));
                            }
                            probe.prepared(waited);
                        }
                        let color = [0.25, 0.43, 0.62, 1.0];
                        let key = sequence
                            .as_ref()
                            .filter(|_| replay && limit <= 900 && current.frames.is_multiple_of(4))
                            .map(|dir| dir.join(format!("toma-{:04}.png", current.frames / 4)));
                        if let Some(path) =
                            lifecycle_capture.as_ref().or(key.as_ref()).or_else(|| {
                                capture
                                    .as_ref()
                                    .filter(|_| current.frames == limit.saturating_sub(1))
                            })
                        {
                            let [w, h] = current.present.extent();
                            match current.present.capture_terrain_rgba(color, view) {
                                Ok(mut pixels) => {
                                    for pixel in pixels.as_chunks_mut::<4>().0 {
                                        pixel[3] = 255;
                                    }
                                    image::save_buffer_with_format(
                                        path,
                                        &pixels,
                                        w,
                                        h,
                                        image::ColorType::Rgba8,
                                        image::ImageFormat::Png,
                                    )?;
                                    eprintln!("PlusD · captura {w}x{h} · {}", path.display());
                                    Ok(())
                                }
                                Err(e) => Err(e),
                            }
                        } else {
                            current.present.draw_terrain(color, view)
                        }
                    } else {
                        current.present.draw(COLOR)
                    };
                    #[cfg(not(feature = "vulkan-preview"))]
                    let drawn = current.present.draw(COLOR);
                    match drawn {
                        Ok(()) => {
                            #[cfg(feature = "vulkan-preview")]
                            if let Some(qa) = &lv_lifecycle {
                                qa.report(&current.present, current.frames)?;
                            }
                            #[cfg(feature = "vulkan-preview")]
                            load_audit.presented(current.frames);
                            #[cfg(feature = "vulkan-preview")]
                            if let Some(p) = &mut master_probe {
                                let previous_gpu =
                                    current.present.take_gpu_detailed_timing_sample();
                                if let Some(summary) = p.presented(
                                    current.frames,
                                    frame_start,
                                    master_prepare,
                                    previous_gpu,
                                ) {
                                    eprintln!("PlusD MASTER window {summary:?}");
                                }
                            }
                            current.frames = current.frames.saturating_add(1);
                        }
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            #[cfg(feature = "vulkan-preview")]
                            if let Some(p) = &mut master_probe {
                                p.reset();
                                current.present.take_gpu_detailed_timing_sample();
                            }
                            #[cfg(feature = "vulkan-preview")]
                            load_audit.failed_frame();
                            current.present.recreate()?;
                            window.request_redraw();
                            return Ok(());
                        }
                        Err(error) => return Err(error.into()),
                    }
                    if let Some(probe) = &mut pacing {
                        probe.drawn(current.present.take_frame_fence_wait());
                    }
                    #[cfg(feature = "vulkan-preview")]
                    if pending.take().is_some() {
                        println!("host-port-presented {}", current.frames);
                    }
                    if current.limit != 0 && current.frames >= current.limit {
                        #[cfg(feature = "vulkan-preview")]
                        if std::env::var_os("PLUSD_VECTOR_GPU_READBACK").is_some() {
                            current.present.report_vector_gpu()?;
                        }
                        let frames = current.frames;
                        if let Some(probe) = &mut pacing {
                            probe.report();
                        }
                        if let Some(first) = current.first_frame {
                            let seconds = first.elapsed().as_secs_f64();
                            if seconds > 0.0 {
                                println!(
                                    "PlusD: wall_seconds={seconds:.3} frames_per_second={:.2}",
                                    f64::from(frames) / seconds
                                );
                            }
                        }
                        state = None;
                        println!("plusd-vulkan: {frames} frames presentados");
                        return Err(Box::new(Done));
                    }
                    #[cfg(feature = "vulkan-preview")]
                    if feed.is_some() {
                        return Ok(());
                    }
                    if let Some(deadline) = current.next_frame {
                        window.request_redraw_at(deadline);
                    } else {
                        window.request_redraw();
                    }
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    #[cfg(feature = "vulkan-preview")]
                    if let Some(p) = &mut master_probe {
                        p.reset();
                    }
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
                Event::PrimaryClick if !replay => {
                    if let Some(scene) = &mut session {
                        scene.click();
                    }
                }
                #[cfg(feature = "vulkan-preview")]
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } if !replay => {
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
                    if let Some(session) = &mut session {
                        session.input(
                            key,
                            pressed,
                            repeat,
                            window,
                            state.as_mut().map(|s| &mut s.present),
                        );
                    }
                }
                #[cfg(feature = "vulkan-preview")]
                Event::FocusLost if !replay => {
                    if let Some(session) = &mut session {
                        session.focus_lost();
                    }
                }
                _ => {}
            }
            Ok(())
        },
    )
}
