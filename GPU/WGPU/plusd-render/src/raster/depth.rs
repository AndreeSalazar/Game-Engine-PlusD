use crate::local_light::LocalLightBuffer;
use crate::water::Water;

use super::DEPTH_FORMAT;
use super::reflection::ReflectionTarget;

pub(super) struct DepthTarget {
    pub(super) size: [u32; 2],
    pub(super) view: wgpu::TextureView,
    pub(super) water_binding: Option<wgpu::BindGroup>,
    pub(super) reflection: Option<ReflectionTarget>,
}

impl DepthTarget {
    pub(super) fn new(
        device: &wgpu::Device,
        size: [u32; 2],
        color_format: wgpu::TextureFormat,
        water: Option<&Water>,
        camera_layout: &wgpu::BindGroupLayout,
        local_lighting: &LocalLightBuffer,
    ) -> Self {
        let view = make_depth(device, size, true);
        let reflection = water.and_then(Water::reflection_level).map(|_| {
            ReflectionTarget::new(device, size, color_format, camera_layout, local_lighting)
        });
        let water_binding = water.map(|water| {
            water.bind_depth(
                device,
                &view,
                reflection.as_ref().map(|target| &target.color),
            )
        });
        Self {
            size,
            view,
            water_binding,
            reflection,
        }
    }
}

pub(super) fn make_depth(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    sampled: bool,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if sampled {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Viewport depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
