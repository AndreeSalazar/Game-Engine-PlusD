use crate::{TerrainMesh, WORLD_SIZE, generate_from, height, sample_ground};

/// A level building site with a smooth transition back to the procedural valley.
#[derive(Clone, Copy)]
pub struct Terrace {
    seed: u32,
    min: [i32; 2],
    max: [i32; 2],
    feather: u32,
    level: f32,
}

impl Terrace {
    pub fn new(seed: u32, min: [i32; 2], max: [i32; 2], feather: u32) -> Option<Self> {
        let bound = WORLD_SIZE as i32 / 2;
        if !(1..=64).contains(&feather)
            || (0..2).any(|axis| {
                min[axis] >= max[axis]
                    || min[axis] < -bound + feather as i32
                    || max[axis] > bound - feather as i32
            })
        {
            return None;
        }
        let center = core::array::from_fn::<_, 2, _>(|i| (min[i] + max[i]) as f32 * 0.5);
        let level = sample_ground(|x, z| height(seed, x, z), center[0], center[1])?;
        Some(Self {
            seed,
            min,
            max,
            feather,
            level,
        })
    }

    pub fn ground_at(self, x: f32, z: f32) -> Option<f32> {
        sample_ground(|x, z| self.height(x, z), x, z)
    }

    pub fn generate(self) -> TerrainMesh {
        generate_from(|x, z| self.height(x, z))
    }

    fn height(self, x: f32, z: f32) -> f32 {
        let outside = |i: usize, coordinate: f32| {
            (self.min[i] as f32 - coordinate)
                .max(coordinate - self.max[i] as f32)
                .max(0.0)
        };
        let dx = outside(0, x);
        let dz = outside(1, z);
        let distance_squared = dx * dx + dz * dz;
        if distance_squared == 0.0 {
            return self.level;
        }
        let base = height(self.seed, x, z);
        if distance_squared >= (self.feather * self.feather) as f32 {
            return base;
        }
        let t = libm::sqrtf(distance_squared) / self.feather as f32;
        self.level + (base - self.level) * (t * t * (3.0 - 2.0 * t))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Terrace, ground_at};

    #[test]
    fn terrace_matches_mesh_and_preserves_the_far_valley() {
        let seed = 8941;
        let site = Terrace::new(seed, [-32, -45], [32, 37], 24).unwrap();
        let level = site.ground_at(0.0, 0.0).unwrap();
        for [x, z] in [[-30.5, -42.75], [25.8, 34.5]] {
            assert!((site.ground_at(x, z).unwrap() - level).abs() < 1e-5);
        }
        let outside = [80.375, -21.25];
        assert_eq!(
            site.ground_at(outside[0], outside[1]),
            ground_at(seed, outside[0], outside[1])
        );
        let mesh = site.generate();
        for &[x, y, z, _, _, _] in mesh.vertices.iter().filter(|v| v[2] == 0.0) {
            assert_eq!(site.ground_at(x, z), Some(y));
        }
        assert!(Terrace::new(seed, [-250, -16], [16, 16], 24).is_none());
    }
}
