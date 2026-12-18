//! Ground collar from the actual low silhouette of a scanned prop. The mesh is
//! generated once per sector and does not add a collider, texture or uniform.
use super::{Scene, scene::Mesh};
pub(super) const SCAN: f32 = 36.0;
const APRON: f32 = 37.0;
const SPOKES: usize = 72;
const ROWS: usize = 7;
const CUT: f32 = 0.063;
type P = [f32; 2];

pub(super) fn eligible(name: &str) -> bool {
    matches!(
        name,
        "SnowEmbankment.glb"
            | "SnowPile.glb"
            | "RockySnowPile.glb"
            | "EntradaRocaFab.glb"
            | "EntradaNieveFab.glb"
    )
}
fn cross([a, b]: P, [c, d]: P) -> f32 {
    a * d - b * c
}
fn minus([a, b]: P, [c, d]: P) -> P {
    [a - c, b - d]
}
fn ray_segment(dir: P, a: P, b: P) -> Option<f32> {
    let e = minus(b, a);
    let det = cross(dir, e);
    if det.abs() < 1e-7 {
        return None;
    }
    let t = cross(a, e) / det;
    let u = cross(a, dir) / det;
    (t > 0.0 && (-0.0001..=1.0001).contains(&u)).then_some(t)
}
fn edges(vertices: &[[f32; 10]], height: &[f32], triangles: &[u32], anchor: P) -> Vec<(P, P)> {
    let mut segments = Vec::with_capacity(triangles.len());
    for t in triangles.as_chunks::<3>().0 {
        let pts = t.map(|i| {
            let v = vertices[i as usize];
            (
                [v[0] - anchor[0], v[2] - anchor[1]],
                height[i as usize] - CUT,
            )
        });
        if pts.iter().all(|p| p.1 < 0.0) {
            continue;
        }
        let mut clip = [[0.0; 2]; 4];
        let mut n = 0;
        let (mut a, mut da) = pts[2];
        for (b, db) in pts {
            if (da < 0.0) != (db < 0.0) {
                let t = da / (da - db);
                clip[n] = std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t);
                n += 1;
            }
            if db >= 0.0 {
                clip[n] = b;
                n += 1;
            }
            a = b;
            da = db;
        }
        for i in 0..n {
            segments.push((clip[i], clip[(i + 1) % n]));
        }
    }
    segments
}
fn boundary(segments: &[(P, P)]) -> Option<[f32; SPOKES]> {
    let raw: [f32; SPOKES] = std::array::from_fn(|i| {
        let (s, c) = (std::f32::consts::TAU * i as f32 / SPOKES as f32).sin_cos();
        segments
            .iter()
            .filter_map(|&(a, b)| ray_segment([c, s], a, b))
            .fold(0.0, f32::max)
    });
    let active = raw.iter().filter(|&&d| d > 0.03).count();
    if active < SPOKES * 3 / 4 || raw.iter().any(|&d| d > 8.0) {
        return None;
    }
    Some(std::array::from_fn(|i| {
        let mut sum = 0.0;
        let mut weight = 0.0;
        for (j, w) in [1.0, 2.0, 4.0, 2.0, 1.0].into_iter().enumerate() {
            let d = raw[(i + SPOKES + j - 2) % SPOKES];
            if d > 0.03 {
                sum += d * w;
                weight += w;
            }
        }
        if weight > 0.0 { sum / weight } else { 0.0 }
    }))
}

