use alloc::borrow::Cow;

use crate::raster::DEPTH_FORMAT;

/// Axis-aligned surface extent in X/Z and elevation in meters.
#[derive(Clone, Copy)]
pub struct WaterBody {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub level: f32,
    pub planar_reflections: bool,
}

impl WaterBody {
    pub fn is_valid(self) -> bool {
        self.level.is_finite()
            && self
                .min
                .into_iter()
                .zip(self.max)
                .all(|(min, max)| min.is_finite() && max.is_finite() && min < max)
    }
}

pub(crate) struct Water {
    body: WaterBody,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    fallback: wgpu::TextureView,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
}

impl Water {
    pub(crate) fn new(device: &wgpu::Device, body: WaterBody) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Water surface, opaque depth and planar reflection"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Water bounds, level and phase"),
            size: core::mem::size_of::<[[f32; 4]; 2]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fallback = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Unused planar reflection"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Self {
            body,
            layout,
            uniform,
            fallback,
            pipeline: None,
        }
    }

    pub(crate) fn update_bounds(&mut self, body: WaterBody) -> bool {
        if self.body.planar_reflections != body.planar_reflections {
            return false;
        }
        self.body = body;
        true
    }

    pub(crate) fn visible_from(&self, eye_height: f32) -> bool {
        eye_height > self.body.level
    }

    pub(crate) fn reflection_level(&self) -> Option<f32> {
        self.body.planar_reflections.then_some(self.body.level)
    }

    pub(crate) fn bind_depth(
        &self,
        device: &wgpu::Device,
        depth: &wgpu::TextureView,
        reflection: Option<&wgpu::TextureView>,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Water surface and viewport depth"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        reflection.unwrap_or(&self.fallback),
                    ),
                },
            ],
        })
    }

    pub(crate) fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        view: (&wgpu::TextureView, wgpu::TextureFormat),
        (depth, bindings): (&wgpu::TextureView, &wgpu::BindGroup),
        camera: (&wgpu::BindGroupLayout, &wgpu::BindGroup),
        phase: f32,
    ) {
        let (color, format) = view;
        let (camera_layout, camera_binding) = camera;
        if self
            .pipeline
            .as_ref()
            .is_none_or(|(built, _)| *built != format)
        {
            self.pipeline = Some((format, self.make_pipeline(device, camera_layout, format)));
        }
        let Some((_, pipeline)) = &self.pipeline else {
            return;
        };
        let [x, z] = self.body.min;
        let [right, far] = self.body.max;
        let enabled = f32::from(u8::from(self.body.planar_reflections));
        let data = [[x, z, right, far], [self.body.level, phase, enabled, 0.0]];
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&data));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Water over opaque scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera_binding, &[]);
        pass.set_bind_group(1, bindings, &[]);
        pass.draw(0..6, 0..1);
    }

    fn make_pipeline(
        &self,
        device: &wgpu::Device,
        camera: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Water shading"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(concat!(
                include_str!("../shaders/common/valley_view.wgsl"),
                include_str!("../shaders/common/local_light.wgsl"),
                include_str!("../shaders/water/water.wgsl")
            ))),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Water pipeline layout"),
            bind_group_layouts: &[Some(camera), Some(&self.layout)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Water pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("water_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("water_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
