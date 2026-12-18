#[derive(Clone, Copy, Debug)]
pub(crate) struct TemporalCamera {
    pub(crate) basis: [[f32; 3]; 4],
    pub(crate) projection: [f32; 3],
}

pub(crate) fn jitter(frame: u64, [width, height]: [u32; 2]) -> [f32; 2] {
    if width == 0 || height == 0 {
        return [0.0; 2];
    }
    let sample = frame % 8 + 1;
    [
        (halton(sample, 2) - 0.5) * 2.0 / width as f32,
        -(halton(sample, 3) - 0.5) * 2.0 / height as f32,
    ]
}

pub(crate) fn camera_cut(previous: TemporalCamera, current: TemporalCamera) -> bool {
    let displacement =
        core::array::from_fn::<_, 3, _>(|axis| current.basis[0][axis] - previous.basis[0][axis]);
    let distance_squared = displacement.iter().map(|value| value * value).sum::<f32>();
    let forward_dot = (0..3)
        .map(|axis| previous.basis[3][axis] * current.basis[3][axis])
        .sum::<f32>();
    distance_squared > 100.0
        || forward_dot < 0.5
        || previous
            .projection
            .iter()
            .zip(current.projection)
            .any(|(old, new)| (old - new).abs() > 1.0e-4)
}

fn halton(mut index: u64, base: u64) -> f32 {
    let mut fraction = 1.0;
    let mut value = 0.0;
    while index > 0 {
        fraction /= base as f32;
        value += fraction * (index % base) as f32;
        index /= base;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::{TemporalCamera, camera_cut, jitter};

    fn camera(eye: [f32; 3], forward: [f32; 3]) -> TemporalCamera {
        TemporalCamera {
            basis: [eye, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], forward],
            projection: [1.73, 0.1, 750.0],
        }
    }

    #[test]
    fn jitter_is_pixel_bounded_and_repeats_after_eight_samples() {
        let samples: [[f32; 2]; 8] =
            core::array::from_fn(|index| jitter(index as u64, [1920, 1080]));
        assert!(
            samples.iter().all(|sample| {
                sample[0].abs() <= 1.0 / 1920.0 && sample[1].abs() <= 1.0 / 1080.0
            })
        );
        assert_eq!(jitter(0, [1920, 1080]), jitter(8, [1920, 1080]));
        assert_ne!(samples[0], samples[1]);
    }

    #[test]
    fn camera_cut_rejects_teleports_rotation_and_projection_changes() {
        let base = camera([0.0; 3], [0.0, 0.0, -1.0]);
        assert!(!camera_cut(base, camera([1.0, 0.0, 0.0], [0.0, 0.0, -1.0])));
        assert!(camera_cut(base, camera([11.0, 0.0, 0.0], [0.0, 0.0, -1.0])));
        assert!(camera_cut(base, camera([0.0; 3], [0.0, 0.0, 1.0])));
        let mut changed_projection = base;
        changed_projection.projection[0] = 1.5;
        assert!(camera_cut(base, changed_projection));
    }
}
