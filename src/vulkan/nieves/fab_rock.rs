//! Bounded, local fracture of a textured snow/rock scan. The scan is an open surface,
//! so the vertical walls we generate are visual cut faces, not recovered solid geology.
use super::{
    AnyError, Scene, View, Walk,
    scan_look::{FaceLook, Profile},
    scene::Mesh,
};
use plusd_vulkan::{FractureBurst, Present};
use plusd_window::Window;
use std::time::Instant;

pub(super) const NAME: &str = "EntradaRocaFab.glb";
const INTACT: usize = 824;
const CUT: usize = 825;
const CELLS: usize = 15;
const PIECES: usize = 64;
const RANGE: f32 = 4.5;

type V = [f32; 3];
type Vertex = [f32; 12]; // position, normal, atlas UV, tint
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f32 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn cross([x, y, z]: V, [a, b, c]: V) -> V {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    mul(a, 1.0 / len(a).max(1e-9))
}
fn pos(a: Vertex) -> V {
    [a[0], a[1], a[2]]
}
fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
fn rand(seed: u32, i: usize) -> f32 {
    (hash(seed.wrapping_add(i as u32)) >> 8) as f32 / 16_777_216.0
}

#[derive(Clone, Copy)]
struct Plane {
    n: V,
    t: f32,
}
impl Plane {
    fn eval(self, v: Vertex) -> f32 {
        dot(pos(v), self.n) - self.t
    }
    fn between(a: V, b: V) -> Self {
        let n = unit([b[0] - a[0], 0.0, b[2] - a[2]]);
        Self {
            n,
            t: dot(n, mul(add(a, b), 0.5)),
        }
    }
}
fn clip(poly: &[Vertex], plane: Plane, out: &mut Vec<Vertex>) {
    out.clear();
    if let Some(&last) = poly.last() {
        let (mut a, mut da) = (last, plane.eval(last));
        for &b in poly {
            let db = plane.eval(b);
            if (da <= 0.0) != (db <= 0.0) {
                let t = da / (da - db);
                out.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t));
            }
            if db <= 0.0 {
                out.push(b);
            }
            a = b;
            da = db;
        }
    }
}

fn tris(mesh: &Mesh) -> impl Iterator<Item = [usize; 3]> + '_ {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| i as usize))
}
fn vertex(mesh: &Mesh, i: usize) -> Vertex {
    let [x, y, z, nx, ny, nz, _, r, g, b] = mesh.vertices[i];
    let [u, v, tile] = mesh.uvs[i];
    [x, y, z, nx, ny, nz, u, v, tile, r, g, b]
}
fn push(mesh: &mut Mesh, tri: [Vertex; 3], kind: f32) -> f32 {
    let [a, b, c] = tri.map(pos);
    let twice_area = len(cross(sub(b, a), sub(c, a)));
    if twice_area <= 1e-8 {
        return 0.0;
    }
    for [x, y, z, nx, ny, nz, u, v, tile, r, g, b] in tri {
        mesh.indices.push(mesh.vertices.len() as u32);
        mesh.vertices.push([x, y, z, nx, ny, nz, kind, r, g, b]);
        mesh.uvs.push([u, v, tile]);
    }
    twice_area * 0.5
}

struct Cell {
    // Original textured skin, generated cut walls, and a detachable snow crust.
    mesh: Mesh,
    low: f32,
    high: f32,
    area: f32,
    snowy: f32,
    center: V,
}
impl Cell {
    fn new() -> Self {
        Self {
            mesh: Mesh::default(),
            low: f32::MAX,
            high: f32::MIN,
            area: 0.0,
            snowy: 0.0,
            center: [0.0; 3],
        }
    }
}
fn sample_faces(mesh: &Mesh, colors: &[[f32; 10]]) -> Vec<FaceLook> {
    tris(mesh)
        .map(|tri| {
            let rgb =
                std::array::from_fn(|c| tri.iter().map(|&i| colors[i][7 + c]).sum::<f32>() / 3.0);
            let [a, b, c] = tri.map(|i| pos(vertex(mesh, i)));
            let up = tri.iter().map(|&i| mesh.vertices[i][4]).sum::<f32>() / 3.0;
            FaceLook::new(rgb, up, len(cross(sub(b, a), sub(c, a))) * 0.5)
        })
        .collect()
}

