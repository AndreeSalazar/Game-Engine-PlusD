//! Stable directional shadow cascade layout. Shared by allocation and recording.
use super::CameraData;
use ash::vk;

pub(super) const CASCADES: [(f32, u32); 3] = [(16.0, 2048), (64.0, 2048), (128.0, 1024)];

pub(super) fn extent(index: usize) -> vk::Extent2D {
    let size = CASCADES[index].1;
    vk::Extent2D {
        width: size,
        height: size,
    }
}

/// Snap the center in the light plane to a texel grid. Receiver offsets use
/// the same view-space Y inversion as the caster. Span is passed to GLSL,
/// avoiding a second independently maintained cascade-radius table.
pub(super) fn camera(
    eye: [f32; 4],
    sun: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    index: usize,
) -> (CameraData, [f32; 4]) {
    let (radius, size) = CASCADES[index];
    let texel = 2.0 * f64::from(radius) / f64::from(size);
    let correction = |axis: [f32; 3]| {
        let plane: f64 = axis
            .iter()
            .zip(eye)
            .map(|(&a, b)| f64::from(a) * f64::from(b))
            .sum();
        ((plane / texel).round() * texel - plane) as f32
    };
    let dx = correction(right);
    let dy = correction(up);
    let light_eye: [f32; 3] =
        std::array::from_fn(|i| eye[i] + sun[i] * 400.0 + right[i] * dx + up[i] * dy);
    (
        [
            [light_eye[0], light_eye[1], light_eye[2], 1.0],
            [right[0], right[1], right[2], radius],
            [up[0], up[1], up[2], -1.0],
            [-sun[0], -sun[1], -sun[2], 800.0],
        ],
        [dx, -dy, 2.0 * radius, 0.0],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_texel_translation_keeps_projection_and_receiver_agreeing() {
        let sun = [0., 0., 1.];
        let right = [1., 0., 0.];
        let up = [0., 1., 0.];
        let (first, initial) = camera([0., 0., 0., 1.], sun, right, up, 0);
        let (second, receiver) = camera([0.004, 0.003, 0., 1.], sun, right, up, 0);
        assert_eq!(first, second);
        assert_eq!(initial[2], 32.0);
        assert!((receiver[0] + 0.004).abs() < 1e-6 && (receiver[1] - 0.003).abs() < 1e-6);
        let world = [1.0, 2.0];
        let caster = [world[0] - second[0][0], -(world[1] - second[0][1])];
        let sampled = [
            world[0] - 0.004 - receiver[0],
            -(world[1] - 0.003) - receiver[1],
        ];
        assert!((caster[0] - sampled[0]).abs() < 1e-6 && (caster[1] - sampled[1]).abs() < 1e-6);
    }
}
