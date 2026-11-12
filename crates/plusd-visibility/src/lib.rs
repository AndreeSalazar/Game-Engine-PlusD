//! Conservative bounds tests in world coordinates.
#![no_std]

pub struct Frustum {
    eye: [f32; 3],
    planes: [([f32; 3], f32); 6],
}

impl Frustum {
    /// The camera basis uses right, up, and forward, in that order.
    pub fn perspective(
        [eye, right, up, forward]: [[f32; 3]; 4],
        aspect: f32,
        [focal, near, far]: [f32; 3],
    ) -> Self {
        let x = aspect / focal;
        let y = 1.0 / focal;
        let side = |axis: [f32; 3], scale| core::array::from_fn(|i| forward[i] * scale + axis[i]);
        Self {
            eye,
            planes: [
                (side(right, x), 0.0),
                (side(right.map(|value| -value), x), 0.0),
                (side(up, y), 0.0),
                (side(up.map(|value| -value), y), 0.0),
                (forward, -near),
                (forward.map(|value| -value), far),
            ],
        }
    }

    /// Keeps boxes crossing a plane, including the camera and the clip boundaries.
    pub fn intersects(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        self.planes.iter().all(|&(normal, offset)| {
            let furthest = core::array::from_fn(|axis| {
                let edge = if normal[axis] >= 0.0 {
                    max[axis]
                } else {
                    min[axis]
                };
                (edge - self.eye[axis]) * normal[axis]
            });
            let [x, y, z] = furthest;
            // Allow rounding differences at clip boundaries between the CPU and WGSL.
            x + y + z + offset >= -0.001 * (1.0 + x.abs() + y.abs() + z.abs() + offset.abs())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_boxes_outside_each_plane_and_keeps_crossing_boxes() {
        let camera = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        let frustum = Frustum::perspective(camera, 2.0, [1.0, 0.1, 40.0]);
        for position in [
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -42.0],
            [22.0, 0.0, -10.0],
            [-22.0, 0.0, -10.0],
            [0.0, 12.0, -10.0],
            [0.0, -12.0, -10.0],
        ] {
            assert!(!frustum.intersects(position.map(|v| v - 0.25), position.map(|v| v + 0.25)));
        }
        assert!(frustum.intersects([19.0, -1.0, -11.0], [21.0, 1.0, -9.0]));
        assert!(frustum.intersects([-1.0; 3], [1.0; 3]));
        assert!(frustum.intersects([0.0, 0.0, -0.1], [0.0, 0.0, -0.1]));
        assert!(frustum.intersects([0.0, 0.0, -40.0], [0.0, 0.0, -40.0]));
    }

    #[test]
    fn follows_camera_translation_rotation_and_aspect() {
        let camera = [
            [10.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
        ];
        let point = [20.0, 0.0, 8.0];
        assert!(Frustum::perspective(camera, 1.0, [1.0, 0.1, 40.0]).intersects(point, point));
        assert!(!Frustum::perspective(camera, 0.5, [1.0, 0.1, 40.0]).intersects(point, point));
    }
}