fn cut_mesh(
    source: &Mesh,
    looks: &[FaceLook],
    profile: &Profile,
    center: V,
    point: V,
    seed: u32,
) -> Vec<Cell> {
    // One locked core plus jittered sites. The fine chips are concentrated at impact.
    let mut sites = [center; CELLS];
    for (i, p) in sites.iter_mut().enumerate().skip(1) {
        let outer = i >= 7;
        let stage = if outer { i - 7 } else { i - 1 };
        let count = if outer { CELLS - 7 } else { 6 };
        let angle =
            std::f32::consts::TAU * (stage as f32 + rand(seed, i * 3) * 0.81) / count as f32;
        let r = (if outer { 0.77 } else { 0.21 })
            + rand(seed, i * 3 + 1) * (if outer { 0.48 } else { 0.38 });
        let origin = if outer { center } else { point };
        *p = add(origin, [angle.cos() * r, 0.0, angle.sin() * r]);
        if len(sub([p[0], 0.0, p[2]], [center[0], 0.0, center[2]])) < 0.14 {
            p[0] += 0.18;
        }
    }
    let mut cells = Vec::with_capacity(CELLS);
    let mut polygon = Vec::with_capacity(18);
    let mut tmp = Vec::with_capacity(18);
    for (i, &site) in sites.iter().enumerate() {
        let planes: Vec<_> = sites
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, &b)| Plane::between(site, b))
            .collect();
        let mut cell = Cell::new();
        let id = 360.0 + i as f32;
        let skin_id = 360.0 + (i + CELLS) as f32;
        let mineral = profile.mineral(0.16 + 0.79 * rand(seed, 700 + i));
        for (tri, look) in tris(source).zip(looks) {
            let v = tri.map(|j| vertex(source, j));
            polygon.clear();
            polygon.extend(v);
            for &p in &planes {
                clip(&polygon, p, &mut tmp);
                std::mem::swap(&mut polygon, &mut tmp);
                if polygon.len() < 3 {
                    break;
                }
            }
            if polygon.len() < 3 {
                continue;
            }
            for j in 1..polygon.len() - 1 {
                let t = [polygon[0], polygon[j], polygon[j + 1]];
                let a = push(&mut cell.mesh, t, id);
                if a == 0.0 {
                    continue;
                }
                cell.area += a;
                let mid = mul(add(add(pos(t[0]), pos(t[1])), pos(t[2])), 1.0 / 3.0);
                cell.center = add(cell.center, mul(mid, a));
                for v in t {
                    cell.low = cell.low.min(v[1]);
                    cell.high = cell.high.max(v[1]);
                }
                if look.frost {
                    cell.snowy += a;
                    if i != 0 {
                        // Replace the scanned white surface by a mineral bed only where
                        // crust is peeled away. The detached skin retains the original UV.
                        let base = cell.mesh.vertices.len() - 3;
                        for v in &mut cell.mesh.vertices[base..] {
                            v[6] = id + 0.5;
                            v[7..].copy_from_slice(&mul(mineral, 0.92));
                        }
                        let mut lifted = t;
                        for v in &mut lifted {
                            v[1] += 0.009;
                        }
                        push(&mut cell.mesh, lifted, skin_id);
                    }
                }
            }
            // At cut boundaries extrude side walls down to the buried bedding plane.
            // The outward direction of the clipping plane determines face winding.
            for j in 0..polygon.len() {
                let a = polygon[j];
                let b = polygon[(j + 1) % polygon.len()];
                let Some(plane) = planes
                    .iter()
                    .find(|p| p.eval(a).abs() < 0.00007 && p.eval(b).abs() < 0.00007)
                else {
                    continue;
                };
                let floor = center[1] - 0.083;
                if a[1].max(b[1]) <= floor {
                    continue;
                }
                let wall = |mut v: Vertex| {
                    v[3..6].copy_from_slice(&plane.n);
                    v[9..].copy_from_slice(&mineral);
                    v
                };
                let (a, b) = (wall(a), wall(b));
                let (mut c, mut d) = (a, b);
                c[1] = a[1].min(floor);
                d[1] = b[1].min(floor);
                let outward = dot(cross(sub(pos(b), pos(a)), sub(pos(c), pos(a))), plane.n) >= 0.0;
                for mut tri in [[a, b, c], [b, d, c]] {
                    if !outward {
                        tri.swap(1, 2);
                    }
                    push(&mut cell.mesh, tri, id + 0.5);
                }
            }
        }
        if cell.area > 0.0 {
            cell.center = mul(cell.center, 1.0 / cell.area);
        }
        cells.push(cell);
    }
    cells
}

