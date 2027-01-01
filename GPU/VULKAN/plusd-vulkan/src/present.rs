//! Composición de `swapchain` + `command` para presentar un cuadro.
//!
//! `Present` es el primer consumidor real de las categorías base: crea la
//! superficie desde el handle de `plusd-window`, abre la swapchain, graba un
//! *dynamic rendering* y lo presenta. La feature `preview` añade un pipeline
//! de diagnóstico.
//!
//! Present retiene la ventana y el contexto hasta destruir los recursos hijos.

#[cfg(feature = "preview")]
mod ambient;
#[cfg(feature = "preview")]
mod area_lights;
mod budget;
#[cfg(feature = "preview")]
mod compose_options;
#[cfg(feature = "preview")]
mod director_palette;
#[cfg(feature = "preview")]
mod eyes;
#[cfg(feature = "preview")]
mod frame_resources;
#[cfg(feature = "preview")]
mod glass;
#[cfg(feature = "preview")]
mod graph;
#[cfg(feature = "preview")]
mod smoke_pane;
#[cfg(feature = "preview")]
pub use glass::GlassPane;
#[cfg(feature = "preview")]
mod irradiance;
#[cfg(feature = "preview")]
mod optical_graph;
mod record;
#[cfg(feature = "preview")]
mod transfer;
#[cfg(feature = "preview")]
pub use director_palette::reserve as reserve_director_palette;
#[cfg(feature = "preview")]
pub use eyes::EyeStats;
#[cfg(feature = "preview")]
mod frame_history;
#[cfg(feature = "preview")]
mod local_shadow;
#[cfg(feature = "preview")]
mod lvc;
#[cfg(feature = "preview")]
mod pass_helpers;
#[cfg(feature = "preview")]
mod passes;
#[cfg(feature = "preview")]
mod path_frame;
#[cfg(feature = "preview")]
mod path_fused;
#[cfg(feature = "preview")]
mod post_bloom;
#[cfg(feature = "preview")]
mod radiance_temporal;
#[cfg(feature = "preview")]
mod retire;
#[cfg(feature = "preview")]
mod spatial_scale;
#[cfg(feature = "preview")]
mod vrs_region;
#[cfg(feature = "preview")]
mod world_scale;
#[cfg(feature = "preview")]
use radiance_temporal::RadiancePointCache;
#[cfg(feature = "preview")]
mod shadow;
#[cfg(feature = "preview")]
mod shadow_cache;
#[cfg(feature = "preview")]
mod shadow_prepare;
#[cfg(feature = "preview")]
mod uniform_audit;
#[cfg(feature = "preview")]
pub use local_shadow::LocalSpotShadow;
#[cfg(feature = "preview")]
mod timer;
#[cfg(feature = "preview")]
use timer::GpuTimer;
#[cfg(feature = "preview")]
mod software_rt;
#[cfg(feature = "preview")]
mod static_sectors;
#[cfg(feature = "preview")]
mod upload;
#[cfg(feature = "preview")]
mod winter;
#[cfg(feature = "preview")]
mod world_effects;
#[cfg(feature = "preview")]
mod world_light;
#[cfg(feature = "preview")]
pub use winter::{WinterContact, WinterLook};

use ash::vk;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::command::{Pool, Sync};
use crate::context::Context;
use crate::core::Error;
use crate::swapchain::{Surface, Swapchain};
#[cfg(feature = "preview")]
use crate::{
    TerrainView,
    memory::{DEPTH_FORMAT, FrameImage, MemoryInfo},
    pipeline::Pipeline,
    scene::Mesh,
};

