//! Real geometry guides, recreated Lambertian input, resident benchmark.
//! Not the complete terrain fragment shader or game FPS.
use serde::Deserialize;
use std::path::Path;

type Vec3 = [f32; 3];
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Vec3, f: f32) -> Vec3 {
    a.map(|v| v * f)
}
fn dot(a: Vec3, b: Vec3) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
#[derive(Deserialize)]
struct Camera {
    basis: [Vec3; 4],
    focal: f32,
}
#[derive(Deserialize)]
struct Scene {
    authored_camera: Camera,
}
#[derive(Deserialize)]
struct Light {
    position: Vec3,
    radius: f32,
    color: Vec3,
    lumens: f32,
}
fn read_f32(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
}
fn mesh(path: &Path) -> Result<Vec<[f32; 12]>, Box<dyn std::error::Error>> {
    let data = std::fs::read(path)?;
    if data.len() != 3036
        || &data[..4] != b"ASH2"
        || u32::from_le_bytes(data[4..8].try_into()?) != 56
        || u32::from_le_bytes(data[8..12].try_into()?) != 84
    {
        return Err("RVS fixture mesh shape".into());
    }
    let vertices: Vec<[f32; 12]> = data[12..12 + 56 * 48]
        .as_chunks::<48>()
        .0
        .iter()
        .map(|b| std::array::from_fn(|i| read_f32(b, i)))
        .collect();
    let indices = &data[12 + 56 * 48..];
    for face in 0..14usize {
        let k = face * 4;
        let expected = [k, k + 1, k + 2, k, k + 2, k + 3];
        for (j, index) in expected.into_iter().enumerate() {
            let at = (face * 6 + j) * 4;
            if u32::from_le_bytes(indices[at..at + 4].try_into()?) != index as u32 {
                return Err("RVS face identity".into());
            }
        }
        if vertices[k..k + 4].iter().any(|v| {
            v.iter().any(|x| !x.is_finite())
                || v[3..6] != vertices[k][3..6]
                || v[9..] != vertices[k][9..]
        }) {
            return Err("RVS face attributes".into());
        }
    }
    Ok(vertices)
}
fn pos(v: &[f32; 12]) -> Vec3 {
    [v[0], v[1], v[2]]
}
fn bary(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<[f32; 3]> {
    let u = sub(b, a);
    let v = sub(c, a);
    let q = sub(p, a);
    let (uu, uv, vv, qu, qv) = (dot(u, u), dot(u, v), dot(v, v), dot(q, u), dot(q, v));
    let den = uu * vv - uv * uv;
    if den.abs() < 1e-9 {
        return None;
    }
    let x = (qu * vv - qv * uv) / den;
    let y = (qv * uu - qu * uv) / den;
    let w = [1. - x - y, x, y];
    if w.iter().all(|v| (-0.02..=1.02).contains(v)) {
        Some(w)
    } else {
        None
    }
}
fn diffuse(p: Vec3, face: &[[f32; 12]]) -> Option<Vec3> {
    for tri in [[0, 1, 2], [0, 2, 3]] {
        let [a, b, c] = tri.map(|i| &face[i]);
        if let Some(weights) = bary(p, pos(a), pos(b), pos(c)) {
            return Some(std::array::from_fn(|k| {
                ((weights[0] * a[6 + k] + weights[1] * b[6 + k] + weights[2] * c[6 + k])
                    * (1. - a[10]))
                    .clamp(0., 1.)
            }));
        }
    }
    None
}
fn percentile(v: &[f64], p: usize) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[(s.len() - 1) * p / 100]
}
pub fn run(
    packet: &Path,
    fixture: &Path,
    tiled: bool,
    stress_count: usize,
    compacted: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let (w, h) = (1280usize, 720usize);
    let n = w * h;
    if std::fs::metadata(packet)?.len() != (n * 48) as u64 {
        return Err("RVS packet size".into());
    }
    let data = std::fs::read(packet)?;
    let geo = &data[n * 16..n * 32];
    let tags = &data[n * 32..];
    let asset = fixture.join("Assets");
    let scene: Scene = serde_json::from_slice(&std::fs::read(asset.join("CineRoom.scene.json"))?)?;
    if scene.authored_camera.focal != 2.5 {
        return Err("RVS fixture focal".into());
    }
    let [eye, right, up, forward] = scene.authored_camera.basis;
    let vertices = mesh(&asset.join("Room-PBR.ashmesh"))?;
    let authored: Vec<Light> =
        serde_json::from_slice(&std::fs::read(asset.join("CineRoom.scene.lights.json"))?)?;
    let mut lights = Vec::new();
    for l in authored {
        let p = sub(l.position, eye);
        lights.push([dot(p, right), -dot(p, up), dot(p, forward), l.radius]);
        lights.push([l.color[0], l.color[1], l.color[2], l.lumens]);
    }
    // Controlled workload extension only, not authored scene light state.
    if stress_count != 0 {
        if !matches!(stress_count, 4 | 8) || lights.len() != 4 {
            return Err("RVS stress light count".into());
        }
        let base = lights.clone();
        while lights.len() < stress_count * 2 {
            let k = lights.len() / 2;
            let mut pos = base[(k % 2) * 2];
            pos[0] += (k as f32 - 3.5) * 0.19;
            pos[1] += (k % 3) as f32 * 0.11;
            pos[2] += (k as f32 - 2.) * 0.15;
            let mut color = base[(k % 2) * 2 + 1];
            color[3] *= 0.55;
            lights.extend([pos, color]);
        }
    }
    let mut guides = Vec::with_capacity(n);
    let mut receivers = 0;
    for i in 0..n {
        let gb = &geo[i * 16..i * 16 + 16];
        let tb = &tags[i * 16..i * 16 + 16];
        let geometry: [f32; 4] = std::array::from_fn(|k| read_f32(gb, k));
        let id = read_f32(tb, 0);
        let mut words = [0u32; 12];
        if id != 0. {
            if !id.is_finite()
                || id.fract() != 0.
                || !(1. ..=53.).contains(&id)
                || !(id as usize - 1).is_multiple_of(4)
                || read_f32(tb, 3) != 1.
                || geometry.iter().any(|v| !v.is_finite())
                || geometry[3] <= 0.
            {
                return Err("RVS input face/depth".into());
            }
            let face = id as usize - 1;
            let depth = geometry[3];
            let px = ((i % w) as f32 + 0.5 - w as f32 * 0.5) / (h as f32 * 1.25) * depth;
            let py = ((i / w) as f32 + 0.5 - h as f32 * 0.5) / (h as f32 * 1.25) * depth;
            let world = add(
                add(add(eye, mul(right, px)), mul(up, -py)),
                mul(forward, depth),
            );
            let color = diffuse(world, &vertices[face..face + 4])
                .ok_or_else(|| format!("RVS barycentric outside face {id} pixel {i}"))?;
            for k in 0..4 {
                words[k] = geometry[k].to_bits();
            }
            for k in 0..3 {
                words[4 + k] = color[k].to_bits();
            }
            words[8] = id as u32;
            // Representative protected stripe; never permit interpolated shading here.
            words[9] = u32::from((638..=642).contains(&(i % w)));
            receivers += 1;
        }
        guides.push(words);
    }
    let full = if compacted {
        Some(plusd_vulkan::rvs_resident::run(
            w as u32, h as u32, &guides, &lights, true, false,
        )?)
    } else {
        None
    };
    let report =
        plusd_vulkan::rvs_resident::run(w as u32, h as u32, &guides, &lights, tiled, compacted)?;
    let mut precision = String::new();
    if let Some(full) = full {
        let peak = full
            .base
            .iter()
            .flat_map(|x| x[..3].iter())
            .copied()
            .fold(0f32, f32::max);
        let budget = peak * 0.005;
        let mut max_native = 0f32;
        let mut max_final = 0f32;
        let mut fail_native = 0usize;
        let mut fail_final = 0usize;
        for (i, ((a, b), c)) in full
            .base
            .iter()
            .zip(&report.base)
            .zip(&report.selective)
            .enumerate()
        {
            if guides[i][8] == 0 {
                continue;
            }
            if a[3] != 1. || b[3] != 1. || c[3] < 2. {
                return Err("RVS packed coverage".into());
            }
            let e = (0..3).map(|k| (a[k] - b[k]).abs()).fold(0f32, f32::max);
            let f = (0..3).map(|k| (a[k] - c[k]).abs()).fold(0f32, f32::max);
            max_native = max_native.max(e);
            max_final = max_final.max(f);
            fail_native += usize::from(e > budget);
            fail_final += usize::from(f > budget);
        }
        precision = format!(
            "PACKED vs original full: peak={peak:.8} budget={budget:.8} max_native={max_native:.8} fail_native={fail_native} max_selective={max_final:.8} fail_selective={fail_final} full_native_median_ms={:.6} full_tile_median_ms={:.6} full_local_bytes={}\n",
            percentile(&full.native_ms, 50),
            percentile(&full.selective_ms, 50),
            full.local_bytes
        );
    }
    let mut count = [0usize; 5];
    let mut errs = Vec::new();
    let mut peak = 0f32;
    for (i, (a, b)) in report.base.iter().zip(&report.selective).enumerate() {
        let category = b[3] as usize;
        if category > 4 || b[3] != category as f32 || a.iter().chain(b).any(|v| !v.is_finite()) {
            return Err("RVS output invalid".into());
        }
        count[category] += 1;
        if guides[i][8] == 0 {
            if *a != [0.; 4] || *b != [0.; 4] {
                return Err("RVS background modified".into());
            }
            continue;
        }
        if a[3] != 1. || category < 2 || (guides[i][9] != 0 && category == 3) {
            return Err("RVS fallback contract".into());
        }
        let error = (0..3).map(|k| (a[k] - b[k]).abs()).fold(0., f32::max);
        peak = peak.max(a[..3].iter().copied().fold(0., f32::max));
        if category == 3 {
            errs.push(error);
        } else if error > 1e-7 {
            return Err("RVS native mismatch".into());
        }
    }
    if count[2] + count[3] + count[4] != receivers || errs.is_empty() || count[4] == 0 {
        return Err("RVS coverage".into());
    }
    errs.sort_by(f32::total_cmp);
    let p95 = errs[(errs.len() - 1) * 95 / 100];
    let max = *errs.last().unwrap();
    let fail = errs.iter().filter(|v| **v > peak * 0.005).count();
    let mut actual_anchors = count[2];
    if tiled {
        actual_anchors = 0;
        for y in (0..h).step_by(16) {
            for x in (0..w).step_by(16) {
                for ay in 0..9 {
                    for ax in 0..9 {
                        let (px, py) = (x + 2 * ax, y + 2 * ay);
                        if px < w && py < h && guides[py * w + px][8] != 0 {
                            actual_anchors += 1;
                        }
                    }
                }
            }
        }
    }
    let base = percentile(&report.native_ms, 50);
    let rvs = percentile(&report.selective_ms, 50);
    Ok(format!(
        "{precision}RVS RESIDENT {w}x{h} tiled={tiled} compacted={compacted} stress_count={stress_count} actual_anchor_shades={actual_anchors} lights={} receivers={receivers} native_shades={receivers} anchor_shades={} fallback_shades={} reconstructed={} background={} local_logical_bytes={} AA_BB_exact=true\nreference_peak={peak:.8} p95_abs={p95:.8} max_abs={max:.8} error_gt_half_pct_peak={fail}\nBENCH 20 samples per mode native_median_ms={base:.6} native_p95_ms={:.6} selective_median_ms={rvs:.6} selective_p95_ms={:.6} net_delta_percent={:.2}\nnative_ms={:?}\nselective_ms={:?}",
        lights.len() / 2,
        count[2],
        count[4],
        count[3],
        count[0],
        report.local_bytes,
        percentile(&report.native_ms, 95),
        percentile(&report.selective_ms, 95),
        100. * (rvs / base - 1.),
        report.native_ms,
        report.selective_ms
    ))
}
#[test]
fn barycentric_guard() {
    assert_eq!(
        bary([0.25, 0.25, 0.], [0., 0., 0.], [1., 0., 0.], [0., 1., 0.]),
        Some([0.5, 0.25, 0.25])
    );
    assert!(bary([2., 2., 0.], [0., 0., 0.], [1., 0., 0.], [0., 1., 0.]).is_none());
}