#[derive(Clone, Copy)]
struct Motion {
    pivot: V,
    delta: V,
    axis: V,
    tilt: f32,
    lift: f32,
    duration: f32,
}
impl Motion {
    fn settle(self, seconds: f32) -> (V, [f32; 4]) {
        let t = (seconds / self.duration).clamp(0.0, 1.0);
        let p = t * (2.0 - t);
        let mut move_by = mul(self.delta, p);
        move_by[1] += self.lift * 4.0 * t * (1.0 - t);
        let (s, c) = (self.tilt * p * 0.5).sin_cos();
        let [x, y, z] = mul(self.axis, s);
        (move_by, [x, y, z, c])
    }
}
struct Broken {
    start: Instant,
    point: V,
    ground: f32,
    motions: [Option<Motion>; PIECES],
    visible: bool,
    pose_settled: bool,
}
pub(super) struct Rock {
    center: V,
    intact: Mesh,
    looks: Vec<FaceLook>,
    profile: Profile,
    sequence: u32,
    broken: Option<Broken>,
    intact_visible: bool,
}
impl Rock {
    pub(super) fn new(scene: &Scene) -> Result<Self, AnyError> {
        let super::scene::FabRockSource {
            anchor: [x, z],
            mesh: intact,
            color_samples: colors,
        } = scene.fab_rock()?;
        if !(3..=12_000).contains(&intact.indices.len())
            || intact.vertices.len() != colors.len()
            || intact.uvs.len() != colors.len()
            || intact.vertices.iter().flatten().any(|v| !v.is_finite())
        {
            return Err("invalid Fab fracture scan mesh".into());
        }
        let floor = scene.floor([x, z]).ok_or("missing Fab rock ground")?;
        let looks = sample_faces(&intact, &colors);
        let profile = Profile::fit(&looks);
        Ok(Self {
            center: [x, floor, z],
            intact,
            looks,
            profile,
            sequence: 0,
            broken: None,
            intact_visible: true,
        })
    }
    pub(super) fn camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        let [x, y, z] = self.center;
        let p = [x - 2.52, z + 1.26];
        let floor = scene.floor(p).ok_or("missing Fab camera ground")?;
        let mut walk = Walk::new(p, p, floor);
        walk.face([x, z]);
        walk.set_photo_pose(1.58, ((floor + 1.58 - y - 0.24) / 2.82).atan());
        Ok(walk)
    }
    pub(super) fn upload(&self, gpu: &mut Present<Window>) -> Result<(), AnyError> {
        load(gpu, INTACT, &self.intact)
    }
    pub(super) fn reset(&mut self, gpu: &mut Present<Window>) -> Result<(), AnyError> {
        if self.broken.take().is_some() {
            gpu.release_world_layer(CUT)?;
            gpu.set_rubble_snow_burst(None);
        }
        Ok(())
    }
    pub(super) fn hit(
        &mut self,
        scene: &Scene,
        walk: &Walk,
        gpu: &mut Present<Window>,
        now: Instant,
        test_seed: Option<u32>,
    ) -> Result<bool, AnyError> {
        if self.broken.is_some() || {
            let [x, z] = walk.position();
            (x - self.center[0]).hypot(z - self.center[2]) > RANGE
        } {
            return Ok(false);
        }
        let (eye, yaw, pitch) = walk.view();
        let ray = View::from_eye(eye, yaw, pitch).forward;
        let Some(dist) = tris(&self.intact)
            .filter_map(|t| ray_hit(eye, ray, t.map(|i| pos(vertex(&self.intact, i)))))
            .min_by(f32::total_cmp)
        else {
            return Ok(false);
        };
        let point = add(eye, mul(ray, dist));
        if (1..8).any(|i| {
            let p = add(eye, mul(ray, dist * i as f32 / 8.0));
            scene.floor([p[0], p[2]]).is_some_and(|y| p[1] <= y + 0.025)
        }) {
            return Ok(false);
        }
        self.sequence = self.sequence.wrapping_add(1);
        let seed = test_seed.unwrap_or_else(|| hash(scene.seed ^ self.sequence));
        let started = Instant::now();
        let cells = cut_mesh(
            &self.intact,
            &self.looks,
            &self.profile,
            self.center,
            point,
            seed,
        );
        let mut mesh = Mesh::default();
        let mut motions = [None; PIECES];
        let mut rock = 0;
        let mut snow = 0;
        let mut snowy_area = 0.0;
        let mut area = 0.0;
        let mut shape_hash = 0u32;
        for (i, cell) in cells.into_iter().enumerate() {
            if cell.area < 0.000_001 {
                continue;
            }
            let offset = sub(cell.center, point);
            let d = len(offset);
            let polar = rand(seed, i + 143) * std::f32::consts::TAU;
            let direction = unit([
                offset[0] + polar.cos() * 0.30 + ray[0] * 0.23,
                0.0,
                offset[2] + polar.sin() * 0.30 + ray[2] * 0.23,
            ]);
            let energy = (1.0 - d / 1.42).clamp(0.0, 1.0);
            let floor = scene
                .floor([cell.center[0], cell.center[2]])
                .unwrap_or(self.center[1]);
            let make = |is_snow: bool| {
                let length = if is_snow {
                    0.23 + energy * 0.90
                } else {
                    0.09 + energy * 0.58
                };
                let mut delta = mul(direction, length * (0.76 + 0.48 * rand(seed, 321 + i)));
                let ground = scene
                    .floor([cell.center[0] + delta[0], cell.center[2] + delta[2]])
                    .unwrap_or(floor);
                let axis = unit([direction[2], 0.17, -direction[0]]);
                let tilt = (0.30 + rand(seed, 481 + i) * 0.65) * (if is_snow { 1.0 } else { 0.81 });
                let (s, c) = tilt.sin_cos();
                let family = 360 + i + if is_snow { CELLS } else { 0 };
                let lowest = cell
                    .mesh
                    .vertices
                    .iter()
                    .filter(|v| v[6] as usize == family)
                    .map(|v| {
                        let q = sub([v[0], v[1], v[2]], cell.center);
                        q[1] * c + cross(axis, q)[1] * s + axis[1] * dot(axis, q) * (1.0 - c)
                    })
                    .fold(0.0, f32::min);
                // Match the rotated base to the local terrain, not the unrotated box.
                delta[1] = ground - lowest - 0.035 - cell.center[1];
                Motion {
                    pivot: cell.center,
                    delta,
                    axis,
                    tilt,
                    lift: if is_snow {
                        0.11 + energy * 0.26
                    } else {
                        0.095 + energy * 0.21
                    },
                    duration: if is_snow {
                        0.39 + energy * 0.18
                    } else {
                        0.53 + energy * 0.28
                    },
                }
            };
            if i != 0 && energy > 0.10 + cell.area.sqrt() * 0.28 {
                rock += 1;
                motions[i] = Some(make(false));
            }
            if i != 0 && energy > 0.045 && cell.snowy > 0.004 {
                snow += 1;
                motions[i + CELLS] = Some(make(true));
            }
            snowy_area += cell.snowy;
            area += cell.area;
            shape_hash = hash(shape_hash ^ cell.center[0].to_bits() ^ cell.high.to_bits());
            let base = mesh.vertices.len() as u32;
            mesh.indices
                .extend(cell.mesh.indices.into_iter().map(|v| v + base));
            mesh.uvs.extend(cell.mesh.uvs);
            mesh.vertices.extend(cell.mesh.vertices);
        }
        if rock == 0 {
            return Ok(false);
        }
        if mesh.indices.len() > 96_000 {
            return Err("Fab fracture exceeded its triangle budget".into());
        }
        let cpu_ms = started.elapsed().as_secs_f64() * 1000.0;
        load(gpu, CUT, &mesh)?;
        println!(
            "{}",
            serde_json::json!({"type":"nieves_fab_fracture","seed":seed,"shape":shape_hash,
            "hit":point,"rock_moving":rock,"snow_moving":snow,"surface_m2":area,"snow_m2":snowy_area,
            "triangles":mesh.indices.len()/3,"cpu_ms":cpu_ms,"stone_palette":self.profile.stone,"snow_tint":self.profile.frost})
        );
        self.broken = Some(Broken {
            start: now,
            point,
            ground: floor_below(scene, point),
            motions,
            visible: true,
            pose_settled: false,
        });
        Ok(true)
    }
    pub(super) fn frame(
        &mut self,
        gpu: &mut Present<Window>,
        sector: usize,
        now: Instant,
    ) -> Result<(), AnyError> {
        let intact = sector == 0 && self.broken.is_none();
        if self.intact_visible != intact {
            gpu.set_world_layer_visible(INTACT, intact)?;
            self.intact_visible = intact;
        }
        if let Some(b) = &mut self.broken {
            let visible = sector == 0;
            if b.visible != visible {
                gpu.set_world_layer_visible(CUT, visible)?;
                b.visible = visible;
            }
            let elapsed = now.saturating_duration_since(b.start).as_secs_f32();
            if visible && !b.pose_settled {
                let mut poses = [[0.0, 0.0, 0.0, 1.0]; PIECES];
                let mut rigid = [[[0.0; 4]; 2]; PIECES];
                for (i, m) in b.motions.iter().enumerate() {
                    if let Some(m) = m {
                        let ([x, y, z], q) = m.settle(elapsed);
                        // Detached snow skin disperses into the puff and existing snow cover.
                        let keep = !(i >= CELLS && elapsed >= m.duration);
                        poses[i] = [x, y, z, f32::from(keep)];
                        let [x, y, z] = m.pivot;
                        rigid[i] = [[x, y, z, 1.0], q];
                    }
                }
                gpu.set_fracture_poses(&poses);
                gpu.set_fracture_rigid(&rigid);
                b.pose_settled = elapsed >= 0.84;
            }
            gpu.set_rubble_snow_burst((visible && elapsed < 0.92).then_some(FractureBurst {
                origin: b.point,
                ground: b.ground,
                seconds: elapsed,
                tint: self.profile.frost,
                strength: 0.42,
                fibres: false,
                snow_cover: None,
                boot_hardness: 0.21,
            }));
        }
        Ok(())
    }
}
fn floor_below(scene: &Scene, p: V) -> f32 {
    scene.floor([p[0], p[2]]).unwrap_or(p[1]).min(p[1])
}
fn load(gpu: &mut Present<Window>, id: usize, mesh: &Mesh) -> Result<(), AnyError> {
    gpu.load_world_layer_with_uv(id, &mesh.vertices, &mesh.indices, Some(&mesh.uvs))?;
    Ok(())
}
fn ray_hit(eye: V, dir: V, [a, b, c]: [V; 3]) -> Option<f32> {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let p = cross(dir, ac);
    let det = dot(ab, p);
    if det.abs() < 1e-7 {
        return None;
    }
    let s = sub(eye, a);
    let u = dot(s, p) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, ab);
    let v = dot(dir, q) / det;
    let t = dot(ac, q) / det;
    (v >= 0.0 && u + v <= 1.0 && (0.05..=RANGE).contains(&t)).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipping_conserves_area_and_interpolates_uv() {
        let vertex = |x, z| [x, 0.0, z, 0.0, 1.0, 0.0, x, z, 2.0, 1.0, 1.0, 1.0];
        let t = [vertex(-1.0, 0.0), vertex(1.0, 0.0), vertex(0.3, 1.0)];
        let mut a = Vec::new();
        let mut b = Vec::new();
        clip(
            &t,
            Plane {
                n: [1.0, 0.0, 0.0],
                t: 0.0,
            },
            &mut a,
        );
        clip(
            &t,
            Plane {
                n: [-1.0, 0.0, 0.0],
                t: 0.0,
            },
            &mut b,
        );
        let mut mesh = Mesh::default();
        let area = [a, b]
            .iter()
            .flat_map(|p| (1..p.len() - 1).map(|j| [p[0], p[j], p[j + 1]]))
            .map(|tri| push(&mut mesh, tri, 360.0))
            .sum::<f32>();
        assert!((area - 1.0).abs() < 1e-6);
        assert!(
            mesh.vertices
                .iter()
                .zip(mesh.uvs)
                .all(|(v, uv)| v[0] == uv[0] && uv[2] == 2.0)
        );
    }
    #[test]
    fn looking_away_does_not_hit() {
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(ray_hit([0.2, 1.0, 0.2], [0.0, -1.0, 0.0], tri), Some(1.0));
        assert_eq!(ray_hit([0.2, 1.0, 0.2], [0.0, 1.0, 0.0], tri), None);
    }
    #[test]
    fn debris_reaches_a_stable_pose() {
        let m = Motion {
            pivot: [0.0; 3],
            delta: [1.0, -0.3, 0.0],
            axis: [0.0, 0.0, 1.0],
            tilt: 0.4,
            lift: 0.35,
            duration: 0.6,
        };
        assert_eq!(m.settle(3.0), m.settle(4.0));
        assert!(m.settle(0.3).0[1] > 0.0);
        assert_eq!(m.settle(3.0).0, m.delta);
    }
}
