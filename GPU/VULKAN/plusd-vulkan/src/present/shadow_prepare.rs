//! CPU-only shadow work that can overlap the preceding GPU submission.
use super::{CameraData, Present, Terrain};
use crate::pipeline::PreparedRanges;

pub(super) fn basis(daylight: [u32; 5]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let sun = if daylight[0] == 0 {
        [-0.44, 0.29, -0.85]
    } else {
        let v = daylight[0].to_le_bytes();
        [0, 1, 2].map(|i| f32::from(v[i]) / 127.5 - 1.0)
    };
    let normalize = |v: [f32; 3]| {
        let len = v[0].hypot(v[1]).hypot(v[2]);
        v.map(|x| x / len)
    };
    let sun = normalize(sun);
    let right = if sun[0].hypot(sun[2]) > 0.001 {
        normalize([sun[2], 0.0, -sun[0]])
    } else {
        [1.0, 0.0, 0.0]
    };
    let up = [
        sun[1] * right[2] - sun[2] * right[1],
        sun[2] * right[0] - sun[0] * right[2],
        sun[0] * right[1] - sun[1] * right[0],
    ];
    (sun, right, up)
}
pub(super) fn cascades(
    t: &Terrain,
    cam: CameraData,
    sun: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
) -> [(CameraData, [f32; 4]); 3] {
    let span = super::shadow::configured_span();
    std::array::from_fn(|i| {
        let forward = if t.world_light.as_ref().is_some_and(|l| !l.authored) {
            cam[3]
        } else {
            [0.; 4]
        };
        super::shadow::camera(cam[0], sun, right, up, i, forward, span)
    })
}
pub(super) struct PreparedShadow {
    camera: CameraData,
    daylight: [u32; 5],
    pub(super) basis: ([f32; 3], [f32; 3], [f32; 3]),
    pub(super) cascades: [(CameraData, [f32; 4]); 3],
    pub(super) ranges: [Option<PreparedRanges>; 3],
    pub(super) spot: Option<PreparedRanges>,
}
impl PreparedShadow {
    pub(super) fn matches(&self, cam: &CameraData, daylight: [u32; 5]) -> bool {
        self.daylight == daylight
            && self.camera.map(|row| row.map(f32::to_bits)) == cam.map(|row| row.map(f32::to_bits))
    }
    pub(super) fn pass(&self, index: usize) -> Option<&PreparedRanges> {
        if index < 3 {
            self.ranges[index].as_ref()
        } else if index == 3 {
            self.spot.as_ref()
        } else {
            None
        }
    }
}
impl<W> Present<W> {
    pub(super) fn prepare_shadows(&self, camera: Option<CameraData>) -> Option<PreparedShadow> {
        let (Some(t), Some(cam)) = (self.terrain.as_ref(), camera) else {
            return None;
        };
        // Avoid speculative range work for cache/split modes; legacy path stays intact.
        if t.frame.shadow_reuse || t.frame.static_depth.is_some() {
            return None;
        }
        let basis = basis(self.daylight);
        let cascades = cascades(t, cam, basis.0, basis.1, basis.2);
        let ranges = std::array::from_fn(|i| {
            t.shadow_pipeline
                .prepare_shadow_ranges(&t.mesh, &t.layers, &cascades[i].0)
        });
        let spot = t.local_shadow.as_ref().and_then(|s| {
            t.shadow_pipeline
                .prepare_shadow_ranges(&t.mesh, &t.layers, &s.camera)
        });
        Some(PreparedShadow {
            camera: cam,
            daylight: self.daylight,
            basis,
            cascades,
            ranges,
            spot,
        })
    }
}
