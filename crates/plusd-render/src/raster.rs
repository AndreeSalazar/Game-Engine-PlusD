use alloc::borrow::Cow;
use wgpu::util::DeviceExt;

use crate::Marker;

pub(crate) const MAX_MARKERS: usize = 16;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4];
const IDENTITY_INSTANCE: [f32; 8] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];

pub(crate) struct Raster {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    camera: wgpu::Buffer,
    terrain_instance: wgpu::Buffer,
    marker_vertices: wgpu::Buffer,
    marker_instances: wgpu::Buffer,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline, wgpu::BindGroup)>,
    depth: Option<([u32; 2], wgpu::TextureView)>,
}

impl Raster {
    pub(crate) fn new(
        device: &wgpu::Device,
        vertices: &[[f32; 6]],
        indices: &[u32],
    ) -> Result<Self, &'static str> {
        let index_count = u32::try_from(indices.len()).map_err(|_| "too many indices")?;
        if index_count == 0
            || !index_count.is_multiple_of(3)
            || indices
                .iter()
                .any(|&index| index as usize >= vertices.len())
            || vertices.iter().flatten().any(|value| !value.is_finite())
        {
            return Err("invalid mesh data");
        }
        let vertex_bytes = bytemuck::cast_slice(vertices);
        let index_bytes = bytemuck::cast_slice(indices);
        let limit = device.limits().max_buffer_size;
        if vertex_bytes.len() as u64 > limit || index_bytes.len() as u64 > limit {
            return Err("mesh exceeds the device buffer size limit");
        }

        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene vertices"),
            contents: vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene indices"),
            contents: index_bytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera basis"),
            size: core::mem::size_of::<[[f32; 4]; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let terrain_instance = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Landscape transform"),
            contents: bytemuck::bytes_of(&IDENTITY_INSTANCE),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let marker_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Marker octahedron"),
            contents: bytemuck::bytes_of(&marker_mesh()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let marker_instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Marker transforms and colors"),
            size: core::mem::size_of::<[[f32; 8]; MAX_MARKERS]>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            vertices,
            indices,
            index_count,
            camera,
            terrain_instance,
            marker_vertices,
            marker_instances,
            pipeline: None,
            depth: None,
        })
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
        camera: [[f32; 3]; 4],
        markers: &[Marker],
    ) {
        let size = [frame.width(), frame.height()];
        let aspect = size[0] as f32 / size[1] as f32;
        let [eye, right, up, forward] = camera;
        let uniform = [
            [eye[0], eye[1], eye[2], aspect],
            [right[0], right[1], right[2], 0.0],
            [up[0], up[1], up[2], 0.0],
            [forward[0], forward[1], forward[2], 0.0],
        ];
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&uniform));
        if !markers.is_empty() {
            let mut instances = [[0.0; 8]; MAX_MARKERS];
            for (instance, marker) in instances.iter_mut().zip(markers) {
                let [x, y, z] = marker.center;
                let [r, g, b] = marker.color;
                *instance = [x, y, z, marker.radius, r, g, b, 1.0];
            }
            queue.write_buffer(
                &self.marker_instances,
                0,
                bytemuck::cast_slice(&instances[..markers.len()]),
            );
        }

        let (format, pipeline, bind_group) = self
            .pipeline
            .get_or_insert_with(|| make_pipeline(device, &self.camera, frame.format()));
        if *format != frame.format() {
            (*format, *pipeline, *bind_group) = make_pipeline(device, &self.camera, frame.format());
        }
        let (depth_size, depth) = self
            .depth
            .get_or_insert_with(|| (size, make_depth(device, size)));
        if *depth_size != size {
            (*depth_size, *depth) = (size, make_depth(device, size));
        }

        let color = frame.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Opaque landscape"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.62,
                        g: 0.70,
                        b: 0.67,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &*bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.terrain_instance.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        if !markers.is_empty() {
            pass.set_vertex_buffer(0, self.marker_vertices.slice(..));
            pass.set_vertex_buffer(1, self.marker_instances.slice(..));
            pass.draw(0..24, 0..markers.len() as u32);
        }
    }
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

fn make_depth(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::TextureView {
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn make_pipeline(
    device: &wgpu::Device,
    camera: &wgpu::Buffer,
    format: wgpu::TextureFormat,
) -> (wgpu::TextureFormat, wgpu::RenderPipeline, wgpu::BindGroup) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Valley shading"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("valley.wgsl"))),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Valley raster pipeline"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: core::mem::size_of::<[f32; 6]>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &VERTEX_ATTRIBUTES,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: core::mem::size_of::<[f32; 8]>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &INSTANCE_ATTRIBUTES,
                }),
            ],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Valley camera"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: camera.as_entire_binding(),
        }],
    });
    (format, pipeline, bind_group)
}
