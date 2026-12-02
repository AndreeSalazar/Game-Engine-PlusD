use alloc::borrow::Cow;

#[derive(Clone, Copy)]
pub enum Reticle {
    Idle,
    Ready,
}

#[derive(Default)]
pub(crate) struct Overlay {
    pub(crate) style: Option<Reticle>,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
}

impl Overlay {
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
    ) {
        let Some(style) = self.style else {
            return;
        };
        let format = frame.format();
        if self
            .pipeline
            .as_ref()
            .is_none_or(|(cached, _)| *cached != format)
        {
            self.pipeline = Some((format, pipeline(device, format)));
        }
        let Some((_, pipeline)) = &self.pipeline else {
            return;
        };

        let view = frame.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Reticle overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let extent = frame.width().min(frame.height()).min(18);
        pass.set_viewport(
            (frame.width() - extent) as f32 * 0.5,
            (frame.height() - extent) as f32 * 0.5,
            extent as f32,
            extent as f32,
            0.0,
            1.0,
        );
        let variant = u32::from(matches!(style, Reticle::Ready));
        pass.set_pipeline(pipeline);
        pass.draw(0..3, variant..variant + 1);
    }
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Reticle shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/ui/reticle.wgsl"))),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Reticle pipeline"),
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
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
