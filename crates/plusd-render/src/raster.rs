use alloc::{borrow::Cow, vec::Vec};
use wgpu::util::DeviceExt;

use crate::local_light::LocalLightBuffer;
use crate::model::{IDENTITY, Instance, Mesh, Model, instance};
use crate::shadow::Shadows;
use crate::terrain_kernel::TerrainKernel;
use crate::timing::{Pass, Timing};
use crate::water::Water;
use crate::{
    Atmosphere, Lighting, Marker, RASTER_PROJECTION, TerrainChunk, TerrainDraw, TerrainSurface,
    WaterBody, material,
};

type CameraData = [[f32; 4]; 20];

pub(crate) const MAX_MARKERS: usize = 16;
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(crate) const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
pub(crate) const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
pub(crate) const UV_ATTRIBUTES: [wgpu::VertexAttribute; 1] =
    wgpu::vertex_attr_array![7 => Float32x2];

#[derive(Clone, Copy)]
enum PipelineKind {
    Sky,
    Terrain,
    Model { double_sided: bool },
}

pub(crate) struct Raster {
    pub(crate) terrain: Mesh,
    terrain_kernel: Option<TerrainKernel>,
    terrain_kernel_ready: bool,
    pub(crate) models: Vec<Model>,
    pub(crate) material_layout: wgpu::BindGroupLayout,
    pub(crate) lighting: Lighting,
    /// Direction toward the sun, shared by shadows, sky and water shading.
    pub(crate) sun: [f32; 3],
    pub(crate) atmosphere: Option<Atmosphere>,
    pub(crate) terrain_surface: TerrainSurface,
    pub(crate) local_lighting: LocalLightBuffer,
    white: wgpu::BindGroup,
    pub(crate) snow_material: Option<wgpu::BindGroup>,
    pub(crate) snow_trail: [[f32; 4]; 8],
    pub(crate) snow_trail_count: u8,
    pub(crate) atlas_origin: Option<[f32; 2]>,
    pub(crate) projection: [f32; 3],
    pub(crate) shadow_filter: crate::ShadowFilter,
    camera: CameraUniform,
    camera_layout: wgpu::BindGroupLayout,
    terrain_instance: wgpu::Buffer,
    marker_vertices: wgpu::Buffer,
    marker_instances: wgpu::Buffer,
    pipelines: Option<(
        wgpu::TextureFormat,
        wgpu::RenderPipeline,
        wgpu::RenderPipeline,
        wgpu::RenderPipeline,
        wgpu::RenderPipeline,
    )>,
    depth: Option<DepthTarget>,
    water: Option<Water>,
    shadows: Shadows,
    pub(crate) shadow_cascades: Option<[crate::ShadowCascade; 3]>,
    pub(crate) water_phase: f32,
    pub(crate) wind_phase: f32,
}

struct DepthTarget {
    size: [u32; 2],
    view: wgpu::TextureView,
    water_binding: Option<wgpu::BindGroup>,
    reflection: Option<ReflectionTarget>,
}

struct ReflectionTarget {
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    camera: CameraUniform,
}

struct CameraUniform {
    buffer: wgpu::Buffer,
    binding: wgpu::BindGroup,
}

impl CameraUniform {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        local: &LocalLightBuffer,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera and lighting"),
            size: core::mem::size_of::<CameraData>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Valley camera"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: local.0.as_entire_binding(),
                },
            ],
        });
        Self { buffer, binding }
    }
}

pub(crate) struct RasterTarget<'a> {
    pub(crate) view: &'a wgpu::TextureView,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) size: [u32; 2],
    pub(crate) camera: [[f32; 3]; 4],
}

