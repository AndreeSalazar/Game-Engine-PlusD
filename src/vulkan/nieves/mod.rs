//! Native Nieves app. CPU pages/GLBs are prepared off the presentation thread.
mod beam_lab;
mod bench;
mod deep_snow;
mod fab_rock;
mod fracture_asset;
mod fracture_data;
mod rubble;
mod scan_contact;
mod scan_look;
mod scan_snow;
pub(crate) use fracture_asset::run as cook_fracture;
mod fracture_lab;
mod glb_view;
mod look;
mod materials;
mod mesh_build;
mod night;
mod props_pbr;
pub(crate) use glb_view::run as view_glb;
mod refuge_art;
mod refuge_room;
mod scene;
mod service;
mod snow_banks;
mod snow_burial;
mod snow_drifts;
mod snow_step_probe;
mod snow_surface;
mod solid_lab;
mod sound;
mod spindrift;
mod tracks;
mod walk;
mod wet_probe;
mod wet_trail;

use plusd_scene::View;
use plusd_vulkan::{Context, Present, TerrainView};
use plusd_window::{Event, Key, Window, WindowConfig};
use serde_json::json;
use std::{
    ffi::OsString,
    path::PathBuf,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::{
    atlas_workers::{self, PageWorkers},
    nieves_fixture::LABELS,
};
use bench::{Action, Run};
use scene::{AnyError, Ground, Props, Scene, ms};
use walk::Walk;

const REFUGE_ROUTE: [[f32; 2]; 3] = [[-1.2, 15.0], [-2.0, 7.0], [-9.2, 6.0]];
const TOUR_REFUGE: [[f32; 2]; 10] = [
    [-1.2, 15.0],
    [-2.0, 7.0],
    [-9.2, 6.0],
    [-15.2, 6.2],
    [-16.0, 1.5],
    [-16.0, -3.8],
    [-9.5, -4.0],
    [-5.0, -0.5],
    [-2.0, 7.0],
    [-0.25, 13.4],
];
const TOUR_TOWER: [[f32; 2]; 4] = [[-1., 10.], [1., -5.], [4., -17.], [8., -20.]];

#[derive(Clone, Copy, PartialEq, Eq)]
enum FracturePreview {
    Intact,
    Broken,
    Impact,
}

enum CupShot {
    Home,
    HomeControl,
    Moved,
    Control,
    Side,
    SideControl,
}

impl CupShot {
    fn moved(&self) -> bool {
        !matches!(self, Self::Home | Self::HomeControl)
    }
    fn side(&self) -> bool {
        matches!(self, Self::Side | Self::SideControl)
    }
    fn shadows(&self) -> bool {
        !matches!(self, Self::Control | Self::SideControl | Self::HomeControl)
    }
}

#[derive(Clone, Copy)]
struct CornerShot {
    moved: bool,
    warm: bool,
    side: bool,
    shadow: bool,
}

impl CornerShot {
    fn parse(value: &str) -> Option<Self> {
        let (pose, shadow) = value
            .strip_suffix("-ref")
            .map_or((value, true), |s| (s, false));
        let (moved, warm, side) = match pose {
            "home" => (false, false, false),
            "cyan" => (true, false, false),
            "both" => (true, true, false),
            "side" => (true, false, true),
            _ => return None,
        };
        Some(Self {
            moved,
            warm,
            side,
            shadow,
        })
    }
}

mod options;
use options::Options;

fn random_wall_seed() -> Result<u32, AnyError> {
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    Ok((ns ^ (ns >> 32) ^ (ns >> 64)) as u32)
}

struct Job {
    index: usize,
    props: bool,
    ground: bool,
}
struct Ready {
    ground: Option<Ground>,
    props: Option<Props>,
    payload_ms: f64,
}
struct Pending {
    index: usize,
    requested: Instant,
}

fn enqueue(
    sender: &mpsc::SyncSender<Job>,
    loaded: [bool; 2],
    eyes: [Option<[f32; 3]>; 2],
    index: usize,
    requested: Instant,
) -> Result<Pending, AnyError> {
    if !loaded[index] || eyes[index].is_none() {
        sender.try_send(Job {
            index,
            props: !loaded[index],
            ground: eyes[index].is_none(),
        })?;
    }
    Ok(Pending { index, requested })
}

struct Arrival {
    index: usize,
    requested: Instant,
    from: [f64; 2],
    target: [f64; 2],
    build_ms: f64,
    payload_ms: f64,
    terrain_submit_ms: f64,
    read_decode_ms: f64,
    assemble_ms: f64,
    model_submit_ms: f64,
    activation_ms: f64,
    pages: usize,
    workers: usize,
    models: usize,
}

#[cfg(test)]
impl Default for Arrival {
    fn default() -> Self {
        Self {
            index: 0,
            requested: Instant::now(),
            from: [0.0; 2],
            target: [0.0; 2],
            build_ms: 0.0,
            payload_ms: 0.0,
            terrain_submit_ms: 0.0,
            read_decode_ms: 0.0,
            assemble_ms: 0.0,
            model_submit_ms: 0.0,
            activation_ms: 0.0,
            pages: 0,
            workers: 0,
            models: 0,
        }
    }
}

struct Runtime {
    gpu: Present<Window>,
    eye: [f32; 3],
    walk: Option<Walk>,
    tracks: Option<tracks::Tracks>,
    sound: Option<sound::Sound>,
    cache_ground: bool,
    eyes: [Option<[f32; 3]>; 2],
}
impl Runtime {
    fn draw(&mut self, capture: bool) -> Result<Option<Vec<u8>>, plusd_vulkan::Error> {
        let View {
            eye,
            right,
            up,
            forward,
        } = {
            let (eye, yaw, pitch) = self.walk.as_ref().map_or((self.eye, 0.0, 0.13), Walk::view);
            View::from_eye(eye, yaw, pitch)
        };
        let color = [0.31, 0.43, 0.62, 1.0];
        let view = TerrainView {
            basis: [eye, right, up, forward],
            focal: 1.5,
            near: 0.1,
            far: 520.0,
        };
        if capture {
            self.gpu.capture_terrain_rgba(color, view).map(Some)
        } else {
            self.gpu.draw_terrain(color, view).map(|()| None)
        }
    }

    fn load_props(
        &mut self,
        index: usize,
        props: Props,
    ) -> Result<(usize, f64, f64, f64), AnyError> {
        let start = Instant::now();
        self.gpu.prepare_static_props(
            index,
            &props.mesh.vertices,
            &props.mesh.indices,
            (!props.mesh.uvs.is_empty()).then_some(props.mesh.uvs.as_slice()),
        )?;
        Ok((
            props.models,
            props.read_decode_ms,
            props.assemble_ms,
            ms(start),
        ))
    }

    fn activate(
        &mut self,
        pending: Pending,
        result: Ready,
        from: [f64; 2],
        target: [f64; 2],
    ) -> Result<Arrival, AnyError> {
        let start = Instant::now();
        let index = pending.index;
        let (build_ms, pages, workers, terrain_submit_ms) = if let Some(ground) = result.ground {
            if self.cache_ground {
                self.gpu.prepare_static_ground(
                    index,
                    &ground.mesh.vertices,
                    &ground.mesh.indices,
                )?;
                self.eyes[index] = Some(ground.eye);
            } else {
                self.gpu
                    .replace_static_terrain(&ground.mesh.vertices, &ground.mesh.indices)?;
            }
            self.eye = ground.eye;
            (ground.build_ms, ground.pages, ground.workers, ms(start))
        } else {
            self.eye = self.eyes[index].ok_or("Nieves cached camera missing")?;
            (0.0, 0, 0, 0.0)
        };
        let (models, read_decode_ms, assemble_ms, model_submit_ms) = result
            .props
            .map(|data| self.load_props(index, data))
            .transpose()?
            .unwrap_or_default();
        self.gpu.select_static_props(index)?;
        if self.cache_ground {
            self.gpu.select_static_ground(index)?;
        }
        if self.walk.is_some() {
            let point = target.map(|v| v as f32);
            let mut walk = Walk::new(point, point, self.eye[1] - 7.5);
            if let Some(tracks) = &mut self.tracks {
                tracks.enter_sector(index);
                if index == 1 {
                    walk.face([point[0] + 8.0, point[1] - 40.0]);
                }
            }
            self.walk = Some(walk);
        }
        Ok(Arrival {
            index,
            requested: pending.requested,
            from,
            target,
            build_ms,
            payload_ms: result.payload_ms,
            terrain_submit_ms,
            read_decode_ms,
            assemble_ms,
            model_submit_ms,
            activation_ms: ms(start),
            pages,
            workers,
            models,
        })
    }
}

fn print_eyes(gpu: &Present<Window>) -> Result<(), AnyError> {
    let stats = gpu
        .eye_stats()?
        .ok_or("eye-rule diagnostics require a visible loaded setup and compute support")?;
    println!(
        "{}",
        json!({"type":"nieves_eye_rule","candidates":stats.candidates,"visible":stats.visible,
        "back_facing":stats.back_facing,"outside":stats.outside,"occluded":stats.occluded,"disabled":stats.disabled})
    );
    Ok(())
}

mod app;

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> Result<(), AnyError> {
    let options = Options::parse(args)?;
    if let Some(path) = &options.service_wav {
        return sound::export_service(path);
    }
    if let Some(path) = &options.snow_foley_export {
        return sound::export_comparison(path);
    }
    let manual = options.cycles.is_none();
    let polished = manual && options.polished;
    let finish = if polished && options.pbr_props && !options.refuge_classic {
        options.refuge_finish
    } else {
        0
    };
    let mut scene = Scene::load_variant(
        &options.directory,
        options.per_pixel,
        options.pbr_props,
        options.fab_local,
        polished,
        scene::Art {
            refuge: !options.refuge_classic,
            window_light: !options.refuge_no_window_light,
            interior: options.refuge_interior,
            finish,
        },
    )?;
    if options.service_off {
        scene.service = None;
    }
    if options.service_shot.is_some()
        && (options.capture.is_none() || scene.service.is_none() || !manual)
    {
        return Err(
            "--service-shot requires a Nieves service link, manual mode and --capture".into(),
        );
    }
    let service_clock = Instant::now();
    let service_link = service::Link::default();
    if options.night_shot
        && ((options.capture.is_none() && options.window_cycle.is_none())
            || scene.service.is_none()
            || !manual
            || options.service_shot.is_some())
    {
        return Err(
            "--night-shot requires a configured service link, manual mode and --capture".into(),
        );
    }
    let service_replay = options
        .service_shot
        .or_else(|| {
            options.night_shot.then_some(
                if options.practical_shot == Some(refuge_room::PracticalView::Relay) {
                    service::Shot::PracticalRelay
                } else if options.art_studio {
                    service::Shot::Studio
                } else if options.art_shot {
                    service::Shot::Art
                } else {
                    service::Shot::Doorway
                },
            )
        })
        .map(service::Replay::new);
    let night_active = options.night_cycle || options.solar_hour.is_some() || options.night_shot;
    let studio_detail = night_active && !options.studio_legacy && !options.art_plain;
    let studio_focus = studio_detail
        && !options.focus_flat
        && options.cup_shot.is_none()
        && options.corner_shot.is_none();
    let solar_elapsed = 0.0_f64;
    let studio_walk_start: Option<[f32; 2]> = None;
    let studio_walk_displacement = 0.0_f32;
    let solar_frame = None;
    let eye_response = night::Eye::default();
    let mut valley_floor = [0.0; 2];
    if night_active {
        for (i, h) in valley_floor.iter_mut().enumerate() {
            let p = if i == 0 {
                scene.refuge_position
            } else {
                scene.relay_position
            };
            *h = scene.floor(p).ok_or("missing winter valley height")?;
        }
    }
    let night_report = None;
    if options.fab_fracture
        && (!manual
            || !polished
            || !options.pbr_props
            || options.fracture_lab
            || options.beam.is_some()
            || options.solid.is_some())
    {
        return Err(
            "--fab-fracture requires polished PBR Nieves without another fracture lab".into(),
        );
    }
    if options.snow_step_shot && options.capture.is_none() {
        return Err("--snow-step-shot requires --capture".into());
    }
    if options.fab_fracture_shot.is_some() && options.capture.is_none() {
        return Err("--fab-fracture-shot requires --capture".into());
    }
    scene.isolate_fab_rock = options.fab_fracture;
    scene.snow_mold_islands = options.snow_mold_islands;
    scene.snow_step_response = options.fab_local
        && options.deep_snow
        && polished
        && options.per_pixel
        && !options.deep_snow_flat
        && !options.snow_step_classic;
    scene.snow_mold = (options.fab_local && options.snow_mold && polished && options.per_pixel)
        .then(|| options.snow_mold_seed.unwrap_or(scene.seed));
    scene.fab_contact = !options.fab_contact_classic && polished && options.pbr_props;
    let fab_rock = options
        .fab_fracture
        .then(|| fab_rock::Rock::new(&scene))
        .transpose()?;
    scene.snow_drifts = options.snow_drifts;
    scene.refuge_wood &= !options.refuge_wood_classic;
    if options.deep_snow {
        scene.drift_patches = Some([
            if options.burial_shot.is_some() {
                deep_snow::Patch::burial_probe(&scene)
            } else {
                deep_snow::Patch::new(&scene, 0, options.collapse_demo)
            },
            deep_snow::Patch::new(&scene, 1, options.collapse_demo),
        ]);
    }
    if let Some(path) = &options.refuge_door_wav {
        return sound::export_door(path, &scene)
            .map_err(|e| format!("could not export door audio: {e}").into());
    }
    if options.refuge_map_shot.is_some() && options.capture.is_none() {
        return Err("--refuge-map-shot requires --capture".into());
    }
    if options.refuge_lamp_shot.is_some() && options.capture.is_none() {
        return Err("--refuge-lamp-shot requires --capture".into());
    }
    if options.refuge_wet_shot.is_some() && options.capture.is_none() {
        return Err("--refuge-wet-shot requires --capture".into());
    }
    if options.refuge_draft_shot.is_some() && options.capture.is_none() {
        return Err("--refuge-draft-shot requires --capture".into());
    }
    let prop_maps = scene.prop_maps.take();
    let surface_maps = scene.surface_maps.take();
    let scene = Arc::new(scene);
    let room = options
        .refuge_interior
        .then(|| refuge_room::Room::new(&scene))
        .transpose()?;
    let boot_water = wet_trail::WetTrail::default();
    let wet_compare_time = None;
    let room_check_phase = 0;
    let room_ready_frame = None;
    let worker_limit = atlas_workers::configured_count()?;
    let workers = PageWorkers::new(worker_limit)?;
    let position = if manual {
        scene.targets[0]
    } else {
        scene.midpoint
    };
    let first_ground = Some(scene.ground(position, &workers)?);
    let preload = if options.resident {
        [Some(scene.props(0)?), Some(scene.props(1)?)]
    } else if manual {
        [Some(scene.props(0)?), None]
    } else {
        [None, None]
    };
    let loaded = preload.each_ref().map(Option::is_some);
    let run = options.cycles.map(Run::new);
    let (requests, inbox) = mpsc::sync_channel::<Job>(1);
    let (results, ready) = mpsc::sync_channel::<Result<Ready, String>>(1);
    let source = Arc::clone(&scene);
    thread::Builder::new()
        .name("plusd-nieves-ash".into())
        .spawn(move || {
            while let Ok(Job {
                index,
                props,
                ground,
            }) = inbox.recv()
            {
                let result = thread::scope(|scope| -> Result<Ready, AnyError> {
                    let prop_job = props
                        .then(|| scope.spawn(|| source.props(index).map_err(|e| e.to_string())));
                    let start = Instant::now();
                    let ground = ground
                        .then(|| source.ground(source.targets[index], &workers))
                        .transpose()?;
                    let payload_ms = ms(start);
                    let props = prop_job
                        .map(|task| task.join().map_err(|_| "Nieves prop worker stopped")?)
                        .transpose()?;
                    Ok(Ready {
                        ground,
                        props,
                        payload_ms,
                    })
                })
                .map_err(|err| err.to_string());
                if results.send(result).is_err() {
                    break;
                }
            }
        })?;
    let mut runtime = None;
    let pending: Option<Pending> = None;
    let arrival: Option<Arrival> = None;
    let index = 0;
    let ready_size = None;
    let frames = 0u32;
    let capture_written = false;
    let limit = std::env::var("PLUSD_VK_FRAMES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let finished = false;
    let checkpoint = 0;
    let forecast = options.forecast.unwrap_or_else(|| {
        if (options.fracture_lab || options.weather_dynamic) && options.weather_demo {
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |t| t.as_nanos());
            1 + (n % 9999) as u32
        } else {
            0
        }
    });
    if options.weather_demo {
        eprintln!("Nieves weather forecast {forecast}");
    }
    let weather = if options.weather_dynamic {
        plusd_game::WinterFront::dynamic(scene.seed, forecast)
    } else {
        plusd_game::WinterFront::forecast(scene.seed, forecast)
    }
    .with_wind_scale(options.wind_scale);
    let snow_contact = polished && !options.snow_contact_off;
    let deep_relief = options.deep_snow && !options.deep_snow_flat;
    let sole_polish = options.deep_snow && !options.deep_snow_classic;
    let snow_policy = if options.deep_snow_mixed {
        deep_snow::Policy::MixedProbe
    } else if options.deep_snow_fixed || options.deep_snow_shot || options.burial_shot.is_some() {
        deep_snow::Policy::Fixed
    } else {
        deep_snow::Policy::Adaptive
    };
    let snow_detail = deep_snow::Detail::default();
    let bank_detail = None;
    let snow_patch = if options.burial_shot.is_some() {
        deep_snow::Patch::burial_probe(&scene)
    } else {
        deep_snow::Patch::new(&scene, 0, options.collapse_demo)
    };
    let rubble_cue = None;
    let boot_puffs = [0u32; 2];
    let snow_steps = [0u32; 3];
    let boot_puff: Option<(plusd_vulkan::FractureBurst, Instant)> = None;
    let seam_time = None;
    let seam_packet = None;
    let seam_phase = 0u8;
    let seam_capture_frame = 32u32;
    let seam_validated = false;
    let lab = if options.fracture_lab {
        let mut lab = fracture_lab::Lab::default();
        lab.use_eyes = !options.eyes_off;
        lab.use_chips = !options.fracture_boxes && !options.fracture_flat;
        lab.live_cut = !options.fracture_no_live_cut;
        lab.cells = options.fracture_cells;
        lab.volume = options.fracture_volume;
        lab.set_cut_variation(options.fracture_variation.unwrap_or(0));
        lab.rubble_roles = options.rubble_roles;
        if options.fracture_proximity {
            lab.enable_proximity();
        }
        lab.structural_load = options.structural_load;
        lab.structural_reserve = options.structural_reserve;
        lab.structural_pressure_pa = options.structural_pressure_pa;
        lab.support_overlay = options.structural_overlay;
        lab.collapse = options.collapse_demo;
        lab.snow_reactive = options.collapse_demo && !options.collapse_no_snow;
        lab.profiles = fracture_data::load(&options.directory)?;
        if options.fracture_wall {
            if options.collapse_varied {
                let seed = if let Some(seed) = options.fracture_seed {
                    seed
                } else {
                    random_wall_seed()?
                };
                eprintln!("Nieves varied collapse session seed: {seed}");
                let mut recipe = fracture_asset::Variety::load(
                    &options.directory,
                    seed,
                    options.fracture_material,
                )?;
                recipe.chaos = options.collapse_chaos;
                lab.set_variety(recipe, options.collapse_generation.unwrap_or(0))?;
            } else {
                lab.wall = Some(if options.fracture_wall_baked {
                    fracture_lab::WallSet::Fixed(fracture_asset::Asset::load(&options.directory)?)
                } else {
                    let assets = if options.collapse_demo {
                        if let Some(material) = options.fracture_material {
                            fracture_asset::Asset::generate_pair_for_material(
                                &options.directory,
                                scene.seed,
                                options.fracture_seed,
                                Some(material),
                            )?
                        } else {
                            let [brick, _] = fracture_asset::Asset::generate_pair_for_material(
                                &options.directory,
                                scene.seed,
                                options.fracture_seed,
                                Some(plusd_destruction::Material::Masonry),
                            )?;
                            let [_, stone] = fracture_asset::Asset::generate_pair_for_material(
                                &options.directory,
                                scene.seed,
                                options.fracture_seed,
                                Some(plusd_destruction::Material::Stone),
                            )?;
                            [brick, stone]
                        }
                    } else {
                        fracture_asset::Asset::generate_pair_for_material(
                            &options.directory,
                            scene.seed,
                            options.fracture_seed,
                            None,
                        )?
                    };
                    fracture_lab::WallSet::Generated(assets)
                });
            }
            lab.impact_power = options.fracture_power.unwrap_or(5.5);
            lab.preview_hit = options.fracture_hit.unwrap_or_default();
        }
        if let Some(path) = &options.fracture_save {
            let loaded = lab.read_ruins(path, &scene)?;
            if (options.fracture_check && loaded) || (options.fracture_restore_check && !loaded) {
                return Err(
                    "write check needs a fresh save; restore check needs an existing save".into(),
                );
            }
        }
        Some(lab)
    } else {
        None
    };
    let beam = options
        .beam
        .map(|c| beam_lab::Lab::new(&scene, c))
        .transpose()?;
    let solid = options
        .solid
        .map(|c| solid_lab::Lab::new(&scene, c))
        .transpose()?;
    let beam_shot_ready = false;
    let beam_clock = None;
    let beam_gaps = Vec::with_capacity(280);
    let torch = options.torch;
    let fracture_check = options
        .fracture_check
        .then(fracture_lab::FractureCheck::default);
    let fracture_finished = false;
    let fracture_preview_ready = false;
    let collision_view = Vec::with_capacity(144);
    let weather_start = None;
    let dynamic_clock = (None::<Instant>, 0.0f64);
    let last_weather = None;
    let portal_crossed = false;
    let walk_last = None;
    let impact_submit = Vec::with_capacity(6);
    let impact_frame_gaps = Vec::with_capacity(6);
    let impact_benchmark_frames = 0_u32;
    let walk_gaps: Vec<f64> = Vec::new();
    let config = WindowConfig {
        title: "PlusD | Nieves · Vulkan nativo",
        logical_size: scene.size,
    };
    let fixed_capture = options.practical_shot.is_some();
    let window_cycle = options.window_cycle.is_some();
    if let Some(dir) = &options.window_cycle {
        std::fs::create_dir(dir)?;
    }
    let shadow_sweep = app::ShadowSweep::from_env(&options)?;
    let mut app = app::AppState {
        options,
        manual,
        polished,
        finish,
        scene,
        service_clock,
        service_link,
        service_replay,
        shadow_sweep,
        night_active,
        studio_detail,
        studio_focus,
        solar_elapsed,
        studio_walk_start,
        studio_walk_displacement,
        solar_frame,
        eye_response,
        valley_floor,
        night_report,
        fab_rock,
        prop_maps,
        surface_maps,
        room,
        boot_water,
        wet_compare_time,
        room_check_phase,
        room_ready_frame,
        worker_limit,
        position,
        first_ground,
        preload,
        loaded,
        run,
        pending,
        arrival,
        index,
        ready_size,
        cycle_rebuilt: false,
        frames,
        capture_written,
        limit,
        finished,
        checkpoint,
        forecast,
        weather,
        snow_contact,
        deep_relief,
        sole_polish,
        snow_policy,
        snow_detail,
        bank_detail,
        snow_patch,
        rubble_cue,
        boot_puffs,
        snow_steps,
        boot_puff,
        seam_time,
        seam_packet,
        seam_phase,
        seam_capture_frame,
        seam_validated,
        lab,
        beam,
        solid,
        beam_shot_ready,
        beam_clock,
        beam_gaps,
        torch,
        fracture_check,
        fracture_finished,
        fracture_preview_ready,
        collision_view,
        weather_start,
        dynamic_clock,
        last_weather,
        portal_crossed,
        walk_last,
        impact_submit,
        impact_frame_gaps,
        impact_benchmark_frames,
        walk_gaps,
        requests,
        ready,
    };
    let callback = |window: &Window, event| app.event(&mut runtime, window, event);
    if window_cycle {
        plusd_window::run_inactive(config, callback)
    } else {
        plusd_window::run_with_capture_size(config, fixed_capture, callback)
    }
}

#[cfg(test)]
mod tests;
