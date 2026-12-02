use alloc::borrow::Cow;

use crate::ShadowCascade;
use crate::model::{Instance, Model};
use crate::raster::{DEPTH_FORMAT, INSTANCE_ATTRIBUTES, UV_ATTRIBUTES, VERTEX_ATTRIBUTES};

/// Layers of the directional map. Each one covers a view distance range.
pub(crate) const CASCADE_COUNT: usize = 3;

const RECEIVER_FLOATS: usize = CASCADE_COUNT * 16 + 8;

pub(crate) struct Shadows {
    pub(crate) receive_layout: wgpu::BindGroupLayout,
    pub(crate) receive: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    caster_uniforms: [wgpu::Buffer; CASCADE_COUNT],
    caster_bindings: [wgpu::BindGroup; CASCADE_COUNT],
    layer_views: [wgpu::TextureView; CASCADE_COUNT],
    _texture: wgpu::Texture,
    cast: Option<[wgpu::RenderPipeline; 2]>,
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
                        view_dimension: wgpu::TextureViewDimension::D2Array,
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
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Directional shadow cascades"),
            size: wgpu::Extent3d {
                width: resolution,
                height: resolution,
                depth_or_array_layers: CASCADE_COUNT as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let array_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Shadow cascade array"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layer_views = core::array::from_fn(|layer| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("Shadow cascade layer"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Shadow cascades"),
            size: (RECEIVER_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let caster_uniforms = core::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Light projection per cascade"),
                size: 80,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow comparison"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            min_filter: wgpu::FilterMode::Nearest,
            mag_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let receive = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Light cascades and shadow texture"),
            layout: &receive_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let caster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow casters"),
            entries: &[uniform_entry],
        });
        let cast = (resolution > 1).then(|| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Shadow caster pipeline layout"),
                bind_group_layouts: &[Some(&caster_layout), Some(material)],
                immediate_size: 0,
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Shadow caster shader"),
                source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(concat!(
                    include_str!("../shaders/common/wind.wgsl"),
                    include_str!("../shaders/shadow/shadow_cast.wgsl")
                ))),
            });
            [
                pipeline(device, &layout, &shader, false),
                pipeline(device, &layout, &shader, true),
            ]
        });
        let caster_bindings = core::array::from_fn(|layer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Light projection for casters"),
                layout: &caster_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: caster_uniforms[layer].as_entire_binding(),
                }],
            })
        });
        Self {
            receive_layout,
            receive,
            uniform,
            caster_uniforms,
            caster_bindings,
            layer_views,
            _texture: texture,
            cast,
            resolution,
        }
    }

    pub(crate) fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        cascades: Option<&[ShadowCascade; CASCADE_COUNT]>,
        wind: f32,
        models: &[Model],
    ) {
        let enabled = cascades.is_some() && self.cast.is_some();
        let mut uniform = [0.0f32; RECEIVER_FLOATS];
        let mut splits = [0.0f32; CASCADE_COUNT];
        if let Some(list) = cascades {
            for (index, cascade) in list.iter().enumerate() {
                uniform[index * 16..index * 16 + 16]
                    .copy_from_slice(bytemuck::cast_slice(&cascade.projection));
                splits[index] = cascade.split;
            }
        } else {
            for index in 0..CASCADE_COUNT {
                let identity: [[f32; 4]; 4] = [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ];
                uniform[index * 16..index * 16 + 16]
                    .copy_from_slice(bytemuck::cast_slice(&identity));
            }
        }
        uniform[CASCADE_COUNT * 16..CASCADE_COUNT * 16 + 4].copy_from_slice(&[
            wind,
            1.0 / self.resolution as f32,
            if enabled { 1.0 } else { 0.0 },
            CASCADE_COUNT as f32,
        ]);
        uniform[CASCADE_COUNT * 16 + 4..CASCADE_COUNT * 16 + 7].copy_from_slice(&splits);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&uniform));
        let (Some(list), Some(pipelines)) = (cascades, self.cast.as_ref().filter(|_| enabled))
        else {
            return;
        };
        let params = [wind, 1.0 / self.resolution as f32, 1.0, 0.0];
        let mut uniform = [0.0f32; 20];
        for (index, cascade) in list.iter().enumerate() {
            uniform[..16].copy_from_slice(bytemuck::cast_slice(&cascade.projection));
            uniform[16..20].copy_from_slice(&params);
            queue.write_buffer(
                &self.caster_uniforms[index],
                0,
                bytemuck::cast_slice(&uniform),
            );
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Directional shadow cascade"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.layer_views[index],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.caster_bindings[index], &[]);
            for model in models {
                model.draw_shadow(&mut pass, [&pipelines[0], &pipelines[1]]);
            }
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
