use alloc::borrow::Cow;

use crate::model::{Instance, Model};
use crate::raster::{DEPTH_FORMAT, INSTANCE_ATTRIBUTES, UV_ATTRIBUTES, VERTEX_ATTRIBUTES};

pub(crate) struct Shadows {
    pub(crate) receive_layout: wgpu::BindGroupLayout,
    pub(crate) receive: wgpu::BindGroup,
    projection: wgpu::Buffer,
    map: wgpu::TextureView,
    cast: Option<(wgpu::BindGroup, [wgpu::RenderPipeline; 2])>,
    resolution: u32,
}

impl Shadows {
    pub(crate) fn new(
        device: &wgpu::Device,
        material: &wgpu::BindGroupLayout,
        resolution: u32,
    ) -> Self {
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let receive_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow receivers"),
            entries: &[
                uniform_entry,
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let map = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Directional shadow map"),
                size: wgpu::Extent3d {
                    width: resolution,
                    height: resolution,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let projection = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Light projection"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow comparison"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let receive = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Light projection and shadow texture"),
            layout: &receive_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: projection.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&map),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let cast = (resolution > 1).then(|| {
            let caster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Shadow casters"),
                entries: &[uniform_entry],
            });
            let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Light projection for casters"),
                layout: &caster_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: projection.as_entire_binding(),
                }],
            });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Shadow caster pipeline layout"),
                bind_group_layouts: &[Some(&caster_layout), Some(material)],
                immediate_size: 0,
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Shadow caster shader"),
                source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(concat!(
                    include_str!("wind.wgsl"),
                    include_str!("shadow_cast.wgsl")
                ))),
            });
            (
                binding,
                [
                    pipeline(device, &layout, &shader, false),
                    pipeline(device, &layout, &shader, true),
                ],
            )
        });
        Self {
            receive_layout,
            receive,
            projection,
            map,
            cast,
            resolution,
        }
    }

    pub(crate) fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        projection: Option<[[f32; 4]; 4]>,
        wind: f32,
        models: &[Model],
        white: &wgpu::BindGroup,
    ) {
        let mut uniform = [[0.0; 4]; 5];
        if let Some(projection) = projection {
            uniform[..4].copy_from_slice(&projection);
        }
        uniform[4] = [
            wind,
            1.0 / self.resolution as f32,
            if projection.is_some() && self.cast.is_some() {
                1.0
            } else {
                0.0
            },
            0.0,
        ];
        queue.write_buffer(&self.projection, 0, bytemuck::bytes_of(&uniform));
        let Some((binding, pipelines)) = self.cast.as_ref().filter(|_| projection.is_some()) else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Directional shadow casters"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.map,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, binding, &[]);
        for model in models {
            model.draw_shadow(&mut pass, white, [&pipelines[0], &pipelines[1]]);
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    double_sided: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Directional depth pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("caster_vertex"),
            compilation_options: Default::default(),
            buffers: &[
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
            ],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: (!double_sided).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 0.7,
                clamp: 0.0,
            },
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("caster_fragment"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: None,
    })
}
