//! Bake the upper envelope of an open snow scan into a small shape field.
//! New snow deposits use warped samples of that field, not copies of the GLB.
use super::{Scene, scene::Mesh};
const GRID: usize = 33;
const STEPS: usize = 24;
const KIND: f32 = 39.0;
pub(super) const SOURCE: &str = "EntradaNieveFab.glb";

struct Mold {
    height: [f32; GRID * GRID],
    thick: f32,
}
fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

impl Mold {
    fn bake(mesh: &Mesh) -> Option<Self> {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for v in &mesh.vertices {
            for i in 0..3 {
                lo[i] = lo[i].min(v[i]);
                hi[i] = hi[i].max(v[i]);
            }
        }
        let span: [f32; 3] = std::array::from_fn(|i| hi[i] - lo[i]);
        if !span
            .into_iter()
            .all(|s| s.is_finite() && (0.02..=12.0).contains(&s))
        {
            return None;
        }
        let n = (GRID - 1) as f32;
        let mut height = [0.0_f32; GRID * GRID];
        let coord = |id: u32| {
            let v = mesh.vertices[id as usize];
            // The extra margin gives the normalized field a zero, antialiased border.
            (
                [
                    (0.06 + 0.88 * (v[0] - lo[0]) / span[0]) * n,
                    (0.06 + 0.88 * (v[2] - lo[2]) / span[2]) * n,
                ],
                ((v[1] - lo[1]) / span[1]).clamp(0.0, 1.0),
            )
        };
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [(a, ya), (b, yb), (c, yc)] = tri.map(coord);
            let ab = sub(b, a);
            let ac = sub(c, a);
            let den = cross(ab, ac);
            if den.abs() < 1e-6 {
                continue;
            }
            let begin: [usize; 2] =
                std::array::from_fn(|i| a[i].min(b[i]).min(c[i]).floor() as usize);
            let end: [usize; 2] =
                std::array::from_fn(|i| (a[i].max(b[i]).max(c[i]).ceil() as usize).min(GRID - 1));
            for y in begin[1]..=end[1] {
                for x in begin[0]..=end[0] {
                    let d = sub([x as f32, y as f32], a);
                    let u = cross(d, ac) / den;
                    let v = cross(ab, d) / den;
                    if u >= -0.0001 && v >= -0.0001 && u + v <= 1.0001 {
                        height[y * GRID + x] =
                            height[y * GRID + x].max(ya + (yb - ya) * u + (yc - ya) * v);
                    }
                }
            }
        }
        if height.iter().filter(|&&y| y > 0.10).count() < 32 {
            return None;
        }
        // The scan is cropped at its original footprint. Soften the isolated
        // upper envelope before warping so a scanned cut does not become a cliff.
        let raw = height;
        let kernel = [1.0, 4.0, 6.0, 4.0, 1.0];
        for z in 2..GRID - 2 {
            for x in 2..GRID - 2 {
                let mut total = 0.0;
                for (j, wz) in kernel.into_iter().enumerate() {
                    for (i, wx) in kernel.into_iter().enumerate() {
                        total += wx * wz * raw[(z + j - 2) * GRID + x + i - 2];
                    }
                }
                height[z * GRID + x] = 0.58 * total / 256.0 + 0.42 * raw[z * GRID + x];
            }
        }
        Some(Self {
            height,
            thick: span[1],
        })
    }
    fn sample(&self, [x, z]: [f32; 2]) -> f32 {
        if x.abs() >= 1.0 || z.abs() >= 1.0 {
            return 0.0;
        }
        let [x, z] = [x, z].map(|a| (a * 0.5 + 0.5) * (GRID - 1) as f32);
        let [a, b] = [x as usize, z as usize];
        let blend = |j| self.height[j] + (x - a as f32) * (self.height[j + 1] - self.height[j]);
        let [low, high] = [blend(b * GRID + a), blend((b + 1) * GRID + a)];
        low + (z - b as f32) * (high - low)
    }
}
fn rand(mut k: u32) -> f32 {
    k = (k ^ (k >> 16)).wrapping_mul(0x7feb352d);
    k = (k ^ (k >> 15)).wrapping_mul(0x846ca68b);
    ((k ^ (k >> 16)) >> 8) as f32 / 16_777_216.0
}
fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy)]
struct Drift {
    center: [f32; 2],
    scale: [f32; 2],
    stretch: f32,
    turn: f32,
    relief: f32,
    flip: f32,
    bend: f32,
}
impl Drift {
    fn shape(self, m: &Mold, x: f32, z: f32) -> f32 {
        let primary = m.sample([
            x * self.stretch * self.flip + z * z * self.bend,
            z + 0.12 * x,
        ]);
        let lee = m.sample([1.52 * (x - 0.28), -1.38 * (z + 0.10 + self.bend * 0.14)]);
        let round = (x + 0.09 * z).hypot(0.93 * z);
        let end =
            (1.0 - smooth(0.60, 1.05, round)) * (1.0 - smooth(0.84, 1.0, x.abs().max(z.abs())));
        let bank = (1.0 - smooth(0.03, 0.97, (x - 0.08).hypot(1.08 * z))) * 0.13;
        end * (0.68 * primary + 0.29 * lee + bank)
    }
    fn project(self, x: f32, z: f32) -> [f32; 2] {
        let (s, c) = self.turn.sin_cos();
        [
            self.center[0] + c * x * self.scale[0] - s * z * self.scale[1],
            self.center[1] + s * x * self.scale[0] + c * z * self.scale[1],
        ]
    }
}
fn sites(anchor: [f32; 2], seed: u32) -> impl Iterator<Item = Drift> {
    // Anchored bands of deposition, not a uniform scatter over the doorway.
    // Coordinates are relative to the shelter; its entrance faces +Z.
    const SITES: [[f32; 4]; 8] = [
        [-5.05, 3.10, 0.83, 0.52],
        [-5.68, 4.68, 1.02, 0.58],
        [-5.88, 6.82, 1.24, 0.66],
        [5.08, 3.84, 0.92, 0.58],
        [5.91, 5.02, 1.12, 0.57],
        [6.68, 6.20, 0.76, 0.50],
        [-2.02, 7.67, 0.82, 0.56],
        [1.94, 8.29, 0.75, 0.51],
    ];
    SITES.into_iter().enumerate().map(move |(i, [x, z, w, d])| {
        let k = |j| rand(seed.wrapping_add(i as u32 * 71 + j));
        Drift {
            center: [
                anchor[0] + x + 0.42 * (k(1) - 0.5),
                anchor[1] + z + 0.44 * (k(2) - 0.5),
            ],
            scale: [w * (1.0 + 0.46 * k(3)), d * (0.93 + 0.47 * k(4))],
            turn: 0.50 + (k(5) - 0.5) * 1.25,
            stretch: 0.91 + 0.28 * k(6),
            relief: 0.95 + 0.80 * k(7),
            flip: if k(8) > 0.5 { 1.0 } else { -1.0 },
            bend: (k(9) - 0.5) * 0.51,
        }
    })
}
fn drape(scene: &Scene, m: &Mold, d: Drift, world: &mut Mesh) -> Option<f32> {
    let n = STEPS + 1;
    let mut rows = Vec::with_capacity(n * n);
    let mut peak = 0.0_f32;
    for iz in 0..n {
        for ix in 0..n {
            let [x, z] = [ix, iz].map(|i| 2.0 * i as f32 / STEPS as f32 - 1.0);
            let p = d.project(x, z);
            let floor = scene.floor(p)?;
            let trail = scene.packed_snow(p);
            let deep = scene.drift_patches.map_or(1.0, |patches| {
                patches
                    .iter()
                    .map(|patch| patch.drift_feather(p))
                    .fold(1.0, f32::min)
            });
            let shape = d.shape(m, x, z);
            let contact = (1.0 - 0.96 * smooth(0.12, 0.75, trail)) * deep;
            let depth = shape * (m.thick * d.relief).clamp(0.12, 0.29) * contact;
            peak = peak.max(depth);
            // A slightly buried border keeps the prop from exposing the square mesh.
            let dy = depth - 0.046 + 0.040 * smooth(0.0, 0.040, depth);
            rows.push(([p[0], floor + dy, p[1]], depth, trail));
        }
    }
    if peak < 0.022 {
        return None;
    }
    let offset = world.vertices.len() as u32;
    let height = |x: usize, z: usize| rows[z * n + x].0;
    for iz in 0..n {
        for ix in 0..n {
            let (p, depth, trail) = rows[iz * n + ix];
            let l = height(ix.saturating_sub(1), iz);
            let r = height((ix + 1).min(STEPS), iz);
            let b = height(ix, iz.saturating_sub(1));
            let t = height(ix, (iz + 1).min(STEPS));
            let a: [f32; 3] = std::array::from_fn(|i| t[i] - b[i]);
            let q: [f32; 3] = std::array::from_fn(|i| r[i] - l[i]);
            let nrm = [
                a[1] * q[2] - a[2] * q[1],
                a[2] * q[0] - a[0] * q[2],
                a[0] * q[1] - a[1] * q[0],
            ];
            let len = nrm[0].hypot(nrm[1]).hypot(nrm[2]).max(1e-6);
            world.vertices.push([
                p[0],
                p[1],
                p[2],
                nrm[0] / len,
                nrm[1] / len,
                nrm[2] / len,
                KIND,
                trail,
                0.0,
                0.0,
            ]);
            world.uvs.push([depth, 0.0, 31.0]);
        }
    }
    for iz in 0..STEPS {
        for ix in 0..STEPS {
            let i = offset + (iz * n + ix) as u32;
            let j = i + n as u32;
            if [i, j, i + 1, j + 1]
                .iter()
                .all(|v| rows[(v - offset) as usize].1 < 0.002)
            {
                continue;
            }
            world
                .indices
                .extend_from_slice(&[i, j, i + 1, j, j + 1, i + 1]);
        }
    }
    Some(peak)
}