pub(super) fn finish(
    scene: &Scene,
    mesh: &mut Mesh,
    base: usize,
    first: usize,
    anchor: P,
    apron: bool,
) -> usize {
    let heights: Vec<_> = mesh.vertices[base..]
        .iter()
        .map(|v| scene.floor([v[0], v[2]]).map_or(2.0, |y| v[1] - y))
        .collect();
    for (v, (uv, &h)) in mesh.vertices[base..]
        .iter_mut()
        .zip(mesh.uvs[base..].iter_mut().zip(&heights))
    {
        if v[6] == 17.0 {
            v[6] = SCAN;
            // Fractional slot payload is kept below 0.25; atlas address is unchanged.
            uv[2] += 0.20 * ((h + 0.06) / 0.48).clamp(0.0, 1.0);
        }
    }
    if !apron {
        return 0;
    }
    let indices: Vec<_> = mesh.indices[first..]
        .iter()
        .map(|i| i - base as u32)
        .collect();
    let silhouette = edges(&mesh.vertices[base..], &heights, &indices, anchor);
    let Some(radius) = boundary(&silhouette) else {
        return 0;
    };
    let avg = radius.iter().sum::<f32>() / SPOKES as f32;
    let width = (0.32 + avg * 0.115).clamp(0.34, 0.65);
    let stature = (0.074 + 0.019 * avg).clamp(0.081, 0.124);
    let shape_seed = anchor[0] * 1.4 + anchor[1] * 3.7;
    let start = mesh.vertices.len();
    let mut samples = Vec::with_capacity(SPOKES * ROWS);
    for (i, r) in radius.into_iter().enumerate() {
        let a = std::f32::consts::TAU * i as f32 / SPOKES as f32;
        let (s, c) = a.sin_cos();
        let wind = 0.5 + 0.5 * (c * 0.88 + s * 0.48);
        let scallop =
            0.72 + 0.18 * (7.0 * a + shape_seed).cos() + 0.10 * (13.0 * a - shape_seed).sin();
        for j in 0..ROWS {
            let t = j as f32 / (ROWS - 1) as f32;
            let radi = (r - 0.20 + t * (0.20 + width * (0.72 + 0.43 * wind) * scallop)).max(0.015);
            let p = [anchor[0] + c * radi, anchor[1] + s * radi];
            let Some(y) = scene.floor(p) else { return 0 };
            let track = scene.packed_snow(p);
            let fall = (1.0 - t).powi(2) * (1.0 + 1.6 * t);
            let ripple = 0.90 + 0.10 * (16.0 * a + t * 4.0 + shape_seed).sin();
            let rise = stature * fall * ripple * (0.72 + 0.33 * wind) * (1.0 - 0.78 * track);
            let burial = 0.062 * t.powi(5);
            samples.push(([p[0], y + rise - burial, p[1]], rise, track));
        }
    }
    for i in 0..SPOKES {
        let prev = (i + SPOKES - 1) % SPOKES;
        let next = (i + 1) % SPOKES;
        for j in 0..ROWS {
            let (p, rise, track) = samples[i * ROWS + j];
            let before = samples[prev * ROWS + j].0;
            let after = samples[next * ROWS + j].0;
            let low = samples[i * ROWS + j.saturating_sub(1)].0;
            let high = samples[i * ROWS + (j + 1).min(ROWS - 1)].0;
            let u: [f32; 3] = std::array::from_fn(|k| after[k] - before[k]);
            let v: [f32; 3] = std::array::from_fn(|k| high[k] - low[k]);
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let l = n[0].hypot(n[1]).hypot(n[2]).max(1e-6);
            let fade = (j as f32 / (ROWS - 1) as f32).powi(4);
            let n = [
                n[0] / l * (1.0 - fade),
                n[1] / l * (1.0 - fade) + fade,
                n[2] / l * (1.0 - fade),
            ];
            mesh.vertices
                .push([p[0], p[1], p[2], n[0], n[1], n[2], APRON, track, 0.0, 0.0]);
            mesh.uvs.push([rise, 0.0, 31.0]);
        }
        for j in 0..ROWS - 1 {
            let a = (start + i * ROWS + j) as u32;
            let b = (start + next * ROWS + j) as u32;
            mesh.indices
                .extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    SPOKES * (ROWS - 1) * 2
}
pub(super) fn copy_apron(scan: &Mesh, world: &mut Mesh) {
    let Some(first) = scan.vertices.iter().position(|v| v[6] == APRON) else {
        return;
    };
    let base = world.vertices.len() as u32;
    world.vertices.extend_from_slice(&scan.vertices[first..]);
    world.uvs.extend_from_slice(&scan.uvs[first..]);
    world.indices.extend(
        scan.indices
            .iter()
            .copied()
            .filter(|&v| v >= first as u32)
            .map(|v| base + (v - first as u32)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_real_non_circular_contour() {
        let e = [
            ([2.0, -1.0], [2.0, 1.0]),
            ([2.0, 1.0], [-2.0, 1.0]),
            ([-2.0, 1.0], [-2.0, -1.0]),
            ([-2.0, -1.0], [2.0, -1.0]),
        ];
        let r = boundary(&e).unwrap();
        assert!((r[0] - 2.0).abs() < 0.03 && (r[18] - 1.0).abs() < 0.03);
        assert!(boundary(&[]).is_none());
    }
    #[test]
    fn contour_ignores_geometry_buried_below_contact() {
        let v = vec![[0.0; 10]; 3];
        assert!(edges(&v, &[-0.1, 0.02, 0.0], &[0, 1, 2], [0.0; 2]).is_empty());
    }
}
