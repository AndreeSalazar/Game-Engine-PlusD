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

struct Options {
    directory: PathBuf,
    cycles: Option<u16>,
    per_pixel: bool,
    pbr_props: bool,
    fab_local: bool,
    fab_contact_classic: bool,
    snow_mold: bool,
    snow_mold_islands: bool,
    snow_mold_seed: Option<u32>,
    snow_mold_shot: bool,
    snow_step_classic: bool,
    snow_step_shot: bool,
    snow_step_audio: Option<PathBuf>,
    refuge_finish: u8,
    refuge_finish_shot: bool,
    refuge_draft_shot: Option<u8>,
    refuge_wet_shot: Option<(bool, u64)>,
    refuge_lamp_shot: Option<(bool, bool)>,
    refuge_map_shot: Option<bool>,
    service_shot: Option<service::Shot>,
    service_wav: Option<PathBuf>,
    service_no_bloom: bool,
    studio_legacy: bool,
    studio_walk: bool,
    cup_shot: Option<CupShot>,
    corner_shot: Option<CornerShot>,
    focus_shot: Option<refuge_room::FocusView>,
    focus_flat: bool,
    practical_flat: bool,
    storm_art_flat: bool,
    practical_shot: Option<refuge_room::PracticalView>,
    night_cycle: bool,
    solar_hour: Option<f32>,
    day_length: f32,
    night_shot: bool,
    night_door_closed: bool,
    night_fog_off: bool,
    night_legacy_lights: bool,
    art_shot: bool,
    art_plain: bool,
    art_mask: bool,
    art_close: bool,
    art_studio: bool,
    service_off: bool,
    refuge_door_wav: Option<PathBuf>,
    fab_contact_shot: Option<bool>,
    fab_fracture: bool,
    fab_fracture_shot: Option<Option<u32>>,
    resident: bool,
    cache_ground: bool,
    walk_check: bool,
    tour_check: bool,
    polished: bool,
    mute: bool,
    sound_check: bool,
    capture: Option<PathBuf>,
    weather_demo: bool,
    weather_dynamic: bool,
    cloud_motion_off: bool,
    sky_shot: bool,
    ground_snow: bool,
    spindrift_shot: Option<bool>,
    snow_drifts: bool,
    snow_drifts_shot: Option<bool>,
    snow_banks: bool,
    snow_banks_classic: bool,
    snow_banks_shot: Option<bool>,
    weather_at: Option<u32>,
    snow_off: bool,
    snow_contact_off: bool,
    deep_snow: bool,
    deep_snow_flat: bool,
    deep_snow_shot: bool,
    deep_snow_overhead: bool,
    deep_snow_classic: bool,
    deep_snow_seam: bool,
    deep_snow_roundtrip: bool,
    deep_snow_fixed: bool,
    deep_snow_mixed: bool,
    deep_snow_impact: Option<bool>,
    snow_surface: snow_surface::Mode,
    burial_shot: Option<u32>,
    burial_close: Option<usize>,
    burial_clean: bool,
    snow_foley_export: Option<PathBuf>,
    refuge_classic: bool,
    refuge_wood_classic: bool,
    refuge_interior: bool,
    refuge_interior_start: bool,
    refuge_interior_check: bool,
    refuge_shot: bool,
    refuge_no_window_light: bool,
    capture_yaw: Option<f32>,
    beam: Option<beam_lab::Config>,
    solid: Option<solid_lab::Config>,
    solid_frame: Option<u32>,
    solid_export: Option<PathBuf>,
    solid_check: bool,
    beam_frame: Option<u32>,
    beam_check: bool,
    fracture_lab: bool,
    fracture_wall: bool,
    fracture_wall_baked: bool,
    collapse_demo: bool,
    collapse_varied: bool,
    collapse_chaos: bool,
    collapse_generation: Option<u32>,
    collapse_wake: bool,
    fracture_cells: bool,
    fracture_volume: bool,
    fracture_proximity: bool,
    fracture_variation: Option<u32>,
    rubble_roles: bool,
    fracture_save: Option<PathBuf>,
    fracture_restore_check: bool,
    fracture_restore_far: bool,
    structural_load: Option<f64>,
    structural_control: bool,
    structural_reserve: bool,
    structural_pressure_pa: Option<f64>,
    structural_overlay: bool,
    collapse_no_snow: bool,
    fracture_material: Option<plusd_destruction::Material>,
    fracture_no_live_cut: bool,
    fracture_seed: Option<u32>,
    fracture_hit: Option<fracture_lab::HitPosition>,
    fracture_power: Option<f32>,
    fracture_check: bool,
    fracture_preview: Option<FracturePreview>,
    fracture_frame: Option<u32>,
    fracture_fx: bool,
    fracture_boxes: bool,
    fracture_flat: bool,
    forecast: Option<u32>,
    snow_load: u32,
    wind_scale: f32,
    eyes_off: bool,
    eyes_stats: bool,
    torch: bool,
}
fn random_wall_seed() -> Result<u32, AnyError> {
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    Ok((ns ^ (ns >> 32) ^ (ns >> 64)) as u32)
}

impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self, AnyError> {
        let directory = args
            .next()
            .ok_or("--nieves requires a project directory")?
            .into();
        let mut cycles = None;
        let mut resident = false;
        let mut cache_ground = true;
        let mut walk_check = false;
        let mut tour_check = false;
        let mut polished = true;
        let mut mute = false;
        let mut sound_check = false;
        let mut capture = None;
        let mut weather_demo = false;
        let mut weather_dynamic = false;
        let mut cloud_motion_off = false;
        let mut sky_shot = false;
        let mut ground_snow = false;
        let mut spindrift_shot = None;
        let mut snow_drifts = false;
        let mut snow_drifts_shot = None;
        let mut snow_banks = false;
        let mut snow_banks_classic = false;
        let mut snow_banks_shot = None;
        let mut weather_at = None;
        let mut snow_off = false;
        let mut snow_contact_off = false;
        let mut deep_snow = false;
        let mut deep_snow_flat = false;
        let mut deep_snow_shot = false;
        let mut deep_snow_overhead = false;
        let mut deep_snow_classic = false;
        let mut deep_snow_seam = false;
        let mut deep_snow_roundtrip = false;
        let mut deep_snow_fixed = false;
        let mut deep_snow_mixed = false;
        let mut deep_snow_impact = None;
        let mut snow_surface = snow_surface::Mode::Auto;
        let mut burial_shot = None;
        let mut burial_close = None;
        let mut burial_clean = false;
        let mut snow_foley_export = None;
        let mut refuge_classic = false;
        let mut refuge_wood_classic = false;
        let mut refuge_interior = false;
        let mut refuge_interior_start = false;
        let mut refuge_interior_check = false;
        let mut refuge_shot = false;
        let mut refuge_no_window_light = false;
        let mut capture_yaw = None;
        let mut fracture_lab = false;
        let mut solid_lab_enabled = false;
        let mut solid_mode = None;
        let mut solid_strain = None;
        let mut solid_grid = None;
        let mut solid_frame = None;
        let mut solid_export = None;
        let mut solid_check = false;
        let mut solid_notch = false;
        let mut solid_section = false;
        let mut solid_heat = solid_lab::Heat::Off;
        let mut beam_mode = false;
        let mut beam_frame = None;
        let mut beam_check = false;
        let mut beam_force = None;
        let mut beam_spread = None;
        let mut beam_at = None;
        let mut beam_surface = None;
        let mut beam_overlay = false;
        let mut beam_notch = true;
        let mut beam_dynamic = false;
        let mut beam_pulse = false;
        let mut fracture_wall = false;
        let mut fracture_wall_baked = false;
        let mut collapse_demo = false;
        let mut collapse_varied = false;
        let mut collapse_chaos = false;
        let mut collapse_generation = None;
        let mut collapse_wake = false;
        let mut fracture_cells = false;
        let mut fracture_volume = false;
        let mut fracture_proximity = false;
        let mut fracture_variation = None;
        let mut rubble_roles = false;
        let mut fracture_save = None;
        let mut fracture_restore_check = false;
        let mut fracture_restore_far = false;
        let mut structural_mode = false;
        let mut structural_stress = None;
        let mut structural_pressure_pa = None;
        let mut structural_control = false;
        let mut structural_overlay = false;
        let mut random_seed_selected = false;
        let mut collapse_no_snow = false;
        let mut fracture_material = None;
        let mut fracture_no_live_cut = false;
        let mut fracture_seed = None;
        let mut fracture_hit = None;
        let mut fracture_power = None;
        let mut fracture_check = false;
        let mut fracture_preview = None;
        let mut fracture_frame = None;
        let mut fracture_fx = true;
        let mut fracture_boxes = false;
        let mut fracture_flat = false;
        let mut forecast = None;
        let mut snow_load = 1;
        let mut wind_scale = 1.0;
        let mut eyes_off = false;
        let mut eyes_stats = false;
        let mut torch = false;
        let mut per_pixel = true;
        let mut pbr_props = true;
        let mut fab_local = false;
        let mut fab_contact_classic = false;
        let mut snow_mold = true;
        let mut snow_mold_islands = false;
        let mut snow_mold_seed = None;
        let mut snow_mold_shot = false;
        let mut snow_step_classic = false;
        let mut snow_step_shot = false;
        let mut snow_step_audio = None;
        let mut refuge_finish = 4;
        let mut refuge_finish_shot = false;
        let mut refuge_draft_shot = None;
        let mut refuge_wet_shot = None;
        let mut refuge_lamp_shot = None;
        let mut refuge_map_shot = None;
        let mut service_shot = None;
        let mut service_wav = None;
        let mut service_no_bloom = false;
        let mut studio_legacy = false;
        let mut studio_walk = false;
        let mut cup_shot = None;
        let mut corner_shot = None;
        let mut focus_shot = None;
        let mut focus_flat = false;
        let mut practical_flat = false;
        let mut storm_art_flat = false;
        let mut practical_shot = None;
        let mut night_cycle = false;
        let mut solar_hour = None;
        let mut day_length = 360.0;
        let mut night_shot = false;
        let mut night_door_closed = false;
        let mut night_fog_off = false;
        let mut night_legacy_lights = false;
        let mut art_shot = false;
        let mut art_plain = false;
        let mut art_mask = false;
        let mut art_close = false;
        let mut art_studio = false;
        let mut service_off = false;
        let mut refuge_door_wav = None;
        let mut fab_contact_shot = None;
        let mut fab_fracture = false;
        let mut fab_fracture_shot = None;
        while let Some(flag) = args.next() {
            if flag == "--snow-step-classic" {
                snow_step_classic = true;
                continue;
            }
            if flag == "--night-cycle" {
                night_cycle = true;
                continue;
            }
            if flag == "--night-shot" {
                night_shot = true;
                refuge_interior = true;
                service_no_bloom = true;
                continue;
            }
            if matches!(
                flag.to_str(),
                Some("--art-shot" | "--art-studio-shot" | "--art-studio-bloom-shot")
            ) {
                art_studio = flag != "--art-shot";
                art_shot = true;
                night_shot = true;
                refuge_interior = true;
                service_no_bloom |= flag != "--art-studio-bloom-shot";
                continue;
            }
            if flag == "--art-close" {
                art_close = true;
                continue;
            }
            if flag == "--art-surface-mask" {
                art_mask = true;
                continue;
            }
            if flag == "--storm-art-flat" {
                storm_art_flat = true;
                continue;
            }
            if flag == "--practical-flat" {
                practical_flat = true;
                continue;
            }
            if flag == "--practical-shot" {
                practical_shot = Some(
                    match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                        Some("approach") => refuge_room::PracticalView::Approach,
                        Some("porch") => refuge_room::PracticalView::Porch,
                        Some("beacon") => refuge_room::PracticalView::Beacon,
                        Some("floor") => refuge_room::PracticalView::Floor,
                        Some("floor-side") => refuge_room::PracticalView::FloorSide,
                        Some("relay") => refuge_room::PracticalView::Relay,
                        _ => {
                            return Err(
                                "--practical-shot expects approach|porch|beacon|floor|floor-side|relay"
                                    .into(),
                            );
                        }
                    },
                );
                art_studio = true;
                art_shot = true;
                night_shot = true;
                refuge_interior = true;
                service_no_bloom = true;
                continue;
            }
            if flag == "--focus-flat" {
                focus_flat = true;
                continue;
            }
            if flag == "--focus-shot" {
                focus_shot = Some(
                    match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                        Some("entry") => refuge_room::FocusView::Entry,
                        Some("desk") => refuge_room::FocusView::Desk,
                        Some("return") => refuge_room::FocusView::Return,
                        _ => return Err("--focus-shot expects entry|desk|return".into()),
                    },
                );
                art_studio = true;
                art_shot = true;
                night_shot = true;
                refuge_interior = true;
                service_no_bloom = true;
                continue;
            }
            if flag == "--corner-shot" {
                corner_shot = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .as_deref()
                        .and_then(CornerShot::parse)
                        .ok_or(
                            "--corner-shot expects home|cyan|both|side, optionally suffixed -ref",
                        )?,
                );
                art_studio = true;
                art_shot = true;
                night_shot = true;
                refuge_interior = true;
                service_no_bloom = true;
                continue;
            }
            if flag == "--cup-shot" {
                cup_shot = Some(
                    match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                        Some("home") => CupShot::Home,
                        Some("moved") => CupShot::Moved,
                        Some("control") => CupShot::Control,
                        Some("side") => CupShot::Side,
                        Some("side-control") => CupShot::SideControl,
                        Some("home-control") => CupShot::HomeControl,
                        _ => return Err(
                            "--cup-shot expects home|moved|control|side|side-control|home-control"
                                .into(),
                        ),
                    },
                );
                art_studio = true;
                art_shot = true;
                night_shot = true;
                refuge_interior = true;
                service_no_bloom = true;
                continue;
            }
            if flag == "--studio-walk" {
                studio_walk = true;
                continue;
            }
            if flag == "--studio-legacy" {
                studio_legacy = true;
                continue;
            }
            if flag == "--night-plain-art" {
                art_plain = true;
                continue;
            }
            if flag == "--night-legacy-lights" {
                night_legacy_lights = true;
                continue;
            }
            if flag == "--night-fog-off" {
                night_fog_off = true;
                continue;
            }
            if flag == "--night-door-closed" {
                night_door_closed = true;
                continue;
            }
            if flag == "--solar-hour" || flag == "--day-length" {
                let v: f32 = args
                    .next()
                    .and_then(|s| s.into_string().ok())
                    .and_then(|s| s.parse().ok())
                    .ok_or("expected a numeric solar hour or day length")?;
                if flag == "--solar-hour" && (0.0..24.0).contains(&v) {
                    solar_hour = Some(v);
                } else if flag == "--day-length" && (60.0..=3600.0).contains(&v) {
                    day_length = v;
                } else {
                    return Err(
                        "solar hour must be in [0,24) and day length in [60,3600] seconds".into(),
                    );
                }
                continue;
            }
            if flag == "--service-no-bloom" {
                service_no_bloom = true;
                continue;
            }
            if flag == "--service-off" {
                service_off = true;
                continue;
            }
            if flag == "--service-wav" {
                service_wav = Some(PathBuf::from(
                    args.next().ok_or("--service-wav requires a WAV path")?,
                ));
                continue;
            }
            if flag == "--service-shot" {
                service_shot = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("dark") => service::Shot::Dark,
                    Some("lit") => service::Shot::Lit,
                    Some("tower") => service::Shot::Tower,
                    Some("radio") => service::Shot::Radio,
                    _ => return Err("--service-shot requires dark, lit, tower or radio".into()),
                });
                refuge_interior = true;
                continue;
            }
            if flag == "--refuge-map-shot" {
                refuge_map_shot = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("open") => true,
                    Some("closed") => false,
                    _ => return Err("--refuge-map-shot requires open or closed".into()),
                });
                refuge_interior = true;
                continue;
            }
            if flag == "--refuge-lamp-shot" {
                refuge_lamp_shot = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("on") => (true, false),
                    Some("off") => (false, false),
                    Some("side") => (true, true),
                    _ => return Err("--refuge-lamp-shot requires on, off or side".into()),
                });
                refuge_interior = true;
                continue;
            }
            if flag == "--refuge-wet-shot" {
                refuge_wet_shot = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("dry") => (true, 0),
                    Some("fresh") => (false, 0),
                    Some("thaw") => (false, 7),
                    Some("gone") => (false, 34),
                    _ => return Err("--refuge-wet-shot requires dry, fresh, thaw or gone".into()),
                });
                refuge_interior = true;
                continue;
            }
            if flag == "--refuge-door-wav" {
                refuge_door_wav = Some(PathBuf::from(
                    args.next()
                        .ok_or("--refuge-door-wav requires a new WAV path")?,
                ));
                continue;
            }
            if flag == "--refuge-draft-shot" {
                refuge_draft_shot = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("closed") => 0,
                    Some("open") => 1,
                    Some("open-dry") => 2,
                    _ => return Err("--refuge-draft-shot requires closed, open or open-dry".into()),
                });
                refuge_interior = true;
                ground_snow = true;
                continue;
            }
            if flag == "--snow-step-audio" {
                snow_step_audio = Some(PathBuf::from(
                    args.next()
                        .ok_or("--snow-step-audio requires a new WAV path")?,
                ));
                snow_step_shot = true;
                deep_snow = true;
                fab_local = true;
                continue;
            }
            if flag == "--snow-step-shot" {
                snow_step_shot = true;
                deep_snow = true;
                fab_local = true;
                continue;
            }
            if flag == "--snow-mold-islands" {
                snow_mold_islands = true;
                continue;
            }
            if flag == "--snow-mold-off" {
                snow_mold = false;
                continue;
            }
            if flag == "--snow-mold-seed" {
                snow_mold_seed = Some(
                    args.next()
                        .and_then(|x| x.to_str().and_then(|s| s.parse::<u32>().ok()))
                        .ok_or("--snow-mold-seed requires an unsigned integer")?,
                );
                fab_local = true;
                continue;
            }
            if flag == "--snow-mold-shot" {
                snow_mold_shot = true;
                fab_local = true;
                continue;
            }
            if flag == "--refuge-finish" {
                refuge_finish = match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("baseline") => 0,
                    Some("detail") => 1,
                    Some("light") => 2,
                    Some("foliage") => 3,
                    Some("final") => 4,
                    _ => {
                        return Err(
                            "--refuge-finish needs baseline, detail, light, foliage or final"
                                .into(),
                        );
                    }
                };
                continue;
            }
            if flag == "--refuge-finish-shot" {
                refuge_finish_shot = true;
                continue;
            }
            if flag == "--fab-contact-shot" {
                let arg = args
                    .next()
                    .ok_or("--fab-contact-shot requires trail or entry")?;
                fab_contact_shot = Some(match arg.to_str() {
                    Some("trail") => false,
                    Some("entry") => true,
                    _ => return Err("--fab-contact-shot requires trail or entry".into()),
                });
                fab_local = true;
                continue;
            }
            if flag == "--fab-contact-classic" {
                fab_contact_classic = true;
                continue;
            }
            if flag == "--fab-fracture" {
                fab_fracture = true;
                fab_local = true;
                continue;
            }
            if flag == "--fab-fracture-shot" {
                let value = args
                    .next()
                    .ok_or("expected intact or a numeric Fab fracture seed")?;
                let value = value.to_str().ok_or("invalid Fab fracture shot")?;
                fab_fracture_shot = Some(if value == "intact" {
                    None
                } else {
                    Some(value.parse::<u32>()?)
                });
                fab_fracture = true;
                fab_local = true;
                continue;
            }
            if flag == "--fab-local" {
                fab_local = true;
                continue;
            }
            if flag == "--walk-check" || flag == "--tour-check" {
                walk_check = true;
                tour_check |= flag == "--tour-check";
                continue;
            }
            if flag == "--mute" {
                mute = true;
                continue;
            }
            if flag == "--sound-check" {
                sound_check = true;
                continue;
            }
            if flag == "--weather-demo" {
                weather_demo = true;
                continue;
            }
            if flag == "--solid-lab" {
                solid_lab_enabled = true;
                continue;
            }
            if flag == "--solid-check" {
                solid_check = true;
                continue;
            }
            if flag == "--solid-notch" {
                solid_notch = true;
                continue;
            }
            if flag == "--solid-cutaway" {
                solid_section = true;
                continue;
            }
            if flag == "--solid-stress" {
                solid_heat = solid_lab::Heat::Tension;
                continue;
            }
            if flag == "--solid-mises" {
                solid_heat = solid_lab::Heat::Mises;
                continue;
            }
            if flag == "--beam-lab" {
                beam_mode = true;
                continue;
            }
            if flag == "--beam-check" {
                beam_check = true;
                continue;
            }
            if flag == "--beam-stress" {
                beam_overlay = true;
                continue;
            }
            if flag == "--beam-dynamic" {
                beam_dynamic = true;
                continue;
            }
            if flag == "--beam-pulse" {
                beam_dynamic = true;
                beam_pulse = true;
                continue;
            }
            if flag == "--beam-uniform-material" {
                beam_notch = false;
                continue;
            }
            if flag == "--fracture-lab" || flag == "--fracture-check" {
                fracture_lab = true;
                fracture_check |= flag == "--fracture-check";
                continue;
            }
            if flag == "--collapse-demo" {
                collapse_demo = true;
                fracture_wall = true;
                fracture_lab = true;
                continue;
            }
            if flag == "--structural-load" {
                structural_mode = true;
                continue;
            }
            if flag == "--structural-overlay" {
                structural_overlay = true;
                continue;
            }
            if flag == "--structural-control" {
                structural_control = true;
                continue;
            }
            if matches!(
                flag.to_str(),
                Some(
                    "--deep-snow"
                        | "--deep-snow-flat"
                        | "--deep-snow-shot"
                        | "--deep-snow-overhead"
                        | "--deep-snow-classic"
                        | "--deep-snow-seam"
                        | "--deep-snow-roundtrip"
                        | "--deep-snow-fixed"
                        | "--deep-snow-mixed-seam"
                        | "--deep-snow-impact"
                        | "--deep-snow-impact-base"
                )
            ) {
                deep_snow = true;
                deep_snow_flat |= flag == "--deep-snow-flat";
                deep_snow_overhead |= flag == "--deep-snow-overhead";
                deep_snow_classic |= flag == "--deep-snow-classic";
                deep_snow_roundtrip |= flag == "--deep-snow-roundtrip";
                deep_snow_fixed |= flag == "--deep-snow-fixed";
                deep_snow_mixed |= flag == "--deep-snow-mixed-seam";
                if flag == "--deep-snow-impact" || flag == "--deep-snow-impact-base" {
                    deep_snow_impact = Some(flag == "--deep-snow-impact");
                }
                deep_snow_seam |= flag == "--deep-snow-seam"
                    || deep_snow_roundtrip
                    || deep_snow_mixed
                    || deep_snow_impact.is_some();
                deep_snow_shot |=
                    flag == "--deep-snow-shot" || deep_snow_overhead || deep_snow_seam;
                continue;
            }
            if flag == "--refuge-classic"
                || flag == "--refuge-shot"
                || flag == "--refuge-no-window-light"
            {
                refuge_classic |= flag == "--refuge-classic";
                refuge_shot |= flag == "--refuge-shot";
                refuge_no_window_light |= flag == "--refuge-no-window-light";
                continue;
            }
            if flag == "--snow-burial-clean" {
                burial_clean = true;
                continue;
            }
            if flag == "--snow-contact-off" {
                snow_contact_off = true;
                continue;
            }
            if flag == "--rubble-roles" {
                rubble_roles = true;
                continue;
            }
            if flag == "--fracture-restore-far" {
                fracture_restore_far = true;
                continue;
            }
            if flag == "--fracture-restore-check" {
                fracture_restore_check = true;
                continue;
            }
            if flag == "--fracture-proximity" {
                fracture_proximity = true;
                fracture_volume = true;
                collapse_demo = true;
                fracture_wall = true;
                fracture_lab = true;
                continue;
            }
            if flag == "--fracture-volume" {
                fracture_volume = true;
                continue;
            }
            if flag == "--fracture-cells" {
                fracture_cells = true;
                continue;
            }
            if flag == "--collapse-wake" {
                collapse_wake = true;
                continue;
            }
            if flag == "--collapse-chaos" {
                collapse_varied = true;
                collapse_chaos = true;
                continue;
            }
            if flag == "--collapse-varied" {
                collapse_varied = true;
                continue;
            }
            if flag == "--collapse-no-snow" {
                collapse_no_snow = true;
                continue;
            }
            if flag == "--fracture-wall" || flag == "--fracture-wall-baked" {
                fracture_lab = true;
                fracture_wall = true;
                fracture_wall_baked |= flag == "--fracture-wall-baked";
                continue;
            }
            if flag == "--eyes-off" {
                eyes_off = true;
                continue;
            }
            if flag == "--eyes-stats" {
                eyes_stats = true;
                continue;
            }
            if flag == "--torch" {
                torch = true;
                continue;
            }
            if flag == "--fracture-no-live-cut" {
                fracture_no_live_cut = true;
                continue;
            }
            if flag == "--fracture-flat" {
                fracture_flat = true;
                continue;
            }
            if flag == "--fracture-boxes" {
                fracture_boxes = true;
                continue;
            }
            if flag == "--no-fracture-fx" {
                fracture_fx = false;
                continue;
            }
            if flag == "--weather-dynamic" || flag == "--cloud-motion-off" {
                weather_dynamic |= flag == "--weather-dynamic";
                cloud_motion_off |= flag == "--cloud-motion-off";
                continue;
            }
            if flag == "--sky-shot" {
                sky_shot = true;
                continue;
            }
            if flag == "--ground-snow" || flag == "--ground-snow-off" {
                ground_snow = flag == "--ground-snow";
                continue;
            }
            if flag == "--refuge-interior"
                || flag == "--refuge-interior-start"
                || flag == "--refuge-interior-check"
            {
                refuge_interior = true;
                refuge_interior_check |= flag == "--refuge-interior-check";
                refuge_interior_start |= flag != "--refuge-interior";
                continue;
            }
            if flag == "--refuge-no-interior" {
                refuge_interior = false;
                refuge_interior_start = false;
                refuge_interior_check = false;
                continue;
            }
            if flag == "--refuge-wood-classic" {
                refuge_wood_classic = true;
                continue;
            }
            if flag == "--snow-banks-classic" {
                snow_banks_classic = true;
                continue;
            }
            if flag == "--snow-banks" || flag == "--snow-banks-off" {
                snow_banks = flag == "--snow-banks";
                continue;
            }
            if flag == "--snow-drifts" || flag == "--snow-drifts-off" {
                snow_drifts = flag == "--snow-drifts";
                continue;
            }
            if flag == "--snow-off" {
                snow_off = true;
                continue;
            }
            let value = args.next().ok_or("missing Nieves option value")?;
            match (flag.to_str(), value.to_str()) {
                (Some("--cycles"),Some(value)) if cycles.is_none() => {
                    cycles=Some(value.parse().ok().filter(|v|(1..=100).contains(v))
                        .ok_or("--cycles must be in 1..=100")?);
                }
                (Some("--assets"),Some("resident"))=>resident=true,
                (Some("--assets"),Some("streamed"))=>resident=false,
                (Some("--terrain"),Some("cache"))=>cache_ground=true,
                (Some("--terrain"),Some("rebuild"))=>cache_ground=false,
                (Some("--surface"),Some("pbr"))=>per_pixel=true,
                (Some("--surface"),Some("vertex"))=>per_pixel=false,
                (Some("--prop-material"),Some("pbr"))=>pbr_props=true,
                (Some("--prop-material"),Some("vertex"))=>pbr_props=false,
                (Some("--look"),Some("original"))=>polished=false,
                (Some("--look"),Some("polished"))=>polished=true,
                (Some("--capture"),Some(_)) if capture.is_none()=>capture=Some(PathBuf::from(value)),
                (Some("--solid-export"),Some(_)) if solid_export.is_none()=>solid_export=Some(PathBuf::from(value)),
                (Some("--solid-frame"),Some(value)) if solid_frame.is_none() => {
                    solid_frame=Some(value.parse::<u32>().ok().filter(|f|*f<=600).ok_or("--solid-frame needs 0..=600")?);
                }
                (Some("--fracture-variation"),Some(value)) if fracture_variation.is_none() => {
                    fracture_variation=Some(value.parse::<u32>().map_err(|_| "--fracture-variation needs an unsigned integer")?);
                }
                (Some("--fracture-save"),Some(value)) if fracture_save.is_none() => {
                    fracture_save=Some(PathBuf::from(value));
                }
                (Some("--solid-mesh"),Some(value)) if solid_grid.is_none() => {
                    use plusd_destruction::solid::Grid;
                    solid_grid=Some(match value{
                        "coarse"=>Grid::Coarse,"fine"=>Grid::Fine,"mirrored"=>Grid::Mirrored,
                        _=>return Err("--solid-mesh needs coarse, fine or mirrored".into()),
                    });
                }
                (Some("--solid-strain"),Some(value)) if solid_strain.is_none() => {
                    solid_strain=Some(value.parse::<f64>().ok().filter(|f|(0.0..=0.10).contains(f)).ok_or("--solid-strain needs 0.0..=0.10")?);
                }
                (Some("--solid-mode"),Some(value)) if solid_mode.is_none() => {
                    solid_mode=Some(match value{
                        "tension"=>solid_lab::Mode::Tension,
                        "compression"=>solid_lab::Mode::Compression,
                        "spin"=>solid_lab::Mode::Spin,
                        "rotated-tension"=>solid_lab::Mode::RotatedTension,
                        _=>return Err("--solid-mode needs tension, compression, spin or rotated-tension".into()),
                    });
                }
                (Some("--beam-frame"),Some(value)) if beam_frame.is_none() => {
                    beam_frame=Some(value.parse::<u32>().ok().filter(|f|*f<=600).ok_or("--beam-frame needs 0..=600")?);
                }
                (Some("--beam-force"),Some(value)) if beam_force.is_none() => {
                    beam_force=Some(value.parse::<f64>().ok().filter(|f|(0.0..=8000.0).contains(f)).ok_or("--beam-force needs 0..=8000 N")?);
                }
                (Some("--beam-spread"),Some(value)) if beam_spread.is_none() => {
                    beam_spread=Some(value.parse::<f64>().ok().filter(|f|(0.0..=2000.0).contains(f)).ok_or("--beam-spread needs 0..=2000 N/m")?);
                }
                (Some("--beam-point"),Some(value)) if beam_at.is_none() => {
                    beam_at=Some(value.parse::<f64>().ok().filter(|f|(0.1..=1.0).contains(f)).ok_or("--beam-point needs 0.1..=1.0 of the span")?);
                }
                (Some("--beam-material"),Some(value)) if beam_surface.is_none() => {
                    beam_surface=Some(match value{
                        "timber"=>beam_lab::Surface::Timber,
                        "stone"=>beam_lab::Surface::Stone,
                        "steel"=>beam_lab::Surface::Steel,
                        _=>return Err("--beam-material needs timber, stone or steel".into()),
                    });
                }
                (Some("--fracture-preview"),Some("intact"))=>{fracture_lab=true;fracture_preview=Some(FracturePreview::Intact);}
                (Some("--fracture-preview"),Some("broken"))=>{fracture_lab=true;fracture_preview=Some(FracturePreview::Broken);}
                (Some("--fracture-preview"),Some("impact"))=>{fracture_lab=true;fracture_preview=Some(FracturePreview::Impact);}
                (Some("--fracture-material"),Some(value)) if fracture_material.is_none() => {
                    use plusd_destruction::Material::*;
                    fracture_material=Some(match value{
                        "brick"=>Masonry,"stone"=>Stone,"wood"=>Timber,
                        _=>return Err("--fracture-material needs brick, stone or wood".into()),
                    });
                }
                (Some("--collapse-generation"),Some(value)) if collapse_generation.is_none() => {
                    collapse_generation=Some(value.parse().ok().filter(|n|(0..=999).contains(n))
                        .ok_or("--collapse-generation requires 0..=999")?);
                }
                (Some("--fracture-seed"),Some(value)) if fracture_seed.is_none() => {
                    fracture_seed=Some(if value=="random" {
                        random_seed_selected=true;
                        let seed=random_wall_seed()?;
                        eprintln!("Nieves fracture seed: {seed}");
                        seed
                    } else {
                        value.parse().map_err(|_|"--fracture-seed requires a u32 or random")?
                    });
                }
                (Some("--fracture-hit"),Some(value)) if fracture_hit.is_none() => {
                    use fracture_lab::HitPosition::*;
                    fracture_hit=Some(match value {
                        "left"=>Left,"center"=>Center,"right"=>Right,"high"=>High,
                        _=>return Err("--fracture-hit must be left, center, right or high".into()),
                    });
                }
                (Some("--fracture-power"),Some(value)) if fracture_power.is_none() => {
                    fracture_power=Some(value.parse().ok().filter(|v|(0.25..=8.0).contains(v))
                        .ok_or("--fracture-power requires 0.25..=8.0")?);
                }
                (Some("--structural-pressure"),Some(value)) if structural_pressure_pa.is_none() => {
                    structural_pressure_pa=Some(value.parse::<f64>().ok().filter(|x| (1.0..=100_000.0).contains(x)).ok_or("structural pressure must be 1..=100000 Pa")?);
                }
                (Some("--structural-stress"),Some(value)) if structural_stress.is_none() => {
                    structural_stress=Some(value.parse::<f64>().ok().filter(|x| (100.0..=1.0e7).contains(x)).ok_or("structural stress must be 100..=10000000 Pa")?);
                }
                (Some("--fracture-frame"),Some(value)) if fracture_frame.is_none() => {
                    fracture_lab=true;
                    fracture_frame=Some(value.parse::<u32>().ok().filter(|n|*n<=600)
                        .ok_or("--fracture-frame requires 0..=600 at 60 fps")?);
                }
                (Some("--forecast"),Some(value))=>forecast=Some(value.parse().ok().filter(|n|*n<=9999).ok_or("forecast must be in 0..=9999")?),
                (Some("--snow-load"),Some(value))=>snow_load=value.parse().ok().filter(|n|(1..=4).contains(n)).ok_or("snow-load must be in 1..=4")?,
                (Some("--wind-scale"),Some(value))=>wind_scale=value.parse().ok().filter(|n|(0.5..=3.0).contains(n)).ok_or("wind-scale must be in 0.5..=3")?,
                (Some("--snow-banks-shot"),Some(value))=>{
                    snow_banks_shot=Some(match value { "far"=>true,"near"=>false,
                        _=>return Err("--snow-banks-shot needs near or far".into()) });
                }
                (Some("--snow-drifts-shot"),Some(value))=>{
                    snow_drifts_shot=Some(match value { "refuge"=>true,"valley"=>false,
                        _=>return Err("--snow-drifts-shot needs refuge or valley".into()) });
                }
                (Some("--spindrift-shot"),Some(value))=>{
                    spindrift_shot=Some(match value { "sheltered"=>true,"open"=>false,
                        _=>return Err("--spindrift-shot needs sheltered or open".into()) });
                }
                (Some("--snow-burial-close"),Some(value))=>{
                    burial_close=Some(match value { "sheltered"=>0,"open"=>1,
                        _=>return Err("--snow-burial-close needs sheltered or open".into()) });
                }
                (Some("--snow-burial-shot"),Some(value))=>{
                    burial_shot=Some(value.parse().ok().filter(|v| *v <= plusd_game::WINTER_DEMO_SECONDS)
                        .ok_or("--snow-burial-shot needs elapsed demo seconds in 0..=64")?);
                    deep_snow=true;
                }
                (Some("--snow-surface"),Some(value))=>{
                    snow_surface=match value {
                        "auto"=>snow_surface::Mode::Auto, "powder"=>snow_surface::Mode::Powder,
                        "crust"=>snow_surface::Mode::Crust,_=>return Err("--snow-surface needs auto, powder or crust".into()),
                    };
                    deep_snow=true;
                }
                (Some("--snow-foley-export"),Some(value)) if snow_foley_export.is_none()=>{
                    snow_foley_export=Some(PathBuf::from(value));
                }
                (Some("--capture-yaw"),Some(value)) if capture_yaw.is_none()=>{
                    capture_yaw=Some(value.parse().ok().filter(|v|(-180.0..=180.0).contains(v))
                        .ok_or("--capture-yaw requires degrees in -180..=180")?);
                }
                (Some("--weather-at"),Some(value)) if weather_at.is_none()=>{
                    weather_at=Some(value.parse().ok().filter(|n|*n<=3600)
                        .ok_or("--weather-at requires whole seconds in 0..=3600")?);
                }
                _=>return Err("usage: plusd-vulkan --nieves <project> [--cycles 1..=100] [--assets resident|streamed] [--terrain cache|rebuild] [--surface pbr|vertex] [--prop-material pbr|vertex] [--fab-local] [--walk-check|--tour-check] [--look original|polished] [--mute|--sound-check] [--capture <png>] [--weather-demo|--weather-dynamic] [--weather-at <seconds>] [--cloud-motion-off] [--sky-shot] [--ground-snow|--ground-snow-off] [--spindrift-shot open|sheltered] [--snow-drifts|--snow-drifts-off] [--snow-drifts-shot refuge|valley] [--snow-banks|--snow-banks-off] [--snow-banks-classic] [--snow-banks-shot near|far] [--snow-off] [--snow-contact-off] [--deep-snow|--deep-snow-flat|--deep-snow-classic|--deep-snow-shot|--deep-snow-overhead|--deep-snow-seam|--deep-snow-roundtrip|--deep-snow-fixed|--deep-snow-mixed-seam|--deep-snow-impact|--deep-snow-impact-base] [--capture-yaw <deg>] [--refuge-classic|--refuge-wood-classic|--refuge-no-window-light] [--refuge-interior|--refuge-interior-start|--refuge-interior-check|--refuge-no-interior] [--refuge-shot] [--snow-surface auto|powder|crust] [--snow-burial-shot <0..64> [--snow-burial-close sheltered|open] [--snow-burial-clean]] [--snow-foley-export <wav>] [--solid-lab [--solid-mode tension|compression|spin|rotated-tension] [--solid-strain <fraction>] [--solid-mesh coarse|fine|mirrored] [--solid-notch] [--solid-cutaway] [--solid-stress|--solid-mises] [--solid-frame <0..600>|--solid-check] [--solid-export <json>]] [--beam-lab [--beam-force <N>] [--beam-spread <N/m>] [--beam-point <fraction>] [--beam-material timber|stone|steel] [--beam-uniform-material] [--beam-dynamic|--beam-pulse] [--beam-stress] [--beam-frame <0..600>|--beam-check]] [--fracture-lab|--fracture-check] [--fracture-wall|--fracture-wall-baked|--collapse-demo] [--fracture-material brick|stone|wood] [--collapse-no-snow] [--collapse-varied|--collapse-chaos] [--collapse-generation 0..=999] [--collapse-wake] [--fracture-cells|--fracture-volume] [--structural-load [--structural-stress <Pa>] [--structural-pressure <Pa>] [--structural-overlay] [--structural-control]] [--fracture-seed <u32|random>] [--fracture-no-live-cut] [--fracture-hit left|center|right|high] [--fracture-power 0.25..=8] [--fracture-preview intact|broken|impact|--fracture-frame 0..=600] [--no-fracture-fx] [--fracture-boxes|--fracture-flat] [--forecast 0..=9999] [--snow-load 1..=4] [--wind-scale 0.5..=3] [--eyes-off|--eyes-stats] [--torch]".into())
            }
        }
        if refuge_interior
            && (!polished
                || !pbr_props
                || !per_pixel
                || refuge_classic
                || cycles.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab
                || walk_check)
        {
            return Err("--refuge-interior needs the polished PBR walking scene".into());
        }
        if refuge_interior_check
            && (capture.is_none()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || burial_shot.is_some()
                || snow_banks_shot.is_some()
                || snow_drifts_shot.is_some()
                || spindrift_shot.is_some())
        {
            return Err("--refuge-interior-check needs a dedicated --capture".into());
        }
        if walk_check && cycles.is_some() {
            return Err("--walk-check is separate from --cycles".into());
        }
        if sound_check && (!walk_check || mute || !polished) {
            return Err("--sound-check requires a polished guided walk with sound enabled".into());
        }
        if capture.is_some() && (walk_check || cycles.is_some()) {
            return Err("--capture is a separate static camera run".into());
        }
        if snow_banks && (!polished || !per_pixel || cycles.is_some()) {
            return Err("--snow-banks needs the polished PBR scene".into());
        }
        if snow_banks_shot.is_some()
            && (capture.is_none()
                || !polished
                || !per_pixel
                || spindrift_shot.is_some()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || snow_drifts_shot.is_some()
                || burial_shot.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab)
        {
            return Err("--snow-banks-shot needs a dedicated outdoor capture".into());
        }
        if snow_drifts && (!polished || !per_pixel || cycles.is_some()) {
            return Err("--snow-drifts needs the polished PBR scene".into());
        }
        if snow_drifts_shot.is_some()
            && (capture.is_none()
                || !polished
                || !per_pixel
                || spindrift_shot.is_some()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || burial_shot.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab)
        {
            return Err("--snow-drifts-shot needs a dedicated outdoor capture".into());
        }
        if spindrift_shot.is_some()
            && (capture.is_none()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || burial_shot.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab)
        {
            return Err("--spindrift-shot needs a dedicated outdoor capture".into());
        }
        if sky_shot
            && (capture.is_none()
                || deep_snow_shot
                || burial_shot.is_some()
                || refuge_shot
                || fracture_lab
                || solid_lab_enabled
                || beam_mode)
        {
            return Err("--sky-shot needs a separate outdoor capture".into());
        }
        if weather_dynamic && weather_at.is_none() {
            weather_demo = true;
        }
        if !weather_dynamic
            && (cloud_motion_off || weather_at.is_some_and(|n| n > plusd_game::WINTER_DEMO_SECONDS))
        {
            return Err("long snapshots and cloud controls require --weather-dynamic".into());
        }
        if (weather_demo || weather_at.is_some())
            && (!polished
                || !per_pixel
                || cycles.is_some()
                || (weather_demo && weather_at.is_some())
                || (weather_demo && capture.is_some()))
        {
            return Err("weather needs the polished PBR walk; capture with --weather-at and keep --cycles unchanged".into());
        }
        if deep_snow && (!polished || cycles.is_some())
            || deep_snow_shot
                && (capture.is_none() || fracture_lab || solid_lab_enabled || beam_mode)
        {
            return Err(
                "deep snow needs polished Nieves; the snow shot needs a plain walking capture"
                    .into(),
            );
        }
        if (burial_clean || burial_close.is_some()) && burial_shot.is_none()
            || burial_shot.is_some()
                && (capture.is_none()
                    || refuge_shot
                    || deep_snow_shot
                    || fracture_lab
                    || beam_mode
                    || solid_lab_enabled)
        {
            return Err("--snow-burial-shot needs its own outdoor capture".into());
        }
        if refuge_shot
            && (capture.is_none()
                || deep_snow_shot
                || fracture_lab
                || beam_mode
                || solid_lab_enabled)
        {
            return Err("--refuge-shot needs a dedicated outdoor capture".into());
        }
        if capture_yaw.is_some() && capture.is_none() {
            return Err("--capture-yaw requires --capture".into());
        }
        if !solid_lab_enabled
            && (solid_mode.is_some()
                || solid_strain.is_some()
                || solid_grid.is_some()
                || solid_frame.is_some()
                || solid_export.is_some()
                || solid_check
                || solid_notch
                || solid_section
                || solid_heat != solid_lab::Heat::Off)
        {
            return Err("solid options require --solid-lab".into());
        }
        if solid_lab_enabled
            && (beam_mode
                || fracture_lab
                || cycles.is_some()
                || walk_check
                || solid_frame.is_some() != capture.is_some()
                || (solid_export.is_some() && solid_frame.is_none())
                || (solid_check && capture.is_some()))
        {
            return Err(
                "solid lab is separate from beam and wall physics; captures require --solid-frame"
                    .into(),
            );
        }
        if !beam_mode
            && (beam_frame.is_some()
                || beam_check
                || beam_force.is_some()
                || beam_spread.is_some()
                || beam_at.is_some()
                || beam_surface.is_some()
                || beam_overlay
                || !beam_notch
                || beam_dynamic)
        {
            return Err("beam options require --beam-lab".into());
        }
        if beam_mode
            && (fracture_lab
                || cycles.is_some()
                || walk_check
                || beam_frame.is_some() != capture.is_some()
                || (beam_check && capture.is_some()))
        {
            return Err("beam lab is separate from fracture, tour and cycles; captures require --beam-frame".into());
        }
        if fracture_frame.is_some() {
            if fracture_preview.is_some() || capture.is_none() {
                return Err(
                    "--fracture-frame needs --capture and cannot mix with --fracture-preview"
                        .into(),
                );
            }
            fracture_preview = Some(FracturePreview::Impact);
        }
        if fracture_lab
            && (!polished
                || cycles.is_some()
                || walk_check
                || (capture.is_some() && fracture_preview.is_none() && !fracture_restore_check)
                || (fracture_preview.is_some() && (capture.is_none() || fracture_check)))
        {
            return Err("fracture lab is a separate polished walking route; use --fracture-preview with --capture".into());
        }
        if fracture_proximity
            && (structural_mode || fracture_preview.is_some() || fracture_wall_baked)
        {
            return Err("--fracture-proximity is a walking mode for the procedural 3D wall".into());
        }
        if fracture_check && capture.is_some() {
            return Err("fracture checking and capture are separate".into());
        }
        if (forecast.is_some() || snow_load > 1 || wind_scale != 1.0)
            && !weather_demo
            && weather_at.is_none()
        {
            return Err("--forecast and --snow-load require a weather mode".into());
        }
        if (eyes_off || eyes_stats || torch) && !fracture_lab {
            return Err("eye rule switches are for the fracture lab".into());
        }
        if collapse_varied && !collapse_demo {
            return Err("--collapse-varied needs --collapse-demo".into());
        }
        if fracture_variation.is_some() && !fracture_volume {
            return Err("--fracture-variation needs volumetric fracture".into());
        }
        if rubble_roles && !fracture_proximity {
            return Err("--rubble-roles requires --fracture-proximity".into());
        }
        if (fracture_save.is_some()
            && (!fracture_proximity
                || random_seed_selected
                || (collapse_varied && (!collapse_chaos || fracture_seed.is_none()))))
            || (fracture_restore_check && (fracture_save.is_none() || fracture_check))
            || (fracture_restore_far && !fracture_restore_check)
        {
            return Err("ruins save needs --fracture-proximity and a stable recipe; restore check is separate".into());
        }
        collapse_varied |= collapse_demo
            && fracture_save.is_none()
            && (random_seed_selected
                || fracture_seed.is_none() && capture.is_none() && !fracture_check);
        if fracture_volume && (!collapse_demo || fracture_no_live_cut || fracture_cells) {
            return Err(
                "--fracture-volume needs live collapse and is separate from the XY cell control"
                    .into(),
            );
        }
        if (structural_mode && !fracture_volume)
            || ((structural_stress.is_some()
                || structural_overlay
                || structural_pressure_pa.is_some())
                && !structural_mode)
            || (structural_pressure_pa.is_some() && fracture_check)
            || (structural_control && (!structural_mode || fracture_frame.is_none()))
        {
            return Err(
                "structural load needs --fracture-volume; control needs --fracture-frame".into(),
            );
        }
        if fracture_cells && (!collapse_demo || fracture_no_live_cut) {
            return Err("--fracture-cells needs --collapse-demo and live fracture".into());
        }
        if collapse_wake && (!collapse_demo || fracture_frame.is_none_or(|n| n < 60)) {
            return Err(
                "--collapse-wake is a diagnostic for collapse captures at frame 60 or later".into(),
            );
        }
        if collapse_generation.is_some()
            && (!collapse_varied || capture.is_none() && !(collapse_chaos && fracture_check))
        {
            return Err("--collapse-generation needs a varied collapse capture".into());
        }
        if (collapse_no_snow || fracture_material.is_some()) && !collapse_demo {
            return Err("material and new snow controls require --collapse-demo".into());
        }
        if collapse_demo && fracture_wall_baked {
            return Err(
                "--collapse-demo requires the generated wall, not the baked control".into(),
            );
        }
        if fracture_no_live_cut && (!fracture_wall || fracture_wall_baked) {
            return Err("--fracture-no-live-cut is for the generated wall".into());
        }
        if fracture_seed.is_some() && (!fracture_wall || fracture_wall_baked) {
            return Err("--fracture-seed is for the generated wall".into());
        }
        if fracture_hit.is_some()
            && (!fracture_wall
                || (fracture_preview.is_none() && !(fracture_check && structural_mode)))
        {
            return Err("--fracture-hit is for wall captures; in-game aim the camera".into());
        }
        if fracture_power.is_some() && (!fracture_wall || fracture_check) {
            return Err(
                "--fracture-power is for free play and captures, not the walking check".into(),
            );
        }
        if fracture_flat && !fracture_wall {
            return Err("--fracture-flat is only for the imported wall".into());
        }
        if fracture_wall && (eyes_stats || fracture_boxes) {
            return Err(
                "the imported wall uses its cooked triangles, not the workshop box route".into(),
            );
        }
        if eyes_stats && (eyes_off || (!fracture_check && capture.is_none())) {
            return Err(
                "--eyes-stats requires an enabled eye rule and a diagnostic capture or check"
                    .into(),
            );
        }
        Ok(Self {
            directory,
            eyes_off,
            eyes_stats,
            torch,
            solid: solid_lab_enabled.then_some(solid_lab::Config {
                mode: solid_mode.unwrap_or_default(),
                strain: solid_strain.unwrap_or(0.06),
                notched: solid_notch,
                grid: solid_grid.unwrap_or_default(),
                section: solid_section,
                heat: solid_heat,
            }),
            solid_frame,
            solid_export,
            solid_check,
            beam: beam_mode.then_some(beam_lab::Config {
                force_n: beam_force.unwrap_or(1800.),
                spread_n_m: beam_spread.unwrap_or(0.),
                at: beam_at.unwrap_or(1.),
                surface: beam_surface.unwrap_or_default(),
                overlay: beam_overlay,
                notch: beam_notch,
                dynamic: beam_dynamic,
                pulse: beam_pulse,
            }),
            beam_frame,
            beam_check,
            fracture_lab,
            fracture_wall,
            fracture_wall_baked,
            collapse_demo,
            collapse_varied,
            collapse_chaos,
            collapse_generation,
            collapse_wake,
            fracture_cells,
            fracture_volume,
            fracture_proximity,
            fracture_variation,
            rubble_roles,
            fracture_save,
            fracture_restore_check,
            fracture_restore_far,
            structural_load: structural_mode.then_some(structural_stress.unwrap_or(38_000.0)),
            structural_control,
            structural_reserve: structural_stress.is_none(),
            structural_pressure_pa,
            structural_overlay,
            collapse_no_snow,
            fracture_material,
            fracture_no_live_cut,
            fracture_seed,
            fracture_hit,
            fracture_power,
            fracture_check,
            fracture_preview,
            fracture_frame,
            fracture_fx,
            fracture_boxes,
            fracture_flat,
            forecast,
            snow_load,
            wind_scale,
            snow_off,
            snow_contact_off,
            deep_snow,
            deep_snow_flat,
            deep_snow_shot,
            deep_snow_overhead,
            deep_snow_classic,
            deep_snow_seam,
            deep_snow_roundtrip,
            deep_snow_fixed,
            deep_snow_mixed,
            deep_snow_impact,
            snow_surface,
            burial_shot,
            burial_close,
            burial_clean,
            snow_foley_export,
            refuge_classic,
            refuge_wood_classic,
            refuge_interior,
            refuge_interior_start,
            refuge_interior_check,
            refuge_shot,
            refuge_no_window_light,
            capture_yaw,
            weather_demo,
            weather_dynamic,
            cloud_motion_off,
            sky_shot,
            ground_snow,
            spindrift_shot,
            snow_drifts,
            snow_drifts_shot,
            snow_banks,
            snow_banks_classic,
            snow_banks_shot,
            weather_at,
            walk_check,
            capture,
            tour_check,
            polished,
            mute,
            sound_check,
            cycles,
            per_pixel,
            pbr_props,
            fab_local,
            fab_contact_classic,
            snow_mold,
            snow_mold_islands,
            snow_mold_seed,
            snow_mold_shot,
            snow_step_classic,
            snow_step_shot,
            snow_step_audio,
            refuge_finish,
            refuge_finish_shot,
            refuge_draft_shot,
            refuge_wet_shot,
            refuge_lamp_shot,
            refuge_map_shot,
            service_shot,
            service_wav,
            service_no_bloom,
            studio_legacy,
            studio_walk,
            cup_shot,
            corner_shot,
            focus_shot,
            focus_flat,
            practical_flat,
            storm_art_flat,
            practical_shot,
            night_cycle,
            solar_hour,
            day_length,
            night_shot,
            night_door_closed,
            night_fog_off,
            night_legacy_lights,
            art_shot,
            art_plain,
            art_mask,
            art_close,
            art_studio,
            service_off,
            refuge_door_wav,
            fab_contact_shot,
            fab_fracture,
            fab_fracture_shot,
            resident,
            cache_ground,
        })
    }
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
    let mut service_link = service::Link::default();
    if options.night_shot
        && (options.capture.is_none()
            || scene.service.is_none()
            || !manual
            || options.service_shot.is_some())
    {
        return Err(
            "--night-shot requires a configured service link, manual mode and --capture".into(),
        );
    }
    let mut service_replay = options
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
    let mut solar_elapsed = 0.0_f64;
    let mut studio_walk_start: Option<[f32; 2]> = None;
    let mut studio_walk_displacement = 0.0_f32;
    let mut solar_frame = None;
    let mut eye_response = night::Eye::default();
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
    let mut night_report = None;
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
    let mut fab_rock = options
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
    let mut prop_maps = scene.prop_maps.take();
    let mut surface_maps = scene.surface_maps.take();
    let scene = Arc::new(scene);
    let mut room = options
        .refuge_interior
        .then(|| refuge_room::Room::new(&scene))
        .transpose()?;
    let mut boot_water = wet_trail::WetTrail::default();
    let mut wet_compare_time = None;
    let mut room_check_phase = 0;
    let mut room_ready_frame = None;
    let worker_limit = atlas_workers::configured_count()?;
    let workers = PageWorkers::new(worker_limit)?;
    let mut position = if manual {
        scene.targets[0]
    } else {
        scene.midpoint
    };
    let mut first_ground = Some(scene.ground(position, &workers)?);
    let preload = if options.resident {
        [Some(scene.props(0)?), Some(scene.props(1)?)]
    } else if manual {
        [Some(scene.props(0)?), None]
    } else {
        [None, None]
    };
    let mut preload = preload;
    let mut loaded = preload.each_ref().map(Option::is_some);
    let mut run = options.cycles.map(Run::new);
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
    let mut pending: Option<Pending> = None;
    let mut arrival: Option<Arrival> = None;
    let mut index = 0;
    let mut ready_size = None;
    let mut frames = 0u32;
    let mut capture_written = false;
    let limit = std::env::var("PLUSD_VK_FRAMES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let mut finished = false;
    let mut checkpoint = 0;
    let mut forecast = options.forecast.unwrap_or_else(|| {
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
    let mut weather = if options.weather_dynamic {
        plusd_game::WinterFront::dynamic(scene.seed, forecast)
    } else {
        plusd_game::WinterFront::forecast(scene.seed, forecast)
    }
    .with_wind_scale(options.wind_scale);
    let mut snow_contact = polished && !options.snow_contact_off;
    let mut deep_relief = options.deep_snow && !options.deep_snow_flat;
    let mut sole_polish = options.deep_snow && !options.deep_snow_classic;
    let snow_policy = if options.deep_snow_mixed {
        deep_snow::Policy::MixedProbe
    } else if options.deep_snow_fixed || options.deep_snow_shot || options.burial_shot.is_some() {
        deep_snow::Policy::Fixed
    } else {
        deep_snow::Policy::Adaptive
    };
    let mut snow_detail = deep_snow::Detail::default();
    let mut bank_detail = None;
    let mut snow_patch = if options.burial_shot.is_some() {
        deep_snow::Patch::burial_probe(&scene)
    } else {
        deep_snow::Patch::new(&scene, 0, options.collapse_demo)
    };
    let mut rubble_cue = None;
    let mut boot_puffs = [0u32; 2];
    let mut snow_steps = [0u32; 3];
    let mut boot_puff: Option<(plusd_vulkan::FractureBurst, Instant)> = None;
    let mut seam_time = None;
    let mut seam_packet = None;
    let mut seam_phase = 0u8;
    let mut seam_capture_frame = 32u32;
    let mut seam_validated = false;
    let mut lab = if options.fracture_lab {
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
    let mut beam = options
        .beam
        .map(|c| beam_lab::Lab::new(&scene, c))
        .transpose()?;
    let mut solid = options
        .solid
        .map(|c| solid_lab::Lab::new(&scene, c))
        .transpose()?;
    let mut beam_shot_ready = false;
    let mut beam_clock = None;
    let mut beam_gaps = Vec::with_capacity(280);
    let mut torch = options.torch;
    let mut fracture_check = options
        .fracture_check
        .then(fracture_lab::FractureCheck::default);
    let mut fracture_finished = false;
    let mut fracture_preview_ready = false;
    let mut collision_view = Vec::with_capacity(144);
    let mut weather_start = None;
    let mut dynamic_clock = (None::<Instant>, 0.0f64);
    let mut last_weather = None;
    let mut portal_crossed = false;
    let mut walk_last = None;
    let mut impact_submit = Vec::with_capacity(6);
    let mut impact_frame_gaps = Vec::with_capacity(6);
    let mut impact_benchmark_frames = 0_u32;
    let mut walk_gaps: Vec<f64> = Vec::new();
    plusd_window::run_with_capture_size(
        WindowConfig {
            title: "PlusD | Nieves · Vulkan nativo",
            logical_size: scene.size,
        },
        options.practical_shot.is_some(),
        |window, event| {
            match event {
                Event::Ready => {
                    if runtime.is_some() {
                        return Ok(());
                    }
                    let mut config = plusd_vulkan::validation_from_env();
                    config.presentation = true;
                    let context = Context::new(config)?;
                    let adapter = context.summary();
                    let mut gpu = Present::new(context, window.clone(), window.drawable_size())?;
                    let ground = first_ground.take().ok_or("missing Nieves start terrain")?;
                    let terrain_atlas = surface_maps.take();
                    let prop_atlas = prop_maps.take();
                    gpu.set_winter_scene(
                        &ground.mesh.vertices,
                        &ground.mesh.indices,
                        &scene.lights,
                        if manual { &scene.light_blockers } else { &[] },
                        terrain_atlas
                            .as_ref()
                            .map(|maps| maps.each_ref().map(Vec::as_slice)),
                        prop_atlas
                            .as_ref()
                            .map(|maps| maps.each_ref().map(Vec::as_slice)),
                        polished.then(|| plusd_vulkan::WinterLook {
                            origins: scene.origins,
                            contacts: scene.contacts.each_ref().map(Vec::as_slice),
                        }),
                    )?;
                    gpu.set_winter_contact_look(snow_contact);
                    gpu.set_winter_refuge_finish(finish >= 2, finish >= 4);
                    gpu.set_winter_deep_relief(deep_relief);
                    gpu.set_winter_sole_polish(sole_polish);
                    if options.snow_banks {
                        bank_detail = Some(snow_banks::Detail::upload(
                            &mut gpu,
                            &scene,
                            0,
                            options.deep_snow,
                            options.snow_banks_classic,
                        )?);
                    }
                    if options.deep_snow {
                        snow_detail.reset(deep_snow::upload(
                            &mut gpu,
                            &scene,
                            0,
                            snow_patch,
                            snow_policy,
                        )?);
                    }
                    if (options.weather_demo || options.weather_at.is_some()) && !options.snow_off {
                        gpu.set_winter_snow_seed(Some(scene.seed));
                        gpu.set_winter_snow_load(options.snow_load);
                    }
                    eprintln!(
                        "Nieves ash props: {} material tiles | {} local scans | atlas CPU {:.2} ms",
                        scene.prop_tiles, scene.local_props, scene.prop_preparation_ms
                    );
                    let mut eyes = [None; 2];
                    if manual && options.cache_ground {
                        gpu.remember_initial_static_ground(0)?;
                        eyes[0] = Some(ground.eye);
                    }
                    if options.ground_snow {
                        let (rect, grid) = spindrift::grid(&scene, 0)?;
                        gpu.set_winter_ground_snow(rect, &grid);
                    }
                    let walk = if manual {
                        let start = if options.refuge_interior_start
                            && let Some(room) = &room
                        {
                            room.start()
                        } else if options.refuge_shot {
                            let [x, z] = scene.refuge_position;
                            [x + 5.15, z + 12.70]
                        } else if options.deep_snow_shot {
                            deep_snow::camera(&scene, options.deep_snow_overhead)
                        } else if options.solid.is_some() {
                            solid_lab::Lab::camera(&scene).0
                        } else if options.beam.is_some() {
                            beam_lab::Lab::camera(&scene).0
                        } else if options.fracture_restore_check {
                            let z = if options.fracture_restore_far {
                                fracture_lab::DISTANT_PROBE_M
                            } else if options.capture.is_some() {
                                7.2
                            } else {
                                3.3
                            };
                            fracture_lab::Lab::test_point(&scene, 0, z)
                        } else if options.fracture_proximity && options.fracture_check {
                            fracture_lab::Lab::test_point(&scene, 0, 25.5)
                        } else if options.fracture_preview.is_some() {
                            fracture_lab::Lab::test_point(&scene, 0, 7.2)
                        } else {
                            scene.spawn
                        };
                        let mut walk = Walk::new(
                            scene.targets[0].map(|v| v as f32),
                            start,
                            scene.floor(start).ok_or("invalid Nieves walking spawn")?,
                        );
                        if options.refuge_interior_start
                            && let Some(room) = &room
                        {
                            let [x, z] = room.world_xz([1.0, 2.6]);
                            walk.face([x, z]);
                        }
                        if let Some(sheltered) = options.spindrift_shot {
                            walk = spindrift::probe(&scene, sheltered)?;
                        } else if let Some(far) = options.snow_banks_shot {
                            walk = snow_banks::camera(&scene, far)?;
                        } else if let Some(refuge) = options.snow_drifts_shot {
                            walk = snow_drifts::camera(&scene, refuge)?;
                        } else if options.sky_shot {
                            let [x, z] = scene.refuge_position;
                            walk.face([x + 1.2, z]);
                            walk.set_photo_pose(2.45, -0.28);
                        } else if options.burial_shot.is_some() {
                            walk = deep_snow::burial_camera(&scene, options.burial_close)?;
                        } else if options.refuge_shot {
                            let [x, z] = scene.refuge_position;
                            walk.face([x + 0.35, z + 0.4]);
                            walk.set_photo_pose(4.5, 0.18);
                        } else if options.deep_snow_seam {
                            walk = deep_snow::seam_camera(&scene, 0)?;
                        } else if options.deep_snow_shot {
                            deep_snow::aim(&mut walk, &scene, options.deep_snow_overhead);
                        } else if options.solid.is_some() {
                            walk.face(solid_lab::Lab::camera(&scene).1);
                        } else if options.beam.is_some() {
                            walk.face(beam_lab::Lab::camera(&scene).1);
                        } else if options.fracture_restore_check {
                            let [x, z] = fracture_lab::Lab::anchor(&scene, 0);
                            walk.face([x, z + 2.20]);
                        } else if options.fracture_preview.is_some() {
                            walk.face(fracture_lab::Lab::anchor(&scene, 0));
                        }
                        if let Some(stage) = options.refuge_draft_shot
                            && let Some(r) = &mut room
                        {
                            walk = r.door_camera(&scene)?;
                            if stage != 0 {
                                r.aim_door(&mut walk);
                                if r.interact(&walk) != Some(refuge_room::Use::Door) {
                                    return Err("door camera failed to open the leaf".into());
                                }
                                for _ in 0..40 {
                                    r.tick(1.0 / 60.0, walk.position());
                                }
                                let _ = r.take_cue();
                                walk = r.door_camera(&scene)?;
                            }
                        }
                        if let Some(open) = options.refuge_map_shot
                            && let Some(r) = &mut room
                        {
                            walk = r.map_camera(&scene, open)?;
                            println!(
                                "{}",
                                json!({"type":"nieves_route","visible":r.reading_map(),
                                "start":scene.refuge_position,"portal":scene.origins[0],"arrival":scene.targets[1],"relay":scene.relay_position})
                            );
                        }
                        if let Some((on, side)) = options.refuge_lamp_shot
                            && let Some(r) = &mut room
                        {
                            walk = r.lamp_camera(&scene, on, side)?;
                        }
                        if let Some((dry, age)) = options.refuge_wet_shot
                            && let Some(r) = &mut room
                        {
                            wet_compare_time =
                                Some(wet_probe::run(&scene, r, &mut boot_water, dry, age)?);
                            walk = wet_probe::camera(&scene, r)?;
                        }
                        if options.snow_step_shot {
                            walk = snow_step_probe::camera(&scene)?;
                        }
                        if options.snow_mold_shot {
                            walk = scene.snow_mold_camera()?;
                        }
                        if options.refuge_finish_shot {
                            walk = scene.refuge_finish_camera()?;
                        }
                        if let Some(entry) = options.fab_contact_shot {
                            walk = scene.fab_contact_camera(entry)?;
                        }
                        if options.fab_fracture_shot.is_some()
                            && let Some(rock) = &fab_rock
                        {
                            walk = rock.camera(&scene)?;
                        }
                        if let Some(yaw) = options.capture_yaw {
                            let (s, c) = yaw.to_radians().sin_cos();
                            walk.face([start[0] - s, start[1] - c]);
                        }
                        Some(walk)
                    } else {
                        None
                    };
                    let sound = if polished
                        && !options.mute
                        && (!options.walk_check || options.sound_check)
                        && options.capture.is_none()
                        && !options.fracture_check
                    {
                        match sound::Sound::open(scene.service.is_some()) {
                            Ok(sound) => Some(sound),
                            Err(err) if options.sound_check => return Err(err),
                            Err(err) => {
                                eprintln!("Nieves sound unavailable: {err}");
                                None
                            }
                        }
                    } else {
                        None
                    };
                    let mut state = Runtime {
                        gpu,
                        eye: ground.eye,
                        walk,
                        tracks: polished.then(|| tracks::Tracks::new(options.deep_snow)),
                        sound,
                        cache_ground: options.cache_ground,
                        eyes,
                    };
                    if let Some(rock) = &mut fab_rock {
                        rock.upload(&mut state.gpu)?;
                        if let Some(Some(seed)) = options.fab_fracture_shot {
                            let settled = Instant::now() - Duration::from_secs(1);
                            if !rock.hit(
                                &scene,
                                state.walk.as_ref().ok_or("missing Fab camera")?,
                                &mut state.gpu,
                                settled,
                                Some(seed),
                            )? {
                                return Err("Fab test camera did not fracture the scan".into());
                            }
                        }
                    }
                    for (target, props) in preload.iter_mut().enumerate() {
                        if let Some(props) = props.take() {
                            let (models, read_decode, assemble, submit) =
                                state.load_props(target, props)?;
                            if !manual {
                                println!(
                                    "{}",
                                    json!({
                                        "type":"nieves_preload","sector":LABELS[target],"models_loaded":models,
                                        "read_decode_ms":read_decode,"model_assemble_cpu_ms":assemble,"model_submit_cpu_ms":submit
                                    })
                                );
                            }
                        }
                    }
                    if manual {
                        state.gpu.select_static_props(0)?;
                    }
                    let size = state.gpu.extent();
                    eprintln!(
                        "Nieves ash: {adapter} | {}x{} | {} pages | {worker_limit} workers",
                        size[0], size[1], ground.pages
                    );
                    if let Some(run) = &run {
                        println!(
                            "{}",
                            json!({
                                "type":"nieves_config","level":"Nieves - Paso del Viento","mode":if options.resident {"resident"} else {"streamed"},
                                "api":"vulkan-ash","adapter":adapter,"resolution":size,"seed":scene.seed,
                                "cycles":run.cycles,"worker_limit":worker_limit,"targets_m":scene.targets,
                                "models_per_sector":scene.counts,"settle_frames_per_jump":20,
                                "terrain_selector":"cpu-distance-preview","materials":if options.per_pixel {"snow-rock-pbr"} else {"vertex-control"},"terrain_cache":options.cache_ground,
                                "prop_material":if options.pbr_props {"pbr"} else {"vertex-control"},
                                "prop_atlas_tiles":scene.prop_tiles,"fab_local_models":scene.local_props,
                                "prop_atlas_cpu_ms":scene.prop_preparation_ms
                            })
                        );
                    }
                    ready_size = Some(size);
                    weather_start = Some(Instant::now());
                    runtime = Some(state);
                    if manual {
                        window.set_title(
                            if options.solid.is_some() {
                                "PlusD | Nieves - Solido FEM | R: carga/descarga | B: reiniciar | F8: seccion | F9: tensiones"
                            } else if options.beam.is_some() {
                                "PlusD | Nieves - Viga FEM | R: carga y descarga | B: reiniciar | F9: tensiones"
                            } else if options.structural_pressure_pa.is_some() {
                                "PlusD | Nieves - Presion | R: aplicar carga | B: rehacer | F9: mapa de cargas"
                            } else if options.structural_load.is_some() {
                                "PlusD | Nieves - Estructura | R: quitar apoyo | B: rehacer | F9: mapa de cargas"
                            } else if options.fracture_lab {
                                "PlusD | Nieves - Fractura | P: empujar | R: romper | B: rehacer | F8: linterna"
                            } else if fab_rock.is_some() {
                                "PlusD | Nieves - Roca Fab | R: romper al apuntar | B: rehacer | F: usar | E: cruzar"
                            } else if room.is_some() {
                                "PlusD | Nieves - Refugio | WASD: caminar | clic: mirar | F: usar | E: cruzar"
                            } else {
                                "PlusD | Nieves - Refugio | WASD: caminar | clic: mirar | F6: altura | E: cruzar"
                            },
                        );
                    }
                    window.request_redraw();
                }
                Event::RedrawRequested => {
                    if capture_written {
                        return Ok(());
                    }
                    let Some(state) = runtime.as_mut() else {
                        return Ok(());
                    };
                    let frame_start = Instant::now();
                    let size = window.drawable_size();
                    if !manual && ready_size != Some(size) {
                        return Err("Nieves benchmark interrupted: drawable size changed".into());
                    }
                    if size.contains(&0) {
                        if let Some(walk) = &mut state.walk {
                            walk.clear_input();
                        }
                        return Ok(());
                    }
                    if pending
                        .as_ref()
                        .is_some_and(|p| p.requested.elapsed() >= Duration::from_secs(30))
                    {
                        return Err("Nieves timed out waiting for prepared sector".into());
                    }
                    if pending.is_some() {
                        let prepared = if pending
                            .as_ref()
                            .is_some_and(|p| state.eyes[p.index].is_some() && loaded[p.index])
                        {
                            Ok(Ok(Ready {
                                ground: None,
                                props: None,
                                payload_ms: 0.0,
                            }))
                        } else {
                            ready.try_recv()
                        };
                        match prepared {
                            Ok(Ok(result)) => {
                                let request = pending.take().expect("pending checked");
                                index = request.index;
                                let target = scene.targets[index];
                                arrival = Some(state.activate(request, result, position, target)?);
                                position = target;
                                if options.snow_banks {
                                    bank_detail = Some(snow_banks::Detail::upload(
                                        &mut state.gpu,
                                        &scene,
                                        index,
                                        options.deep_snow,
                                        options.snow_banks_classic,
                                    )?);
                                }
                                if options.deep_snow {
                                    boot_puff = None;
                                    state.gpu.set_step_snow_burst(None);
                                    snow_patch =
                                        deep_snow::Patch::new(&scene, index, options.collapse_demo);
                                    snow_detail.reset(deep_snow::upload(
                                        &mut state.gpu,
                                        &scene,
                                        index,
                                        snow_patch,
                                        snow_policy,
                                    )?);
                                }
                                if options.ground_snow {
                                    let (rect, grid) = spindrift::grid(&scene, index)?;
                                    state.gpu.set_winter_ground_snow(rect, &grid);
                                }
                                loaded[index] = true;
                                if options.deep_snow_roundtrip && seam_phase == 2 && index == 0 {
                                    state.walk = Some(deep_snow::seam_camera(&scene, 0)?);
                                    seam_phase = 3;
                                    seam_capture_frame = frames.saturating_add(32);
                                }
                                if manual {
                                    window.set_title(&format!(
                                        "PlusD | Nieves - {} | WASD: caminar | clic: mirar | F: usar | F6: altura | E: cruzar",
                                        LABELS[index]
                                    ));
                                }
                            }
                            Ok(Err(err)) => return Err(err.into()),
                            Err(mpsc::TryRecvError::Empty) => {}
                            Err(mpsc::TryRecvError::Disconnected) => {
                                return Err("Nieves CPU worker stopped".into());
                            }
                        }
                    }
                    let service_now = if service_replay.is_some() {
                        f64::from(frames) / 60.0
                    } else {
                        service::seconds(service_clock)
                    };
                    if let Some(replay) = &mut service_replay
                        && let Some(walk) = &mut state.walk
                    {
                        match replay.step(&scene, &mut service_link, walk, index, frames)? {
                            service::ReplayAction::None => {
                                if options.art_studio
                                    && options.studio_walk
                                    && let Some(t) = replay.studio_walk_time()
                                    && let Some(room) = &room
                                {
                                    let [x, z] = *studio_walk_start.get_or_insert(walk.position());
                                    room.studio_walk(&scene, walk, t, &mut collision_view);
                                    let [a, b] = walk.position();
                                    studio_walk_displacement =
                                        studio_walk_displacement.max((a - x).hypot(b - z));
                                }
                            }
                            service::ReplayAction::Studio => {
                                let room = room.as_mut().ok_or("studio shot requires room")?;
                                *walk = if let Some(view) = options.practical_shot {
                                    room.practical_camera(&scene, view)?
                                } else if let Some(view) = options.focus_shot {
                                    room.focus_camera(&scene, view)?
                                } else if let Some(shot) = options.corner_shot {
                                    room.corner_camera(&scene, shot.moved, shot.warm, shot.side)?
                                } else if let Some(shot) = &options.cup_shot {
                                    room.cup_camera(&scene, shot.moved(), shot.side())?
                                } else {
                                    room.studio_camera(&scene)?
                                };
                            }
                            service::ReplayAction::Art => {
                                *walk = room
                                    .as_mut()
                                    .ok_or("art shot requires room")?
                                    .art_camera(&scene, options.art_mask || options.art_close)?;
                            }
                            service::ReplayAction::Doorway => {
                                *walk = room
                                    .as_mut()
                                    .ok_or("night shot requires room")?
                                    .night_camera(&scene, !options.night_door_closed)?;
                            }
                            service::ReplayAction::Cross(next) => {
                                pending = Some(enqueue(
                                    &requests,
                                    loaded,
                                    state.eyes,
                                    next,
                                    Instant::now(),
                                )?);
                            }
                            service::ReplayAction::Sound(cue) => {
                                if let Some(sound) = &mut state.sound {
                                    sound.service(cue);
                                }
                            }
                        }
                    }
                    if options.weather_demo || options.weather_at.is_some() {
                        let seconds = if let Some(t) = options.weather_at {
                            f64::from(t)
                        } else if options.weather_dynamic {
                            let now = Instant::now();
                            if let Some(old) = dynamic_clock.0.replace(now) {
                                dynamic_clock.1 +=
                                    now.saturating_duration_since(old).as_secs_f64().min(0.15);
                            }
                            dynamic_clock.1
                        } else {
                            weather_start
                                .map_or(0.0, |t| t.elapsed().as_secs_f64())
                                .min(f64::from(plusd_game::WINTER_DEMO_SECONDS))
                        };
                        let tick = (seconds * f64::from(plusd_game::WEATHER_HZ)) as u32;
                        let sample = weather.advance_to(tick);
                        let seconds = if options.weather_at.is_some() {
                            sample.seconds
                        } else {
                            // Preserve sub-tick flake motion without jumping the weather clock after a pause.
                            sample.seconds
                                + (seconds - f64::from(sample.seconds)).clamp(0.0, 0.099) as f32
                        };
                        if options.weather_dynamic {
                            state.gpu.set_winter_clouds([
                                1.0 + forecast as f32 * 0.0139,
                                sample.cloud_cover,
                                if options.cloud_motion_off {
                                    0.0
                                } else {
                                    sample.wind_travel_m * 1.23 + seconds * 2.8
                                },
                                if options.cloud_motion_off {
                                    0.0
                                } else {
                                    sample.high_cloud_travel_m
                                },
                            ]);
                        }
                        last_weather = Some(sample);
                        let sub = seconds - sample.seconds;
                        state.gpu.set_winter_air(
                            sample.wind_travel_m + sub * sample.wind_mps,
                            sample.wind_mps,
                        );
                        state.gpu.set_winter_weather([
                            sample.snowfall,
                            sample.fresh_snow_mm,
                            sample.wetness,
                            seconds,
                        ]);
                        if options.capture.is_some() && frames == 0 {
                            println!(
                                "{}",
                                json!({"type":"nieves_weather","seconds":sample.seconds,
                                    "snowfall":sample.snowfall,"fresh_snow_mm":sample.fresh_snow_mm,"wetness":sample.wetness,
                                    "deposition_mm":sample.deposition_mm,"wind_mps":sample.wind_mps,"wind_travel_m":sample.wind_travel_m,
                                    "candidate_flakes":plusd_vulkan::storm_slots(sample.snowfall,options.snow_load)*729,
                                    "forecast":forecast,"dynamic":options.weather_dynamic,
                                    "cloud_cover":sample.cloud_cover,"high_cloud_travel_m":sample.high_cloud_travel_m,
                                })
                            );
                        }
                    }
                    if let Some(walk) = &mut state.walk {
                        if let Some(sample) = last_weather {
                            let force = spindrift::force(sample);
                            let wake = spindrift::wake(&scene, walk.view().0);
                            let inside = room
                                .as_ref()
                                .is_some_and(|r| index == 0 && r.inside(walk.position()));
                            let gain = spindrift::wind_gain(sample.wind_mps, wake)
                                * if inside { 0.20 } else { 1.0 };
                            if options.ground_snow {
                                state.gpu.set_winter_ground_force(force);
                            }
                            if !(index == 0 && room.is_some())
                                && let Some(sound) = &state.sound
                            {
                                sound.wind_level(gain);
                            }
                            if options.spindrift_shot.is_some() && frames == 0 {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_spindrift","force":force,"wake":wake,
                                    "wind_gain":gain,"enabled":options.ground_snow,"wind_mps":sample.wind_mps})
                                );
                            }
                        }
                        let from = walk.position();
                        if let Some(solid) = &mut solid {
                            if let Some(frame) = options.solid_frame {
                                if !beam_shot_ready {
                                    solid.toggle();
                                    for _ in 0..frame * 2 {
                                        solid.step()?;
                                    }
                                    println!("{}", solid.data());
                                    if let Some(path) = &options.solid_export {
                                        solid.export(path)?;
                                    }
                                    beam_shot_ready = true;
                                }
                            } else if options.solid_check {
                                if frames == 0 {
                                    solid.toggle();
                                }
                                for _ in 0..2 {
                                    solid.step()?;
                                }
                            } else {
                                solid.advance(Instant::now())?;
                                collision_view.clear();
                                collision_view.extend_from_slice(&scene.obstacles);
                                solid.obstacles(&scene, from, &mut collision_view);
                                walk.frame(Instant::now(), &collision_view, |p| scene.floor(p));
                            }
                            solid.upload(&mut state.gpu)?;
                        } else if let Some(beam) = &mut beam {
                            if let Some(frame) = options.beam_frame {
                                if !beam_shot_ready {
                                    beam.toggle_load();
                                    for _ in 0..frame * 2 {
                                        beam.step(&scene, from)?;
                                    }
                                    println!("{}", beam.data());
                                    beam_shot_ready = true;
                                }
                            } else if options.beam_check {
                                if frames == 0 {
                                    beam.toggle_load();
                                }
                                for _ in 0..2 {
                                    beam.step(&scene, from)?;
                                }
                            } else {
                                beam.advance(&scene, from, Instant::now())?;
                                collision_view.clear();
                                collision_view.extend_from_slice(&scene.obstacles);
                                beam.obstacles(&scene, from, &mut collision_view);
                                walk.frame(Instant::now(), &collision_view, |p| scene.floor(p));
                            }
                            beam.upload(&mut state.gpu)?;
                        } else if let Some(lab) = &mut lab {
                            lab.stream(&mut state.gpu, &scene, index, from)?;
                            if options.fracture_restore_check && frames == 0 {
                                println!(
                                    "{}",
                                    lab.verify_restored_ruin(
                                        &state.gpu,
                                        &scene,
                                        index,
                                        from,
                                        options.fracture_restore_far
                                    )?
                                );
                            }
                            if let Some(stage) = options.fracture_preview
                                && !fracture_preview_ready
                            {
                                if stage != FracturePreview::Intact {
                                    let y = scene
                                        .floor(fracture_lab::Lab::anchor(&scene, index))
                                        .ok_or("preview floor")?;
                                    let report = if options.structural_control {
                                        plusd_destruction::BreakReport::default()
                                    } else {
                                        lab.hit_test(&scene, index, y)
                                    };
                                    if report.detached == 0
                                        && options.fracture_power.is_none()
                                        && options.structural_load.is_none()
                                    {
                                        return Err("capture did not fracture".into());
                                    }
                                    println!(
                                        "{}",
                                        json!({"type":"nieves_fracture_preview","chipped":report.chipped,
                                        "detached":report.detached,"detailed":!options.fracture_boxes && !options.fracture_flat,
                                        "imported_wall":options.fracture_wall})
                                    );
                                    let ticks = options.fracture_frame.map_or_else(
                                        || {
                                            if stage == FracturePreview::Broken {
                                                520
                                            } else {
                                                26
                                            }
                                        },
                                        |frame| frame * (plusd_destruction::STEP_HZ / 60),
                                    );
                                    for _ in 0..ticks {
                                        lab.simulated_tick(&scene, from);
                                    }
                                    if let Some(frame) = options.fracture_frame {
                                        let wake = if options.collapse_wake {
                                            Some(lab.wake_probe(&scene, from)?)
                                        } else {
                                            None
                                        };
                                        println!(
                                            "{}",
                                            lab.frame_data(
                                                frame,
                                                ticks,
                                                report,
                                                options.fracture_fx,
                                                wake
                                            )
                                        );
                                    }
                                }
                                fracture_preview_ready = true;
                            }
                            if options.fracture_check {
                                for _ in 0..2 {
                                    lab.simulated_tick(&scene, from);
                                }
                            } else if options.fracture_preview.is_none()
                                && !options.fracture_restore_check
                            {
                                lab.frame(&scene, from, Instant::now());
                            }
                            collision_view.clear();
                            collision_view.extend_from_slice(&scene.obstacles);
                            lab.block_walk(&scene, from, &mut collision_view);
                            if let Some(check) = &mut fracture_check {
                                let before = check.blocked_at.is_some();
                                fracture_finished =
                                    check.frame(lab, &scene, walk, &collision_view)?;
                                if options.collapse_demo && !before && check.blocked_at.is_some() {
                                    impact_benchmark_frames = 6;
                                }
                            } else if options.capture.is_none() {
                                walk.frame(Instant::now(), &collision_view, |p| scene.floor(p));
                            }
                            lab.upload(&mut state.gpu, &scene)?;
                            let age =
                                options.fracture_frame.map(|n| n as f32 / 60.0).or_else(|| {
                                    options.fracture_preview.map(|stage| {
                                        if stage == FracturePreview::Impact {
                                            26.0 / plusd_destruction::STEP_HZ as f32
                                        } else {
                                            3.0
                                        }
                                    })
                                });
                            rubble_cue = lab.publish_burst(
                                &mut state.gpu,
                                &scene,
                                age,
                                options.fracture_fx,
                                options.deep_snow.then_some(snow_patch),
                            );
                            state.gpu.set_eye_torch(torch);
                        } else if options.walk_check {
                            let destination = if !options.tour_check {
                                REFUGE_ROUTE.get(checkpoint).copied()
                            } else if index == 0 {
                                TOUR_REFUGE.get(checkpoint).copied()
                            } else {
                                TOUR_TOWER
                                    .get(checkpoint - TOUR_REFUGE.len())
                                    .map(|p| std::array::from_fn(|a| p[a] + scene.origins[1][a]))
                            };
                            if let Some(goal) = destination {
                                if walk
                                    .guide(goal, 1.0 / 60.0, &scene.obstacles, |p| scene.floor(p))
                                {
                                    checkpoint += 1;
                                }
                            } else if options.tour_check && !portal_crossed {
                                pending = Some(enqueue(
                                    &requests,
                                    loaded,
                                    state.eyes,
                                    1,
                                    Instant::now(),
                                )?);
                                portal_crossed = true;
                            }
                        } else if let Some(room) = &mut room
                            && index == 0
                        {
                            room.frame(
                                walk.position(),
                                options.refuge_interior_check
                                    || options.cup_shot.is_some()
                                    || options.corner_shot.is_some(),
                            );
                            collision_view.clear();
                            collision_view.extend_from_slice(&scene.obstacles);
                            room.obstacles(&mut collision_view);
                            if options.refuge_interior_check {
                                if room_ready_frame.is_none()
                                    && room.check(
                                        &scene,
                                        walk,
                                        &collision_view,
                                        &mut room_check_phase,
                                        frames,
                                    )?
                                {
                                    room_ready_frame = Some(frames + 16);
                                }
                            } else {
                                walk.frame(Instant::now(), &collision_view, |p| {
                                    room.floor(&scene, p)
                                });
                            }
                        } else {
                            walk.frame(Instant::now(), &scene.obstacles, |p| scene.floor(p));
                        }
                        if options.deep_snow {
                            snow_detail.select(
                                &mut state.gpu,
                                snow_patch,
                                walk.position(),
                                snow_policy,
                            )?;
                        }
                        let floor = room
                            .as_ref()
                            .filter(|_| index == 0)
                            .map_or(wet_trail::Floor::Snow, |r| {
                                r.walking_surface(walk.position())
                            });
                        let indoors = floor == wet_trail::Floor::Wood;
                        if index != 0 {
                            boot_water.leave_sector();
                        }
                        if scene.snow_step_response && options.capture.is_none() {
                            let p = walk.position();
                            let snow = last_weather.map_or(0.0, |w| w.fresh_snow_mm);
                            let above = if indoors {
                                0.0
                            } else {
                                let lee = if index == 0 {
                                    scene.lee_snow_contact.get().and_then(|g| g.sample(p, snow))
                                } else {
                                    None
                                };
                                let deep = snow_patch
                                    .contact(&scene, p)
                                    .map_or(0.0, |[_, edge, h]| h * edge);
                                lee.unwrap_or(0.0).max(deep)
                            };
                            walk.snow_support(Instant::now(), above);
                        }
                        if let Some(tracks) = &mut state.tracks {
                            let surface = snow_surface::Surface {
                                mode: options.snow_surface,
                                weather: last_weather,
                            };
                            let now = if options.deep_snow_seam {
                                *seam_time.get_or_insert_with(Instant::now)
                            } else {
                                Instant::now()
                            };
                            if let Some(seconds) = options.burial_shot {
                                if frames == 0 {
                                    // Hold camera, pose and sky unchanged; only the recorded deposition advances.
                                    let dose = plusd_game::WinterFront::new(scene.seed)
                                        .advance_to(seconds * plusd_game::WEATHER_HZ)
                                        .deposition_mm;
                                    for (i, p) in
                                        deep_snow::burial_points(&scene).into_iter().enumerate()
                                    {
                                        let y = scene.floor(p).ok_or("burial probe floor")?;
                                        let retention = snow_burial::retention(&scene, p, y);
                                        if !options.burial_clean {
                                            tracks.stamp_probe(p, y, 0.30, now, retention);
                                        }
                                        println!(
                                            "{}",
                                            json!({"type":"nieves_burial_probe","name":if i==0{"sheltered"}else{"open"},"xz":p,
                                            "seconds":seconds,"dose_mm":dose,"retention":retention,"fill_m":snow_burial::fill_metres(retention,0.0,dose)})
                                        );
                                    }
                                    tracks.set_deposition(dose);
                                }
                            } else {
                                tracks
                                    .set_deposition(last_weather.map_or(0.0, |w| w.deposition_mm));
                            }
                            if options.snow_step_shot && frames == 0 {
                                let landings = snow_step_probe::stamp(&scene, tracks, now, surface);
                                if let Some(path) = &options.snow_step_audio {
                                    sound::export_landings(path, &landings).map_err(|e| {
                                        format!("could not export snow transition audio: {e}")
                                    })?;
                                }
                            }
                            if options.deep_snow_shot && frames == 0 {
                                if options.deep_snow_seam {
                                    let p = deep_snow::stamp_seam(tracks, &scene, now, surface)?;
                                    if let Some(aligned) = options.deep_snow_impact {
                                        let y = scene.floor(p).ok_or("impact probe floor")?;
                                        let sample = snow_patch
                                            .contact(&scene, p)
                                            .ok_or("impact probe cover")?;
                                        // Exactly the same event and intensity; change only the reference surface.
                                        let mut event = deep_snow::boot_puff(
                                            [p[0], y, p[1]],
                                            0.10,
                                            Some(sample),
                                            if options.snow_surface == snow_surface::Mode::Auto {
                                                0.25
                                            } else {
                                                surface.hardness(sample[0], p)
                                            },
                                        );
                                        if !aligned {
                                            event.snow_cover = None;
                                        }
                                        state.gpu.set_step_snow_burst(Some(event));
                                        println!(
                                            "{}",
                                            json!({"type":"nieves_snow_impact","aligned":aligned,"xz":p,"base_ground":y,"sample":sample,"seconds":event.seconds})
                                        );
                                    }
                                    println!(
                                        "{}",
                                        json!({"type":"nieves_snow_seam_stamp","world_xz":p})
                                    );
                                } else {
                                    deep_snow::stamp_capture(tracks, &scene, now, surface);
                                }
                                println!(
                                    "{}",
                                    json!({"type":"nieves_deep_snow_shot","steps":tracks.steps,"geometry":deep_relief,"sole_polish":sole_polish,"overhead":options.deep_snow_overhead,
                                        "surface":format!("{:?}",options.snow_surface),
                                        "hardness_at_seam":surface.hardness(1.0,[0.0,21.0]),
                                        "powder_candidates_at_seam":plusd_vulkan::FractureBurst::boot_candidates(surface.hardness(1.0,[0.0,21.0])),
                                    })
                                );
                            }
                            if floor != wet_trail::Floor::Snow
                                && options.refuge_wet_shot.is_none()
                                && let Some(contact) = tracks.stride(from, walk.position(), now)
                            {
                                let material = room
                                    .as_ref()
                                    .map_or(floor, |r| r.walking_surface(contact.at));
                                let mut moisture = boot_water.solid(contact, material, now);
                                if material == wet_trail::Floor::Snow {
                                    moisture = 0.0;
                                }
                                if let Some(sound) = &mut state.sound {
                                    sound.foot_solid(material, moisture, contact.pressure);
                                }
                            }
                            if floor == wet_trail::Floor::Snow
                                && options.refuge_wet_shot.is_none()
                                && !options.snow_step_shot
                                && let Some(step) =
                                    tracks.step(from, walk.position(), now, &scene, surface)
                            {
                                let point = step.point;
                                if index == 0
                                    && let Some(r) = &room
                                    && r.walking_surface([point[0], point[2]])
                                        == wet_trail::Floor::Snow
                                {
                                    boot_water.snow(step.foot, step.landing, now);
                                }
                                snow_steps[snow_surface::foley(step.hardness) as usize] += 1;
                                if scene.snow_step_response {
                                    walk.snow_land(now, step.landing.sink);
                                }
                                if let Some(sound) = &mut state.sound {
                                    if scene.snow_step_response {
                                        sound.foot_landing(step.landing);
                                    } else {
                                        sound.foot(step.hardness);
                                    }
                                }
                                if options.deep_snow
                                    && !options.deep_snow_shot
                                    && (scene.snow_step_response || step.landing.cover.is_some())
                                {
                                    let mut puff = deep_snow::boot_puff(
                                        point,
                                        0.0,
                                        step.landing.cover,
                                        step.hardness,
                                    );
                                    if scene.snow_step_response {
                                        // Loose snow yields a short spray; packed snow only chips.
                                        puff.strength *= 0.46
                                            + 0.54 * (step.landing.sink / 0.068).clamp(0.0, 1.0);
                                    }
                                    boot_puffs[index] += 1;
                                    boot_puff = Some((puff, now));
                                }
                            }
                            if options.deep_snow && !options.deep_snow_shot {
                                if boot_puff.is_some_and(|(_, start)| {
                                    now.saturating_duration_since(start).as_secs_f32() >= 0.48
                                }) {
                                    boot_puff = None;
                                }
                                state.gpu.set_step_snow_burst(boot_puff.map(
                                    |(mut event, start)| {
                                        event.seconds =
                                            now.saturating_duration_since(start).as_secs_f32();
                                        event
                                    },
                                ));
                            }
                            let (mut marks, mut fill) = tracks.snapshot(now, walk.position());
                            if options.deep_snow_roundtrip {
                                if seam_phase == 0 && seam_packet.is_none() {
                                    seam_packet = Some((marks, fill));
                                } else if index == 1 && marks.iter().any(|m| m[1][2] > 0.0) {
                                    return Err(
                                        "refuge prints leaked into the tower snow sector".into()
                                    );
                                } else if seam_phase == 3 && !seam_validated {
                                    if seam_packet != Some((marks, fill))
                                        || marks.iter().filter(|m| m[1][2] > 0.0).count() != 1
                                    {
                                        return Err(
                                            "the same seam print did not return in the refuge"
                                                .into(),
                                        );
                                    }
                                    seam_validated = true;
                                    println!(
                                        "{}",
                                        json!({"type":"nieves_snow_return","same_print":true,"stored":tracks.stored()})
                                    );
                                }
                            }
                            if let Some(lab) = &lab {
                                lab.add_snow_marks(&mut marks, &mut fill);
                            }
                            state.gpu.set_winter_footprints(&marks, &fill);
                        }
                    }
                    if let Some(detail) = &mut bank_detail
                        && let Some(walk) = &state.walk
                    {
                        detail.select(&mut state.gpu, walk.position())?;
                    }
                    if let Some(room) = &mut room {
                        state.gpu.set_refuge_room(room.packet(
                            index == 0,
                            options.cup_shot.as_ref().is_none_or(CupShot::shadows),
                            options.corner_shot.is_none_or(|shot| shot.shadow)
                                && options.cup_shot.is_none(),
                        ));
                        state
                            .gpu
                            .set_refuge_route(room.route_packet(&scene, index == 0));
                        state.gpu.set_refuge_wet(
                            boot_water
                                .packet(wet_compare_time.unwrap_or_else(Instant::now), index == 0),
                        );
                        state
                            .gpu
                            .set_refuge_draft(index == 0 && options.refuge_draft_shot != Some(2));
                        if index == 0
                            && let Some(walk) = &state.walk
                        {
                            let eye = walk.view().0;
                            let draft = room.draft(eye);
                            let cue = room.take_cue();
                            if let Some(sound) = &mut state.sound {
                                let open_gain = last_weather.map_or(0.63, |sample| {
                                    spindrift::wind_gain(
                                        sample.wind_mps,
                                        spindrift::wake(&scene, eye),
                                    )
                                });
                                sound.wind_profile(draft.gain * open_gain, draft.tone);
                                if let Some(cue) = cue {
                                    let p = room.world_xz([0.95, 2.64]);
                                    sound.door(cue, (eye[0] - p[0]).hypot(eye[2] - p[1]));
                                }
                            }
                            if options.refuge_draft_shot.is_some() && frames == 0 {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_refuge_draft","opening":draft.opening,
                                    "wind_gain":draft.gain,"tone":draft.tone,"force":last_weather.map_or(0.0,spindrift::force),
                                    "visual":options.refuge_draft_shot!=Some(2),"eye":eye})
                                );
                            }
                        }
                    }
                    if let Some(layout) = &scene.service {
                        state.gpu.set_service_lights(layout.frame(
                            index,
                            service_link.stage(service_now),
                            service::LightLook {
                                bloom: !options.service_no_bloom,
                                studio_detail,
                                studio_focus,
                                practicals: !options.practical_flat,
                                storm_art: !options.storm_art_flat
                                    && !options.practical_flat
                                    && !options.art_plain
                                    && night_active
                                    && options.cup_shot.is_none()
                                    && options.corner_shot.is_none(),
                            },
                        ));
                        if let Some(walk) = &state.walk
                            && let Some(cue) = service_link.arrival(
                                layout,
                                index,
                                room.as_ref().is_some_and(|r| r.inside(walk.position())),
                                walk,
                                service_now,
                            )
                        {
                            if let Some(sound) = &mut state.sound {
                                sound.service(cue);
                            }
                            eprintln!("Nieves: el refugio recibe la señal del relé");
                        }
                    } else if options.service_no_bloom {
                        let mut bypass = [[0.0; 4]; service::GUIDES + 1];
                        bypass[0][1] = 1.0;
                        state.gpu.set_service_lights(bypass);
                    }
                    if let Some(rock) = &mut fab_rock {
                        rock.frame(&mut state.gpu, index, Instant::now())?;
                    }
                    if night_active {
                        let elapsed = solar_frame
                            .replace(frame_start)
                            .map_or(0.0, |old| {
                                frame_start.saturating_duration_since(old).as_secs_f64()
                            })
                            .min(0.15);
                        solar_elapsed += elapsed;
                        let hour = options.solar_hour.unwrap_or(if options.night_shot {
                            22.2
                        } else {
                            17.55
                        }) + if options.night_cycle && !options.night_shot {
                            24.0 * (solar_elapsed / f64::from(options.day_length)) as f32
                        } else {
                            0.0
                        };
                        let (cloud, storm, travel) = last_weather.map_or((0.10, 0.0, 0.0), |w| {
                            (w.cloud_cover, w.snowfall, w.wind_travel_m)
                        });
                        let light = night::Light::sample(hour, cloud, storm);
                        let weight = room
                            .as_ref()
                            .zip(state.walk.as_ref())
                            .filter(|_| index == 0)
                            .map_or(0.0, |(r, w)| {
                                let powered = studio_focus
                                    && service_link.stage(service_now)
                                        == plusd_game::SignalStage::Online;
                                r.adaptation_weight(w.view().0, powered)
                            });
                        let target_ev = light.target_ev(weight);
                        let ev = if options.practical_shot.is_some() {
                            -0.32
                        } else if options.focus_shot.is_some() {
                            -0.36
                        } else if options.corner_shot.is_some() {
                            target_ev
                        } else {
                            eye_response.update(frame_start, target_ev)
                        };
                        let travel = if options.weather_at.is_some() {
                            travel
                        } else {
                            last_weather.map_or(solar_elapsed as f32 * 0.42, |w| w.wind_travel_m)
                        };
                        state.gpu.set_daylight(light.packed(ev));
                        state.gpu.set_winter_night(light.packet(
                            valley_floor[index],
                            storm,
                            travel,
                            night::Look {
                                fog: !options.night_fog_off,
                                pools: !options.night_legacy_lights,
                                art: !options.art_plain,
                                mask: options.art_mask && options.art_shot,
                            },
                        ));
                        night_report = Some((light.hour, light.night, ev, storm));
                    }
                    window.pre_present_notify();
                    let capture_ready = options.capture.is_some()
                        && frames >= seam_capture_frame
                        && service_replay.as_ref().is_none_or(service::Replay::ready)
                        && (!options.deep_snow_roundtrip || seam_validated)
                        && (!options.refuge_interior_check
                            || room_ready_frame.is_some_and(|ready| frames >= ready));
                    match state.draw(capture_ready) {
                        Ok(Some(rgba)) => {
                            if let Some(replay) = &service_replay {
                                println!("{}", replay.report(&service_link, frames, index)?);
                            }
                            if let Some(view) = options.practical_shot {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_practical","view":view.name(),
                                    "shaped":!options.practical_flat,"storm_art":!options.storm_art_flat && !options.practical_flat && !options.art_plain,"sector":index})
                                );
                            }
                            if let Some((view, room)) = options.focus_shot.zip(room.as_ref()) {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_focus","view":view.name(),
                                    "inside":state.walk.as_ref().is_some_and(|w| room.inside(w.position())),
                                    "directed":studio_focus,"farol":room.lamp_gain()})
                                );
                            }
                            if let Some((shot, room)) = options.corner_shot.zip(room.as_ref()) {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_corner","offset_m":room.case_offset(),
                                    "farol":room.lamp_gain(),"side":shot.side,"case_shadow":shot.shadow})
                                );
                            }
                            if let Some((shot, room)) = options.cup_shot.as_ref().zip(room.as_ref())
                            {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_cup","moved":shot.moved(),
                                    "side":shot.side(),"area_shadow":shot.shadows(),"offset_m":room.cup_shift()})
                                );
                            }
                            if let Some((hour, night, ev, storm)) = night_report {
                                let opening = room
                                    .as_ref()
                                    .zip(state.walk.as_ref())
                                    .map_or(0.0, |(r, w)| r.draft(w.view().0).opening);
                                println!(
                                    "{}",
                                    json!({"type":"nieves_night","hour":hour,"night":night,
                                    "eye_ev":ev,"storm":storm,"door_open":opening>0.5,
                                    "valley_fog":!options.night_fog_off,"bloom":!options.service_no_bloom,
                                    "practical_pools":!options.night_legacy_lights,"color_script":!options.art_plain,
                                    "snow_mask":options.art_mask && options.art_shot,"studio_detail":!options.studio_legacy && !options.art_plain,
                                    "studio_walk":options.art_studio && options.studio_walk,
                                    "studio_walk_displacement_m":studio_walk_displacement})
                                );
                            }
                            if let Some(detail) = &bank_detail {
                                println!("{}", detail.stats());
                            }
                            if options.eyes_stats {
                                print_eyes(&state.gpu)?;
                            }
                            if options.deep_snow {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_snow_detail","lod":snow_detail.stats()})
                                );
                            }
                            if options.collapse_demo
                                && let Some(cue) = rubble_cue
                            {
                                println!(
                                    "{}",
                                    json!({"type":"nieves_rubble_snow_impact",
                                    "aligned":cue.snow_cover.is_some(),"base_origin":cue.origin,
                                    "sample":cue.snow_cover,"seconds":cue.seconds})
                                );
                            }
                            let path = options.capture.as_ref().expect("capture path");
                            let file = std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(path)?;
                            let [w, h] = state.gpu.extent();
                            use image::ImageEncoder;
                            let mut writer = std::io::BufWriter::new(file);
                            image::codecs::png::PngEncoder::new(&mut writer).write_image(
                                &rgba,
                                w,
                                h,
                                image::ExtendedColorType::Rgba8,
                            )?;
                            std::io::Write::flush(&mut writer)?;
                            // A queued Win32 redraw may arrive before request_exit is handled.
                            capture_written = true;
                            eprintln!("Nieves captured {w}x{h}: {}", path.display());
                            window.request_exit();
                            return Ok(());
                        }
                        Ok(None) => {}
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            state.gpu.recreate()?;
                            window.request_redraw();
                            return Ok(());
                        }
                        Err(err) => return Err(err.into()),
                    }
                    if let Some(replay) = &mut service_replay {
                        replay.sample(frame_start, Instant::now());
                    }
                    frames = frames.saturating_add(1);
                    if options.deep_snow && options.walk_check {
                        snow_detail.presented();
                    }
                    if options.fracture_restore_check && options.capture.is_none() {
                        window.request_exit();
                        return Ok(());
                    }
                    let now = Instant::now();
                    if options.beam_check || options.solid_check {
                        if let Some(old) = beam_clock.replace(now)
                            && frames > 20
                        {
                            beam_gaps.push((now - old).as_secs_f64() * 1000.0);
                        }
                        if frames >= 300 {
                            beam_gaps.sort_unstable_by(f64::total_cmp);
                            let p95 = beam_gaps
                                .get((beam_gaps.len() * 95).div_ceil(100).saturating_sub(1));
                            println!(
                                "{}",
                                json!({"type":if options.solid_check{"nieves_solid_check"}else{"nieves_beam_check"},
                                "frames":frames,"resolution":ready_size,"p95_ms":p95,"worst_ms":beam_gaps.last(),
                                "result":solid.as_ref().map(solid_lab::Lab::data)
                                    .unwrap_or_else(||beam.as_ref().expect("beam check fixture").data())})
                            );
                            window.request_exit();
                            return Ok(());
                        }
                    }
                    let arrived = arrival.take();
                    if options.deep_snow_roundtrip && pending.is_none() {
                        if seam_phase == 0 && frames >= 32 {
                            pending = Some(enqueue(&requests, loaded, state.eyes, 1, now)?);
                            seam_phase = 1;
                        } else if seam_phase == 1 && index == 1 && arrived.is_some() {
                            pending = Some(enqueue(&requests, loaded, state.eyes, 0, now)?);
                            seam_phase = 2;
                        }
                    }
                    if let Some(run) = &mut run {
                        match run.frame(now, pending.is_some(), arrived.as_ref()) {
                            Action::Draw => {}
                            Action::Jump(target) => {
                                pending =
                                    Some(enqueue(&requests, loaded, state.eyes, target, now)?);
                            }
                            Action::Finish => {
                                finished = true;
                                window.request_exit();
                                return Ok(());
                            }
                        }
                    } else if let Some(item) = arrived {
                        eprintln!(
                            "Nieves ash: {} presented in {:.2} ms",
                            LABELS[item.index],
                            ms(item.requested)
                        );
                    }
                    if options.fracture_check {
                        if let Some(last) = walk_last.replace(now) {
                            let gap = (now - last).as_secs_f64() * 1000.0;
                            walk_gaps.push(gap);
                            if impact_benchmark_frames > 0 {
                                impact_frame_gaps.push(gap);
                            }
                        }
                        if impact_benchmark_frames > 0 {
                            impact_submit.push(frame_start.elapsed().as_secs_f64() * 1000.0);
                            impact_benchmark_frames -= 1;
                        }
                        if fracture_finished {
                            if options.eyes_stats {
                                print_eyes(&state.gpu)?;
                            }
                            let check = fracture_check.as_ref().expect("fracture probe");
                            let lab = lab.as_mut().expect("fracture lab");
                            let (pieces, bonds, dynamic) = lab.counts();
                            walk_gaps.sort_unstable_by(f64::total_cmp);
                            let i = (walk_gaps.len() * 95).div_ceil(100).saturating_sub(1);
                            println!(
                                "{}",
                                json!({"type":"nieves_fracture_check","generated":lab.generated,
                                "pieces":pieces,"bonds":bonds,"dynamic":dynamic,"broken_bonds":check.report.broken_bonds,
                                "blocked_m":check.blocked_at,"end_m":state.walk.as_ref().map(Walk::position),
                                "contacts":lab.contacts,"frames":frames,"p95_ms":walk_gaps.get(i),
                                "snow_load":options.snow_load,"forecast":forecast,"resolution":ready_size,
                                "push_m":check.push_m,"push_changed_bonds":false,
                                "imported_wall":options.fracture_wall,"mesh_cuts":lab.active_cut_count(),
                                "collapse_demo":options.collapse_demo,"snow_marks":lab.snow_mark_count(),
                                "sleeping":lab.rest_counts().0,"moving":lab.rest_counts().1,"convex_prisms":lab.prism_count(),"rubble_roles":lab.rubble_data(0),
                                "volumetric_fragments":lab.volume_count(),"peak_out_of_plane_deg":lab.out_of_plane_deg(),
                                "volume_cut":lab.last_cut,"volume_timing_ms":lab.volume_timing_ms,"structure_load":lab.support_data(),"structural_active_tick_max_ms":lab.support_tick_ms(),
                                "walk_route":if check.detour {"detour"}else{"breach"},
                                "rolled_deg":lab.rolled_deg(),"angular_contacts":lab.angular_contacts,"rubble_transfers":lab.transfers,
                                "worst_frame_ms":walk_gaps.last(),"impact_frame_ms":impact_frame_gaps.first(),
                                "impact_window_max_ms":impact_frame_gaps.iter().copied().reduce(f64::max),
                                "impact_cpu_submit_ms":impact_submit.first(),
                                "fracture_fx":check.report.cue.map(|c|format!("{:?}",c.debris))})
                            );
                            if options.fracture_proximity {
                                lab.verify_proximity_return(&mut state.gpu, &scene)?;
                            }
                            if let Some(path) = &options.fracture_save {
                                lab.save_ruins(path, &scene)?;
                            }
                            if options.rubble_roles {
                                lab.verify_role_wake()?;
                            }
                            if options.collapse_varied {
                                let walk =
                                    state.walk.as_ref().ok_or("missing rebuild check camera")?;
                                if !lab.set_reset(&mut state.gpu, &scene, walk)? {
                                    return Err(
                                        "verified walk did not leave room to rebuild".into()
                                    );
                                }
                            }
                            window.request_exit();
                            return Ok(());
                        }
                    }
                    if options.walk_check {
                        if let Some(last) = walk_last.replace(now) {
                            walk_gaps.push((now - last).as_secs_f64() * 1000.0);
                        }
                        let goal = if options.tour_check {
                            TOUR_REFUGE.len() + TOUR_TOWER.len()
                        } else {
                            REFUGE_ROUTE.len()
                        };
                        if checkpoint == goal {
                            let walk = state.walk.as_ref().ok_or("missing Nieves walk camera")?;
                            walk_gaps.sort_unstable_by(f64::total_cmp);
                            let percentile = |p: usize| {
                                (walk_gaps.len() * p)
                                    .div_ceil(100)
                                    .checked_sub(1)
                                    .map(|i| walk_gaps[i])
                            };
                            println!(
                                "{}",
                                json!({
                                    "type":"nieves_walk_check","api":"vulkan-ash",
                                    "route":if options.tour_check {"refuge_portal_tower"} else {"refuge_path"},
                                    "look":if polished {"polished"} else {"original"},
                                    "steps":state.tracks.as_ref().map(|t|t.steps),
                                    "stored_prints":state.tracks.as_ref().map(|t|t.stored()),
                                    "snow_lod":options.deep_snow.then(|| snow_detail.stats()),
                                    "snow_boot_puffs":options.deep_snow.then_some(boot_puffs),
                                    "snow_step_banks":snow_steps,
                                    "weather":last_weather.map(|w| json!({
                                        "seconds":w.seconds,"snowfall":w.snowfall,
                                        "fresh_snow_mm":w.fresh_snow_mm,"wetness":w.wetness
                                    })),
                                    "sound":state.sound.as_ref().map(|s| {
                                        let stats=s.stats();
                                        json!({ "callbacks":stats.callbacks,"signal_frames":stats.signal_frames,
                                            "completed_voices":stats.completed_voices,"dropped_voices":stats.dropped_voices,
                                            "stream_errors":stats.stream_errors })
                                    }),
                                    "start_m":scene.spawn,"end_m":walk.position(),"checkpoints":checkpoint,
                                    "frames_presented":frames,"resolution":ready_size,
                                    "lamp_blockers":scene.light_blockers.len(),
                                    "frame_gap_p95_ms":percentile(95),"frame_gap_p99_ms":percentile(99),
                                    "frame_gap_max_ms":walk_gaps.last(),
                                })
                            );
                            window.request_exit();
                            return Ok(());
                        }
                        if frames > if options.tour_check { 2200 } else { 720 } {
                            return Err("Nieves walking check did not reach the refuge".into());
                        }
                    }
                    if manual
                        && options.capture.is_none()
                        && !options.walk_check
                        && !options.fracture_check
                        && limit > 0
                        && frames >= limit
                    {
                        eprintln!("Nieves ash: {frames} frames presented");
                        if let Some((hour, night, ev, storm)) = night_report {
                            println!(
                                "{}",
                                json!({"type":"nieves_night_live",
                                "start_hour":options.solar_hour.unwrap_or(17.55),
                                "end_hour":hour,"night":night,"eye_ev":ev,"storm":storm,"frames":frames})
                            );
                        }
                        window.request_exit();
                        return Ok(());
                    }
                    window.request_redraw();
                }
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } if manual
                    && !options.walk_check
                    && !options.fracture_check
                    && !options.fracture_restore_check
                    && options.capture.is_none() =>
                {
                    if let Some(r) = &mut room
                        && r.reading_map()
                    {
                        if pressed && !repeat && matches!(key, Key::F | Key::Escape) {
                            r.close_map();
                        }
                        window.request_redraw();
                        return Ok(());
                    }
                    if pressed
                        && !repeat
                        && matches!(key, Key::F7)
                        && options.weather_demo
                        && !options.weather_dynamic
                    {
                        if options.fracture_lab || forecast > 0 {
                            forecast = 1 + forecast % 9999;
                            eprintln!("Nieves weather forecast {forecast}");
                        }
                        weather = plusd_game::WinterFront::forecast(scene.seed, forecast)
                            .with_wind_scale(options.wind_scale);
                        weather_start = Some(Instant::now());
                    }
                    if pressed && !repeat && polished && matches!(key, Key::F1) {
                        snow_contact = !snow_contact;
                        if let Some(state) = &mut runtime {
                            state.gpu.set_winter_contact_look(snow_contact);
                        }
                        println!(
                            "{}",
                            json!({"type":"nieves_snow_contact","enhanced":snow_contact})
                        );
                    }
                    if pressed && !repeat && options.deep_snow && matches!(key, Key::F3) {
                        sole_polish = !sole_polish;
                        if let Some(state) = &mut runtime {
                            state.gpu.set_winter_sole_polish(sole_polish);
                        }
                        println!(
                            "{}",
                            json!({"type":"nieves_snow_sole","polished":sole_polish})
                        );
                    }
                    if pressed && !repeat && options.deep_snow && matches!(key, Key::F2) {
                        deep_relief = !deep_relief;
                        if let Some(state) = &mut runtime {
                            state.gpu.set_winter_deep_relief(deep_relief);
                        }
                        println!(
                            "{}",
                            json!({"type":"nieves_deep_snow","geometry":deep_relief})
                        );
                    }
                    if pressed && !repeat && options.fracture_lab && matches!(key, Key::F8) {
                        torch = !torch;
                    }
                    if pressed && matches!(key, Key::Escape) {
                        window.release_cursor();
                    }
                    if let Some(state) = &mut runtime {
                        if let Some(walk) = &mut state.walk {
                            walk.key(key, pressed, repeat);
                            if index == 0
                                && pressed
                                && !repeat
                                && let Some(rock) = &mut fab_rock
                            {
                                match key {
                                    Key::R => {
                                        rock.hit(
                                            &scene,
                                            walk,
                                            &mut state.gpu,
                                            Instant::now(),
                                            None,
                                        )?;
                                    }
                                    Key::B => rock.reset(&mut state.gpu)?,
                                    _ => {}
                                }
                            }
                            if pressed && !repeat && matches!(key, Key::F) {
                                let inside =
                                    room.as_ref().is_some_and(|r| r.inside(walk.position()));
                                let cue = scene.service.as_ref().and_then(|layout| {
                                    service_link.press(
                                        layout,
                                        index,
                                        inside,
                                        walk,
                                        service::seconds(service_clock),
                                    )
                                });
                                if let Some(cue) = cue {
                                    if let Some(sound) = &mut state.sound {
                                        sound.service(cue);
                                    }
                                    let label = match cue {
                                        service::Cue::Start => {
                                            "Relé arrancando. Las balizas marcarán el regreso."
                                        }
                                        service::Cue::RadioClear => "Radio: señal recibida.",
                                        service::Cue::RadioStatic => "Radio: sin señal.",
                                        service::Cue::RadioSearching => "Radio: buscando...",
                                    };
                                    eprintln!("Nieves: {label}");
                                    window.set_title(&format!(
                                        "PlusD | Nieves | {label} | E: cruzar"
                                    ));
                                } else if index == 0
                                    && let Some(room) = &mut room
                                    && let Some(used) = room.interact(walk)
                                {
                                    if used == refuge_room::Use::Map {
                                        walk.clear_input();
                                    }
                                    println!("Nieves: {}.", used.name());
                                }
                            }
                            if pressed
                                && !repeat
                                && let Some(solid) = &mut solid
                            {
                                if matches!(key, Key::R) {
                                    solid.toggle();
                                } else if matches!(key, Key::F8) {
                                    solid.section();
                                } else if matches!(key, Key::F9) {
                                    solid.heat();
                                } else if matches!(key, Key::F10) {
                                    println!("{}", solid.data());
                                } else if matches!(key, Key::B) {
                                    solid.reset(&scene)?;
                                }
                            }
                            if pressed
                                && !repeat
                                && let Some(beam) = &mut beam
                            {
                                if matches!(key, Key::R) {
                                    beam.toggle_load();
                                } else if matches!(key, Key::F9) {
                                    beam.toggle_overlay();
                                } else if matches!(key, Key::B) {
                                    beam.reset(walk.position())?;
                                }
                            }
                            if pressed
                                && !repeat
                                && let Some(lab) = &mut lab
                            {
                                if matches!(key, Key::F9)
                                    && let Some(path) = &options.fracture_save
                                {
                                    if let Err(e) = lab.save_ruins(path, &scene) {
                                        eprintln!("Nieves could not save ruins: {e}");
                                    }
                                } else if matches!(key, Key::F9)
                                    && options.structural_load.is_some()
                                {
                                    lab.support_overlay = !lab.support_overlay;
                                } else if matches!(key, Key::F10) && options.fracture_proximity {
                                    if let Some(data) = lab.proximity_data(index) {
                                        println!("{data}");
                                    }
                                    if let Some(data) = lab.rubble_data(index) {
                                        println!("{data}");
                                    }
                                } else if matches!(key, Key::P) {
                                    if lab.push_view(walk) {
                                        eprintln!("Nieves: objeto empujado, sin romper uniones");
                                    }
                                } else if matches!(key, Key::R) {
                                    let hit = lab.hit_view(&scene, walk);
                                    if let Some(cut) = &lab.last_cut {
                                        eprintln!("Nieves live mesh cut: {cut}");
                                    }
                                    if hit.detached > 0 || hit.broken_bonds > 0 || hit.chipped > 0 {
                                        eprintln!(
                                            "Nieves fracture: {} detached, {} bonds broken, {} chipped",
                                            hit.detached, hit.broken_bonds, hit.chipped
                                        );
                                    }
                                } else if matches!(key, Key::B)
                                    && lab.set_reset(&mut state.gpu, &scene, walk)?
                                {
                                    eprintln!("Nieves fracture: shelter rebuilt");
                                }
                            }
                        }
                        if pressed
                            && !repeat
                            && matches!(key, Key::E)
                            && options.beam.is_none()
                            && options.solid.is_none()
                            && pending.is_none()
                            && arrival.is_none()
                        {
                            pending = Some(enqueue(
                                &requests,
                                loaded,
                                state.eyes,
                                1 - index,
                                Instant::now(),
                            )?);
                        }
                    }
                    window.request_redraw();
                }
                Event::PrimaryClick
                    if manual && !options.walk_check && options.capture.is_none() =>
                {
                    if let Err(err) = window.capture_cursor() {
                        eprintln!("Nieves ash cursor: {err}");
                    }
                }
                Event::MouseMotion { delta }
                    if manual
                        && !options.walk_check
                        && options.capture.is_none()
                        && window.cursor_captured()
                        && !room.as_ref().is_some_and(refuge_room::Room::reading_map) =>
                {
                    if let Some(walk) = runtime.as_mut().and_then(|state| state.walk.as_mut()) {
                        walk.look_mouse(delta);
                    }
                }
                Event::FocusLost => {
                    if let Some(walk) = runtime.as_mut().and_then(|state| state.walk.as_mut()) {
                        walk.clear_input();
                    }
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    if let Some(state) = &mut runtime {
                        state.gpu.resize(window.drawable_size())?;
                    }
                    window.request_redraw();
                }
                Event::CloseRequested => {
                    if !manual && !finished {
                        return Err("Nieves benchmark closed before completion".into());
                    }
                    if !options.fracture_check
                        && !options.fracture_restore_check
                        && let (Some(lab), Some(path)) = (&lab, &options.fracture_save)
                    {
                        lab.save_ruins(path, &scene)?;
                    }
                    drop(runtime.take());
                }
                _ => {}
            }
            Ok(())
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn polish_keeps_both_fixtures_and_places_contact_and_paths() {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let scene = Scene::load(&p, true, true, false, true, true, true).unwrap();
        assert_eq!(scene.counts, [43, 43]);
        assert!(scene.contacts.iter().all(|stamps| stamps.len() >= 43));
        assert_eq!(scene.lights.len(), 4);
        assert!(
            scene
                .lights
                .iter()
                .all(|v| v[0][2] > scene.light_blockers[0][1][2])
        );
        let props = scene.props(0).unwrap();
        assert!(
            props
                .mesh
                .vertices
                .iter()
                .any(|v| v[6] == refuge_art::WINDOW_KIND)
        );
        assert!(
            props
                .mesh
                .vertices
                .iter()
                .any(|v| v[6] == refuge_art::ROOF_SNOW_KIND)
        );
        assert_eq!(scene.packed_snow([-15.2, 6.2]), 1.0);
        assert_eq!(scene.packed_snow([1028.0, -33.0]), 1.0);
        assert_eq!(scene.packed_snow([-30.0, 6.2]), 0.0);
        let tree = look::variation("Abeto.glb", [12.0, 10.0], true);
        let neighbor = look::variation("Abeto.glb", [14.0, 11.0], true);
        assert!(tree.pine && tree.sink > 0.0 && tree.scale != neighbor.scale);
    }

    #[test]
    fn refuge_cup_marks_an_entire_authored_mesh_and_no_other_enamel() {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let scene = Scene::load_variant(
            &p,
            true,
            true,
            false,
            true,
            scene::Art {
                refuge: true,
                window_light: true,
                interior: true,
                finish: 0,
            },
        )
        .unwrap();
        let mesh = scene.props(0).unwrap().mesh;
        assert!(
            mesh.vertices.iter().filter(|v| v[6] == 434.0).count() >= 96,
            "authored paper must keep a distinct surface ID"
        );
        let origin = scene.refuge_position;
        let y0 = scene.floor(origin).unwrap();
        let mut count = 0;
        let mut bounds = [f32::INFINITY, f32::NEG_INFINITY];
        for tri in mesh.indices.as_chunks::<3>().0 {
            let v = std::array::from_fn::<_, 3, _>(|i| mesh.vertices[tri[i] as usize]);
            if v.iter().any(|p| p[6] == refuge_art::CUP_KIND) {
                assert!(v.iter().all(|p| p[6] == refuge_art::CUP_KIND));
                assert!(refuge_art::cup_triangle(v.map(|p| [
                    p[0] - origin[0],
                    p[1] - y0,
                    p[2] - origin[1]
                ])));
                for p in v {
                    bounds[0] = bounds[0].min(p[1] - y0);
                    bounds[1] = bounds[1].max(p[1] - y0);
                }
                count += 1;
            }
        }
        assert_eq!(count, (refuge_art::CUP_SIDES * 20) as usize);
        assert!(bounds[0] < 1.411 && bounds[1] > 1.533);
        assert!(
            scene
                .props(1)
                .unwrap()
                .mesh
                .vertices
                .iter()
                .all(|v| v[6] != refuge_art::CUP_KIND)
        );
    }

    #[test]
    fn refuge_wood_changes_material_coordinates_not_geometry() {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let mut scene = Scene::load(&p, true, true, false, true, true, true).unwrap();
        let polished = scene.props(0).unwrap();
        assert!(
            scene
                .props(1)
                .unwrap()
                .mesh
                .vertices
                .iter()
                .all(|v| v[6] != refuge_art::WOOD_KIND)
        );
        scene.refuge_wood = false;
        let old = scene.props(0).unwrap();
        assert_eq!(polished.mesh.indices, old.mesh.indices);
        assert_eq!(polished.mesh.vertices.len(), old.mesh.vertices.len());
        let mut wood = 0;
        for (i, (a, b)) in old
            .mesh
            .vertices
            .iter()
            .zip(&polished.mesh.vertices)
            .enumerate()
        {
            assert_eq!(&a[..6], &b[..6]);
            if b[6] == refuge_art::WOOD_KIND {
                wood += 1;
                assert_eq!(a[6], 17.0);
                let [x, y, z] = polished.mesh.uvs[i];
                assert!(x.abs() < 4.25 && (0.35..4.9).contains(&y) && z.abs() < 3.0);
            } else {
                assert_eq!(a, b);
                assert_eq!(old.mesh.uvs[i], polished.mesh.uvs[i]);
            }
        }
        assert!(wood > 500);
    }

    #[test]
    fn snow_drifts_leave_sector_geometry_and_lod_unchanged() {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let mut scene = Scene::load(&p, true, false, false, true, true, true).unwrap();
        scene.drift_patches = Some([0, 1].map(|i| deep_snow::Patch::new(&scene, i, false)));
        let workers = PageWorkers::new(5).unwrap();
        for target in scene.targets {
            scene.snow_drifts = false;
            let before = scene.ground(target, &workers).unwrap();
            scene.snow_drifts = true;
            let after = scene.ground(target, &workers).unwrap();
            assert_eq!(before.mesh.indices, after.mesh.indices);
            assert_eq!(before.mesh.vertices.len(), after.mesh.vertices.len());
            let mut visible = 0;
            for (a, b) in before.mesh.vertices.iter().zip(&after.mesh.vertices) {
                assert_eq!(a[..8], b[..8]);
                assert!(b[8..].iter().all(|v| (0.0..=1.0).contains(v)));
                visible += usize::from(b[8] > 0.3 || b[9] > 0.3);
            }
            assert!(visible > 1000);
        }
    }

    #[test]
    fn real_nieves_has_two_disjoint_dense_sectors_and_paged_ground() {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let scene = Scene::load(&p, true, true, false, false, false, false).unwrap();
        assert_eq!(scene.counts, [43, 43]);
        assert_eq!(scene.light_blockers.len(), 1);
        assert_eq!(scene.obstacles.len(), 2);
        assert!(scene.floor(scene.spawn).is_some());
        assert!(scene.lights[0][0][2] > scene.light_blockers[0][1][2]);
        let workers = PageWorkers::new(5).unwrap();
        for (i, target) in scene.targets.into_iter().enumerate() {
            let terrain = scene.ground(target, &workers).unwrap();
            assert_eq!((terrain.pages, terrain.workers), (169, 5));
            assert!(
                terrain
                    .mesh
                    .vertices
                    .iter()
                    .all(|v| v[6] == 16.0 && (0.0..=1.0).contains(&v[7]))
            );
            let props = scene.props(i).unwrap();
            assert_eq!(props.models, 43);
            assert_eq!(props.mesh.uvs.len(), props.mesh.vertices.len());
            assert!(props.mesh.vertices.iter().all(|v| v[6] == 17.0));
            assert!(
                props
                    .mesh
                    .uvs
                    .iter()
                    .all(|uv| (0.0..576.0).contains(&uv[2]))
            );
            assert!(!props.mesh.indices.is_empty());
            assert!(
                props
                    .mesh
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < props.mesh.vertices.len())
            );
        }
    }
}