#[cfg(feature = "preview")]
struct Terrain {
    glass_pane: Option<GlassPane>,
    layers: std::collections::BTreeMap<usize, Mesh>,
    retired: retire::Retired,
    optical_graph: Option<crate::vector_occlusion::SourceGraph>,
    world_light: Option<world_light::Layer>,
    static_ground: [Option<Mesh>; 2],
    active_static_ground: Option<usize>,
    static_props: [Option<Mesh>; 2],
    active_static_props: Option<usize>,
    shadow_pipeline: Pipeline,
    local_shadow: Option<local_shadow::Target>,
    planar_pipeline: Option<Pipeline>,
    water_level: Option<f32>,
    winter_footprints: Option<[[[f32; 4]; 2]; winter::FOOT_COUNT]>,
    winter_foot_fill: [f32; winter::FOOT_COUNT],
    winter_weather: [f32; 4],
    winter_contact_look: bool,
    winter_refuge_finish: [bool; 2],
    refuge_draft: bool,
    winter_deep_relief: bool,
    winter_sole_polish: bool,
    winter_night: Option<[[f32; 4]; 2]>,
    fracture_poses: Option<[[f32; 4]; crate::pipeline::FRACTURE_PIECES]>,
    fracture_rolls: Option<[[f32; 4]; crate::pipeline::FRACTURE_PIECES]>,
    fracture_rigid: Option<[[[f32; 4]; 2]; crate::pipeline::FRACTURE_PIECES]>,
    refuge_room: Option<[[f32; 4]; 4]>,
    refuge_route: [[f32; 4]; 2],
    service_lights: [[f32; 4]; crate::pipeline::SERVICE_LIGHTS + 1],
    previous_service_lights: std::cell::Cell<[[f32; 4]; crate::pipeline::SERVICE_LIGHTS + 1]>,
    refuge_route_previous: std::cell::Cell<[[f32; 4]; 2]>,
    refuge_wet: Option<[[f32; 4]; crate::pipeline::WET_FOOT_MARKS * 2 + 1]>,
    rubble_snow_burst: Option<FractureBurst>,
    step_snow_burst: Option<FractureBurst>,
    eyes: Option<(usize, eyes::Eyes)>,
    eye_torch: [f32; 4],
    fracture_burst: Option<FractureBurst>,
    world_bursts: [Option<WorldBurst>; 8],
    smoke_trail: Option<SmokeTrail>,
    snow_load: u32,
    winter_air: [f32; 2],
    winter_clouds: [f32; 4],
    winter_ground: [[f32; 4]; 75],
    winter_ground_dirty: std::cell::Cell<bool>,
    winter_snow_seed: Option<u32>,
    winter_shelter: Option<[[f32; 4]; 2]>,
    _palette: crate::memory::Buffer,
    director_palette: Option<director_palette::DynamicPalette>,
    _ray_geometry: Option<crate::memory::Buffer>,
    previous_pose: crate::memory::Buffer,
    area_lights_pending: Option<[[[f32; 4]; 2]; crate::pipeline::MAX_LOCAL_LIGHTS]>,
    local_lights_pending: Option<area_lights::LocalPacket>,
    clustered_lights_pending: Option<Vec<u32>>,
    _material_maps: Vec<FrameImage>,
    mesh: Mesh,
    depth: FrameImage,
    frame: SceneFrame,
    memory: MemoryInfo,
}

/// A temporary visual event: no particulates enter the rigid-body solver.
#[cfg(feature = "preview")]
#[derive(Clone, Copy)]
pub struct FractureBurst {
    pub origin: [f32; 3],
    pub ground: f32,
    /// Packed path, feather, and uncompressed depth at a snow contact.
    pub snow_cover: Option<[f32; 3]>,
    pub boot_hardness: f32,
    pub tint: [f32; 3],
    pub seconds: f32,
    pub strength: f32,
    pub fibres: bool,
}

/// Scaled world-space particles; separate from local fracture and snow.
#[cfg(feature = "preview")]
#[derive(Clone, Copy)]
pub struct WorldBurst {
    pub burst: FractureBurst,
    pub scale: f32,
    pub flavor: u8, // 0 dust/grit, 1 spray, 2 wind, 3 pressure ring
}
/// Persistent procedural trail: one world-space source and a bounded GPU history.
#[cfg(feature = "preview")]
#[derive(Clone, Copy, Debug)]
pub struct SmokeTrail {
    pub origin: [f32; 3],
    pub radius: f32,
    pub seconds: f32,
    pub strength: f32,
    pub probe_lighting: bool,
}
#[cfg(feature = "preview")]
impl SmokeTrail {
    pub const INSTANCES: u32 = 48;
    pub fn valid(self) -> bool {
        self.origin
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1.0e6)
            && (0.05..=16.0).contains(&self.radius)
            && (0.0..4.0).contains(&self.seconds)
            && (0.0..=1.0).contains(&self.strength)
    }
}

#[cfg(feature = "preview")]
impl FractureBurst {
    pub const CANDIDATES: u32 = 224;

    pub fn boot_candidates(hardness: f32) -> u32 {
        36 - (hardness.clamp(0.0, 1.0) * 30.0).round() as u32
    }
}

#[cfg(feature = "preview")]
const HDR: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

#[cfg(feature = "preview")]
pub fn storm_slots(snowfall: f32, load: u32) -> u32 {
    (storm_budget(snowfall, load) / 2.0).ceil() as u32 * 2
}

#[cfg(feature = "preview")]
fn storm_budget(snowfall: f32, load: u32) -> f32 {
    ((8.0 + 24.0 * snowfall.clamp(0.0, 1.0)) * load.clamp(1, 4) as f32).clamp(8.0, 64.0)
}

#[cfg(feature = "preview")]
struct PlanarTarget {
    region: Option<FrameImage>,
    region_anchor: std::cell::RefCell<vrs_region::AnchorState>,
    color: FrameImage,
    depth: FrameImage,
    extent: vk::Extent2D,
}

