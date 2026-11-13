use alloc::borrow::Cow;

use crate::raster::DEPTH_FORMAT;

/// Axis-aligned surface extent in X/Z and elevation in meters.
#[derive(Clone, Copy)]
pub struct WaterBody {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub level: f32,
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
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
}

impl Water {
    pub(crate) fn new(device: &wgpu::Device, body: WaterBody) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Water surface and opaque depth"),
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
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Water bounds, level and phase"),
            size: core::mem::size_of::<[[f32; 4]; 2]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            body,
            layout,
            uniform,
            pipeline: None,
        }
    }

    pub(crate) fn visible_from(&self, eye_height: f32) -> bool {
        eye_height > self.body.level
    }

    pub(crate) fn bind_depth(
        &self,
        device: &wgpu::Device,
        depth: &wgpu::TextureView,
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
        let data = [[x, z, right, far], [self.body.level, phase, 0.0, 0.0]];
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
                include_str!("valley_view.wgsl"),
                include_str!("water.wgsl")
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
