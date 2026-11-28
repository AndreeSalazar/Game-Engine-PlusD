use crate::{
    PageCoord, TerrainMesh, TerrainPage, WORLD_SIZE, generate_from, generate_page_from, height,
    infinite_height, page_ground_from, sample_ground,
};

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

    pub fn atlas_page(self, coord: PageCoord) -> Result<TerrainPage, &'static str> {
        generate_page_from(coord, |x, z| self.atlas_height(x, z))
    }

    pub fn atlas_ground_at(self, x: f64, z: f64) -> Option<f32> {
        page_ground_from(|x, z| self.atlas_height(x, z), x, z)
    }

    fn atlas_height(self, x: i64, z: i64) -> f32 {
        let extent = x.unsigned_abs().max(z.unsigned_abs());
        if extent >= 224 {
            return infinite_height(self.seed, x, z);
        }
        let authored = self.height(x as f32, z as f32);
        if extent <= 128 {
            return authored;
        }
        let t = (extent - 128) as f32 / 96.0;
        authored + (infinite_height(self.seed, x, z) - authored) * t * t * (3.0 - 2.0 * t)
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
    use crate::{PageCoord, Terrace, ground_at};

    #[test]
    fn atlas_keeps_the_terrace_and_shares_normals_across_the_blend() {
        let site = Terrace::new(8941, [-27, -39], [27, 33], 18).unwrap();
        assert!(
            (site.atlas_ground_at(-10.2, 2.6).unwrap() - site.ground_at(-10.2, 2.6).unwrap()).abs()
                < 1e-5
        );
        let left = site.atlas_page(PageCoord::new(5, 0)).unwrap();
        let right = site.atlas_page(PageCoord::new(6, 0)).unwrap();
        for (a, b) in left
            .vertices
            .as_chunks::<33>()
            .0
            .iter()
            .zip(right.vertices.as_chunks::<33>().0)
        {
            assert_eq!(&a[32][1..], &b[0][1..]);
        }
        assert_eq!(
            site.atlas_ground_at(1024.3, -16.8),
            crate::page_ground_at(8941, 1024.3, -16.8)
        );
    }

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
