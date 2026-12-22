//! Perspective shadow for one explicitly selected, directed local light.
use super::CameraData;
use crate::{
    Error,
    memory::{DEPTH_FORMAT, FrameImage, MemoryInfo},
};
use ash::vk;

pub(super) const EXTENT: vk::Extent2D = vk::Extent2D {
    width: 1024,
    height: 1024,
};

/// The application chooses the light slot and direction. Outside the square
/// perspective coverage the original local-light visibility proxy is retained.
#[derive(Clone, Copy, Debug)]
pub struct LocalSpotShadow {
    pub light_index: usize,
    pub direction: [f32; 3],
    pub half_angle_degrees: f32,
}

pub(super) struct Target {
    pub(super) image: FrameImage,
    pub(super) camera: CameraData,
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let len = v[0].hypot(v[1]).hypot(v[2]);
    v.map(|x| x / len)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Return exactly the same transform to the caster and GLSL receiver.
/// The light index is encoded as index + 1; zero disables the receiver.
pub(super) fn projection(
    settings: LocalSpotShadow,
    lights: &[[[f32; 4]; 2]],
) -> Result<(CameraData, [[f32; 4]; 2]), Error> {
    let [volume, _] = *lights
        .get(settings.light_index)
        .ok_or(Error::Unsupported("local shadow light slot"))?;
    let d = settings.direction;
    let len = d[0].hypot(d[1]).hypot(d[2]);
    if !len.is_finite()
        || len < 1.0e-5
        || !(15.0..=75.0).contains(&settings.half_angle_degrees)
        || !volume.iter().all(|v| v.is_finite())
        || !(0.15..=64.0).contains(&volume[3])
    {
        return Err(Error::Unsupported("local shadow projection"));
    }
    let forward = norm(d);
    let reference = if forward[1].abs() > 0.95 {
        [0., 0., 1.]
    } else {
        [0., 1., 0.]
    };
    let right = norm(cross(reference, forward));
    let up = cross(forward, right);
    let focal = 1.0 / settings.half_angle_degrees.to_radians().tan();
    let camera = [
        [volume[0], volume[1], volume[2], 1.0],
        [right[0], right[1], right[2], focal],
        [up[0], up[1], up[2], 0.025],
        [forward[0], forward[1], forward[2], volume[3]],
    ];
    // Keep the portable 16 KiB scene uniform limit. The origin is already in
    // pointLights, so store only the normalized forward and projection scalars.
    let packet = [
        [
            forward[0],
            forward[1],
            forward[2],
            settings.light_index as f32 + 1.0,
        ],
        [focal, camera[2][3], camera[3][3], 0.0],
    ];
    Ok((camera, packet))
}

impl Target {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        camera: CameraData,
    ) -> Result<Self, Error> {
        Ok(Self {
            image: FrameImage::new(device, memory, EXTENT, DEPTH_FORMAT)?,
            camera,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a.into_iter().zip(b).map(|(a, b)| a * b).sum()
    }

    #[test]
    fn projection_packet_matches_caster_and_center() {
        let lights = [[[2., 3., 4., 8.], [1., 1., 1., 100.]]];
        let (camera, packet) = projection(
            LocalSpotShadow {
                light_index: 0,
                direction: [0., -1., 0.],
                half_angle_degrees: 60.,
            },
            &lights,
        )
        .unwrap();
        assert_eq!(&camera[3][..3], &packet[0][..3]);
        assert_eq!(packet[0][3], 1.0);
        assert_eq!(packet[1], [camera[1][3], camera[2][3], camera[3][3], 0.0]);
        let vec: [f32; 3] = [0., -2., 0.];
        let axis = |i: usize| [camera[i][0], camera[i][1], camera[i][2]];
        assert!(dot(vec, axis(1)).abs() < 1e-6);
        assert!(dot(vec, axis(2)).abs() < 1e-6);
        assert_eq!(dot(vec, axis(3)), 2.);
        assert!(dot(axis(1), axis(2)).abs() < 1e-6);
        for i in 1..4 {
            assert!((dot(axis(i), axis(i)) - 1.).abs() < 1e-6);
        }
        let near = camera[2][3];
        let far = camera[3][3];
        let depth = |z| (z - near) * far / ((far - near) * z);
        assert!(depth(near).abs() < 1e-6 && (depth(far) - 1.).abs() < 1e-6);
    }

    #[test]
    fn invalid_light_direction_or_angle_rejected() {
        let lights = [[[0., 0., 0., 8.], [1., 1., 1., 100.]]];
        for (index, direction, angle) in [
            (1, [0., -1., 0.], 60.),
            (0, [0.; 3], 60.),
            (0, [0., -1., 0.], 90.),
        ] {
            assert!(
                projection(
                    LocalSpotShadow {
                        light_index: index,
                        direction,
                        half_angle_degrees: angle
                    },
                    &lights
                )
                .is_err()
            );
        }
    }
}
