use alloc::boxed::Box;
use core::{error::Error, sync::atomic::Ordering};

use crate::{Renderer, TextureData, material};
use wgpu::util::DeviceExt;

pub enum ExternalDraw<'a> {
    Clear,
    Triangle,
    Indexed(ExternalMesh<'a>),
}

pub struct ExternalMesh<'a> {
    pub vertices: &'a [[f32; 5]],
    pub indices: &'a [u16],
    pub texture: TextureData<'a>,
}

const ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];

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
        let indexed = match &draw {
            ExternalDraw::Clear => None,
            ExternalDraw::Triangle => {
                prepare_pipeline(&mut self.external_triangle, &self.device, format, false);
                None
            }
            ExternalDraw::Indexed(mesh) => {
                let pipeline =
                    prepare_pipeline(&mut self.external_indexed, &self.device, format, true);
                Some(IndexedDraw::upload(
                    &self.device,
                    &self.queue,
                    pipeline,
                    mesh,
                )?)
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
                label: Some("HOST PORT diagnostic pass"),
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
            if let Some(indexed) = &indexed {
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

fn prepare_pipeline<'a>(
    slot: &'a mut Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    indexed: bool,
) -> &'a wgpu::RenderPipeline {
    if slot.as_ref().is_some_and(|(current, _)| *current != format) {
        *slot = None;
    }
    &slot
        .get_or_insert_with(|| (format, make_pipeline(device, format, indexed)))
        .1
}

fn make_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    indexed: bool,
) -> wgpu::RenderPipeline {
    let layouts = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<[f32; 5]>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    })];
    let (label, source, buffers) = if indexed {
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
        layout: None,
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

struct IndexedDraw<'a> {
    pipeline: &'a wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    texture: wgpu::BindGroup,
    count: u32,
}

impl<'a> IndexedDraw<'a> {
    fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &'a wgpu::RenderPipeline,
        mesh: &ExternalMesh<'_>,
    ) -> Result<Self, &'static str> {
        if mesh.vertices.len() < 3
            || mesh.vertices.len() > u16::MAX as usize + 1
            || !(3..=u16::MAX as usize).contains(&mesh.indices.len())
            || !mesh.indices.len().is_multiple_of(3)
            || mesh
                .indices
                .iter()
                .any(|&index| usize::from(index) >= mesh.vertices.len())
            || !mesh
                .vertices
                .iter()
                .flatten()
                .all(|value| value.is_finite())
        {
            return Err("invalid external mesh");
        }
        let color = material::upload_texture(device, queue, &mesh.texture, true, false)?;
        let texture = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HOST PORT texture"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&color.sampler),
                },
            ],
        });
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("HOST PORT vertices"),
            contents: bytemuck::cast_slice(mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("HOST PORT indices"),
            contents: bytemuck::cast_slice(mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Ok(Self {
            pipeline,
            vertices,
            indices,
            texture,
            count: mesh.indices.len() as u32,
        })
    }

    fn encode(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(self.pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_bind_group(0, &self.texture, &[]);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }
}
