//! Owns GPU initialization and presentation. The native wgpu backends use std.
#![no_std]

extern crate alloc;

use alloc::{boxed::Box, sync::Arc};
use core::{
    error::Error,
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

use wgpu::CurrentSurfaceTexture;

mod atmosphere;
mod external_frame;
mod hud;
mod local_light;
mod material;
mod mipmap;
mod model;
mod post;
mod raster;
mod reticle;
mod shadow;
mod terrain_kernel;
mod timing;
mod water;

pub use atmosphere::Atmosphere;
pub use external_frame::{
    ExternalBlend, ExternalCompute, ExternalCull, ExternalDepth, ExternalDraw, ExternalGeometry,
    ExternalMesh, ExternalSubmission, ExternalUpdate, PipelineState, RetainedDraw,
};
pub use local_light::{ContactShadow, LightBlocker, PointLight};
pub use material::{Filter, TextureData, Wrap};
pub use reticle::Reticle;
pub use terrain_kernel::TerrainChunk;
pub use timing::{PassTime, TimingReport};
pub use water::WaterBody;

/// Focal scale, near and far planes shared by culling and the raster shader.
pub const RASTER_PROJECTION: [f32; 3] = [1.73, 0.10, 750.0];

/// Receiver sampling policy for the same directional shadow map.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum ShadowFilter {
    Standard = 0,
    Adaptive = 1,
    Reference = 2,
}

/// One camera-following cascade of the directional shadow map.
#[derive(Clone, Copy, PartialEq)]
pub struct ShadowCascade {
    pub projection: [[f32; 4]; 4],
    pub split: f32,
}

pub enum TerrainDraw<'a> {
    All,
    Ranges(&'a [core::ops::Range<u32>]),
    Gpu { culling: bool, error_pixels: f32 },
}

#[derive(Clone, Copy, Default)]
pub enum TerrainSurface {
    #[default]
    Temperate,
    Snow,
}

#[derive(Clone, Copy)]
pub enum Backend {
    Dx12,
    Vulkan,
}

#[derive(Clone, Copy)]
pub struct Marker {
    pub center: [f32; 3],
    pub radius: f32,
    pub color: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct Lighting {
    /// Linear color shared by the clear and distant fog.
    pub sky: [f32; 3],
    pub brightness: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            sky: [0.62, 0.70, 0.67],
            brightness: 1.0,
        }
    }
}

pub struct ModelPart {
    pub node: usize,
    pub indices: core::ops::Range<u32>,
    pub color: [f32; 3],
    pub texture: Option<usize>,
    /// Normal, metallic/roughness, occlusion and emissive texture slots.
    pub maps: [Option<usize>; 4],
    pub surface: [f32; 4],
    pub emissive: [f32; 3],
    pub alpha_mask: Option<(f32, f32)>,
    pub double_sided: bool,
}

pub struct ModelData<'a> {
    pub vertices: &'a [[f32; 6]],
    pub uvs: &'a [[f32; 2]],
    pub indices: &'a [u32],
    pub parts: alloc::vec::Vec<ModelPart>,
    pub textures: &'a [TextureData<'a>],
}

#[derive(Clone, Copy)]
pub struct ModelId(usize);

/// One rigid placement. Positive fade removes mesh pixels and negative fade
/// keeps impostor pixels from the same screen-space pattern.
#[derive(Clone, Copy)]
pub struct ModelInstance {
    pub transform: [[f32; 4]; 4],
    pub fade: f32,
    pub wind: f32,
}

pub struct Renderer<T> {
    surface: wgpu::Surface<'static>,
    target: T,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: Option<wgpu::SurfaceConfiguration>,
    device_lost: Arc<AtomicBool>,
    scene_format: wgpu::TextureFormat,
    scene_color: Option<post::SceneColorTarget>,
    external_triangle: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    external_indexed: Option<external_frame::IndexedResources>,
    post: post::PostProcess,
    raster: Option<raster::Raster>,
    reticle: reticle::Overlay,
    hud: hud::Hud,
    timing: timing::Timing,
}

/// Prepares terrain buffers on the same device as the active renderer.
pub struct TerrainUploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    owner: Arc<AtomicBool>,
}

