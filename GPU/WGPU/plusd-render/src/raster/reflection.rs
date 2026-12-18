use crate::local_light::LocalLightBuffer;

use super::CameraData;
use super::CameraUniform;
use super::depth::make_depth;

pub(super) struct ReflectionTarget {
    pub(super) color: wgpu::TextureView,
    pub(super) depth: wgpu::TextureView,
    pub(super) camera: CameraUniform,
}

impl ReflectionTarget {
    pub(super) fn new(
        device: &wgpu::Device,
        viewport: [u32; 2],
        format: wgpu::TextureFormat,
        camera_layout: &wgpu::BindGroupLayout,
        local_lighting: &LocalLightBuffer,
    ) -> Self {
        let [width, height] = viewport.map(|dim| dim.div_ceil(2));
        let color = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Planar reflection color"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let depth = make_depth(device, [width, height], false);
        let camera = CameraUniform::new(device, camera_layout, local_lighting);
        Self {
            color,
            depth,
            camera,
        }
    }
}

pub(super) fn reflected_camera(mut camera: CameraData, level: f32) -> CameraData {
    camera[0][1] = 2.0 * level - camera[0][1];
    camera[1][0] = -camera[1][0];
    camera[1][2] = -camera[1][2];
    camera[2][1] = -camera[2][1];
    camera[3][1] = -camera[3][1];
    camera[6][0] = level;
    camera[6][1] = 1.0;
    camera
}

#[cfg(test)]
mod tests {
    use super::reflected_camera;

    #[test]
    fn planar_camera_mirrors_height_and_keeps_a_right_handed_basis() {
        let mut original = [[0.0; 4]; 20];
        original[..10].copy_from_slice(&[
            [2.0, 11.0, 4.0, 1.77],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.0; 4],
            [0.0; 4],
            [0.0; 4],
            [0.20, 0.30, 0.40, 0.05],
            [20.0, 200.0, 0.90, 15.0],
            [1.0, 0.0, 0.0, 0.0],
        ]);
        original[19] = [-0.2, 0.9, 0.3, 0.0];
        let reflected = reflected_camera(original, 8.0);
        assert_eq!(reflected[0], [2.0, 5.0, 4.0, 1.77]);
        assert_eq!(reflected[1], [-1.0, 0.0, 0.0, 0.0]);
        assert_eq!(reflected[2], [0.0, -1.0, 0.0, 0.0]);
        assert_eq!(reflected[3], original[3]);
        assert_eq!(reflected[6], [8.0, 1.0, 0.0, 0.0]);
        assert_eq!(reflected[7..], original[7..]);
        assert_eq!(reflected[19], [-0.2, 0.9, 0.3, 0.0]);
    }
}
