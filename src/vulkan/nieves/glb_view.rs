//! Native GLB inspection. Shares the production prop raster and actor skinning paths.
use super::{
    mesh_build::flatten,
    props_pbr,
    scene::{AnyError, Mesh},
};
use plusd_assets::load_glb;
use plusd_scene::View;
use plusd_vulkan::{Context, Present, TerrainView};
use plusd_window::{Event, Key, Window, WindowConfig};
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

mod profile;
mod rig;
#[cfg(test)]
mod rig_fixture;

const SIZE: [u32; 2] = [1280, 720];
const COLOR: [f32; 4] = [0.026, 0.040, 0.067, 1.0];

struct Options {
    model: PathBuf,
    clip: Option<String>,
    capture: Option<PathBuf>,
    cycle: bool,
    ssr: bool,
    rig_shadow: bool,
    software_rt: bool,
    rt_profile_active: bool,
    profile: Option<profile::Options>,
}

impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self, AnyError> {
        let model = PathBuf::from(args.next().ok_or("--visor-glb requiere un archivo .glb")?);
        if !model
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
        {
            return Err("--visor-glb requiere extensión .glb".into());
        }
        let mut cycle = false;
        let mut ssr = false;
        let mut rig_shadow = false;
        let mut software_rt = false;
        let mut rt_profile_active = false;
        let mut profile = None;
        let mut flag = args.next();
        let clip = if flag.as_deref().is_some_and(|f| f == "--clip") {
            let name = args
                .next()
                .and_then(|v| v.into_string().ok())
                .filter(|n| !n.trim().is_empty())
                .ok_or("--clip requiere un nombre exacto")?;
            flag = args.next();
            Some(name)
        } else {
            None
        };
        let capture = match flag {
            Some(flag)
                if flag == "--perfil" || flag == "--perfil-rt" || flag == "--perfil-raster-rt" =>
            {
                software_rt = flag != "--perfil";
                rt_profile_active = flag == "--perfil-rt";
                let frames = args
                    .next()
                    .and_then(|v| v.to_str()?.parse::<u32>().ok())
                    .filter(|n| (60..=120_000).contains(n))
                    .ok_or("--perfil requiere 60..=120000 cuadros")?;
                let output = PathBuf::from(
                    args.next()
                        .ok_or("--perfil requiere un nuevo informe JSON")?,
                );
                let limit_fps = match args.next() {
                    None => None,
                    Some(flag) if flag == "--fps" => Some(
                        args.next()
                            .and_then(|v| v.to_str()?.parse::<u32>().ok())
                            .filter(|n| (15..=240).contains(n))
                            .ok_or("--fps requiere 15..=240")?,
                    ),
                    _ => return Err("Opción de perfil GLB desconocida".into()),
                };
                profile = Some(profile::Options {
                    frames,
                    output,
                    limit_fps,
                });
                None
            }
            None => None,
            Some(flag) if flag == "--software-rt" => {
                software_rt = true;
                None
            }
            Some(flag) if flag == "--ciclo-ventana" => {
                cycle = true;
                None
            }
            Some(flag)
                if flag == "--capturas"
                    || flag == "--capturas-ssr"
                    || flag == "--capturas-sombra-rig"
                    || flag == "--capturas-rt" =>
            {
                ssr = flag == "--capturas-ssr";
                rig_shadow = flag == "--capturas-sombra-rig";
                software_rt = flag == "--capturas-rt";
                Some(PathBuf::from(
                    args.next()
                        .ok_or("Capturas requieren un directorio nuevo")?,
                ))
            }
            _ => {
                return Err("Uso: --visor-glb <modelo.glb> [--clip <nombre>] [--capturas <directorio-nuevo> | --capturas-ssr <directorio-nuevo> | --capturas-sombra-rig <directorio-nuevo> | --software-rt | --capturas-rt <directorio-nuevo> | --ciclo-ventana | --perfil | --perfil-rt | --perfil-raster-rt <cuadros> <informe.json> [--fps <límite>]]".into());
            }
        };
        if args.next().is_some() {
            return Err("Argumentos adicionales del visor GLB".into());
        }
        Ok(Self {
            model,
            clip,
            capture,
            cycle,
            ssr,
            rig_shadow,
            software_rt,
            rt_profile_active,
            profile,
        })
    }
}

