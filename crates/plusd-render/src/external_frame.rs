use alloc::boxed::Box;
use core::{error::Error, sync::atomic::Ordering};

use crate::Renderer;

impl<T: Clone + Into<wgpu::SurfaceTarget<'static>>> Renderer<T> {
    /// Draws a validated external clear and optional diagnostic triangle into the swapchain.
    pub fn present_external_frame(
        &mut self,
        size: [u32; 2],
        rgba: [f32; 4],
        triangle: bool,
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
        if triangle
            && self
                .external_triangle
                .as_ref()
                .is_none_or(|(current, _)| *current != format)
        {
            self.external_triangle = Some((format, triangle_pipeline(&self.device, format)));
        }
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
            if triangle && let Some((_, pipeline)) = &self.external_triangle {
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

fn triangle_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("HOST PORT triangle"),
        source: wgpu::ShaderSource::Wgsl(include_str!("external_frame.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("HOST PORT triangle"),
        layout: None,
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