#[cfg(feature = "preview")]
impl PlanarTarget {
    fn new(device: &ash::Device, memory: MemoryInfo, extent: vk::Extent2D) -> Result<Self, Error> {
        let extent = vk::Extent2D {
            width: extent.width.div_ceil(2),
            height: extent.height.div_ceil(2),
        };
        Ok(Self {
            region: None,
            region_anchor: Default::default(),
            color: FrameImage::new(device, memory, extent, HDR)?,
            depth: FrameImage::new(device, memory, extent, DEPTH_FORMAT)?,
            extent,
        })
    }
}
#[cfg(feature = "preview")]
struct SceneFrame {
    output_scale: Option<spatial_scale::OutputScale>,
    render_extent: vk::Extent2D,
    glass_pipeline: Option<Pipeline>,
    glass_smoke: Option<smoke_pane::SmokePaneLayer>,
    compose: Pipeline,
    bloom: Option<post_bloom::Pyramid>,
    radiance_points: Option<RadiancePointCache>,
    path_frame: Option<path_frame::PathFrame>,
    snow: Option<Pipeline>,
    history_alias: Option<frame_resources::HistoryAlias>,
    hdr: FrameImage,
    geometry: FrameImage,
    motion: FrameImage,
    light: FrameImage,
    planar: Option<PlanarTarget>,
    history: FrameImage,
    previous_geometry: FrameImage,
    shadow: [FrameImage; 3],
    shadow_stamp: Option<shadow_cache::Stamp>,
    shadow_reuse: bool,
    shadow_counts: [u64; 2],
    static_depth: Option<[FrameImage; 3]>,
    static_stamps: [Option<shadow_cache::StaticStamp>; 3],
    static_observed: [Option<shadow_cache::StaticStamp>; 3],
    static_counts: [u64; 2],
    previous: std::cell::Cell<Option<frame_history::FrameHistory>>,
    uniform_audit: uniform_audit::Audit,
}

type CameraData = [[f32; 4]; 4];

/// Ventana lista para presentar el cuadro de diagnóstico de Vulkan.
pub struct Present<W> {
    device: ash::Device,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    queue: vk::Queue,
    pool: Pool,
    sync: Sync,
    swapchain: Swapchain,
    surface: Surface,
    size: [u32; 2],
    budget_trace: Option<budget::BudgetTrace>,
    #[cfg(feature = "preview")]
    pipeline: Pipeline,
    #[cfg(feature = "preview")]
    external_images: Vec<FrameImage>,
    #[cfg(feature = "preview")]
    capture: Option<crate::memory::Buffer>,
    #[cfg(feature = "preview")]
    actor_walk: [f32; 7],
    #[cfg(feature = "preview")]
    actor_action: f32,
    #[cfg(feature = "preview")]
    replay: bool,
    #[cfg(feature = "preview")]
    validation_frame: Option<u32>,
    #[cfg(feature = "preview")]
    skip_static_history: bool,
    #[cfg(feature = "preview")]
    adaptive_bounce: u8,
    #[cfg(feature = "preview")]
    compose_exact: compose_options::Exact,
    #[cfg(feature = "preview")]
    wet_atlas_reflections: bool,
    #[cfg(feature = "preview")]
    compose_profile: u8,
    #[cfg(feature = "preview")]
    compose_ao: u8,
    #[cfg(feature = "preview")]
    post_ao_lod: bool,
    #[cfg(feature = "preview")]
    compose_coverage: u8,
    #[cfg(feature = "preview")]
    cpu_shadow_prep: bool,
    #[cfg(feature = "preview")]
    shadow_prepared: Option<shadow_prepare::PreparedShadow>,
    #[cfg(feature = "preview")]
    show_scene_motion: u8,
    #[cfg(feature = "preview")]
    material_view: u32,
    #[cfg(feature = "preview")]
    planar_reflections: bool,
    #[cfg(feature = "preview")]
    glass_enabled: bool,
    #[cfg(feature = "preview")]
    scale_rt_possible: bool,
    #[cfg(feature = "preview")]
    night_vision_amount: f32,
    #[cfg(feature = "preview")]
    daylight: [u32; 5],
    #[cfg(feature = "preview")]
    terrain: Option<Box<Terrain>>,
    #[cfg(feature = "preview")]
    timer: Option<GpuTimer>,
    #[cfg(feature = "preview")]
    timing_pending: bool,
    _context: Context,
    _window: W,
}