struct Bounds {
    center: [f32; 3],
    radius: f32,
    bottom: f32,
}

impl Bounds {
    fn from_vertices(vertices: &[[f32; 10]]) -> Result<Self, AnyError> {
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for v in vertices {
            for i in 0..3 {
                if !v[i].is_finite() || v[i].abs() > 1e5 {
                    return Err("Posición GLB inválida o fuera de la escala del visor".into());
                }
                low[i] = low[i].min(v[i]);
                high[i] = high[i].max(v[i]);
            }
        }
        let center = std::array::from_fn(|i| (low[i] + high[i]) * 0.5);
        let radius = (high[0] - low[0])
            .hypot(high[1] - low[1])
            .hypot(high[2] - low[2])
            * 0.5;
        if !(0.0001..=500.0).contains(&radius) {
            return Err("GLB sin volumen visible o escala GLB fuera de rango".into());
        }
        Ok(Self {
            center,
            radius,
            bottom: low[1],
        })
    }

    fn view(&self, close: bool, yaw: f32, extent: [u32; 2]) -> TerrainView {
        self.view_with_pitch(close, yaw, if close { 0.04 } else { 0.12 }, extent)
    }

    fn view_with_pitch(&self, close: bool, yaw: f32, pitch: f32, extent: [u32; 2]) -> TerrainView {
        let focal = 1.64;
        let aspect = (extent[0] as f32 / (extent[1].max(1) as f32)).clamp(0.05, 1.0);
        let mut camera = View::from_eye([0.0; 3], yaw, pitch);
        let fit = (focal / aspect).hypot(1.0);
        let distance = self.radius * fit * if close { 0.97 } else { 1.87 };
        camera.eye = std::array::from_fn(|i| self.center[i] - camera.forward[i] * distance);
        TerrainView {
            basis: [camera.eye, camera.right, camera.up, camera.forward],
            focal,
            near: (self.radius * 0.04).max(0.0001),
            far: distance + self.radius * 5.0 + 2.0,
        }
    }
}

fn light(night: bool, albedo: bool) -> [u32; 5] {
    let rgba = u32::from_le_bytes;
    if night {
        [
            rgba([110, 213, 197, 3]),
            rgba([111, 195, 255, 9]),
            rgba([114, 151, 238, 45]),
            1.15_f32.to_bits(),
            (-0.31_f32).to_bits(),
        ]
    } else {
        [
            rgba([173, 235, 190, if albedo { 5 } else { 7 }]),
            rgba([255, 244, 234, 0]),
            rgba([232, 242, 255, 88]),
            1.72_f32.to_bits(),
            0.0_f32.to_bits(),
        ]
    }
}

struct Asset {
    mesh: Mesh,
    atlas: [Vec<u8>; 2],
    bounds: Bounds,
    parts: usize,
    textures: usize,
    masked_parts: usize,
    rig: Option<rig::Rig>,
}

impl Asset {
    fn load(path: &Path, clip: Option<&str>) -> Result<Self, AnyError> {
        let model = load_glb(path)?;
        if clip.is_some() && model.skin.is_none() {
            return Err("--clip requiere un GLB con skin".into());
        }
        if model.skin.is_none() && !model.clips.is_empty() {
            return Err("El visor no admite animación de nodos sin skin".into());
        }
        let masked_parts = model
            .parts
            .iter()
            .filter(|p| p.alpha_mask.is_some())
            .count();
        let (atlas, slots) = props_pbr::single(&model)?;
        let (rig, mesh, bounds) = if model.skin.is_some() {
            let (rig, mesh, bounds) = rig::Rig::bake(&model, &slots, clip)?;
            (Some(rig), mesh, bounds)
        } else {
            let mesh = flatten(&model, Some(&slots), false, false)?;
            let bounds = Bounds::from_vertices(&mesh.vertices)?;
            (None, mesh, bounds)
        };
        Ok(Self {
            mesh,
            atlas,
            bounds,
            parts: model.parts.len(),
            textures: model.textures.len(),
            masked_parts,
            rig,
        })
    }

