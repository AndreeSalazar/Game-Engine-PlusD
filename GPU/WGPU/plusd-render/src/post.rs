use alloc::borrow::Cow;

mod temporal;

pub(crate) use temporal::TemporalCamera;
use temporal::{camera_cut, jitter};

const SCENE_USAGES: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TEXTURE_BINDING);
const HISTORY_COUNT: usize = 2;

pub(crate) struct SceneColorTarget {
    pub(crate) size: [u32; 2],
    pub(crate) format: wgpu::TextureFormat,
    _texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    history: [HistoryTarget; HISTORY_COUNT],
}

struct HistoryTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub(crate) struct PostFrame<'a> {
    pub(crate) scene: &'a SceneColorTarget,
    pub(crate) depth: Option<&'a wgpu::TextureView>,
    pub(crate) camera: Option<TemporalCamera>,
    pub(crate) jitter: [f32; 2],
    pub(crate) output: &'a wgpu::Texture,
}

pub(crate) struct PostProcess {
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    pipeline: Option<(
        (wgpu::TextureFormat, wgpu::TextureFormat),
        wgpu::RenderPipeline,
    )>,
    _fallback_depth: wgpu::Texture,
    fallback_depth_view: wgpu::TextureView,
    exposure: f32,
    history_read: usize,
    history_valid: bool,
    previous_camera: Option<TemporalCamera>,
    previous_jitter: [f32; 2],
    frame_index: u64,
}

pub(crate) fn scene_format(adapter: &wgpu::Adapter) -> Result<wgpu::TextureFormat, &'static str> {
    let supports_scene_target = |format| {
        let features = adapter.get_texture_format_features(format);
        features.allowed_usages.contains(SCENE_USAGES)
            && features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
    };
    choose_scene_format(
        supports_scene_target(wgpu::TextureFormat::Rgba16Float),
        supports_scene_target(wgpu::TextureFormat::Rgba8Unorm),
    )
}

fn choose_scene_format(
    rgba16_float_supported: bool,
    rgba8_unorm_supported: bool,
) -> Result<wgpu::TextureFormat, &'static str> {
    if rgba16_float_supported {
        Ok(wgpu::TextureFormat::Rgba16Float)
    } else if rgba8_unorm_supported {
        Ok(wgpu::TextureFormat::Rgba8Unorm)
    } else {
        Err("adapter cannot create a sampleable and blendable scene color target")
    }
}