pub(super) fn append(scene: &Scene, model: &Mesh, world: &mut Mesh, seed: u32) {
    let start = std::time::Instant::now();
    let Some(mold) = Mold::bake(model) else {
        eprintln!("Nieves: Fab snow source has no usable height envelope");
        return;
    };
    let before = world.indices.len();
    let v = world.vertices.len();
    let mut shapes = 0;
    let mut peak = 0.0_f32;
    let mut signature = 0u32;
    for site in sites(scene.refuge_position, seed) {
        if let Some(h) = drape(scene, &mold, site, world) {
            shapes += 1;
            peak = peak.max(h);
            signature = signature.rotate_left(7) ^ h.to_bits() ^ site.center[0].to_bits();
        }
    }
    println!(
        "{}",
        serde_json::json!({"type":"nieves_snow_mold","source":SOURCE,"seed":seed,
        "grid":GRID,"shape_signature":signature,"source_triangles":model.indices.len()/3,
        "deposits":shapes,"vertices":world.vertices.len()-v,"triangles":(world.indices.len()-before)/3,
        "peak_m":peak,"cpu_ms":start.elapsed().as_secs_f64()*1000.0,"additional_texture_bytes":0})
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upper_envelope_uses_scan_height_and_leaves_a_zero_border() {
        let mut v = Mesh::default();
        for [x, y, z] in [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
            [0.5, 0.3, 0.5],
        ] {
            v.vertices
                .push([x, y, z, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        }
        v.indices
            .extend_from_slice(&[0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4]);
        let m = Mold::bake(&v).unwrap();
        assert!(m.sample([0.0; 2]) > 0.91);
        assert_eq!(m.sample([1.0, 0.5]), 0.0);
        assert!(m.sample([0.5, 0.5]) < 0.7);
    }
    #[test]
    fn positions_are_repeatable_but_seeds_change_drift_geometry() {
        let read = |seed| {
            sites([0.0; 2], seed)
                .map(|s| (s.center, s.scale, s.bend))
                .collect::<Vec<_>>()
        };
        assert_eq!(read(17), read(17));
        assert_ne!(read(17), read(83));
    }
}