    fn upload(
        &self,
        gpu: &mut Present<Window>,
        shadow_receiver: bool,
        software_rt: bool,
    ) -> Result<(), AnyError> {
        let [x, _, z] = self.bounds.center;
        let y = self.bounds.bottom - self.bounds.radius * 0.008;
        let r = self.bounds.radius * if shadow_receiver { 2.5 } else { 1.0 };
        // The ground only initializes the terrain pass; it sits under the model.
        let ground = [
            [x - r, y, z - r, 0.0, 1.0, 0.0, 9.0, 0.10, 0.12, 0.15],
            [x - r, y, z + r, 0.0, 1.0, 0.0, 9.0, 0.10, 0.12, 0.15],
            [x + r, y, z + r, 0.0, 1.0, 0.0, 9.0, 0.10, 0.12, 0.15],
            [x + r, y, z - r, 0.0, 1.0, 0.0, 9.0, 0.10, 0.12, 0.15],
        ];
        if software_rt {
            let mut vertices = ground.to_vec();
            vertices.extend_from_slice(&self.mesh.vertices);
            let mut indices = vec![0, 1, 2, 0, 2, 3];
            indices.extend(self.mesh.indices.iter().map(|i| i + 4));
            let mut uvs = vec![[-1.0, -1.0, 0.0]; 4];
            uvs.extend_from_slice(&self.mesh.uvs);
            gpu.set_static_ray_scene(&vertices, &indices, &uvs, [&self.atlas[0], &self.atlas[1]])?;
            return Ok(());
        }
        if let Some(rig) = &self.rig {
            let mut vertices = ground.to_vec();
            vertices.extend_from_slice(&self.mesh.vertices);
            let mut indices = vec![0, 1, 2, 0, 2, 3];
            indices.extend(self.mesh.indices.iter().map(|i| i + 4));
            let mut uvs = vec![[-1.0, -1.0, 0.0]; 4];
            uvs.extend_from_slice(&self.mesh.uvs);
            gpu.set_surface_with_actor_materials(
                &vertices,
                &indices,
                &rig.words,
                &[],
                &[],
                &[],
                Some(&uvs),
                Some(&self.atlas[0]),
                Some(&self.atlas[1]),
            )?;
            if self.masked_parts != 0 {
                gpu.enable_masked_prop_shadows()?;
            }
            return Ok(());
        }
        gpu.set_winter_scene(
            &ground,
            &[0, 1, 2, 0, 2, 3],
            &[],
            &[],
            None,
            Some([&self.atlas[0], &self.atlas[1]]),
            None,
        )?;
        if self.masked_parts != 0 {
            gpu.enable_masked_prop_shadows()?;
        }
        gpu.prepare_static_props(
            0,
            &self.mesh.vertices,
            &self.mesh.indices,
            Some(&self.mesh.uvs),
        )?;
        gpu.select_static_props(0)?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Shot {
    close: bool,
    night: bool,
    name: &'static str,
    albedo: bool,
}

const ALBEDO_VIEW: u32 = 12;
const SHOTS: [Shot; 5] = [
    Shot {
        close: true,
        night: false,
        name: "neutra-cerca.png",
        albedo: false,
    },
    Shot {
        close: false,
        night: false,
        name: "neutra-lejos.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: true,
        name: "anden-cerca.png",
        albedo: false,
    },
    Shot {
        close: false,
        night: true,
        name: "anden-lejos.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "albedo-cerca.png",
        albedo: true,
    },
];

const RIG_SHOTS: [Shot; 4] = [
    Shot {
        close: true,
        night: false,
        name: "rig-inicio.png",
        albedo: true,
    },
    Shot {
        close: true,
        night: false,
        name: "rig-mitad.png",
        albedo: true,
    },
    Shot {
        close: true,
        night: false,
        name: "rig-retorno.png",
        albedo: true,
    },
    Shot {
        close: true,
        night: false,
        name: "rig-mitad-luz.png",
        albedo: false,
    },
];

const SSR_SHOTS: [Shot; 4] = [
    Shot {
        close: true,
        night: false,
        name: "ssr-base.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "ssr-material.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "ssr-confidence.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "ssr-preview.png",
        albedo: false,
    },
];

const RIG_SHADOW_SHOTS: [Shot; 6] = [
    Shot {
        close: true,
        night: false,
        name: "sombra-inicio.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "sombra-mitad.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "sombra-retorno.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "luz-inicio.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "luz-mitad.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "luz-retorno.png",
        albedo: false,
    },
];

const RT_SHOTS: [Shot; 6] = [
    Shot {
        close: true,
        night: false,
        name: "rt-raster.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "rt-sombra.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "rt-reflejo.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "rt-hits.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "rt-hibrido.png",
        albedo: false,
    },
    Shot {
        close: true,
        night: false,
        name: "rt-retorno.png",
        albedo: false,
    },
];

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> Result<(), AnyError> {
    let opts = Options::parse(args)?;
    if opts.profile.as_ref().is_some_and(|p| p.output.exists()) {
        return Err("El informe de perfil debe ser un archivo nuevo".into());
    }
    let ready_delay = if opts.cycle {
        match std::env::var("PLUSD_TEST_GLBCYCLE_READY_DELAY_MS") {
            Ok(raw) => raw
                .parse::<u64>()
                .ok()
                .filter(|ms| *ms <= 5000)
                .ok_or("Demora de prueba GLB requiere 0..5000 ms")?,
            Err(std::env::VarError::NotPresent) => 0,
            Err(error) => return Err(error.into()),
        }
    } else {
        0
    };
    let loading = Instant::now();
    let asset = Asset::load(&opts.model, opts.clip.as_deref())?;
    let asset_cpu_ms = loading.elapsed().as_secs_f64() * 1000.0;
    if asset.rig.is_some() && (opts.profile.is_some() || opts.cycle || opts.ssr) {
        return Err("Perfil, SSR y ciclo de ventana rig pendientes; usa visor o capturas".into());
    }
    if opts.rig_shadow && asset.rig.is_none() {
        return Err("--capturas-sombra-rig requiere GLB animado con skin".into());
    }
    if opts.software_rt
        && (asset.rig.is_some() || asset.masked_parts != 0 || asset.mesh.indices.len() / 3 > 65_536)
    {
        return Err(
            "Software RT inicial requiere malla opaca estática de hasta 65536 triángulos".into(),
        );
    }
    let shots: &[Shot] = if opts.software_rt {
        &RT_SHOTS
    } else if opts.rig_shadow {
        &RIG_SHADOW_SHOTS
    } else if opts.ssr {
        &SSR_SHOTS
    } else if asset.rig.is_some() {
        &RIG_SHOTS
    } else {
        &SHOTS
    };
    let mut animation_start = Instant::now();
    let mut profile = opts
        .profile
        .as_ref()
        .map(|p| profile::Profile::new(p.frames));
    let mut upload_ms = 0.0;
    // No output or window until decoding and static-material validation succeed.
    if let Some(dir) = &opts.capture {
        fs::create_dir(dir)?;
    }
    let mut gpu: Option<Present<Window>> = None;
    let (mut yaw, mut close, mut night, mut albedo) = (
        if opts.software_rt { 0.0 } else { 0.26 },
        true,
        opts.profile.is_some(),
        false,
    );
    let mut rt_enabled = opts.software_rt;
    let mut captured = 0;
    let mut retries = 0;
    let mut adapter = String::new();
    let mut extent = [0, 0];
    let mut forced_rebuild = false;
    let mut first_frame_at: Option<Instant> = None;
    let config = WindowConfig {
        title: if opts.software_rt {
            "PlusD · Software RT · F7 activar/desactivar · F1/F2 vistas · F3 luz · F6 textura · ←/→ giro"
        } else {
            "PlusD · Visor GLB · F1/F2 vistas · F3 luz · F6 textura · ←/→ giro"
        },
        logical_size: SIZE,
    };
    let callback = |window: &Window, event| -> Result<(), AnyError> {
        match event {
            Event::Ready => {
                let mut config = plusd_vulkan::validation_from_env();
                config.presentation = true;
                let ctx = Context::new(config)?;
                adapter = ctx.summary();
                let mut present = Present::new(ctx, window.clone(), window.drawable_size())?;
                let upload = Instant::now();
                asset.upload(&mut present, opts.rig_shadow, opts.software_rt)?;
                upload_ms = upload.elapsed().as_secs_f64() * 1000.0;
                eprintln!(
                    "Visor GLB: {adapter} · {} partes · {} texturas",
                    asset.parts, asset.textures
                );
                if let Some(rig) = &asset.rig {
                    eprintln!(
                        "Rig GPU: {} · {}s · {} huesos · {} poses",
                        rig.name, rig.duration, rig.words[2], rig.words[3]
                    );
                    animation_start = Instant::now();
                }
                gpu = Some(present);
                if ready_delay > 0 {
                    // Delay only the diagnostic's first presentation, not the
                    // event loop: Windows remains responsive during the wait.
                    eprintln!("GLB cycle injected delay {ready_delay} ms");
                    let delay = Duration::from_millis(ready_delay);
                    first_frame_at = Some(Instant::now() + delay);
                    let wake = window.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(delay);
                        wake.request_redraw();
                    });
                }
                window.request_redraw();
            }
            Event::Resized | Event::ScaleFactorChanged => {
                if let Some(gpu) = gpu.as_mut() {
                    let size = window.drawable_size();
                    if opts.profile.is_some() && size != SIZE {
                        return Err("Perfil GLB interrumpido por cambio de tamaño".into());
                    }
                    gpu.resize(size)?;
                    if opts.cycle {
                        eprintln!("GLB cycle size {}x{}", size[0], size[1]);
                    }
                    window.request_redraw();
                }
            }
            Event::Key {
                key,
                pressed: true,
                repeat: false,
            } => {
                if opts.profile.is_some() {
                    if matches!(key, Key::Escape) {
                        window.request_exit();
                    }
                    return Ok(());
                }
                match key {
                    Key::Escape => window.request_exit(),
                    Key::F1 => close = true,
                    Key::F2 => close = false,
                    Key::F3 => {
                        night = !night;
                        albedo = false;
                    }
                    Key::F6 => albedo = !albedo,
                    Key::F7 if opts.software_rt => rt_enabled = !rt_enabled,
                    Key::Left => yaw -= 0.24,
                    Key::Right => yaw += 0.24,
                    _ => {}
                }
                window.request_redraw();
            }
            Event::RedrawRequested if !window.drawable_size().contains(&0) => {
                if first_frame_at.is_some_and(|deadline| Instant::now() < deadline) {
                    return Ok(());
                }
                let Some(gpu) = gpu.as_mut() else {
                    return Ok(());
                };
                extent = gpu.extent();
                if let Some(p) = &mut profile {
                    if extent != SIZE {
                        return Err("Perfil GLB requiere 1280x720".into());
                    }
                    gpu.set_daylight(light(!opts.software_rt, false));
                    gpu.set_material_view(if opts.rt_profile_active { 23 } else { 0 });
                    let view = if opts.software_rt {
                        asset.bounds.view_with_pitch(true, 0.0, 0.42, extent)
                    } else {
                        asset.bounds.view(true, 0.26, extent)
                    };
                    let start = Instant::now();
                    gpu.draw_terrain(COLOR, view)?;
                    let now = Instant::now();
                    if p.presented(
                        now,
                        now.duration_since(start).as_secs_f64() * 1000.0,
                        gpu.take_gpu_timing_sample(),
                    ) {
                        window.request_exit();
                    } else {
                        if let Some(fps) = opts.profile.as_ref().and_then(|o| o.limit_fps) {
                            let deadline = start + Duration::from_secs_f64(1.0 / f64::from(fps));
                            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
                        }
                        window.request_redraw();
                    }
                } else if let Some(dir) = &opts.capture {
                    let Some(shot) = shots.get(captured) else {
                        return Ok(());
                    };
                    if let Some(rig) = &asset.rig {
                        let phase = if opts.rig_shadow {
                            [0.0, 0.5, 1.0][captured % 3]
                        } else {
                            [0.0, 0.5, 1.0, 0.5][captured]
                        };
                        gpu.set_actor_walk([0.0; 4], rig.duration * phase);
                    }
                    let mut daylight = light(shot.night, shot.albedo);
                    if opts.rig_shadow {
                        // Neutral viewer disables post effects by default; this
                        // fixture explicitly enables composition and shadows.
                        daylight[0] &= !0x0400_0000;
                    }
                    gpu.set_daylight(daylight);
                    let view = if opts.software_rt {
                        gpu.set_material_view([0, 21, 22, 24, 23, 0][captured]);
                        asset.bounds.view_with_pitch(true, 0.0, 0.42, extent)
                    } else if opts.rig_shadow {
                        gpu.set_material_view(if captured < 3 { 13 } else { 0 });
                        asset.bounds.view_with_pitch(false, -2.3, 0.68, extent)
                    } else if opts.ssr {
                        gpu.set_material_view([0, 18, 19, 20][captured]);
                        asset.bounds.view_with_pitch(true, 0.0, 0.42, extent)
                    } else {
                        gpu.set_material_view(if shot.albedo { ALBEDO_VIEW } else { 0 });
                        asset.bounds.view(shot.close, 0.26, extent)
                    };
                    match gpu.capture_terrain_rgba(COLOR, view) {
                        Ok(rgba) => {
                            image::save_buffer(
                                dir.join(shot.name),
                                &rgba,
                                extent[0],
                                extent[1],
                                image::ColorType::Rgba8,
                            )?;
                            captured += 1;
                            retries = 0;
                            if captured == shots.len() {
                                window.request_exit();
                            } else {
                                window.request_redraw();
                            }
                        }
                        Err(plusd_vulkan::Error::OutOfDate) if retries < 3 => {
                            retries += 1;
                            gpu.recover_out_of_date(window.drawable_size())?;
                            window.request_redraw();
                        }
                        Err(e) => return Err(e.into()),
                    }
                } else {
                    if let Some(rig) = &asset.rig {
                        gpu.set_actor_walk(
                            [0.0; 4],
                            animation_start.elapsed().as_secs_f32() % rig.duration,
                        );
                    }
                    gpu.set_daylight(light(night && !albedo, albedo));
                    gpu.set_material_view(if albedo {
                        ALBEDO_VIEW
                    } else if rt_enabled {
                        23
                    } else {
                        0
                    });
                    let view = if opts.software_rt {
                        asset.bounds.view_with_pitch(close, yaw, 0.42, extent)
                    } else {
                        asset.bounds.view(close, yaw, extent)
                    };
                    match gpu.draw_terrain(COLOR, view) {
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            gpu.recover_out_of_date(window.drawable_size())?;
                            window.request_redraw();
                        }
                        Err(error) => return Err(error.into()),
                        Ok(()) => {
                            if asset.rig.is_some() {
                                std::thread::sleep(Duration::from_millis(16));
                                window.request_redraw();
                            }
                            if opts.cycle {
                                eprintln!("GLB cycle presented {}x{}", extent[0], extent[1]);
                                // Exercise the real rebuild path once. This is an injected
                                // invalidation, not a claim the driver returned OutOfDate.
                                if !forced_rebuild && window.drawable_size() == extent {
                                    gpu.recover_out_of_date(extent)?;
                                    forced_rebuild = true;
                                    eprintln!(
                                        "GLB cycle injected rebuild {}x{}",
                                        extent[0], extent[1]
                                    );
                                    window.request_redraw();
                                }
                            }
                        }
                    }
                }
            }
            Event::CloseRequested if opts.cycle => {
                eprintln!("GLB cycle close");
            }
            _ => {}
        }
        Ok(())
    };
    let result = if opts.cycle {
        plusd_window::run_inactive(config, callback)
    } else {
        plusd_window::run_with_capture_size(
            config,
            opts.capture.is_some() || opts.profile.is_some(),
            callback,
        )
    };
    drop(gpu);
    result?;
    if let (Some(p), Some(profile_opts)) = (profile, &opts.profile) {
        p.write(profile_opts, serde_json::json!({
            "hardware":adapter, "resolucion":extent, "triangulos":asset.mesh.indices.len()/3,
            "partes":asset.parts, "texturas":asset.textures, "lighting":if opts.software_rt {"neutral"}else{"night"}, "asset_cpu_ms":asset_cpu_ms,
            "software_rt": opts.software_rt, "rt_active": opts.rt_profile_active,
            "upload_wall_ms":upload_ms
        }))?;
    }
    if let Some(dir) = &opts.capture {
        if captured != shots.len() {
            return Err("Captura incompleta: no se escribió informe".into());
        }
        let report = serde_json::json!({
            "hardware": adapter, "resolucion": extent, "triangulos": asset.mesh.indices.len()/3,
            "partes": asset.parts, "texturas":asset.textures, "partes_recortadas":asset.masked_parts, "radio_m":asset.bounds.radius,
            "capturas": shots.iter().map(|s| s.name).collect::<Vec<_>>(),
            "software_rt": opts.software_rt,
            "rig": asset.rig.as_ref().map(|r| serde_json::json!({"clip":r.name,"duracion_s":r.duration,"joints":r.words[2],"samples":r.words[3],"backend":"gpu-skinning"})),
        });
        fs::write(
            dir.join("informe.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_flags_and_keeps_paths_with_spaces() {
        let args = |values: &'static [&'static str]| values.iter().map(OsString::from);
        let opts = Options::parse(args(&["a b.GLB", "--capturas", "d e"])).unwrap();
        assert_eq!(opts.model, Path::new("a b.GLB"));
        assert_eq!(opts.capture.as_deref(), Some(Path::new("d e")));
        let clip = Options::parse(args(&[
            "a.glb",
            "--clip",
            "Bend and shift",
            "--capturas",
            "d e",
        ]))
        .unwrap();
        assert_eq!(clip.clip.as_deref(), Some("Bend and shift"));
        assert_eq!(clip.capture.as_deref(), Some(Path::new("d e")));
        assert!(Options::parse(args(&["a.glb", "--clip"])).is_err());
        let ssr = Options::parse(args(&["a.glb", "--capturas-ssr", "new"])).unwrap();
        assert!(ssr.ssr && ssr.capture.as_deref() == Some(Path::new("new")));
        let shadow = Options::parse(args(&["a.glb", "--capturas-sombra-rig", "shadow"])).unwrap();
        assert!(shadow.rig_shadow && shadow.capture.as_deref() == Some(Path::new("shadow")));
        let rt = Options::parse(args(&["a.glb", "--capturas-rt", "rt"])).unwrap();
        assert!(rt.software_rt && rt.capture.as_deref() == Some(Path::new("rt")));
        assert!(
            Options::parse(args(&["a.glb", "--software-rt"]))
                .unwrap()
                .software_rt
        );
        let cycle = Options::parse(args(&["a.glb", "--ciclo-ventana"])).unwrap();
        assert!(cycle.cycle && cycle.capture.is_none());
        let prof = Options::parse(args(&["a.glb", "--perfil", "120", "sample.json"])).unwrap();
        assert_eq!(prof.profile.unwrap().frames, 120);
        let prt = Options::parse(args(&["a.glb", "--perfil-rt", "120", "rt.json"])).unwrap();
        assert!(prt.software_rt && prt.rt_profile_active);
        assert!(Options::parse(args(&["a.glb", "--perfil", "5", "sample.json"])).is_err());
        assert!(Options::parse(args(&["a.glb", "--ciclo-ventana", "--capturas", "d"])).is_err());
        for bad in [
            &[][..],
            &["a.gltf"],
            &["a.glb", "--capturas"],
            &["a.glb", "--extra"],
        ] {
            assert!(Options::parse(args(bad)).is_err());
        }
    }

    #[test]
    fn camera_keeps_scale_and_rejects_bad_bounds() {
        let mut vertices = [[0.0; 10]; 2];
        assert!(Bounds::from_vertices(&vertices).is_err());
        vertices[0][1] = 1.4;
        vertices[1][1] = 1.7;
        let bounds = Bounds::from_vertices(&vertices).unwrap();
        assert!((bounds.center[1] - 1.55).abs() < 0.0001);
        let close = bounds.view(true, 0.26, SIZE);
        let far = bounds.view(false, 0.26, SIZE);
        assert!(far.basis[0][2] > close.basis[0][2]);
        assert!(bounds.view(true, 0.26, [400, 900]).basis[0][2] > close.basis[0][2]);
        vertices[1][0] = f32::NAN;
        assert!(Bounds::from_vertices(&vertices).is_err());
    }

    #[test]
    fn raster_data_from_versioned_pbr_chart() {
        let asset = Asset::load(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("projects/Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb")
                .as_path(),
            None,
        )
        .unwrap();
        assert_eq!(asset.textures, 8);
        assert_eq!(asset.mesh.vertices.len(), asset.mesh.uvs.len());
        assert!(asset.mesh.vertices.iter().all(|v| v[6] == 17.0));
        assert!(asset.atlas[0].iter().any(|&v| v != 0));
    }
}