impl<W> Present<W> {
    /// Abre la superficie y la swapchain para el tamaño físico actual.
    ///
    /// El contexto debe haberse creado con `ContextOptions::presentation = true`;
    /// si no, devuelve `Error::Unsupported` en lugar de fallar dentro del driver.
    pub fn new(context: Context, window: W, size: [u32; 2]) -> Result<Self, Error>
    where
        W: HasWindowHandle + HasDisplayHandle,
    {
        if !context.presentation() {
            return Err(Error::Unsupported(
                "presentar con un contexto sin swapchain habilitada",
            ));
        }
        let instance = context.instance().raw();
        let entry = context.instance().entry();
        let device = context.device().raw();
        let physical = context.device().physical();
        #[cfg(feature = "preview")]
        if crate::cine_path_filter::frame_enabled() {
            // SAFETY: physical belongs to the live context.
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            if limits.max_color_attachments < 5 {
                return Err(Error::Unsupported("CINE path needs five scene attachments"));
            }
        }
        let mut budget_trace = budget::BudgetTrace::new(context.device().memory_budget());
        if let Some(trace) = &mut budget_trace {
            trace.phase(instance, physical, device, "open");
        }
        let handle = window
            .window_handle()
            .map_err(|_| Error::Unsupported("el handle de ventana"))?;
        let display = window
            .display_handle()
            .map_err(|_| Error::Unsupported("el handle de pantalla"))?;
        let surface = Surface::create(entry, instance, handle.as_raw(), display.as_raw())?;
        if !surface.supports(physical, context.graphics_queue())? {
            return Err(Error::NoPresentQueue);
        }
        let swapchain = Swapchain::create(
            instance,
            device,
            physical,
            &surface,
            size,
            vk::SwapchainKHR::null(),
        )?;
        #[cfg(feature = "preview")]
        let compose_coverage = std::env::var("PLUSD_COMPOSE_COVERAGE")
            .ok()
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|mode| (1..=18).contains(mode))
            .unwrap_or(0);
        #[cfg(feature = "preview")]
        if compose_coverage != 0 {
            let extent = swapchain.extent();
            if !matches!(
                swapchain.format(),
                vk::Format::B8G8R8A8_SRGB | vk::Format::R8G8B8A8_SRGB
            ) || u64::from(extent.width) * u64::from(extent.height) >= (1 << 24)
                || std::env::var_os("PLUSD_VK_CAPTURA_PNG").is_none()
                || std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_none()
                || std::env::var_os("PLUSD_UNCAPPED_EXAM").is_some()
            {
                return Err(Error::Unsupported(
                    "cobertura requiere captura fija sRGB, sin UNCAPPED",
                ));
            }
        }
        let pool = Pool::create(device, context.graphics_queue())?;
        let sync = Sync::create(device, swapchain.image_count())?;
        #[cfg(feature = "preview")]
        let pipeline = Pipeline::new(device, swapchain.format(), None, &[], None)?;
        if let Some(trace) = &mut budget_trace {
            trace.phase(instance, physical, device, "ready");
        }
        Ok(Self {
            device: device.clone(),
            instance: instance.clone(),
            physical,
            queue: context.device().queue(),
            pool,
            sync,
            swapchain,
            surface,
            size,
            budget_trace,
            #[cfg(feature = "preview")]
            pipeline,
            #[cfg(feature = "preview")]
            external_images: Vec::new(),
            #[cfg(feature = "preview")]
            capture: None,
            #[cfg(feature = "preview")]
            material_view: 0,
            #[cfg(feature = "preview")]
            planar_reflections: true,
            #[cfg(feature = "preview")]
            glass_enabled: false,
            #[cfg(feature = "preview")]
            scale_rt_possible: false,
            #[cfg(feature = "preview")]
            night_vision_amount: 0.0,
            #[cfg(feature = "preview")]
            replay: std::env::var_os("PLUSD_COMPARAR_PASEO").is_some(),
            #[cfg(feature = "preview")]
            validation_frame: None,
            #[cfg(feature = "preview")]
            skip_static_history: std::env::var_os("PLUSD_HISTORIAL_ESTATICO").is_none(),
            #[cfg(feature = "preview")]
            adaptive_bounce: match std::env::var("PLUSD_ADAPTIVE_BOUNCE").as_deref() {
                Ok("1") => 1,
                Ok("2") => 2,
                _ => 0,
            },
            #[cfg(feature = "preview")]
            compose_exact: compose_options::Exact::from_env(),
            #[cfg(feature = "preview")]
            wet_atlas_reflections: std::env::var("PLUSD_WET_ATLAS_REFLECTIONS").as_deref()
                == Ok("1"),
            #[cfg(feature = "preview")]
            compose_coverage,
            #[cfg(feature = "preview")]
            post_ao_lod: std::env::var("PLUSD_POST_AO_LOD").as_deref() == Ok("1"),
            #[cfg(feature = "preview")]
            compose_ao: match std::env::var("PLUSD_COMPOSE_AO").as_deref() {
                Ok("1") => 1,
                Ok("2") => 2,
                _ => 0,
            },
            #[cfg(feature = "preview")]
            compose_profile: if std::env::var("PLUSD_UNCAPPED_EXAM").as_deref() == Ok("profile")
                && std::env::var_os("PLUSD_GPU_TIMINGS").is_some()
            {
                match std::env::var("PLUSD_COMPOSE_PROFILE").as_deref() {
                    Ok("ao") => 1,
                    Ok("bounce") => 2,
                    Ok("sun") => 3,
                    Ok("history_edges") => 4,
                    Ok("bloom") => 5,
                    _ => 0,
                }
            } else {
                0
            },
            #[cfg(feature = "preview")]
            cpu_shadow_prep: std::env::var("PLUSD_CPU_SHADOW_PREP").as_deref() == Ok("1"),
            #[cfg(feature = "preview")]
            shadow_prepared: None,
            #[cfg(feature = "preview")]
            show_scene_motion: match std::env::var("PLUSD_VK_MOSTRAR_MOVIMIENTO").as_deref() {
                Ok("actor") => 2,
                Ok("hair") => 3,
                Ok(_) => 1,
                Err(_) => 0,
            },
            #[cfg(feature = "preview")]
            daylight: [0; 5],
            #[cfg(feature = "preview")]
            terrain: None,
            #[cfg(feature = "preview")]
            actor_walk: [0.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0],
            #[cfg(feature = "preview")]
            actor_action: 0.0,
            #[cfg(feature = "preview")]
            timer: GpuTimer::new(device, instance, physical, context.graphics_queue())?,
            #[cfg(feature = "preview")]
            timing_pending: false,
            _context: context,
            _window: window,
        })
    }

    /// Graba y presenta un cuadro de diagnóstico.
    ///
    /// `Err(Error::OutOfDate)` significa que la swapchain debe recrearse; el
    /// llamador debe usar `recover_out_of_date` y volver a intentar. Un tamaño cero
    /// (ventana minimizada) no dibuja y devuelve `Ok`.
    pub fn draw(&mut self, color: [f32; 4]) -> Result<(), Error> {
        self.draw_frame(color, None, false)
    }

    #[cfg(feature = "preview")]
    pub fn set_daylight(&mut self, packed: [u32; 5]) {
        self.daylight = packed;
    }

    #[cfg(feature = "preview")]
    fn planar_reflections_enabled(&self) -> bool {
        self.planar_reflections && std::env::var_os("PLUSD_VK_SIN_REFLEJO_PLANAR").is_none()
    }

    /// Actual planar target level, usable as an additional visual demand hint.
    #[cfg(feature = "preview")]
    pub fn planar_water_level(&self) -> Option<f32> {
        let t = self.terrain.as_ref()?;
        t.frame.planar.as_ref()?;
        t.planar_pipeline.as_ref()?;
        let level = t.water_level.filter(|v| v.is_finite())?;
        let camera = t.frame.previous.get()?.camera;
        (camera[0][1] > level + 0.02 && self.daylight[0] & 0x0400_0000 == 0).then_some(level)
    }

    /// Select planar reflections before uploading a scene. Changing it does not rebuild an active scene.
    #[cfg(feature = "preview")]
    pub fn set_planar_reflections(&mut self, enabled: bool) {
        self.planar_reflections = enabled;
    }

    /// Visible-color composition only; no change to lights, visibility or geometry.
    #[cfg(feature = "preview")]
    pub fn set_night_vision_amount(&mut self, amount: f32) {
        self.night_vision_amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// Explicit per-frame clock for deterministic hardware QA only.
    /// The caller owns the replay state; this does not alter the normal game clock.
    #[cfg(feature = "preview")]
    pub fn set_validation_frame(&mut self, frame: Option<u32>) {
        self.validation_frame = frame;
    }

    #[cfg(feature = "preview")]
    pub fn set_material_view(&mut self, view: u32) {
        self.material_view = material_view_id(view);
    }

    /// Whether the scene owns its geometric local spotlight shadow target.
    #[cfg(feature = "preview")]
    pub fn has_local_spot_shadow(&self) -> bool {
        self.terrain
            .as_ref()
            .is_some_and(|terrain| terrain.local_shadow.is_some())
    }

    #[cfg(feature = "preview")]
    pub fn set_actor_walk(&mut self, transform: [f32; 4], seconds: f32) {
        self.set_actor_locomotion(transform, seconds, 1.0, 0.0);
    }

    #[cfg(feature = "preview")]
    pub fn set_actor_locomotion(
        &mut self,
        transform: [f32; 4],
        seconds: f32,
        weight: f32,
        idle_time: f32,
    ) {
        if !weight.is_finite() || !idle_time.is_finite() {
            return;
        }
        if transform.iter().all(|x| x.is_finite()) && seconds.is_finite() {
            self.actor_walk = [
                transform[0],
                transform[1],
                transform[2],
                transform[3],
                seconds,
                weight.clamp(0.0, 1.0),
                idle_time,
            ];
        }
    }

    /// Optional normalized action pose and a generic normalized screen meter.
    /// None preserves the original rendering and animation contracts.
    #[cfg(feature = "preview")]
    pub fn set_actor_presentation(&mut self, action: Option<f32>, meter: Option<f32>) {
        self.actor_action = action
            .filter(|v| v.is_finite())
            .map_or(0.0, |v| 1.0 + v.clamp(0.0, 1.0));
        if let Some(t) = &mut self.terrain {
            t.refuge_route[1][3] = meter
                .filter(|v| v.is_finite())
                .map_or(0.0, |v| 1.0 + v.clamp(0.0, 1.0));
        }
    }

    /// Optional screen print in the final compose pass. The map takes precedence.
    #[cfg(feature = "preview")]
    pub fn set_ink_impact(&mut self, phase: Option<f32>) {
        if let Some(t) = &mut self.terrain {
            let channel = &mut t.refuge_route[1][2];
            if *channel <= 0.0 {
                *channel = phase
                    .filter(|x| (0.0..=1.0).contains(x))
                    .map_or(0.0, |x| -1.0 - x);
            }
        }
    }

    /// Charge grade shares the optional display channel. Map and ink win.
    #[cfg(feature = "preview")]
    pub fn set_charge_intensity(&mut self, amount: f32) {
        self.set_charge_art(amount, false);
    }

    #[cfg(feature = "preview")]
    pub fn set_charge_art(&mut self, amount: f32, stylized: bool) {
        if let Some(t) = &mut self.terrain {
            let z = &mut t.refuge_route[1][2];
            if *z == 0. || *z <= -3. {
                *z = if amount.is_finite() && amount > 0. {
                    -(if stylized { 5. } else { 3. }) - amount.min(1.)
                } else {
                    0.
                };
            }
        }
    }

    /// CPU-only hint from prior recorded camera state. Not a visibility proof;
    /// consumers must prioritize mandatory work independently of this hint.
    #[cfg(feature = "preview")]
    pub fn previous_scene_view(&self) -> Option<(TerrainView, f32)> {
        let c = self.terrain.as_ref()?.frame.previous.get()?.camera;
        Some((
            TerrainView {
                basis: c.map(|v| [v[0], v[1], v[2]]),
                focal: c[1][3],
                near: c[2][3],
                far: c[3][3],
            },
            c[0][3],
        ))
    }

    /// Takes the previous submitted frame's three GPU pass times (milliseconds),
    /// available after the next draw reads its completed timestamp queries.
    #[cfg(feature = "preview")]
    pub fn take_gpu_timing_sample(&mut self) -> Option<[f64; 3]> {
        self.timer.as_mut().and_then(GpuTimer::take_sample)
    }

    /// Detailed previous-frame timestamps: setup/cascades, local shadow,
    /// scene (including planar reflection), and composition/history, in ms.
    /// Consumes the same sample as the aggregate three-pass API.
    #[cfg(feature = "preview")]
    pub fn take_gpu_detailed_timing_sample(&mut self) -> Option<[f64; 4]> {
        self.timer.as_mut().and_then(GpuTimer::take_detailed_sample)
    }

    /// Presenta el terreno desde una cámara con el aspecto de la swapchain actual.
    #[cfg(feature = "preview")]
    pub fn draw_terrain(&mut self, color: [f32; 4], view: TerrainView) -> Result<(), Error> {
        self.draw_frame(color, Some(view.pack(self.swapchain.extent())?), false)
    }

    /// Presenta el color lineal solicitado por un productor externo.
    pub fn clear_frame(&mut self, rgba: [f32; 4]) -> Result<(), Error> {
        if !rgba.iter().all(|value| (0.0..=1.0).contains(value)) {
            return Err(Error::Unsupported("color RGBA fuera de rango"));
        }
        self.draw_frame(rgba, None, true)
    }

    fn draw_frame(
        &mut self,
        color: [f32; 4],
        camera: Option<CameraData>,
        clear_only: bool,
    ) -> Result<(), Error> {
        if self.size.contains(&0) {
            return Ok(());
        }
        #[cfg(feature = "preview")]
        if !clear_only && self.terrain.is_some() != camera.is_some() {
            return Err(Error::Unsupported(
                "dibujar terreno sin malla y cámara compatibles",
            ));
        }
        #[cfg(feature = "preview")]
        {
            self.shadow_prepared = if self.cpu_shadow_prep && !clear_only {
                self.prepare_shadows(camera)
            } else {
                None
            };
        }
        self.sync.wait()?;
        #[cfg(feature = "preview")]
        self.collect_retired("frame_wait");
        if let Some(trace) = &mut self.budget_trace {
            trace.before(&self.instance, self.physical, &self.device);
        }
        #[cfg(feature = "preview")]
        if self.timing_pending
            && let Some(timer) = &mut self.timer
        {
            timer.read()?;
            self.timing_pending = false;
        }
        let (image, suboptimal) = match unsafe {
            self.swapchain.loader().acquire_next_image(
                self.swapchain.raw(),
                u64::MAX,
                self.sync.image_available(),
                vk::Fence::null(),
            )
        } {
            Ok(pair) => pair,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Err(Error::OutOfDate),
            Err(error) => return Err(Error::Vulkan(error)),
        };

        let command = self.pool.begin()?;
        #[cfg(feature = "preview")]
        if let Some(t) = &self.terrain {
            t.frame.begin_submission();
        }
        self.record(command, image, color, camera, clear_only)?;
        // SAFETY: el command buffer está grabando y pertenece al pool.
        unsafe { self.device.end_command_buffer(command) }.map_err(Error::Vulkan)?;
        let wait = [vk::SemaphoreSubmitInfo::default()
            .semaphore(self.sync.image_available())
            .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
        let signal = [self.sync.render_finished(image)];
        let signal_info = [vk::SemaphoreSubmitInfo::default()
            .semaphore(signal[0])
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(command)];
        let submit = vk::SubmitInfo2::default()
            .wait_semaphore_infos(&wait)
            .command_buffer_infos(&commands)
            .signal_semaphore_infos(&signal_info);
        self.sync.reset()?;
        // SAFETY: el comando terminó de grabarse, los semáforos y el fence
        // pertenecen a este dispositivo y la cola es la de gráficos.
        unsafe {
            self.device
                .queue_submit2(self.queue, &[submit], self.sync.in_flight())
        }
        .map_err(Error::Vulkan)?;
        self.sync.submitted();
        #[cfg(feature = "preview")]
        if let Some(t) = &mut self.terrain {
            t.frame.commit_submission();
        }
        if let Some(trace) = &mut self.budget_trace {
            trace.submitted();
        }
        #[cfg(feature = "preview")]
        {
            self.timing_pending = self.timer.is_some() && camera.is_some();
        }
        let swapchains = [self.swapchain.raw()];
        let indices = [image];
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&signal)
            .swapchains(&swapchains)
            .image_indices(&indices);
        // SAFETY: la swapchain y la cola pertenecen al dispositivo; el índice
        // salió de `acquire_next_image` en este mismo cuadro.
        let presented = unsafe { self.swapchain.loader().queue_present(self.queue, &present) };
        if let Some(trace) = &mut self.budget_trace {
            trace.after(&self.instance, self.physical, &self.device);
        }
        classify_present(suboptimal, presented)
    }

    /// Recrea la swapchain para un tamaño nuevo. Un tamaño cero suspende el
    /// dibujo sin destruir nada, para que restaurar la ventana sea barato.
    pub fn resize(&mut self, size: [u32; 2]) -> Result<(), Error> {
        self.reconfigure(size, false)
    }

    /// Recupera una surface invalidada incluso si su tamaño no cambió.
    /// Un tamaño cero suspende el dibujo hasta la próxima restauración.
    pub fn recover_out_of_date(&mut self, size: [u32; 2]) -> Result<(), Error> {
        self.reconfigure(size, true)
    }

    fn reconfigure(&mut self, size: [u32; 2], invalidated: bool) -> Result<(), Error> {
        let rebuild = needs_rebuild(self.size, size, invalidated);
        self.size = size;
        if rebuild { self.recreate() } else { Ok(()) }
    }

    /// Fuerza la recreación conservando el tamaño actual (por `OutOfDate`).
    pub fn recreate(&mut self) -> Result<(), Error> {
        if self.size.contains(&0) {
            return Ok(());
        }
        // SAFETY: se espera a que no quede trabajo en vuelo antes de retirar la
        // swapchain anterior.
        self.sync.device_idle()?;
        if let Some(trace) = &mut self.budget_trace {
            trace.phase(&self.instance, self.physical, &self.device, "before_resize");
        }
        let next = Swapchain::create(
            &self.instance,
            &self.device,
            self.physical,
            &self.surface,
            self.size,
            self.swapchain.raw(),
        )?;
        #[cfg(feature = "preview")]
        if let Some(terrain) = &mut self.terrain {
            let frame = SceneFrame::new(
                &self.device,
                terrain.memory,
                next.extent(),
                next.format(),
                terrain.planar_pipeline.is_some(),
                terrain.winter_footprints.is_some() || terrain.frame.snow.is_some(),
                self.glass_enabled,
                self._context.device().vrs_region(),
                post_bloom::linear_supported(&self.instance, self.physical),
                spatial_scale::ray_compatible(
                    self.scale_rt_possible
                        || terrain._ray_geometry.is_some()
                        || terrain
                            .world_light
                            .as_ref()
                            .is_some_and(|l| l.rays.is_some()),
                ) && spatial_scale::supported(&self.instance, self.physical, next.format()),
                &terrain.previous_pose,
                &self.pool,
                self.queue,
            )?;
            terrain.depth = FrameImage::new(
                &self.device,
                terrain.memory,
                frame.render_extent,
                DEPTH_FORMAT,
            )?;
            terrain.frame = frame;
        } else if self.pipeline.format != next.format() {
            let views: Vec<_> = self
                .external_images
                .iter()
                .map(|image| image.view)
                .collect();
            self.pipeline = Pipeline::new(&self.device, next.format(), None, &views, None)?;
        }
        // La swapchain anterior queda retirada cuando `next` se crea. Asignarla
        // aquí la destruye junto con sus vistas, ya sin trabajo en vuelo.
        self.swapchain = next;
        self.sync = Sync::create(&self.device, self.swapchain.image_count())?;
        if let Some(trace) = &mut self.budget_trace {
            trace.phase(&self.instance, self.physical, &self.device, "after_resize");
        }
        Ok(())
    }

    /// Tamaño físico usado por la swapchain.
    pub fn extent(&self) -> [u32; 2] {
        [
            self.swapchain.extent().width,
            self.swapchain.extent().height,
        ]
    }

    /// Formato de color elegido, en texto, para la línea de diagnóstico.
    pub fn format_name(&self) -> String {
        format!("{:?}", self.swapchain.format())
    }
}

