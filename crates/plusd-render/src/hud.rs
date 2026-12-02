use crate::material::{self, TextureData};
use alloc::borrow::Cow;

#[derive(Default)]
pub(crate) struct Hud {
    vertices: Option<wgpu::Buffer>,
    count: u32,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    atlas: Option<(wgpu::BindGroupLayout, wgpu::BindGroup)>,
}

impl Hud {
    pub(crate) fn visible(&self) -> bool {
        self.vertices.is_some() && self.count != 0
    }

    pub(crate) fn set_atlas(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &TextureData<'_>,
    ) -> Result<(), &'static str> {
        let layout = material::layout(device);
        let binding = material::upload(device, queue, &layout, data)?;
        self.atlas = Some((layout, binding));
        self.pipeline = None;
        Ok(())
    }

    pub(crate) fn set_rects(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rects: &[[[f32; 4]; 3]],
    ) -> Result<(), &'static str> {
        const LIMIT: usize = 2048;
        if rects.len() > LIMIT || rects.iter().flatten().flatten().any(|v| !v.is_finite()) {
            return Err("invalid HUD rectangles");
        }
        self.count = rects.len() as u32;
        if rects.is_empty() {
            return Ok(());
        }
        let buffer = self.vertices.get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("HUD rectangles"),
                size: core::mem::size_of::<[[[f32; 4]; 3]; LIMIT]>() as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(rects));
        Ok(())
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::Texture,
    ) {
        let Some(buffer) = self.vertices.as_ref().filter(|_| self.count != 0) else {
            return;
        };
        let format = frame.format();
        let (layout, binding) = self.atlas.get_or_insert_with(|| {
            let layout = material::layout(device);
            let binding = material::upload(device, queue, &layout, &material::WHITE)
                .expect("the white HUD pixel fits every device");
            (layout, binding)
        });
        if self
            .pipeline
            .as_ref()
            .is_none_or(|(cached, _)| *cached != format)
        {
            self.pipeline = Some((format, pipeline(device, format, layout)));
        }
        let Some((_, pipeline)) = &self.pipeline else {
            return;
        };
        let view = frame.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Game HUD"),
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
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &*binding, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, 0..self.count);
    }
}

fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    atlas: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("HUD shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/ui/hud.wgsl"))),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("HUD layout"),
        bind_group_layouts: &[Some(atlas)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("HUD pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 48,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
            })],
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
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
