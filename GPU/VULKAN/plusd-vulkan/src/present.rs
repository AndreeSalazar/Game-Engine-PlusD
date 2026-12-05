//! Composición de `swapchain` + `command` para presentar un cuadro.
//!
//! `Present` es el primer consumidor real de las categorías base: crea la
//! superficie desde el handle de `plusd-window`, abre la swapchain, graba un
//! *dynamic rendering* y lo presenta. La feature `preview` añade un pipeline
//! de diagnóstico.
//!
//! Present retiene la ventana y el contexto hasta destruir los recursos hijos.

#[cfg(feature = "preview")]
mod irradiance;
#[cfg(feature = "preview")]
mod passes;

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
    shadow_pipeline: Pipeline,
    planar_pipeline: Option<Pipeline>,
    water_level: Option<f32>,
    _palette: crate::memory::Buffer,
    previous_pose: crate::memory::Buffer,
    _material_maps: Vec<FrameImage>,
    mesh: Mesh,
    depth: FrameImage,
    frame: SceneFrame,
    memory: MemoryInfo,
}

#[cfg(feature = "preview")]
const HDR: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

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
    hdr: FrameImage,
    geometry: FrameImage,
    motion: FrameImage,
    light: FrameImage,
    planar: Option<PlanarTarget>,
    history: FrameImage,
    previous_geometry: FrameImage,
    shadow: [FrameImage; 2],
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
        let shadow_extent = vk::Extent2D {
            width: 1024,
            height: 1024,
        };
        let shadow = [
            FrameImage::new(device, memory, shadow_extent, DEPTH_FORMAT)?,
            FrameImage::new(device, memory, shadow_extent, DEPTH_FORMAT)?,
        ];
        let compose = Pipeline::new(
            device,
            format,
            None,
            &[
                hdr.view,
                geometry.view,
                history.view,
                shadow[0].view,
                shadow[1].view,
                previous_geometry.view,
                motion.view,
                light.view,
                planar.as_ref().map_or(hdr.view, |target| target.color.view),
            ],
            None,
        )?;
        Ok(Self {
            compose,
            hdr,
            geometry,
            motion,
            light,
            planar,
            history,
            shadow,
            previous_geometry,
            previous: std::cell::Cell::new(None),
        })
    }
}

#[cfg(feature = "preview")]
struct GpuTimer {
    device: ash::Device,
    pool: vk::QueryPool,
    mask: u64,
    milliseconds: f64,
    frames: u32,
    totals: [f64; 3],
}