impl<W> Drop for Present<W> {
    fn drop(&mut self) {
        // SAFETY: se espera a que el dispositivo termine antes de destruir
        // semáforos, pool, vistas y swapchain, en ese orden de campos.
        if self.sync.device_idle().is_ok() {
            if let Some(trace) = &mut self.budget_trace {
                trace.phase(&self.instance, self.physical, &self.device, "closing_idle");
            }
            #[cfg(feature = "preview")]
            if self.sync.tracing() {
                self.collect_retired("closing_idle");
            }
        }
    }
}

// Both acquire and present can independently report VK_SUBOPTIMAL_KHR.
// Preserve fatal errors; rebuild only on surface invalidation.
fn classify_present(
    acquire_suboptimal: bool,
    presented: Result<bool, vk::Result>,
) -> Result<(), Error> {
    match presented {
        Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Err(Error::OutOfDate),
        Err(error) => Err(Error::Vulkan(error)),
        Ok(false) if !acquire_suboptimal => Ok(()),
        Ok(_) => Err(Error::OutOfDate),
    }
}

fn needs_rebuild(current: [u32; 2], requested: [u32; 2], invalidated: bool) -> bool {
    !requested.contains(&0) && (invalidated || current != requested)
}

#[cfg(any(feature = "preview", test))]
fn material_view_id(view: u32) -> u32 {
    match view {
        32..=48 => view,
        _ => view.min(29),
    }
}
#[cfg(test)]
mod surface_tests {
    use super::{Error, classify_present, material_view_id, needs_rebuild, vk};

