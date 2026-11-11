use alloc::borrow::Cow;
use wgpu::util::DeviceExt;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];

pub(crate) struct Raster {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    camera: wgpu::Buffer,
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
        Ok(Self {
            vertices,
            indices,
            index_count,
            camera,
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
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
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
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: core::mem::size_of::<[f32; 6]>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRIBUTES,
            })],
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
