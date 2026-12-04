use alloc::boxed::Box;
use core::{error::Error, sync::atomic::Ordering};

use crate::{Renderer, TextureData};

mod indexed;
pub(super) use indexed::IndexedResources;

pub enum ExternalDraw<'a> {
    Clear,
    Triangle,
    Indexed(ExternalMesh<'a>),
    Retained {
        changes: &'a [ExternalUpdate<'a>],
        draw: Option<RetainedDraw>,
    },
}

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
    DropMesh(u32),
    DropTexture(u32),
}

#[derive(Clone, Copy)]
pub struct RetainedDraw {
    pub mesh: u32,
    pub texture: u32,
    pub offset: [f32; 2],
}

impl<T: Clone + Into<wgpu::SurfaceTarget<'static>>> Renderer<T> {
    /// Draws a clear and an optional external pass into the swapchain.
    pub fn present_external_frame(
        &mut self,
        size: [u32; 2],
        rgba: [f32; 4],
        draw: ExternalDraw<'_>,
        before_present: impl FnOnce(),
    ) -> Result<bool, Box<dyn Error>> {
        if self.device_lost.load(Ordering::Acquire) {
            return Err("wgpu device was lost".into());
        }
        if !rgba.iter().all(|value| (0.0..=1.0).contains(value)) {
            return Err("invalid external clear color".into());
        }
        if size.contains(&0) {
            return Ok(false);
        }
        let Some((frame, suboptimal)) = self.acquire_frame(size)? else {
            return Ok(false);
        };
        let format = frame.texture.format();
        let indexed = match draw {
            ExternalDraw::Clear => None,
            ExternalDraw::Triangle => {
                prepare_pipeline(&mut self.external_triangle, &self.device, format, None);
                None
            }
            ExternalDraw::Indexed(_) | ExternalDraw::Retained { .. } => {
                let resources = self
                    .external_indexed
                    .get_or_insert_with(|| IndexedResources::new(&self.device, format));
                resources.prepare(&self.device, &self.queue, format, &draw)?
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("HOST PORT frame"),
            });
        {
            let [r, g, b, a] = rgba.map(f64::from);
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
        self.queue.submit([encoder.finish()]);
        before_present();
        self.queue.present(frame);
        if suboptimal {
            self.config = None;
        }
        Ok(true)
    }
}

fn prepare_pipeline(
    slot: &mut Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    indexed_layout: Option<&wgpu::PipelineLayout>,
) {
    if slot.as_ref().is_none_or(|(current, _)| *current != format) {
        *slot = Some((format, make_pipeline(device, format, indexed_layout)));
    }
}

fn make_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    indexed_layout: Option<&wgpu::PipelineLayout>,
) -> wgpu::RenderPipeline {
    let layouts = [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<[f32; 5]>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<[f32; 2]>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![2 => Float32x2],
        }),
    ];
    let (label, source, buffers) = if indexed_layout.is_some() {
        (
            "HOST PORT indexed",
            include_str!("external_indexed.wgsl"),
            layouts.as_slice(),
        )
    } else {
        (
            "HOST PORT triangle",
            include_str!("external_frame.wgsl"),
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
