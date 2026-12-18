//! Bake the upper envelope of an open snow scan into a small shape field.
//! New snow deposits use warped samples of that field, not copies of the GLB.
use super::{Scene, scene::Mesh};
const GRID: usize = 33;
const STEPS: usize = 24;
const KIND: f32 = 39.0;
const SOFT_CONTACT: f32 = 424.0;

/// The same sampled deck that the renderer draws; no second, estimated snow height.
pub(super) struct ContactGrid {
    lo: [f32; 2],
    hi: [f32; 2],
    dims: [usize; 2],
    values: Vec<f32>,
}
fn buried_depth(thick: f32) -> f32 {
    thick - 0.046 + 0.040 * smooth(0.0, 0.040, thick)
}
impl ContactGrid {
    fn new(rows: &[([f32; 3], f32, f32)], cols: usize, lines: usize) -> Self {
        let (a, b) = (rows[0].0, rows[rows.len() - 1].0);
        Self {
            lo: [a[0], a[2]],
            hi: [b[0], b[2]],
            dims: [cols, lines],
            values: rows.iter().map(|r| r.1).collect(),
        }
    }
    pub(super) fn sample(&self, p: [f32; 2], snow_mm: f32) -> Option<f32> {
        let [u, v] = std::array::from_fn(|i| (p[i] - self.lo[i]) / (self.hi[i] - self.lo[i]));
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return None;
        }
        let [w, h] = self.dims;
        let (u, v) = (u * w as f32, v * h as f32);
        let (ix, iz) = ((u as usize).min(w - 1), (v as usize).min(h - 1));
        let (s, t) = (
            (u - ix as f32).clamp(0.0, 1.0),
            (v - iz as f32).clamp(0.0, 1.0),
        );
        let i = iz * (w + 1) + ix;
        let [a, b, c, d] = [i, i + 1, i + w + 1, i + w + 2].map(|k| self.values[k]);
        // Same diagonal as the mesh: (0,1) to (1,0).
        let depth = if s + t <= 1.0 {
            a + (b - a) * s + (c - a) * t
        } else {
            d + (c - d) * (1.0 - s) + (b - d) * (1.0 - t)
        };
        let weather_gain = 0.76 + 0.41 * smooth(0.0, 22.0, snow_mm);
        let surface = buried_depth(depth) + depth * (weather_gain - 1.0);
        (surface > 0.003).then_some(surface)
    }
}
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
    drape_surface(scene, world, [STEPS; 2], [0.96, KIND], |x, z| {
        (
            d.project(x, z),
            d.shape(m, x, z) * (m.thick * d.relief).clamp(0.12, 0.29),
        )
    })
}
fn drape_surface(
    scene: &Scene,
    world: &mut Mesh,
    [cols, rows_count]: [usize; 2],
    [trail_break, kind]: [f32; 2],
    surface: impl Fn(f32, f32) -> ([f32; 2], f32),
) -> Option<f32> {
    let n = cols + 1;
    let mut rows = Vec::with_capacity(n * (rows_count + 1));
    let mut peak = 0.0_f32;
    for iz in 0..=rows_count {
        for ix in 0..=cols {
            let x = 2.0 * ix as f32 / cols as f32 - 1.0;
            let z = 2.0 * iz as f32 / rows_count as f32 - 1.0;
            let (p, shape) = surface(x, z);
            let floor = scene.floor(p)?;
            let trail = scene.packed_snow(p);
            let deep = scene.drift_patches.map_or(1.0, |patches| {
                patches
                    .iter()
                    .map(|patch| patch.drift_feather(p))
                    .fold(1.0, f32::min)
            });
            let contact = (1.0 - trail_break * smooth(0.12, 0.75, trail)) * deep;
            let depth = shape * contact;
            peak = peak.max(depth);
            // A slightly buried border keeps the prop from exposing the square mesh.
            let dy = buried_depth(depth);
            rows.push(([p[0], floor + dy, p[1]], depth, trail));
        }
    }
    if peak < 0.022 {
        return None;
    }
    if kind == SOFT_CONTACT {
        let _ = scene
            .lee_snow_contact
            .set(ContactGrid::new(&rows, cols, rows_count));
    }
    let mut used = vec![false; rows.len()];
    let mut local_indices = Vec::new();
    for iz in 0..rows_count {
        for ix in 0..cols {
            let i = iz * n + ix;
            let j = i + n;
            let corners = [i, j, i + 1, j + 1];
            if corners.iter().all(|&v| rows[v].1 < 0.002) {
                continue;
            }
            local_indices.extend_from_slice(&[i, j, i + 1, j, j + 1, i + 1]);
            for v in corners {
                used[v] = true;
            }
        }
    }
    let mut remap = vec![0; rows.len()];
    let height = |x: usize, z: usize| rows[z * n + x].0;
    for iz in 0..=rows_count {
        for ix in 0..=cols {
            let k = iz * n + ix;
            if !used[k] {
                continue;
            }
            remap[k] = world.vertices.len() as u32;
            let (p, depth, trail) = rows[k];
            let l = height(ix.saturating_sub(1), iz);
            let r = height((ix + 1).min(cols), iz);
            let b = height(ix, iz.saturating_sub(1));
            let t = height(ix, (iz + 1).min(rows_count));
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
                kind,
                trail,
                0.0,
                0.0,
            ]);
            world.uvs.push([depth, 0.0, 31.0]);
        }
    }
    world
        .indices
        .extend(local_indices.into_iter().map(|v| remap[v]));
    Some(peak)
}