/// Validated terrain buffers that can be reused without uploading the geometry again.
pub struct PreparedTerrain {
    mesh: model::Mesh,
    owner: Arc<AtomicBool>,
}

/// Element offsets for a span of vertices that is unchanged between two terrain meshes.
pub struct VertexCopy {
    pub source: usize,
    pub destination: usize,
    pub count: usize,
}

impl TerrainUploader {
    pub fn prepare(
        &self,
        vertices: &[[f32; 6]],
        indices: &[u32],
    ) -> Result<PreparedTerrain, &'static str> {
        Ok(PreparedTerrain {
            mesh: model::Mesh::terrain(&self.device, vertices, indices)?,
            owner: Arc::clone(&self.owner),
        })
    }

    /// Prepares a terrain window with the same vertex count and index topology.
    /// Copies unchanged spans on the GPU and reports the bytes uploaded from the host.
    pub fn prepare_reusing_vertices(
        &self,
        previous: &PreparedTerrain,
        vertices: &[[f32; 6]],
        copies: &[VertexCopy],
    ) -> Result<(PreparedTerrain, usize), &'static str> {
        if !Arc::ptr_eq(&previous.owner, &self.owner) {
            return Err("terrain copy source belongs to another renderer");
        }
        let (mesh, bytes) =
            previous
                .mesh
                .reuse_terrain_vertices(&self.device, &self.queue, vertices, copies)?;
        Ok((
            PreparedTerrain {
                mesh,
                owner: Arc::clone(&self.owner),
            },
            bytes,
        ))
    }
}