impl Raster {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[[f32; 6]],
        indices: &[u32],
    ) -> Result<Self, &'static str> {
        let terrain = Mesh::terrain(device, vertices, indices)?;
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Camera layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let local_lighting = LocalLightBuffer::new(device);
        let camera = CameraUniform::new(device, &camera_layout, &local_lighting);
        let material_layout = material::layout(device);
        let white = material::upload(device, queue, &material_layout, &material::WHITE)?;
        let shadows = Shadows::new(device, &material_layout, 1);
        let terrain_instance = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Landscape transform"),
            contents: bytemuck::bytes_of(&instance(IDENTITY, [0.0; 4])),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let marker_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Marker octahedron"),
            contents: bytemuck::bytes_of(&marker_mesh()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let marker_instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Marker transforms and colors"),
            size: core::mem::size_of::<[Instance; MAX_MARKERS]>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            terrain,
            terrain_kernel: None,
            terrain_kernel_ready: false,
            models: Vec::new(),
            material_layout,
            lighting: Lighting::default(),
            sun: [-0.70, 0.55, -0.40],
            atmosphere: None,
            terrain_surface: TerrainSurface::default(),
            local_lighting,
            white,
            snow_material: None,
            snow_trail: [[0.0; 4]; 8],
            snow_trail_count: 0,
            atlas_origin: None,
            projection: RASTER_PROJECTION,
            shadow_filter: crate::ShadowFilter::Standard,
            camera,
            camera_layout,
            terrain_instance,
            marker_vertices,
            marker_instances,
            pipelines: None,
            depth: None,
            water: None,
            shadows,
            shadow_cascades: None,
            water_phase: 0.0,
            wind_phase: 0.0,
        })
    }

    pub(crate) fn set_shadow_resolution(
        &mut self,
        device: &wgpu::Device,
        resolution: u32,
    ) -> Result<(), &'static str> {
        if resolution < 2
            || !resolution.is_power_of_two()
            || resolution > device.limits().max_texture_dimension_2d
        {
            return Err("invalid shadow map resolution");
        }
        self.shadows = Shadows::new(device, &self.material_layout, resolution);
        self.pipelines = None;
        Ok(())
    }

    pub(crate) fn set_water(
        &mut self,
        device: &wgpu::Device,
        body: Option<WaterBody>,
    ) -> Result<(), &'static str> {
        if body.is_some_and(|body| !body.is_valid()) {
            return Err("invalid water bounds or level");
        }
        match (&mut self.water, body) {
            (Some(water), Some(body)) => {
                if water.update_bounds(body) {
                    return Ok(());
                }
            }
            (None, None) => return Ok(()),
            _ => {}
        }
        self.water = body.map(|body| Water::new(device, body));
        self.depth = None;
        Ok(())
    }

    pub(crate) fn replace_terrain(
        &mut self,
        device: &wgpu::Device,
        vertices: &[[f32; 6]],
        indices: &[u32],
    ) -> Result<(), &'static str> {
        self.activate_terrain(Mesh::terrain(device, vertices, indices)?);
        Ok(())
    }

    pub(crate) fn activate_terrain(&mut self, mesh: Mesh) {
        self.terrain = mesh;
        self.terrain_kernel_ready = false;
    }

    pub(crate) fn set_terrain_chunks(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        wgsl: &'static str,
        chunks: &[TerrainChunk],
    ) -> Result<(), &'static str> {
        self.terrain_kernel
            .get_or_insert_with(|| TerrainKernel::new(device, wgsl))
            .update(device, queue, chunks, self.terrain.count)?;
        self.terrain_kernel_ready = true;
        Ok(())
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: RasterTarget<'_>,
        (markers, terrain): (&[Marker], TerrainDraw<'_>),
        timing: &mut Timing,
    ) -> Result<(), &'static str> {
        if let TerrainDraw::Ranges(ranges) = &terrain {
            let mut previous_end = 0;
            for range in *ranges {
                if range.is_empty()
                    || range.start < previous_end
                    || range.end > self.terrain.count
                    || !range.start.is_multiple_of(3)
                    || !range.end.is_multiple_of(3)
                {
                    return Err("invalid terrain draw ranges");
                }
                previous_end = range.end;
            }
        }
        if let TerrainDraw::Gpu {
            culling,
            error_pixels,
        } = terrain
        {
            let kernel = self
                .terrain_kernel
                .as_mut()
                .filter(|_| self.terrain_kernel_ready)
                .ok_or("terrain kernel records are stale or missing")?;
            if !error_pixels.is_finite() || error_pixels < 0.0 {
                return Err("invalid terrain kernel LOD budget");
            }
            kernel.select(
                queue,
                encoder,
                target.camera,
                target.size,
                self.projection,
                (culling, error_pixels),
            )?;
        }
        let aspect = target.size[0] as f32 / target.size[1] as f32;
        let [eye, right, up, forward] = target.camera;
        let [r, g, b] = self.lighting.sky;
        let [focal, near, far] = self.projection;
        let [fog_color, fog_range] = self.atmosphere.map_or([[0.0; 4]; 2], Atmosphere::uniforms);
        let snow = matches!(self.terrain_surface, TerrainSurface::Snow);
        let mut uniform: CameraData = [[0.0; 4]; 20];
        uniform[..10].copy_from_slice(&[
            [eye[0], eye[1], eye[2], aspect],
            [right[0], right[1], right[2], 0.0],
            [up[0], up[1], up[2], 0.0],
            [forward[0], forward[1], forward[2], 0.0],
            [r, g, b, self.lighting.brightness],
            [focal, near, far, self.wind_phase],
            [0.0; 4],
            fog_color,
            fog_range,
            [
                f32::from(u8::from(snow)),
                f32::from(u8::from(self.snow_material.is_some())),
                f32::from(self.snow_trail_count),
                f32::from(self.shadow_filter as u8),
            ],
        ]);
        uniform[10..18].copy_from_slice(&self.snow_trail);
        if let Some([x, z]) = self.atlas_origin {
            uniform[18] = [x, z, 1.0, 0.0];
        }
        let [sun_x, sun_y, sun_z] = self.sun;
        uniform[19] = [sun_x, sun_y, sun_z, 0.0];
        queue.write_buffer(&self.camera.buffer, 0, bytemuck::bytes_of(&uniform));
        if !markers.is_empty() {
            let mut instances = [[[0.0; 4]; 5]; MAX_MARKERS];
            for (data, marker) in instances.iter_mut().zip(markers) {
                let [x, y, z] = marker.center;
                let [r, g, b] = marker.color;
                let mut transform = IDENTITY;
                transform[0][0] = marker.radius;
                transform[1][1] = marker.radius;
                transform[2][2] = marker.radius;
                transform[3] = [x, y, z, 1.0];
                *data = instance(transform, [r, g, b, 1.0]);
            }
            queue.write_buffer(
                &self.marker_instances,
                0,
                bytemuck::cast_slice(&instances[..markers.len()]),
            );
        }

        let create = || {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Valley shading"),
                source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(concat!(
                    include_str!("../shaders/common/valley_view.wgsl"),
                    include_str!("../shaders/common/local_light.wgsl"),
                    include_str!("../shaders/common/wind.wgsl"),
                    include_str!("../shaders/common/shadow_receive.wgsl"),
                    include_str!("../shaders/scene/valley.wgsl")
                ))),
            });
            (
                target.format,
                make_pipeline(
                    device,
                    &shader,
                    &self.camera_layout,
                    None,
                    target.format,
                    PipelineKind::Sky,
                ),
                make_pipeline(
                    device,
                    &shader,
                    &self.camera_layout,
                    Some((&self.material_layout, &self.shadows.receive_layout)),
                    target.format,
                    PipelineKind::Terrain,
                ),
                make_pipeline(
                    device,
                    &shader,
                    &self.camera_layout,
                    Some((&self.material_layout, &self.shadows.receive_layout)),
                    target.format,
                    PipelineKind::Model {
                        double_sided: false,
                    },
                ),
                make_pipeline(
                    device,
                    &shader,
                    &self.camera_layout,
                    Some((&self.material_layout, &self.shadows.receive_layout)),
                    target.format,
                    PipelineKind::Model { double_sided: true },
                ),
            )
        };
        if self
            .pipelines
            .as_ref()
            .is_none_or(|(format, ..)| *format != target.format)
        {
            self.pipelines = Some(create());
        }
        if self
            .depth
            .as_ref()
            .is_none_or(|depth| depth.size != target.size)
        {
            let view = make_depth(device, target.size, self.water.is_some());
            let reflection = self
                .water
                .as_ref()
                .and_then(Water::reflection_level)
                .map(|_| {
                    let [width, height] = target.size.map(|dim| dim.div_ceil(2));
                    let color = device
                        .create_texture(&wgpu::TextureDescriptor {
                            label: Some("Planar reflection color"),
                            size: wgpu::Extent3d {
                                width,
                                height,
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: target.format,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                                | wgpu::TextureUsages::TEXTURE_BINDING,
                            view_formats: &[],
                        })
                        .create_view(&Default::default());
                    ReflectionTarget {
                        color,
                        depth: make_depth(device, [width, height], false),
                        camera: CameraUniform::new(
                            device,
                            &self.camera_layout,
                            &self.local_lighting,
                        ),
                    }
                });
            let water_binding = self.water.as_ref().map(|water| {
                water.bind_depth(
                    device,
                    &view,
                    reflection.as_ref().map(|target| &target.color),
                )
            });
            self.depth = Some(DepthTarget {
                size: target.size,
                view,
                water_binding,
                reflection,
            });
        }
        let depth = self.depth.as_ref().ok_or("viewport depth is missing")?;
        let active_water = self
            .water
            .as_ref()
            .filter(|water| water.visible_from(eye[1]));

        let shadow_pass = self.shadow_cascades.is_some();
        if shadow_pass {
            timing.begin(encoder, Pass::Shadow);
        }
        self.shadows.draw(
            queue,
            encoder,
            self.shadow_cascades.as_ref(),
            self.wind_phase,
            &self.models,
        );
        if shadow_pass {
            timing.end(encoder, Pass::Shadow);
        }
        if let (Some(level), Some(reflection)) = (
            active_water.and_then(Water::reflection_level),
            depth.reflection.as_ref(),
        ) {
            queue.write_buffer(
                &reflection.camera.buffer,
                0,
                bytemuck::bytes_of(&reflected_camera(uniform, level)),
            );
            timing.begin(encoder, Pass::Reflection);
            self.draw_opaque(
                encoder,
                (&reflection.color, &reflection.depth),
                &reflection.camera.binding,
                None,
                false,
            )?;
            timing.end(encoder, Pass::Reflection);
        }
        timing.begin(encoder, Pass::Opaque);
        self.draw_opaque(
            encoder,
            (target.view, &depth.view),
            &self.camera.binding,
            Some((terrain, markers.len())),
            active_water.is_some(),
        )?;
        timing.end(encoder, Pass::Opaque);
        if let (Some(water), Some(binding)) = (
            self.water
                .as_mut()
                .filter(|water| water.visible_from(eye[1])),
            depth.water_binding.as_ref(),
        ) {
            timing.begin(encoder, Pass::Water);
            water.draw(
                (device, queue),
                encoder,
                (target.view, target.format),
                (&depth.view, binding),
                (&self.camera_layout, &self.camera.binding),
                self.water_phase,
            );
            timing.end(encoder, Pass::Water);
        }
        Ok(())
    }

    fn draw_opaque(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (color, depth): (&wgpu::TextureView, &wgpu::TextureView),
        camera: &wgpu::BindGroup,
        terrain_and_markers: Option<(TerrainDraw<'_>, usize)>,
        keep_depth: bool,
    ) -> Result<(), &'static str> {
        let (_, sky, plain, textured, two_sided) = self
            .pipelines
            .as_ref()
            .ok_or("opaque pipelines are missing")?;
        let [r, g, b] = self.lighting.sky;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(if terrain_and_markers.is_some() {
                "Opaque landscape"
            } else {
                "Planar reflection"
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(r),
                        g: f64::from(g),
                        b: f64::from(b),
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: if keep_depth {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(plain);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.white, &[]);
        pass.set_bind_group(2, &self.shadows.receive, &[]);
        if let Some((terrain, marker_count)) = terrain_and_markers {
            if let Some(snow) = &self.snow_material {
                pass.set_bind_group(1, snow, &[]);
            }
            self.terrain.bind(&mut pass);
            pass.set_vertex_buffer(1, self.terrain_instance.slice(..));
            match terrain {
                TerrainDraw::All => pass.draw_indexed(0..self.terrain.count, 0, 0..1),
                TerrainDraw::Ranges(ranges) => {
                    for range in ranges {
                        pass.draw_indexed(range.clone(), 0, 0..1);
                    }
                }
                TerrainDraw::Gpu { .. } => {
                    self.terrain_kernel
                        .as_ref()
                        .ok_or("missing terrain kernel")?
                        .draw(&mut pass)?;
                }
            }
            if marker_count != 0 {
                pass.set_bind_group(1, &self.white, &[]);
                pass.set_vertex_buffer(0, self.marker_vertices.slice(..));
                pass.set_vertex_buffer(1, self.marker_instances.slice(..));
                pass.draw(0..24, 0..marker_count as u32);
            }
        }
        for model in self.models.iter().filter(|model| model.visible) {
            model.draw(&mut pass, [textured, two_sided]);
        }
        pass.set_pipeline(sky);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

fn reflected_camera(mut camera: CameraData, level: f32) -> CameraData {
    camera[0][1] = 2.0 * level - camera[0][1];
    camera[1][0] = -camera[1][0];
    camera[1][2] = -camera[1][2];
    camera[2][1] = -camera[2][1];
    camera[3][1] = -camera[3][1];
    camera[6] = [level, 1.0, 0.0, 0.0];
    camera
}

fn marker_mesh() -> [[f32; 6]; 24] {
    let ring = [
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
    ];
    let mut mesh = [[0.0; 6]; 24];
    for (face, vertices) in mesh.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let a = ring[face % 4];
        let b = ring[(face + 1) % 4];
        let cap = if face < 4 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, -1.0, 0.0]
        };
        let [nx, ny, nz] =
            core::array::from_fn(|axis| (a[axis] + b[axis] + cap[axis]) * 0.577_350_26);
        let corners = if face < 4 { [cap, b, a] } else { [cap, a, b] };
        for (vertex, [x, y, z]) in vertices.iter_mut().zip(corners) {
            *vertex = [x, y, z, nx, ny, nz];
        }
    }
    mesh
}