const WIND: [f32; 2] = [0.88, 0.48];
const WALL: [f32; 2] = [4.2, 2.8];

fn wake_distance(p: [f32; 2]) -> Option<f32> {
    // Trace upwind from the point to the authored plinth projected on XZ.
    // A diagonal ray ties both the shoulder and the wake to the same barrier.
    let near: [f32; 2] = std::array::from_fn(|i| (p[i] - WALL[i]) / WIND[i]);
    let far: [f32; 2] = std::array::from_fn(|i| (p[i] + WALL[i]) / WIND[i]);
    let enter = near[0].max(near[1]);
    let leave = far[0].min(far[1]);
    (leave >= enter.max(0.0)).then_some(enter.max(0.0))
}
fn doorstep_mask([x, z]: [f32; 2]) -> f32 {
    // The refuge ramps from Z=2.65 to Z=4.02 around X=0.955.
    let passage = (1.0 - smooth(1.12, 1.47, (x - 0.955).abs()))
        * smooth(2.33, 2.60, z)
        * (1.0 - smooth(4.28, 5.04, z));
    1.0 - passage
}
fn ellipsoid(x: f32, z: f32) -> f32 {
    (1.0 - smooth(0.10, 1.0, x.hypot(z))).powf(1.3)
}
fn drape_lee(scene: &Scene, m: &Mold, world: &mut Mesh, seed: u32) -> Option<f32> {
    let anchor = scene.refuge_position;
    let drift_bias = rand(seed ^ 0x8fed_33a9) - 0.5;
    let drift_shift = rand(seed ^ 0x1a62_fa75) - 0.5;
    let (grid, kind) = if scene.snow_step_response {
        ([288, 224], SOFT_CONTACT)
    } else {
        ([64, 48], KIND)
    };
    drape_surface(scene, world, grid, [0.38, kind], |u, v| {
        let [x, z] = [1.60 + 6.55 * u, 1.56 + 4.96 * v];
        let right_side = x - WALL[0];
        let front = z - WALL[1];
        let exterior = right_side.abs().min(front.abs());
        let out = right_side.max(z.abs() - WALL[1]).max(-x - WALL[0]);
        let shade = wake_distance([x, z]).map_or(0.0, |d| 1.0 - smooth(2.15, 5.15, d));
        // Long soft tongue on the downwind corner, with a little powder at its foot.
        let along = right_side * WIND[0] + (z - 1.3) * WIND[1];
        let side = (z - 1.3) * WIND[0] - right_side * WIND[1];
        let tongue = ellipsoid((along - 1.08) / 3.28, (side - 0.18 * drift_bias) / 1.74);
        let shoulder = ellipsoid((right_side - 0.47) / 2.03, (z - 0.64) / 3.50);
        let door_left = ellipsoid((x + 2.66) / 1.75, (front - 0.38) / 1.38) * 0.64;
        let door_right = ellipsoid((x - 3.19) / 1.26, (front - 0.43) / 1.82) * 0.77;
        let ridge = tongue
            .max(0.86 * shoulder)
            .max(door_left.max(door_right) * smooth(-0.14, 0.04, front));
        // Blend the changes from the scan into a continuous base, not an abrupt stamped edge.
        let profile = m.sample([
            (along + drift_shift * 0.78) * 0.29,
            (side + 0.39 * drift_bias) * 0.52,
        ]);
        let ribs = (z * 5.7 + x * 1.32 + drift_shift * 3.4).sin() * (z * 2.2 - x * 5.3).sin();
        let grain = 0.73 + 0.30 * profile + 0.095 * ribs;
        let slab = (m.thick * 1.05).clamp(0.23, 0.36);
        let pad = 1.0 - smooth(0.89, 1.0, u.abs().max(v.abs()));
        let wall_join = smooth(-0.11, 0.02, out) * (0.87 + 0.13 * smooth(0.0, 0.28, exterior));
        let depth =
            slab * ridge * grain * pad * wall_join * doorstep_mask([x, z]) * (0.48 + 0.52 * shade);
        ([anchor[0] + x, anchor[1] + z], depth)
    })
}

pub(super) fn append(scene: &Scene, model: &Mesh, world: &mut Mesh, seed: u32, islands: bool) {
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
    let mut connected = 0;
    if !islands && let Some(h) = drape_lee(scene, &mold, world, seed) {
        connected = 1;
        peak = peak.max(h);
        signature ^= h.to_bits();
    }
    for (i, site) in sites(scene.refuge_position, seed).enumerate() {
        // Keep two wind-stripped remnants for contrast, not a field of islands.
        if !islands && !matches!(i, 2 | 7) {
            continue;
        }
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
        "deposits":shapes+connected,"connected_banks":connected,"vertices":world.vertices.len()-v,"triangles":(world.indices.len()-before)/3,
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
    fn wake_is_leeward_and_stair_core_rejects_deposition() {
        assert!(wake_distance([5.8, 2.9]).is_some_and(|x| x > 1.5 && x < 2.1));
        assert_eq!(wake_distance([-5.8, -2.9]), None);
        assert_eq!(doorstep_mask([0.955, 3.65]), 0.0);
        assert_eq!(doorstep_mask([4.1, 3.4]), 1.0);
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