impl<T: Clone + Into<wgpu::SurfaceTarget<'static>>> Renderer<T> {
    pub async fn new(target: T, backend: Backend) -> Result<Self, Box<dyn Error>> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = match backend {
            Backend::Dx12 => wgpu::Backends::DX12,
            Backend::Vulkan => wgpu::Backends::VULKAN,
        };
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(target.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("PlusD device"),
                required_features: adapter.features()
                    & (wgpu::Features::MULTI_DRAW_INDIRECT_COUNT
                        | wgpu::Features::TIMESTAMP_QUERY
                        | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS),
                ..Default::default()
            })
            .await?;
        let scene_format = post::scene_format(&adapter)?;
        let post = post::PostProcess::new(&device);

        let device_lost = Arc::new(AtomicBool::new(false));
        let callback_flag = Arc::clone(&device_lost);
        device.set_device_lost_callback(move |_, _| callback_flag.store(true, Ordering::Release));

        let timing = timing::Timing::new(&device, &queue);
        Ok(Self {
            surface,
            target,
            instance,
            adapter,
            device,
            queue,
            config: None,
            device_lost,
            scene_format,
            scene_color: None,
            external_triangle: None,
            external_indexed: None,
            post,
            raster: None,
            reticle: reticle::Overlay::default(),
            hud: hud::Hud::default(),
            timing,
        })
    }

    /// True when the adapter samples GPU pass timestamps.
    pub fn timing_enabled(&self) -> bool {
        self.timing.enabled()
    }

    /// Last completed GPU sample. Missing passes did not run in that frame.
    pub fn timing_report(&mut self) -> Option<TimingReport> {
        self.timing.take_report()
    }

    pub fn adapter_summary(&self) -> impl fmt::Display {
        let info = self.adapter.get_info();
        alloc::format!(
            "{:?} / {} · linear scene target {:?}",
            info.backend,
            info.name,
            self.scene_format
        )
    }

    pub fn supports_terrain_kernel(&self) -> bool {
        self.adapter.get_downlevel_capabilities().flags.contains(
            wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION,
        )
    }

    pub fn terrain_uploader(&self) -> TerrainUploader {
        TerrainUploader {
            device: self.device.clone(),
            queue: self.queue.clone(),
            owner: Arc::clone(&self.device_lost),
        }
    }

    pub fn terrain_snapshot(&self) -> Option<PreparedTerrain> {
        self.raster.as_ref().map(|raster| PreparedTerrain {
            mesh: raster.terrain.clone(),
            owner: Arc::clone(&self.device_lost),
        })
    }

    pub fn activate_prepared_terrain(
        &mut self,
        terrain: &PreparedTerrain,
    ) -> Result<(), &'static str> {
        if !Arc::ptr_eq(&terrain.owner, &self.device_lost) {
            return Err("prepared terrain belongs to another renderer");
        }
        self.raster
            .as_mut()
            .ok_or("initialize the landscape before switching terrain")?
            .activate_terrain(terrain.mesh.clone());
        Ok(())
    }

    /// Installs the trusted terrain shader on first use and updates records for the current mesh.
    pub fn set_terrain_chunks(
        &mut self,
        wgsl: &'static str,
        chunks: &[TerrainChunk],
    ) -> Result<(), &'static str> {
        if !self.supports_terrain_kernel() {
            return Err("adapter does not support indirect terrain selection");
        }
        self.raster
            .as_mut()
            .ok_or("set the landscape before its visibility records")?
            .set_terrain_chunks(&self.device, &self.queue, wgsl, chunks)
    }

    /// Uploads position/normal pairs and a triangle index list.
    pub fn set_mesh(
        &mut self,
        vertices: &[[f32; 6]],
        indices: &[u32],
    ) -> Result<(), Box<dyn Error>> {
        if let Some(raster) = &mut self.raster {
            raster.replace_terrain(&self.device, vertices, indices)?;
        } else {
            self.raster = Some(raster::Raster::new(
                &self.device,
                &self.queue,
                vertices,
                indices,
            )?);
        }
        Ok(())
    }

    pub fn add_model(&mut self, data: ModelData<'_>) -> Result<ModelId, Box<dyn Error>> {
        let raster = self
            .raster
            .as_mut()
            .ok_or("set the landscape before the model")?;
        let id = ModelId(raster.models.len());
        raster.models.push(model::Model::new(
            &self.device,
            &self.queue,
            &raster.material_layout,
            data,
        )?);
        Ok(id)
    }

    pub fn set_model_pose(
        &mut self,
        model: ModelId,
        matrices: &[[[f32; 4]; 4]],
        origin: [f32; 3],
    ) -> Result<(), Box<dyn Error>> {
        self.raster
            .as_mut()
            .and_then(|raster| raster.models.get_mut(model.0))
            .ok_or("model ID is out of range")?
            .pose(&self.queue, matrices, origin)?;
        Ok(())
    }

    pub fn set_model_visible(&mut self, model: ModelId, visible: bool) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .and_then(|raster| raster.models.get_mut(model.0))
            .ok_or("model ID is out of range")?
            .visible = visible;
        Ok(())
    }

    /// Replaces visible placements of a single-node rigid model.
    pub fn set_model_instances(
        &mut self,
        model: ModelId,
        placements: &[ModelInstance],
    ) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .and_then(|raster| raster.models.get_mut(model.0))
            .ok_or("model ID is out of range")?
            .batch(&self.device, &self.queue, placements)
    }

    pub fn set_model_casts_shadow(
        &mut self,
        model: ModelId,
        enabled: bool,
    ) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .and_then(|raster| raster.models.get_mut(model.0))
            .ok_or("model ID is out of range")?
            .casts_shadow = enabled;
        Ok(())
    }

    pub fn set_shadow_instances(
        &mut self,
        model: ModelId,
        placements: &[[[f32; 4]; 4]],
        wind: f32,
    ) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .and_then(|raster| raster.models.get_mut(model.0))
            .ok_or("model ID is out of range")?
            .set_shadow_batch(&self.device, &self.queue, placements, wind)
    }

    pub fn set_shadow_resolution(&mut self, resolution: u32) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .ok_or("set the landscape before shadows")?
            .set_shadow_resolution(&self.device, resolution)
    }

    pub fn set_shadow_cascades(
        &mut self,
        cascades: Option<[ShadowCascade; 3]>,
    ) -> Result<(), &'static str> {
        if let Some(list) = &cascades {
            let mut previous = 0.0;
            for cascade in list {
                if !cascade.split.is_finite()
                    || cascade.split <= previous
                    || cascade
                        .projection
                        .iter()
                        .flatten()
                        .any(|value| !value.is_finite())
                {
                    return Err("invalid shadow cascades");
                }
                previous = cascade.split;
            }
        }
        self.raster
            .as_mut()
            .ok_or("set the landscape before shadows")?
            .shadow_cascades = cascades;
        Ok(())
    }

    pub fn set_wind_phase(&mut self, phase: f32) {
        if let Some(raster) = &mut self.raster
            && (0.0..=1.0).contains(&phase)
        {
            raster.wind_phase = phase;
        }
    }

    pub fn set_model_vertices(
        &mut self,
        model: ModelId,
        vertices: &[[f32; 6]],
    ) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .and_then(|raster| raster.models.get_mut(model.0))
            .ok_or("model ID is out of range")?
            .write_vertices(&self.queue, vertices)
    }

    pub fn set_lighting(&mut self, lighting: Lighting) -> Result<(), &'static str> {
        if !lighting
            .sky
            .into_iter()
            .chain([lighting.brightness])
            .all(|value| (0.0..=1.0).contains(&value))
        {
            return Err("invalid raster lighting");
        }
        self.raster
            .as_mut()
            .ok_or("set the landscape before lighting")?
            .lighting = lighting;
        Ok(())
    }

    /// Sets the direction toward the sun, in world space and normalized on the GPU.
    pub fn set_sun(&mut self, direction: [f32; 3]) -> Result<(), &'static str> {
        let length_squared: f32 = direction.iter().map(|value| value * value).sum();
        if !direction.iter().all(|value| value.is_finite())
            || !(0.01..=4.0).contains(&length_squared)
        {
            return Err("sun direction must be a finite non-zero vector");
        }
        self.raster
            .as_mut()
            .ok_or("set the landscape before the sun")?
            .sun = direction;
        Ok(())
    }

    /// Selects a fog profile for raster views. `None` uses the original valley profile.
    pub fn set_atmosphere(&mut self, atmosphere: Option<Atmosphere>) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .ok_or("set the landscape before atmosphere")?
            .atmosphere = atmosphere;
        Ok(())
    }

    pub fn set_terrain_surface(&mut self, surface: TerrainSurface) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .ok_or("set the landscape before selecting its surface")?
            .terrain_surface = surface;
        Ok(())
    }

    /// Defines the centerline of packed-snow paths in world XZ meters.
    pub fn set_snow_trail(&mut self, segments: &[[f32; 4]]) -> Result<(), &'static str> {
        let raster = self
            .raster
            .as_mut()
            .ok_or("set the landscape before the snow trail")?;
        if segments.len() > raster.snow_trail.len()
            || segments.iter().any(|&[ax, az, bx, bz]| {
                ![ax, az, bx, bz]
                    .into_iter()
                    .all(|value| (-256.0..=256.0).contains(&value))
                    || (bx - ax) * (bx - ax) + (bz - az) * (bz - az) < 0.25
            })
        {
            return Err(
                "snow trail accepts up to eight segments of at least half a meter inside the valley",
            );
        }
        raster.snow_trail.fill([0.0; 4]);
        raster.snow_trail[..segments.len()].copy_from_slice(segments);
        raster.snow_trail_count = segments.len() as u8;
        Ok(())
    }

    /// Sends a world origin for material variation while the mesh remains local.
    pub fn set_atlas_origin(&mut self, origin: [f32; 2]) -> Result<(), &'static str> {
        if !origin
            .into_iter()
            .all(|coordinate| (-1.0e7..=1.0e7).contains(&coordinate))
        {
            return Err("invalid atlas shading origin");
        }
        self.raster
            .as_mut()
            .ok_or("set the landscape before its origin")?
            .atlas_origin = Some(origin);
        Ok(())
    }

    /// Uploads tiled snow color, normal, packed AO/roughness, rock color and rock normal.
    /// Returns the logical RGBA8 mip bytes, excluding driver padding and staging.
    pub fn set_snow_textures(&mut self, maps: [&TextureData<'_>; 5]) -> Result<u64, &'static str> {
        let raster = self
            .raster
            .as_mut()
            .ok_or("set the landscape before uploading snow textures")?;
        let mut bytes = 0;
        let mut textures = alloc::vec::Vec::with_capacity(maps.len());
        for (slot, map) in maps.into_iter().enumerate() {
            textures.push(material::upload_texture(
                &self.device,
                &self.queue,
                map,
                matches!(slot, 0 | 3),
                true,
            )?);
            let [mut width, mut height] = map.size;
            for _ in 0..=width.max(height).ilog2() {
                bytes += u64::from(width) * u64::from(height) * 4;
                width = (width / 2).max(1);
                height = (height / 2).max(1);
            }
        }
        let textures: [material::GpuTexture; 5] = textures
            .try_into()
            .map_err(|_| "expected five snow textures")?;
        raster.snow_material = Some(material::bind(
            &self.device,
            &raster.material_layout,
            textures.each_ref(),
            [[0.0; 4]; 2],
        ));
        Ok(bytes)
    }

    pub fn set_local_lighting(
        &mut self,
        lights: &[PointLight],
        contacts: &[ContactShadow],
        blockers: &[LightBlocker],
    ) -> Result<(), &'static str> {
        self.raster
            .as_ref()
            .ok_or("set the landscape before local lighting")?
            .local_lighting
            .update(&self.queue, lights, contacts, blockers)
    }

    /// Sets the linear exposure multiplier before tone mapping. Values outside 1/16..16 are rejected.
    pub fn set_exposure(&mut self, exposure: f32) -> Result<(), &'static str> {
        self.post.set_exposure(exposure)
    }

    /// Configures the vertical projection and opaque shadow filter for the next view.
    pub fn set_view_quality(
        &mut self,
        focal_scale: f32,
        shadows: ShadowFilter,
    ) -> Result<(), &'static str> {
        if !(0.5..=8.0).contains(&focal_scale) {
            return Err("invalid camera focal scale");
        }
        let raster = self
            .raster
            .as_mut()
            .ok_or("set the landscape before view quality")?;
        raster.projection[0] = focal_scale;
        raster.shadow_filter = shadows;
        Ok(())
    }

    pub fn set_reticle(&mut self, reticle: Option<Reticle>) {
        self.reticle.style = reticle;
    }

    /// Rectangles use a clip-space top-left corner, positive size and linear color.
    pub fn set_hud_rects(&mut self, rects: &[[[f32; 4]; 3]]) -> Result<(), &'static str> {
        self.hud.set_rects(&self.device, &self.queue, rects)
    }

    pub fn set_hud_atlas(&mut self, atlas: &TextureData<'_>) -> Result<(), &'static str> {
        self.hud.set_atlas(&self.device, &self.queue, atlas)
    }

    pub fn set_water(&mut self, body: Option<WaterBody>) -> Result<(), &'static str> {
        self.raster
            .as_mut()
            .ok_or("set the landscape before water")?
            .set_water(&self.device, body)
    }

    /// Phase in turns. The shader uses whole multiples so the waves wrap seamlessly.
    pub fn set_water_phase(&mut self, phase: f32) {
        if let Some(raster) = &mut self.raster
            && (0.0..=1.0).contains(&phase)
        {
            raster.water_phase = phase;
        }
    }

    pub fn draw(
        &mut self,
        size: [u32; 2],
        camera: [[f32; 3]; 4],
        markers: &[Marker],
        before_present: impl FnOnce(),
    ) -> Result<Option<wgpu::TextureFormat>, Box<dyn Error>> {
        self.draw_terrain(size, camera, markers, TerrainDraw::All, before_present)
    }

    pub fn draw_terrain(
        &mut self,
        size: [u32; 2],
        camera: [[f32; 3]; 4],
        markers: &[Marker],
        terrain: TerrainDraw<'_>,
        before_present: impl FnOnce(),
    ) -> Result<Option<wgpu::TextureFormat>, Box<dyn Error>> {
        if self.device_lost.load(Ordering::Acquire) {
            return Err("wgpu device was lost".into());
        }
        if size.contains(&0) {
            self.config = None;
            self.post.reset_history();
            return Ok(None);
        }
        if markers.len() > raster::MAX_MARKERS
            || markers.iter().any(|marker| {
                !marker.radius.is_finite()
                    || marker.radius <= 0.0
                    || !marker
                        .center
                        .iter()
                        .chain(&marker.color)
                        .all(|value| value.is_finite())
            })
        {
            return Err("invalid viewport markers".into());
        }

        let Some((frame, suboptimal)) = self.acquire_frame(size)? else {
            return Ok(None);
        };
        let format = frame.texture.format();
        if self
            .scene_color
            .as_ref()
            .is_none_or(|target| target.size != size)
        {
            self.post.reset_history();
            self.scene_color = Some(
                self.post
                    .create_target(&self.device, size, self.scene_format),
            );
        }
        let temporal_camera = self.raster.as_ref().map(|raster| post::TemporalCamera {
            basis: camera,
            projection: raster.projection,
        });
        let temporal_enabled =
            temporal_camera.is_some() && self.scene_format == wgpu::TextureFormat::Rgba16Float;
        let jitter = self.post.jitter(size, temporal_enabled);
        let scene_color = self
            .scene_color
            .as_ref()
            .ok_or("linear scene target is missing")?;
        self.timing.begin_frame(&self.device);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("PlusD viewport"),
            });
        if let Some(raster) = &mut self.raster {
            raster.draw(
                &self.device,
                &self.queue,
                &mut encoder,
                raster::RasterTarget {
                    view: &scene_color.view,
                    format: scene_color.format,
                    size,
                    camera,
                    jitter,
                },
                (markers, terrain),
                &mut self.timing,
            )?;
        } else {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Clear viewport"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &scene_color.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.018,
                            g: 0.036,
                            b: 0.073,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        self.timing.begin(&mut encoder, timing::Pass::Post);
        let depth = self.raster.as_ref().and_then(raster::Raster::depth_view);
        self.post.draw(
            &self.device,
            &self.queue,
            &mut encoder,
            post::PostFrame {
                scene: scene_color,
                depth,
                camera: temporal_camera,
                jitter,
                output: &frame.texture,
            },
        );
        self.timing.end(&mut encoder, timing::Pass::Post);
        if self.reticle.style.is_some() {
            self.timing.begin(&mut encoder, timing::Pass::Reticle);
            self.reticle
                .draw(&self.device, &mut encoder, &frame.texture);
            self.timing.end(&mut encoder, timing::Pass::Reticle);
        } else {
            self.reticle
                .draw(&self.device, &mut encoder, &frame.texture);
        }
        if self.hud.visible() {
            self.timing.begin(&mut encoder, timing::Pass::Hud);
            self.hud
                .draw(&self.device, &self.queue, &mut encoder, &frame.texture);
            self.timing.end(&mut encoder, timing::Pass::Hud);
        } else {
            self.hud
                .draw(&self.device, &self.queue, &mut encoder, &frame.texture);
        }
        self.timing.finish(&mut encoder);
        self.queue.submit([encoder.finish()]);
        self.timing.submitted();
        before_present();
        self.queue.present(frame);
        if suboptimal {
            self.config = None;
        }
        Ok(Some(format))
    }

    fn acquire_frame(
        &mut self,
        size: [u32; 2],
    ) -> Result<Option<(wgpu::SurfaceTexture, bool)>, Box<dyn Error>> {
        let mut frame = self.acquire(size)?;
        if matches!(
            frame,
            CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Outdated
        ) {
            if matches!(frame, CurrentSurfaceTexture::Lost) {
                self.surface = self.instance.create_surface(self.target.clone())?;
            }
            self.config = None;
            frame = self.acquire(size)?;
        }

        let suboptimal = matches!(frame, CurrentSurfaceTexture::Suboptimal(_));
        let frame = match frame {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                frame
            }
            CurrentSurfaceTexture::Validation => {
                return Err("wgpu surface validation failed".into());
            }
            _ => return Ok(None),
        };
        Ok(Some((frame, suboptimal)))
    }

    fn acquire(
        &mut self,
        [width, height]: [u32; 2],
    ) -> Result<CurrentSurfaceTexture, Box<dyn Error>> {
        let needs_config = self
            .config
            .as_ref()
            .is_none_or(|config| config.width != width || config.height != height);
        if needs_config {
            let mut config = self
                .surface
                .get_default_config(&self.adapter, width, height)
                .ok_or("adapter has no compatible surface configuration")?;
            if let Some(format) = self
                .surface
                .get_capabilities(&self.adapter)
                .formats
                .into_iter()
                .find(wgpu::TextureFormat::is_srgb)
            {
                config.format = format;
            }
            config.present_mode = wgpu::PresentMode::Fifo;
            self.surface.configure(&self.device, &config);
            self.config = Some(config);
        }
        Ok(self.surface.get_current_texture())
    }
}
