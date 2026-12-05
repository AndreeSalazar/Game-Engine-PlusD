use super::Coast;

const CELL: f32 = 0.50;

pub(super) fn valid(patches: &[[f32; 4]]) -> bool {
    patches.len() <= 4
        && patches.iter().all(|[x, z, xx, zz]| {
            [x, z, xx, zz].into_iter().all(|v| v.is_finite())
                && (0.5..=64.0).contains(&(xx - x))
                && (0.5..=64.0).contains(&(zz - z))
        })
        && patches
            .iter()
            .map(|[x, z, xx, zz]| (xx - x) * (zz - z))
            .sum::<f32>()
            <= 2048.0
}

pub(super) fn mesh(coast: &Coast) -> (Vec<[f32; 10]>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let [wx, wz, wxx, wzz, water] = coast.water;
    for (patch, &[min_x, min_z, max_x, max_z]) in coast.grass_patches.iter().enumerate() {
        let cols = ((max_x - min_x) / CELL).ceil() as u32;
        let rows = ((max_z - min_z) / CELL).ceil() as u32;
        for row in 0..rows {
            for col in 0..cols {
                let mut random = Scatter((patch as u32 + 1) * 65537 + row * 257 + col + 17);
                let x = min_x + ((col as f32 + random.next()) / cols as f32) * (max_x - min_x);
                let z = min_z + ((row as f32 + random.next()) / rows as f32) * (max_z - min_z);
                let y = coast.ground([x, z]);
                let inside_water = (wx..=wxx).contains(&x) && (wz..=wzz).contains(&z);
                let paving = coast.decks.iter().any(|[x0, z0, x1, z1, _]| {
                    (x0 - 0.18..=x1 + 0.18).contains(&x) && (z0 - 0.18..=z1 + 0.18).contains(&z)
                });
                if x.abs() > coast.half_extent(0) - 0.18
                    || z.abs() > coast.half_extent(1) - 0.18
                    || (inside_water && y < water + 0.20)
                    || paving
                    || coast.occupied([x, z], 0.18)
                {
                    continue;
                }

                let patchiness = 0.60 + 0.25 * (x * 0.49 + (z * 0.34).sin()).sin();
                let border = (x - min_x).min(max_x - x).min(z - min_z).min(max_z - z);
                let margin = (border / 2.6).clamp(0.0, 1.0);
                let coverage = margin * margin * (3.0 - 2.0 * margin);
                if random.next() > patchiness * coverage {
                    continue;
                }
                for _ in 0..4 {
                    let root_x = x + (random.next() - 0.5) * 0.24;
                    let root_z = z + (random.next() - 0.5) * 0.24;
                    let root_y = coast.ground([root_x, root_z]) - 0.009;
                    let angle = random.next() * std::f32::consts::TAU;
                    let (sine, cosine) = angle.sin_cos();
                    let height = 0.13 + 0.26 * random.next();
                    let width = 0.014 + 0.024 * random.next();
                    let lean = 0.28 + random.next() * 0.43;
                    let hue = random.next();
                    let first = vertices.len() as u32;
                    for [side, level] in [
                        [-0.5, 0.0],
                        [0.5, 0.0],
                        [-0.32, 0.56],
                        [0.32, 0.56],
                        [0.0, 1.0],
                    ] {
                        let bend = level * level * height * lean;
                        let flex = 0.05 + 0.95 * level * level;
                        let tint = 0.60 + 0.43 * level;
                        vertices.push([
                            root_x + cosine * width * side + sine * bend,
                            root_y + height * level,
                            root_z + sine * width * side - cosine * bend,
                            -sine * flex,
                            0.28 * flex,
                            cosine * flex,
                            12.0, // Grass vertex input. Its shaded material is foliage (10).
                            (0.048 + 0.072 * hue) * tint,
                            (0.13 + 0.11 * hue) * tint,
                            (0.024 + 0.023 * hue) * tint,
                        ]);
                    }
                    indices.extend([
                        first,
                        first + 1,
                        first + 2,
                        first + 1,
                        first + 3,
                        first + 2,
                        first + 2,
                        first + 3,
                        first + 4,
                    ]);
                }
            }
        }
    }
    (vertices, indices)
}

struct Scatter(u32);

impl Scatter {
    fn next(&mut self) -> f32 {
        let state = self.0.wrapping_mul(747796405).wrapping_add(2891336453);
        self.0 = state;
        let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277803737);
        (((word >> 22) ^ word) >> 8) as f32 / 16777216.0
    }
}
