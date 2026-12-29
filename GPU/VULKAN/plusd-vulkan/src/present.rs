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
#[cfg(feature = "preview")]
mod eyes;
#[cfg(feature = "preview")]
mod irradiance;
#[cfg(feature = "preview")]
pub use eyes::EyeStats;
#[cfg(feature = "preview")]
mod local_shadow;
#[cfg(feature = "preview")]
mod passes;
#[cfg(feature = "preview")]
mod retire;
#[cfg(feature = "preview")]
mod shadow;
#[cfg(feature = "preview")]
mod shadow_cache;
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
    layers: std::collections::BTreeMap<usize, Mesh>,
    retired: retire::Retired,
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
    snow_load: u32,
    winter_air: [f32; 2],
    winter_clouds: [f32; 4],
    winter_ground: [[f32; 4]; 75],
    winter_ground_dirty: std::cell::Cell<bool>,
    winter_snow_seed: Option<u32>,
    winter_shelter: Option<[[f32; 4]; 2]>,
    _palette: crate::memory::Buffer,
    _ray_geometry: Option<crate::memory::Buffer>,
    previous_pose: crate::memory::Buffer,
    area_lights_pending: Option<[[[f32; 4]; 2]; crate::pipeline::MAX_LOCAL_LIGHTS]>,
    local_lights_pending: Option<area_lights::LocalPacket>,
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
            color: FrameImage::new(device, memory, extent, HDR)?,
            depth: FrameImage::new(device, memory, extent, DEPTH_FORMAT)?,
            extent,
        })
    }
}
#[cfg(feature = "preview")]
struct SceneFrame {
    compose: Pipeline,
    snow: Option<Pipeline>,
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
    previous: std::cell::Cell<Option<passes::FrameHistory>>,
}
#[cfg(feature = "preview")]
impl SceneFrame {
    fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        format: vk::Format,
        planar_enabled: bool,
        winter_enabled: bool,
        scene_probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        let planar = planar_enabled
            .then(|| PlanarTarget::new(device, memory, extent))
            .transpose()?;
        let hdr = FrameImage::new(device, memory, extent, HDR)?;
        let geometry = FrameImage::new(device, memory, extent, HDR)?;
        let motion = FrameImage::new(device, memory, extent, HDR)?;
        let light = FrameImage::new(device, memory, extent, HDR)?;
        let history = FrameImage::new(device, memory, extent, HDR)?;
        let previous_geometry = FrameImage::new(device, memory, extent, HDR)?;
        let split = std::env::var_os("PLUSD_SHADOW_STATIC_SPLIT").is_some();
        let make_shadow = |i| {
            if split {
                FrameImage::shadow_transfer(device, memory, shadow::extent(i))
            } else {
                FrameImage::new(device, memory, shadow::extent(i), DEPTH_FORMAT)
            }
        };
        let shadow = [make_shadow(0)?, make_shadow(1)?, make_shadow(2)?];
        let static_depth = if split {
            Some([make_shadow(0)?, make_shadow(1)?, make_shadow(2)?])
        } else {
            None
        };
        let compose = Pipeline::new_composition(
            device,
            format,
            &[
                hdr.view,
                geometry.view,
                history.view,
                shadow[0].view, // near
                shadow[2].view, // far: radius 128
                shadow[1].view, // mid: radius 64
                previous_geometry.view,
                motion.view,
                light.view,
                planar.as_ref().map_or(hdr.view, |target| target.color.view),
            ],
            scene_probe,
        )?;
        let snow = winter_enabled
            .then(|| Pipeline::new_snow(device, format, geometry.view, scene_probe))
            .transpose()?;
        Ok(Self {
            compose,
            snow,
            hdr,
            geometry,
            motion,
            light,
            planar,
            history,
            shadow,
            shadow_stamp: None,
            shadow_reuse: std::env::var_os("PLUSD_SHADOW_CACHE").is_some(),
            shadow_counts: [0; 2],
            static_depth,
            static_stamps: Default::default(),
            static_observed: Default::default(),
            static_counts: [0; 2],
            previous_geometry,
            previous: std::cell::Cell::new(None),
        })
    }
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
    #[cfg(feature = "preview")]
    pipeline: Pipeline,
    #[cfg(feature = "preview")]
    external_images: Vec<FrameImage>,
    #[cfg(feature = "preview")]
    capture: Option<crate::memory::Buffer>,
    #[cfg(feature = "preview")]
    actor_walk: [f32; 7],
    #[cfg(feature = "preview")]
    replay: bool,
    #[cfg(feature = "preview")]
    skip_static_history: bool,
    #[cfg(feature = "preview")]
    show_scene_motion: u8,
    #[cfg(feature = "preview")]
    material_view: u32,
    #[cfg(feature = "preview")]
    planar_reflections: bool,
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
        let pool = Pool::create(device, context.graphics_queue())?;
        let sync = Sync::create(device, swapchain.image_count())?;
        #[cfg(feature = "preview")]
        let pipeline = Pipeline::new(device, swapchain.format(), None, &[], None)?;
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
            night_vision_amount: 0.0,
            #[cfg(feature = "preview")]
            replay: std::env::var_os("PLUSD_COMPARAR_PASEO").is_some(),
            #[cfg(feature = "preview")]
            skip_static_history: std::env::var_os("PLUSD_HISTORIAL_ESTATICO").is_none(),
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

    #[cfg(feature = "preview")]
    pub fn set_material_view(&mut self, view: u32) {
        self.material_view = view.min(29);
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

    /// Presenta el terreno desde una cámara con el aspecto de la swapchain actual.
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

    #[cfg(feature = "preview")]
    pub fn draw_terrain(&mut self, color: [f32; 4], view: TerrainView) -> Result<(), Error> {
        self.draw_frame(color, Some(view.pack(self.swapchain.extent())?), false)
    }

    /// Copies only the rendered game frame, not desktop pixels. Not for timed runs.
    #[cfg(feature = "preview")]
    pub fn capture_terrain_rgba(
        &mut self,
        color: [f32; 4],
        view: TerrainView,
    ) -> Result<Vec<u8>, Error> {
        if !self.swapchain.capture_supported || self.size.contains(&0) {
            return Err(Error::Unsupported(
                "swapchain RGBA8 transfer-source capture",
            ));
        }
        let t = self
            .terrain
            .as_ref()
            .ok_or(Error::Unsupported("capture without terrain"))?;
        let [width, height] = self.extent();
        let camera = view.pack(self.swapchain.extent())?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        self.sync.wait()?;
        self.capture = Some(crate::memory::Buffer::upload(
            &self.device,
            t.memory,
            &pixels,
            vk::BufferUsageFlags::TRANSFER_DST,
        )?);
        let frame = self.draw_frame(color, Some(camera), false);
        if frame.is_ok() || matches!(frame, Err(Error::OutOfDate)) {
            self.sync.wait()?;
            let buffer = self.capture.take().expect("capture buffer");
            frame?;
            buffer.read_idle(&mut pixels)?;
            if self.swapchain.format() == vk::Format::B8G8R8A8_SRGB {
                for p in pixels.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
            }
            return Ok(pixels);
        }
        frame.map(|_| pixels)
    }

    /// Instala una imagen RGBA8 sRGB externa para presentarla con draw.
    #[cfg(feature = "preview")]
    pub fn set_external_rgba(&mut self, size: [u32; 2], bytes: &[u8]) -> Result<(), Error> {
        self.set_external_planes((size, bytes), None)
    }

    /// Instala una escena y una interfaz RGBA8 sRGB con alfa recto.
    #[cfg(feature = "preview")]
    pub fn set_external_planes(
        &mut self,
        scene: ([u32; 2], &[u8]),
        overlay: Option<([u32; 2], &[u8])>,
    ) -> Result<(), Error> {
        let sources = std::iter::once(scene).chain(overlay);
        if self.terrain.is_some()
            || sources
                .clone()
                .flat_map(|(size, _)| size)
                .any(|n| !(1..=8192).contains(&n))
        {
            return Err(Error::Unsupported(
                "imagen externa incompatible con este destino",
            ));
        }
        // SAFETY: the physical device belongs to this instance. The upload
        // reuses the frame command pool, so previously submitted work must finish.
        let memory = unsafe {
            self.device.device_wait_idle().map_err(Error::Vulkan)?;
            MemoryInfo(
                self.instance
                    .get_physical_device_memory_properties(self.physical),
            )
        };
        let images = sources
            .map(|(size, bytes)| {
                let extent = vk::Extent2D {
                    width: size[0],
                    height: size[1],
                };
                FrameImage::upload_rgba(
                    &self.device,
                    memory,
                    &self.pool,
                    self.queue,
                    (extent, 1),
                    vk::Format::R8G8B8A8_SRGB,
                    bytes,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let views: Vec<_> = images.iter().map(|image| image.view).collect();
        let pipeline = Pipeline::new(&self.device, self.swapchain.format(), None, &views, None)?;
        self.pipeline = pipeline;
        self.external_images = images;
        Ok(())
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
        self.sync.wait()?;
        #[cfg(feature = "preview")]
        self.collect_retired();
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
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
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
            let depth = FrameImage::new(&self.device, terrain.memory, next.extent(), DEPTH_FORMAT)?;
            let frame = SceneFrame::new(
                &self.device,
                terrain.memory,
                next.extent(),
                next.format(),
                terrain.planar_pipeline.is_some(),
                terrain.winter_footprints.is_some() || terrain.frame.snow.is_some(),
                &terrain.previous_pose,
            )?;
            terrain.depth = depth;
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

    fn record(
        &mut self,
        command: vk::CommandBuffer,
        image: u32,
        color: [f32; 4],
        _camera: Option<CameraData>,
        _clear_only: bool,
    ) -> Result<(), Error> {
        let view = self.swapchain.view(image);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(0)
            .level_count(1)
            .base_array_layer(0)
            .layer_count(1);
        // SAFETY: el command buffer está grabando; la imagen y su vista salieron
        // de la swapchain actual y el layout de partida es `UNDEFINED` porque la
        // imagen se adquirió en este cuadro.
        unsafe {
            let to_color = [vk::ImageMemoryBarrier2::default()
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                // Match the acquisition wait stage so the transition also follows the wait.
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)];
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&to_color),
            );
        }

        let clear = vk::ClearValue {
            color: vk::ClearColorValue { float32: color },
        };
        let attachment = vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(clear);
        let attachments = [attachment];
        let info = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: self.swapchain.extent(),
            })
            .layer_count(1)
            .color_attachments(&attachments);
        #[cfg(feature = "preview")]
        if !_clear_only {
            self.record_preview_passes(command, _camera.as_ref(), attachment, info);
        }
        #[cfg(feature = "preview")]
        if _clear_only {
            // SAFETY: the acquired image is in attachment layout and the command is recording.
            unsafe {
                self.device.cmd_begin_rendering(command, &info);
                self.device.cmd_end_rendering(command);
            }
        }
        #[cfg(not(feature = "preview"))]
        // SAFETY: la vista adquirida está en layout de attachment y el comando está grabando.
        unsafe {
            self.device.cmd_begin_rendering(command, &info);
            self.device.cmd_end_rendering(command);
        }

        let (layout, stage, access) = (
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        );
        #[cfg(feature = "preview")]
        let (layout, stage, access) = if let Some(buffer) = &self.capture {
            let image = self.swapchain.image(image);
            let copy_layout = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            let ready = [vk::ImageMemoryBarrier2::default()
                .old_layout(layout)
                .new_layout(copy_layout)
                .src_stage_mask(stage)
                .src_access_mask(access)
                .dst_stage_mask(vk::PipelineStageFlags2::COPY)
                .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(range)];
            let size = self.swapchain.extent();
            let region = [vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(vk::Extent3D {
                    width: size.width,
                    height: size.height,
                    depth: 1,
                })];
            let host = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer.raw)
                .size(vk::WHOLE_SIZE)];
            // SAFETY: this image was acquired with TRANSFER_SRC usage; the tightly
            // packed host-visible buffer has width*height*4 bytes and lives through the fence.
            unsafe {
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().image_memory_barriers(&ready),
                );
                self.device.cmd_copy_image_to_buffer(
                    command,
                    image,
                    copy_layout,
                    buffer.raw,
                    &region,
                );
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&host),
                );
            }
            (
                copy_layout,
                vk::PipelineStageFlags2::COPY,
                vk::AccessFlags2::TRANSFER_READ,
            )
        } else {
            (layout, stage, access)
        };
        // SAFETY: the acquired image is transitioning from its last use to presentation.
        unsafe {
            let to_present = [vk::ImageMemoryBarrier2::default()
                .old_layout(layout)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                .src_stage_mask(stage)
                .src_access_mask(access)];
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&to_present),
            );
        }
        Ok(())
    }
}

impl<W> Drop for Present<W> {
    fn drop(&mut self) {
        // SAFETY: se espera a que el dispositivo termine antes de destruir
        // semáforos, pool, vistas y swapchain, en ese orden de campos.
        unsafe { self.device.device_wait_idle() }.ok();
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

#[cfg(test)]
mod surface_tests {
    use super::{Error, classify_present, needs_rebuild, vk};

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
