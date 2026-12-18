use alloc::boxed::Box;
use core::{error::Error, sync::atomic::Ordering, time::Duration};

use crate::{Renderer, TextureData};

mod compute;
mod indexed;
pub use compute::ExternalCompute;
pub(super) use indexed::IndexedResources;

pub enum ExternalDraw<'a> {
    Clear,
    Triangle,
    Indexed(ExternalMesh<'a>),
    Retained {
        changes: &'a [ExternalUpdate<'a>],
        compute: Option<ExternalCompute>,
        depth: bool,
        draws: &'a [RetainedDraw],
    },
}

pub struct ExternalSubmission(wgpu::SubmissionIndex);

pub struct ExternalMesh<'a> {
    pub vertices: &'a [[f32; 5]],
    pub indices: &'a [u16],
    pub texture: TextureData<'a>,
}

pub enum ExternalUpdate<'a> {
    UploadMesh {
        id: u32,
        vertices: &'a [[f32; 5]],
        indices: &'a [u16],
    },
    UploadTexture {
        id: u32,
        texture: TextureData<'a>,
    },
    CreateStorageTexture {
        id: u32,
        size: [u32; 2],
    },
    DropMesh(u32),
    DropTexture(u32),
}

#[derive(Clone, Copy)]
pub struct RetainedDraw {
    pub geometry: ExternalGeometry,
    pub texture: u32,
    pub offset: [f32; 2],
    pub tint: [f32; 4],
    pub pipeline: PipelineState,
}

#[derive(Clone, Copy)]
pub enum ExternalGeometry {
    Indexed(u32),
    Screen,
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub struct PipelineState {
    pub depth: ExternalDepth,
    pub cull: ExternalCull,
    pub front_ccw: bool,
    pub blend: ExternalBlend,
    pub color_mask: u8,
}

impl Default for PipelineState {
    fn default() -> Self {
        Self {
            depth: ExternalDepth::LessWrite,
            cull: ExternalCull::None,
            front_ccw: true,
            blend: ExternalBlend::Opaque,
            color_mask: 15,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExternalDepth {
    Disabled,
    LessWrite,
    LessRead,
}
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExternalCull {
    None,
    Front,
    Back,
}
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExternalBlend {
    Opaque,
    Alpha,
}

impl<T: Clone + Into<wgpu::SurfaceTarget<'static>>> Renderer<T> {
    /// Draws a clear and an optional external pass into the swapchain.
    pub fn present_external_frame(
        &mut self,
        size: [u32; 2],
        rgba: [f32; 4],
        draw: ExternalDraw<'_>,
        before_present: impl FnOnce(),
    ) -> Result<Option<ExternalSubmission>, Box<dyn Error>> {
        if self.device_lost.load(Ordering::Acquire) {
            return Err("wgpu device was lost".into());
        }
        if !rgba.iter().all(|value| (0.0..=1.0).contains(value)) {
            return Err("invalid external clear color".into());
        }
        if size.contains(&0) {
            return Ok(None);
        }
        let Some((frame, suboptimal)) = self.acquire_frame(size)? else {
            return Ok(None);
        };
        let format = frame.texture.format();
        let indexed = match draw {
            ExternalDraw::Clear => None,
            ExternalDraw::Triangle => {
                if self
                    .external_triangle
                    .as_ref()
                    .is_none_or(|(current, _)| *current != format)
                {
                    self.external_triangle =
                        Some((format, make_pipeline(&self.device, format, None, None)));
                }
                None
            }
            ExternalDraw::Indexed(_) | ExternalDraw::Retained { .. } => {
                let resources = self
                    .external_indexed
                    .get_or_insert_with(|| IndexedResources::new(&self.device, format));
                resources.prepare(&self.device, &self.queue, format, size, &draw)?
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("HOST PORT frame"),
            });
        if let Some(compute) = indexed.as_ref().and_then(|pass| pass.compute.as_ref()) {
            compute.encode(&mut encoder);
        }
        {
            let [r, g, b, a] = rgba.map(f64::from);
            let depth = indexed
                .as_ref()
                .and_then(|pass| pass.depth.as_ref())
                .map(|view| wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HOST PORT external pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: depth,
                ..Default::default()
            });
            if let Some(indexed) = indexed {
                indexed.encode(&mut pass);
            } else if matches!(draw, ExternalDraw::Triangle)
                && let Some((_, pipeline)) = &self.external_triangle
            {
                pass.set_pipeline(pipeline);
                pass.draw(0..3, 0..1);
            }
        }
        let submission = self.queue.submit([encoder.finish()]);
        before_present();
        self.queue.present(frame);
        if suboptimal {
            self.config = None;
        }
        Ok(Some(ExternalSubmission(submission)))
    }

    pub fn wait_external_gpu(&self, submission: ExternalSubmission) -> Result<(), Box<dyn Error>> {
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission.0),
            timeout: Some(Duration::from_secs(5)),
        })?;
        if self.device_lost.load(Ordering::Acquire) {
            return Err("wgpu device was lost".into());
        }
        Ok(())
    }
}

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

fn make_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    indexed_layout: Option<&wgpu::PipelineLayout>,
    state: Option<PipelineState>,
) -> wgpu::RenderPipeline {
    let layouts = [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<[f32; 5]>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<[f32; 6]>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![2 => Float32x2, 3 => Float32x4],
        }),
    ];
    let (label, source, buffers) = if indexed_layout.is_some() {
        (
            "HOST PORT indexed",
            include_str!("../shaders/external_frame/external_indexed.wgsl"),
            layouts.as_slice(),
        )
    } else {
        (
            "HOST PORT triangle",
            include_str!("../shaders/external_frame/external_frame.wgsl"),
            &[][..],
        )
    };
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: indexed_layout,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: state.map_or_else(wgpu::PrimitiveState::default, |state| {
            wgpu::PrimitiveState {
                front_face: if state.front_ccw {
                    wgpu::FrontFace::Ccw
                } else {
                    wgpu::FrontFace::Cw
                },
                cull_mode: match state.cull {
                    ExternalCull::None => None,
                    ExternalCull::Front => Some(wgpu::Face::Front),
                    ExternalCull::Back => Some(wgpu::Face::Back),
                },
                ..Default::default()
            }
        }),
        depth_stencil: state.map(|state| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(state.depth == ExternalDepth::LessWrite),
            depth_compare: Some(if state.depth == ExternalDepth::Disabled {
                wgpu::CompareFunction::Always
            } else {
                wgpu::CompareFunction::Less
            }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: state
                    .filter(|state| state.blend == ExternalBlend::Alpha)
                    .map(|_| wgpu::BlendState::ALPHA_BLENDING),
                write_mask: state.map_or(wgpu::ColorWrites::ALL, |state| {
                    wgpu::ColorWrites::from_bits_truncate(u32::from(state.color_mask))
                }),
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