fn make_depth(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    sampled: bool,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if sampled {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Viewport depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn make_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    camera: &wgpu::BindGroupLayout,
    shading: Option<(&wgpu::BindGroupLayout, &wgpu::BindGroupLayout)>,
    format: wgpu::TextureFormat,
    kind: PipelineKind,
) -> wgpu::RenderPipeline {
    let layouts = [
        Some(camera),
        shading.map(|(material, _)| material),
        shading.map(|(_, shadow)| shadow),
    ];
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Valley layout"),
        bind_group_layouts: &layouts[..if shading.is_some() { 3 } else { 1 }],
        immediate_size: 0,
    });
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: core::mem::size_of::<[f32; 6]>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: core::mem::size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE_ATTRIBUTES,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: core::mem::size_of::<[f32; 2]>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &UV_ATTRIBUTES,
        }),
    ];
    let (vertex, fragment, count, cull) = match kind {
        PipelineKind::Sky => ("sky_vertex", "sky_fragment", 0, None),
        PipelineKind::Terrain => ("vertex", "fragment", 2, Some(wgpu::Face::Back)),
        PipelineKind::Model { double_sided } => (
            "model_vertex",
            "model_fragment",
            3,
            (!double_sided).then_some(wgpu::Face::Back),
        ),
    };
    let sky = matches!(kind, PipelineKind::Sky);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Valley raster pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &buffers[..count],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!sky),
            depth_compare: Some(if sky {
                wgpu::CompareFunction::Equal
            } else {
                wgpu::CompareFunction::Less
            }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod reflection_tests {
    use super::reflected_camera;

    #[test]
    fn planar_camera_mirrors_height_and_keeps_a_right_handed_basis() {
        let mut original = [[0.0; 4]; 20];
        original[..10].copy_from_slice(&[
            [2.0, 11.0, 4.0, 1.77],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
            [0.20, 0.30, 0.40, 0.05],
            [20.0, 200.0, 0.90, 15.0],
            [1.0, 0.0, 0.0, 0.0],
        ]);
        original[19] = [-0.2, 0.9, 0.3, 0.0];
        let reflected = reflected_camera(original, 8.0);
        assert_eq!(reflected[0], [2.0, 5.0, 4.0, 1.77]);
        assert_eq!(reflected[1], [-1.0, 0.0, 0.0, 0.0]);
        assert_eq!(reflected[2], [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(reflected[3], original[3]);
        assert_eq!(reflected[6], [8.0, 1.0, 0.0, 0.0]);
        assert_eq!(reflected[7..], original[7..]);
        assert_eq!(reflected[19], [-0.2, 0.9, 0.3, 0.0]);
    }
}