#[cfg(feature = "preview")]
impl GpuTimer {
    fn new(
        device: &ash::Device,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        family: u32,
    ) -> Result<Option<Self>, Error> {
        if std::env::var_os("PLUSD_GPU_TIMINGS").is_none() {
            return Ok(None);
        }
        let bits = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            [family as usize]
            .timestamp_valid_bits;
        if bits == 0 {
            return Ok(None);
        }
        let props = unsafe { instance.get_physical_device_properties(physical) };
        let pool = unsafe {
            device.create_query_pool(
                &vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(4),
                None,
            )
        }
        .map_err(Error::Vulkan)?;
        Ok(Some(Self {
            device: device.clone(),
            pool,
            mask: u64::MAX >> (64 - bits),
            milliseconds: f64::from(props.limits.timestamp_period) * 1e-6,
            frames: 0,
            totals: [0.0; 3],
        }))
    }
    fn mark(&self, cmd: vk::CommandBuffer, i: u32) {
        unsafe {
            if i == 0 {
                self.device.cmd_reset_query_pool(cmd, self.pool, 0, 4);
            }
            self.device.cmd_write_timestamp(
                cmd,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                self.pool,
                i,
            );
        }
    }
    fn read(&mut self) -> Result<(), Error> {
        let mut values = [0u64; 4];
        unsafe {
            self.device.get_query_pool_results(
                self.pool,
                0,
                &mut values,
                vk::QueryResultFlags::TYPE_64,
            )
        }
        .map_err(Error::Vulkan)?;
        self.frames += 1;
        for (sum, pair) in self.totals.iter_mut().zip(values.windows(2)) {
            *sum += ((pair[1].wrapping_sub(pair[0])) & self.mask) as f64 * self.milliseconds;
        }
        if self.frames == 60 {
            let [shadow, scene, compose] = self.totals.map(|x| x / 60.0);
            eprintln!(
                "GPU · media de 60 cuadros · sombras {shadow:.2} ms · escena {scene:.2} ms · composición e historial {compose:.2} ms"
            );
            self.frames = 0;
            self.totals = [0.0; 3];
        }
        Ok(())
    }
}
#[cfg(feature = "preview")]
impl Drop for GpuTimer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_query_pool(self.pool, None);
        }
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
            material_view: 0,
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
    /// llamador puede hacerlo con `resize` y volver a intentar. Un tamaño cero
    /// (ventana minimizada) no dibuja y devuelve `Ok`.
    pub fn draw(&mut self, color: [f32; 4]) -> Result<(), Error> {
        self.draw_frame(color, None, false)
    }

    /// Sube terreno estático. Las posiciones y normales usan seis f32 por vértice.
    #[cfg(feature = "preview")]
    pub fn set_terrain(&mut self, vertices: &[[f32; 6]], indices: &[u32]) -> Result<(), Error> {
        let vertices: Vec<_> = vertices
            .iter()
            .map(|&[x, y, z, nx, ny, nz]| [x, y, z, nx, ny, nz, 0.0])
            .collect();
        self.set_surface_mesh(&vertices, indices)
    }

    /// Indexed XYZ, normal and surface type (land = 0, water = 1).
    #[cfg(feature = "preview")]
    pub fn set_surface_mesh(
        &mut self,
        vertices: &[[f32; 7]],
        indices: &[u32],
    ) -> Result<(), Error> {
        let colored: Vec<_> = vertices
            .iter()
            .map(|&[x, y, z, nx, ny, nz, m]| [x, y, z, nx, ny, nz, m, 1.0, 1.0, 1.0])
            .collect();
        self.set_colored_surface_mesh(&colored, indices)
    }

    /// XYZ, normal, surface type, linear base color.
    #[cfg(feature = "preview")]
    pub fn set_colored_surface_mesh(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        self.set_animated_surface_mesh(vertices, indices, &[0; 9])
    }

    /// Palette words: scene vertex base, skinned count, joints, frames, duration,
    /// pivot XYZ, head joint; five words per skinned vertex and affine frame matrices.
    #[cfg(feature = "preview")]
    pub fn set_animated_surface_mesh(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
    ) -> Result<(), Error> {
        self.set_surface_with_probes(vertices, indices, words, &[])
    }

    /// Installs terrain, optional animation, and local irradiance probes.
    /// Each probe contains position/radius, direction/strength, and linear RGB.
    #[cfg(feature = "preview")]
    pub fn set_surface_with_probes(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
    ) -> Result<(), Error> {
        self.set_surface_with_probe_visibility(vertices, indices, words, probes, &[])
    }

    /// Like the basic probe field, with opaque AABBs in the same local coordinates.
    /// Each blocker contains minimum and maximum XYZ in two padded vectors.
    #[cfg(feature = "preview")]
    pub fn set_surface_with_probe_visibility(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
    ) -> Result<(), Error> {
        self.set_surface_with_local_lights(vertices, indices, words, probes, blockers, &[])
    }

    /// Installs scene data with up to eight local point lights.
    /// Each light is `[position, radius]` and `[linear RGB, lumens]` in local coordinates.
    #[cfg(feature = "preview")]
    pub fn set_surface_with_local_lights(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
        local_lights: &[[[f32; 4]; 2]],
    ) -> Result<(), Error> {
        self.set_surface_with_actor_materials(
            vertices,
            indices,
            words,
            probes,
            blockers,
            local_lights,
            None,
            None,
            None,
        )
    }

    /// Installs a scene with optional per-pixel character UVs and a mipmapped material atlas.
    /// The surface atlas packs tangent normal XY, perceptual roughness, and metalness in RGBA.
    #[cfg(feature = "preview")]
    pub fn set_surface_with_actor_materials(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
        local_lights: &[[[f32; 4]; 2]],
        material_uv: Option<&[[f32; 3]]>,
        character_color_atlas: Option<&[u8]>,
        character_surface_atlas: Option<&[u8]>,
    ) -> Result<(), Error> {
        let scene_uniform = irradiance::pack(probes, blockers, local_lights)?;
        if words.len() < 9 || words.len() > 16_000_000 {
            return Err(Error::Unsupported("tamaño de paleta"));
        }
        let [base, count, joints, frames] =
            [words[0], words[1], words[2], words[3]].map(|v| v as usize);
        if count != 0 {
            if base > vertices.len()
                || count > vertices.len() - base
                || !(1..=2048).contains(&joints)
                || !(2..=4096).contains(&frames)
                || words.len() < 9 + 5 * count + 12 * joints * frames
                || (words[8] & 2047) as usize >= joints
                || !(0.001..=3600.0).contains(&f32::from_bits(words[4]))
            {
                return Err(Error::Unsupported("cabecera de animación inválida"));
            }
            let extra = &words[9 + 5 * count + 12 * joints * frames..];
            if !extra.is_empty()
                && (extra.len() < 2
                    || !(2..=4096).contains(&extra[0])
                    || !(0.001..=3600.0).contains(&f32::from_bits(extra[1]))
                    || extra.len() != 2 + 12 * joints * extra[0] as usize)
            {
                return Err(Error::Unsupported("clip de reposo inválido"));
            }
            for row in words[9..9 + 5 * count].as_chunks::<5>().0 {
                if [row[0] & 65535, row[0] >> 16, row[1] & 65535, row[1] >> 16]
                    .iter()
                    .any(|&v| v as usize >= joints)
                {
                    return Err(Error::Unsupported("índice de hueso inválido"));
                }
            }
        }
        // SAFETY: el dispositivo físico pertenece a la instancia que conserva el contexto.
        let (format, memory) = unsafe {
            (
                self.instance
                    .get_physical_device_format_properties(self.physical, DEPTH_FORMAT),
                MemoryInfo(
                    self.instance
                        .get_physical_device_memory_properties(self.physical),
                ),
            )
        };
        if !format.optimal_tiling_features.contains(
            vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT
                | vk::FormatFeatureFlags::SAMPLED_IMAGE,
        ) {
            return Err(Error::Unsupported("profundidad D32_SFLOAT"));
        }
        let ribbons = if count == 0 {
            0
        } else {
            (words[8] >> 11) as usize
        };
        let ribbon_start = if count == 0 { 0 } else { base + count };
        if ribbons > (vertices.len() - ribbon_start) / 16 {
            return Err(Error::Unsupported("tamaño de las hebras"));
        }
        if material_uv.is_some() != character_color_atlas.is_some()
            || material_uv.is_some() != character_surface_atlas.is_some()
        {
            return Err(Error::Unsupported("atlas de personaje incompleto"));
        }
        let mesh = Mesh::new_with_uv(
            &self.device,
            memory,
            vertices,
            material_uv,
            indices,
            (ribbon_start, ribbons),
        )?;
        let hdr_features = unsafe {
            self.instance
                .get_physical_device_format_properties(self.physical, HDR)
        }
        .optimal_tiling_features;
        if !hdr_features.contains(
            vk::FormatFeatureFlags::COLOR_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE,
        ) {
            return Err(Error::Unsupported("HDR RGBA16F"));
        }
        let extent = self.swapchain.extent();
        let depth = FrameImage::new(&self.device, memory, extent, DEPTH_FORMAT)?;
        let mut levels = vertices.iter().filter(|v| v[6] == 1.0).map(|v| v[1]);
        let water_level = levels
            .next()
            .filter(|&level| levels.all(|y| (y - level).abs() < 0.002));
        let planar_enabled =
            water_level.is_some() && std::env::var_os("PLUSD_VK_SIN_REFLEJO_PLANAR").is_none();
        let frame = SceneFrame::new(
            &self.device,
            memory,
            extent,
            self.swapchain.format(),
            planar_enabled,
        )?;
        let palette = crate::memory::Buffer::upload(
            &self.device,
            memory,
            bytemuck::cast_slice(words),
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        let upload = |format, data: &[u8]| {
            FrameImage::upload_ground_map(
                &self.device,
                memory,
                &self.pool,
                self.queue,
                format,
                data,
            )
        };
        let mut maps = vec![
            upload(
                vk::Format::R8G8B8A8_SRGB,
                include_bytes!("../shaders/scene/materials/suelo-color.rgba"),
            )?,
            upload(
                vk::Format::R8G8B8A8_UNORM,
                include_bytes!("../shaders/scene/materials/suelo-superficie.rgba"),
            )?,
            upload(
                vk::Format::R8G8B8A8_SRGB,
                include_bytes!("../shaders/scene/materials/muelle-color.rgba"),
            )?,
            upload(
                vk::Format::R8G8B8A8_UNORM,
                include_bytes!("../shaders/scene/materials/muelle-superficie.rgba"),
            )?,
        ];
        const ATLAS_SIZE: u32 = 2048;
        const ATLAS_LEVELS: u32 = 6;
        const WHITE: [u8; 4] = [255, 255, 255, 255];
        const FLAT_SURFACE: [u8; 4] = [128, 128, 255, 0];
        let atlas_extent = vk::Extent2D {
            width: ATLAS_SIZE,
            height: ATLAS_SIZE,
        };
        let (atlas_extent, atlas_levels, color_bytes, surface_bytes) = if let (
            Some(color),
            Some(surface),
        ) =
            (character_color_atlas, character_surface_atlas)
        {
            (atlas_extent, ATLAS_LEVELS, color, surface)
        } else {
            (
                vk::Extent2D {
                    width: 1,
                    height: 1,
                },
                1,
                &WHITE[..],
                &FLAT_SURFACE[..],
            )
        };
        maps.push(FrameImage::upload_rgba(
            &self.device,
            memory,
            &self.pool,
            self.queue,
            (atlas_extent, atlas_levels),
            vk::Format::R8G8B8A8_SRGB,
            color_bytes,
        )?);
        maps.push(FrameImage::upload_rgba(
            &self.device,
            memory,
            &self.pool,
            self.queue,
            (atlas_extent, atlas_levels),
            vk::Format::R8G8B8A8_UNORM,
            surface_bytes,
        )?);
        let views = maps.iter().map(|image| image.view).collect::<Vec<_>>();
        let previous_pose = crate::memory::Buffer::upload(
            &self.device,
            memory,
            bytemuck::cast_slice(&scene_uniform),
            vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
        )?;
        let pipeline = Pipeline::new(
            &self.device,
            HDR,
            Some(&palette),
            &views,
            Some(&previous_pose),
        )?;
        let shadow_pipeline = Pipeline::new(
            &self.device,
            DEPTH_FORMAT,
            Some(&palette),
            &[],
            Some(&previous_pose),
        )?;
        let planar_pipeline = planar_enabled
            .then(|| Pipeline::new_planar(&self.device, HDR, &palette, &views, &previous_pose))
            .transpose()?;
        // SAFETY: se espera al dispositivo antes de reemplazar recursos de un cuadro previo.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        self.pipeline = pipeline;
        self.external_images.clear();
        self.terrain = Some(Box::new(Terrain {
            layers: Default::default(),
            shadow_pipeline,
            planar_pipeline,
            water_level,
            _palette: palette,
            previous_pose,
            _material_maps: maps,
            mesh,
            depth,
            frame,
            memory,
        }));
        Ok(())
    }

    #[cfg(feature = "preview")]
    pub fn load_world_layer(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("capa sin terreno"))?;
        let mesh = Mesh::new(&self.device, terrain.memory, vertices, indices, (0, 0))?;
        self.sync.wait()?;
        terrain.layers.insert(id, mesh);
        Ok(())
    }

    #[cfg(feature = "preview")]
    pub fn release_world_layer(&mut self, id: usize) -> Result<(), Error> {
        self.sync.wait()?;
        if let Some(t) = &mut self.terrain {
            t.layers.remove(&id);
        }
        Ok(())
    }

    #[cfg(feature = "preview")]
    pub fn set_daylight(&mut self, packed: [u32; 5]) {
        self.daylight = packed;
    }

    #[cfg(feature = "preview")]
    pub fn set_material_view(&mut self, view: u32) {
        self.material_view = view.min(11);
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
    #[cfg(feature = "preview")]
    pub fn draw_terrain(&mut self, color: [f32; 4], view: TerrainView) -> Result<(), Error> {
        self.draw_frame(color, Some(view.pack(self.swapchain.extent())?), false)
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
        match unsafe { self.swapchain.loader().queue_present(self.queue, &present) } {
            Ok(_) => {}
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Err(Error::OutOfDate),
            Err(error) => return Err(Error::Vulkan(error)),
        }
        if suboptimal {
            return Err(Error::OutOfDate);
        }
        Ok(())
    }

    /// Recrea la swapchain para un tamaño nuevo. Un tamaño cero suspende el
    /// dibujo sin destruir nada, para que restaurar la ventana sea barato.
    pub fn resize(&mut self, size: [u32; 2]) -> Result<(), Error> {
        if size == self.size {
            return Ok(());
        }
        self.size = size;
        if size.contains(&0) {
            return Ok(());
        }
        self.recreate()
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
        &self,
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

        // SAFETY: la imagen ya se usó como attachment y se transfiere a
        // presentación; el command buffer sigue grabando.
        unsafe {
            let to_present = [vk::ImageMemoryBarrier2::default()
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)];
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
