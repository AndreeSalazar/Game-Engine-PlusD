use wgpu::util::DeviceExt;

#[derive(Clone, Copy)]
pub struct ExternalCompute {
    pub texture: u32,
    pub even: [f32; 4],
    pub odd: [f32; 4],
}

pub(super) struct StorageTarget {
    pub view: wgpu::TextureView,
    size: [u32; 2],
}

impl StorageTarget {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Result<Self, &'static str> {
        let limit = device.limits().max_texture_dimension_2d.min(512);
        if !size.iter().all(|n| (1..=limit).contains(n)) {
            return Err("invalid HOST PORT storage texture dimensions");
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HOST PORT writable texture"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Ok(Self {
            view: texture.create_view(&Default::default()),
            size,
        })
    }
}

pub(super) fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("HOST PORT texture fill"),
        source: wgpu::ShaderSource::Wgsl(include_str!("compute.wgsl").into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("HOST PORT texture fill"),
        layout: None,
        module: &module,
        entry_point: Some("fill"),
        compilation_options: Default::default(),
        cache: None,
    })
}

pub(super) struct ComputeWork {
    pipeline: wgpu::ComputePipeline,
    bindings: wgpu::BindGroup,
    groups: [u32; 2],
}

impl ComputeWork {
    pub fn prepare(
        device: &wgpu::Device,
        pipeline: &wgpu::ComputePipeline,
        target: &StorageTarget,
        fill: ExternalCompute,
    ) -> Self {
        let constants = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("HOST PORT fill parameters"),
            contents: bytemuck::bytes_of(&[fill.even, fill.odd]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HOST PORT fill bindings"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&target.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: constants.as_entire_binding(),
                },
            ],
        });
        Self {
            pipeline: pipeline.clone(),
            bindings,
            groups: target.size.map(|n| n.div_ceil(8)),
        }
    }

    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("HOST PORT fill texture"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.dispatch_workgroups(self.groups[0], self.groups[1], 1);
    }
}