impl PostProcess {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Temporal resolve inputs"),
            entries: &[
                texture_entry(0),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                texture_entry(3),
            ],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Temporal resolve camera and exposure"),
            size: core::mem::size_of::<[[f32; 4]; 12]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fallback_depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Disabled temporal depth fallback"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let fallback_depth_view = fallback_depth.create_view(&Default::default());
        Self {
            layout,
            params,
            pipeline: None,
            _fallback_depth: fallback_depth,
            fallback_depth_view,
            exposure: 1.0,
            history_read: 0,
            history_valid: false,
            previous_camera: None,
            previous_jitter: [0.0; 2],
            frame_index: 0,
        }
    }

    pub(crate) fn create_target(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> SceneColorTarget {
        let texture = create_color_texture(device, size, format, "Linear HDR scene color");
        let view = texture.create_view(&Default::default());
        let history = core::array::from_fn(|_| {
            let texture =
                create_color_texture(device, size, format, "Temporal color and depth history");
            let view = texture.create_view(&Default::default());
            HistoryTarget {
                _texture: texture,
                view,
            }
        });
        SceneColorTarget {
            size,
            format,
            _texture: texture,
            view,
            history,
        }
    }

    pub(crate) fn jitter(&self, size: [u32; 2], enabled: bool) -> [f32; 2] {
        if enabled {
            jitter(self.frame_index, size)
        } else {
            [0.0; 2]
        }
    }

    pub(crate) fn reset_history(&mut self) {
        self.history_read = 0;
        self.history_valid = false;
        self.previous_camera = None;
        self.previous_jitter = [0.0; 2];
        self.frame_index = 0;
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
        frame: PostFrame<'_>,
    ) {
        let PostFrame {
            scene,
            depth,
            camera,
            jitter: current_jitter,
            output,
        } = frame;
        let output_format = output.format();
        let formats = (output_format, scene.format);
        if self
            .pipeline
            .as_ref()
            .is_none_or(|(cached, _)| *cached != formats)
        {
            self.pipeline = Some((formats, pipeline(device, &self.layout, formats)));
        }
        let Some((_, pipeline)) = &self.pipeline else {
            return;
        };

        let hdr_history = scene.format == wgpu::TextureFormat::Rgba16Float;
        let previous_camera = self.previous_camera.unwrap_or_else(|| {
            camera.unwrap_or(TemporalCamera {
                basis: [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
                projection: [1.73, 0.1, 750.0],
            })
        });
        let cut = camera.is_some_and(|current| camera_cut(previous_camera, current));
        let temporal_enabled = camera.is_some() && hdr_history;
        let can_blend_history = temporal_enabled && self.history_valid && !cut;
        let current_camera = camera.unwrap_or(previous_camera);
        let mut values = [[0.0; 4]; 12];
        values[0] = [
            current_camera.basis[0][0],
            current_camera.basis[0][1],
            current_camera.basis[0][2],
            scene.size[0] as f32 / scene.size[1] as f32,
        ];
        values[1] = xyz(current_camera.basis[1]);
        values[2] = xyz(current_camera.basis[2]);
        values[3] = xyz(current_camera.basis[3]);
        values[4] = [
            current_camera.projection[0],
            current_camera.projection[1],
            current_camera.projection[2],
            if temporal_enabled { 1.0 } else { 0.0 },
        ];
        values[5] = [
            current_jitter[0],
            current_jitter[1],
            self.previous_jitter[0],
            self.previous_jitter[1],
        ];
        values[6] = [
            previous_camera.basis[0][0],
            previous_camera.basis[0][1],
            previous_camera.basis[0][2],
            values[0][3],
        ];
        values[7] = xyz(previous_camera.basis[1]);
        values[8] = xyz(previous_camera.basis[2]);
        values[9] = xyz(previous_camera.basis[3]);
        values[10] = [
            previous_camera.projection[0],
            previous_camera.projection[1],
            previous_camera.projection[2],
            0.0,
        ];
        values[11] = [
            self.exposure,
            if output_format.is_srgb() { 0.0 } else { 1.0 },
            if can_blend_history { 1.0 } else { 0.0 },
            if can_blend_history { 0.88 } else { 0.0 },
        ];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&values));

        let depth = depth.unwrap_or(&self.fallback_depth_view);
        let history_write = 1 - self.history_read;
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Temporal resolve frame bindings"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&scene.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &scene.history[self.history_read].view,
                    ),
                },
            ],
        });
        let output_view = output.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Temporal resolve and tone mapping"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: &output_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: &scene.history[history_write].view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);

        if temporal_enabled {
            self.history_read = history_write;
            self.history_valid = true;
            self.previous_camera = Some(current_camera);
            self.previous_jitter = current_jitter;
            self.frame_index = self.frame_index.wrapping_add(1);
        } else {
            self.reset_history();
        }
    }
}

fn xyz(value: [f32; 3]) -> [f32; 4] {
    [value[0], value[1], value[2], 0.0]
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn create_color_texture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    label: &'static str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: SCENE_USAGES,
        view_formats: &[],
    })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    (output_format, history_format): (wgpu::TextureFormat, wgpu::TextureFormat),
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Temporal resolve and ACES tone mapping shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/post/post.wgsl"))),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Temporal resolve and tone mapping pipeline"),
        layout: Some(
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Temporal resolve layout"),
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
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: history_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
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
    use super::{choose_scene_format, tone_map};

    #[test]
    fn scene_format_prefers_linear_hdr_when_both_formats_are_supported() {
        assert_eq!(
            choose_scene_format(true, true),
            Ok(wgpu::TextureFormat::Rgba16Float)
        );
    }

    #[test]
    fn scene_format_falls_back_to_linear_rgba8() {
        assert_eq!(
            choose_scene_format(false, true),
            Ok(wgpu::TextureFormat::Rgba8Unorm)
        );
    }

    #[test]
    fn scene_format_fails_when_no_supported_format_is_available() {
        assert_eq!(
            choose_scene_format(false, false),
            Err("adapter cannot create a sampleable and blendable scene color target")
        );
    }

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
