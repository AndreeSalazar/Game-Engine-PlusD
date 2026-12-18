//! AABB queries and conservative swept translation along one axis.
pub const CONTACT_EPSILON: f32 = 0.0004;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    pub fn from_center(center: [f32; 3], half: [f32; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| center[i] - half[i]),
            max: std::array::from_fn(|i| center[i] + half[i]),
        }
    }

    pub fn center(self) -> [f32; 3] {
        std::array::from_fn(|i| (self.min[i] + self.max[i]) * 0.5)
    }

    pub fn volume(self) -> f32 {
        (0..3)
            .map(|i| (self.max[i] - self.min[i]).max(0.0))
            .product()
    }

    pub fn translated(self, offset: [f32; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i] + offset[i]),
            max: std::array::from_fn(|i| self.max[i] + offset[i]),
        }
    }

    pub fn overlaps(self, b: Self) -> bool {
        (0..3).all(|i| self.overlap_on(b, i))
    }

    pub fn overlap_on(self, b: Self, i: usize) -> bool {
        self.max[i] > b.min[i] + CONTACT_EPSILON && self.min[i] < b.max[i] - CONTACT_EPSILON
    }

    pub fn distance_sq(self, p: [f32; 3]) -> f32 {
        (0..3)
            .map(|i| (p[i] - p[i].clamp(self.min[i], self.max[i])).powi(2))
            .sum()
    }
}

pub fn sweep_axis(
    bounds: Bounds,
    axis: usize,
    desired: f32,
    colliders: impl IntoIterator<Item = Bounds>,
) -> f32 {
    if axis >= 3 || !desired.is_finite() {
        return 0.0;
    }
    let mut shift = desired;
    for b in colliders {
        if (0..3)
            .filter(|&i| i != axis)
            .all(|i| bounds.overlap_on(b, i))
        {
            if shift > 0.0 && bounds.max[axis] <= b.min[axis] + CONTACT_EPSILON {
                shift = shift.min((b.min[axis] - bounds.max[axis]).max(0.0));
            } else if shift < 0.0 && bounds.min[axis] >= b.max[axis] - CONTACT_EPSILON {
                shift = shift.max((b.max[axis] - bounds.min[axis]).min(0.0));
            }
        }
    }
    shift
}

pub fn terrain_support(b: Bounds, ground: &impl Fn([f32; 2]) -> Option<f32>) -> f32 {
    let [x, _, z] = b.center();
    [
        [x, z],
        [b.min[0], b.min[2]],
        [b.max[0], b.min[2]],
        [b.min[0], b.max[2]],
        [b.max[0], b.max[2]],
    ]
    .into_iter()
    .filter_map(ground)
    .filter(|y| y.is_finite())
    .fold(f32::NEG_INFINITY, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swept_contact_stops_a_fast_body_at_a_thin_wall() {
        let a = Bounds::from_center([0.0; 3], [0.5; 3]);
        let wall = Bounds {
            min: [1.25, -2.0, -2.0],
            max: [1.26, 2.0, 2.0],
        };
        assert_eq!(sweep_axis(a, 0, 8.0, [wall]), 0.75);
        assert_eq!(sweep_axis(a, 1, 8.0, [wall]), 8.0);
    }
}