    #[test]
    fn cine_path_diagnostics_do_not_alias_reserved_views() {
        for view in 32..=48 {
            assert_eq!(material_view_id(view), view);
        }
        for view in [30, 31, 49, u32::MAX] {
            assert_eq!(material_view_id(view), 29);
        }
    }

    #[test]
    fn handles_suboptimal_from_acquire_or_present_and_preserves_errors() {
        assert!(classify_present(false, Ok(false)).is_ok());
        for (acquire, present) in [(true, false), (false, true), (true, true)] {
            assert!(matches!(
                classify_present(acquire, Ok(present)),
                Err(Error::OutOfDate)
            ));
        }
        assert!(matches!(
            classify_present(false, Err(vk::Result::ERROR_OUT_OF_DATE_KHR)),
            Err(Error::OutOfDate)
        ));
        assert!(matches!(
            classify_present(true, Err(vk::Result::ERROR_DEVICE_LOST)),
            Err(Error::Vulkan(vk::Result::ERROR_DEVICE_LOST))
        ));
    }

    #[test]
    fn same_size_invalidation_rebuilds_but_minimized_surface_waits() {
        let size = [1280, 720];
        assert!(!needs_rebuild(size, size, false));
        assert!(needs_rebuild(size, size, true));
        assert!(needs_rebuild(size, [800, 600], false));
        assert!(needs_rebuild(size, [800, 600], true));
        assert!(!needs_rebuild(size, [0, 0], true));
        assert!(needs_rebuild([0, 0], size, false));
    }
}
