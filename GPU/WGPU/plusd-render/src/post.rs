use alloc::borrow::Cow;

const SCENE_USAGES: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TEXTURE_BINDING);

pub(crate) struct SceneColorTarget {
    pub(crate) size: [u32; 2],
    pub(crate) format: wgpu::TextureFormat,
    _texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    binding: wgpu::BindGroup,
}

pub(crate) struct PostProcess {
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    exposure: f32,
}

pub(crate) fn scene_format(adapter: &wgpu::Adapter) -> Result<wgpu::TextureFormat, &'static str> {
    for format in [
        wgpu::TextureFormat::Rgba16Float,
        wgpu::TextureFormat::Rgba8Unorm,
    ] {
        let features = adapter.get_texture_format_features(format);
        if features.allowed_usages.contains(SCENE_USAGES)
            && features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
        {
            return Ok(format);
        }
    }
    Err("adapter cannot create a sampleable and blendable scene color target")
}

impl PostProcess {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Tone mapping inputs"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Tone mapping exposure and output encoding"),
            size: core::mem::size_of::<[f32; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            params,
            pipeline: None,
            exposure: 1.0,
        }
    }

    pub(crate) fn create_target(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> SceneColorTarget {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Linear HDR scene color"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: SCENE_USAGES,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Linear scene color for tone mapping"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.params.as_entire_binding(),
                },
            ],
        });
        SceneColorTarget {
            size,
            format,
            _texture: texture,
            view,
            binding,
        }
    }

    pub(crate) fn set_exposure(&mut self, exposure: f32) -> Result<(), &'static str> {
        if !exposure.is_finite() || !(1.0 / 16.0..=16.0).contains(&exposure) {
            return Err("exposure must be finite and within 1/16..16");
        }
        self.exposure = exposure;
        Ok(())
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &SceneColorTarget,
        output: &wgpu::Texture,
    ) {
        let format = output.format();
        if self
            .pipeline
            .as_ref()
            .is_none_or(|(cached, _)| *cached != format)
        {
            self.pipeline = Some((format, pipeline(device, &self.layout, format)));
        }
        let Some((_, pipeline)) = &self.pipeline else {
            return;
        };
        let encode_srgb = if format.is_srgb() { 0.0 } else { 1.0 };
        let params = [self.exposure, encode_srgb, 0.0, 0.0];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        let view = output.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Tone mapping to display"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &scene.binding, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ACES tone mapping shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/post/post.wgsl"))),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Tone mapping pipeline"),
        layout: Some(
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Tone mapping layout"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            }),
        ),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
fn tone_map(value: f32) -> f32 {
    let value = value.max(0.0);
    ((value * (2.51 * value + 0.03)) / (value * (2.43 * value + 0.59) + 0.14)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::tone_map;

    #[test]
    fn tone_map_keeps_black_and_bounds_highlights() {
        assert_eq!(tone_map(0.0), 0.0);
        assert!(tone_map(1.0) > 0.0);
        assert!(tone_map(1.0) < 1.0);
        assert!(tone_map(100.0) <= 1.0);
    }

    #[test]
    fn tone_map_is_monotonic_for_finite_scene_values() {
        let samples = [0.0, 0.01, 0.1, 0.5, 1.0, 4.0, 32.0];
        assert!(
            samples
                .windows(2)
                .all(|pair| tone_map(pair[0]) < tone_map(pair[1]))
        );
    }
}
