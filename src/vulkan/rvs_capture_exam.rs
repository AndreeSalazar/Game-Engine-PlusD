//! Real capture audit. Quantized diffuse IDs are proxies, not geometry identity.
//! A native-reference comparison is an offline diagnostic, never a runtime oracle.
use plusd_rvs::{Color, Guide, Reconstruction};
use std::{collections::HashMap, path::Path};

fn decode(w: usize, h: usize, bytes: &[u8]) -> Result<Vec<[f32; 4]>, &'static str> {
    let n = w.checked_mul(h).ok_or("RVS capture overflow")?;
    if w == 0 || h == 0 || w > 1920 || h > 1080 || bytes.len() != n * 48 {
        return Err("RVS capture extent or packet size");
    }
    let data: Vec<[f32; 4]> = bytes
        .as_chunks::<16>()
        .0
        .iter()
        .map(|p| {
            std::array::from_fn(|k| f32::from_le_bytes(p[k * 4..k * 4 + 4].try_into().unwrap()))
        })
        .collect();
    if data.iter().flatten().any(|v| !v.is_finite()) {
        return Err("RVS capture nonfinite");
    }
    Ok(data)
}

// A guard using ONLY compact anchors and identity proxies, not the native target.
// Conservative 3x3 neighborhood around the lower-left anchor.
fn anchor_span(
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    anchors: &[Color],
    guides: &[Guide],
) -> Option<f32> {
    let (sw, sh) = (w.div_ceil(2), h.div_ceil(2));
    let (ax, ay) = (x / 2, y / 2);
    if ax == 0 || ay == 0 || ax + 1 >= sw || ay + 1 >= sh {
        return None;
    }
    let id = guides[y * w + x].surface;
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for j in ay - 1..=ay + 1 {
        for i in ax - 1..=ax + 1 {
            let g = guides[2 * j * w + 2 * i];
            if g.surface != id || g.protected || id == 0 {
                return None;
            }
            let c = anchors[j * sw + i];
            for k in 0..3 {
                if !c[k].is_finite() || c[k] < 0. {
                    return None;
                }
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
    }
    Some((0..3).map(|k| hi[k] - lo[k]).fold(0f32, f32::max))
}

pub fn run(w: usize, h: usize, path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    run_packet(w, h, path, false)
}
pub fn run_face(w: usize, h: usize, path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    run_packet(w, h, path, true)
}
fn run_packet(
    w: usize,
    h: usize,
    path: &Path,
    face_mode: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    if w == 0
        || h == 0
        || w > 1920
        || h > 1080
        || std::fs::metadata(path)?.len() != (w * h * 48) as u64
    {
        return Err("RVS capture size".into());
    }
    let bytes = std::fs::read(path)?;
    let data = decode(w, h, &bytes)?;
    let n = w * h;
    let (signal, rest) = data.split_at(n);
    let (geo, mat) = rest.split_at(n);
    let mut ids = HashMap::new();
    let mut guides = Vec::with_capacity(n);
    let mut tags = Vec::with_capacity(n);
    let mut receivers = 0;
    for (g, m) in geo.iter().zip(mat) {
        let valid = m[3] == 1. && g[3] > 0. && m[..3].iter().all(|v| *v >= 0.);
        // Exact diffuse proxy, only for comparing the observed light signal.
        // Does NOT prove object identity/material identity across geometry.
        let id = if valid {
            receivers += 1;
            if face_mode
                && (m[0] < 1. || m[0] >= 262144. || m[0].fract() != 0. || m[1] != 0. || m[2] != 0.)
            {
                return Err("invalid authored face ID".into());
            }
            let key = [m[0].to_bits(), m[1].to_bits(), m[2].to_bits()];
            let next = ids.len() as u32 + 1;
            *ids.entry(key).or_insert(next)
        } else {
            0
        };
        guides.push(Guide {
            surface: id,
            depth: g[3],
            normal: [g[0], g[1], g[2]],
            protected: !valid,
        });
        tags.push([id, u32::from(!valid), 0, 0]);
    }
    let mut anchors = Vec::<Color>::new();
    let mut anchor_receivers = 0usize;
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let i = y * w + x;
            let s = signal[i];
            anchors.push([s[0], s[1], s[2]]);
            anchor_receivers += usize::from(tags[i][0] != 0);
        }
    }
    let colors: Vec<_> = anchors.iter().map(|c| [c[0], c[1], c[2], 0.]).collect();
    let cpu = Reconstruction::new(w, h, &guides, &anchors, 1, 1).ok_or("RVS oracle packet")?;
    let (out, ms) = plusd_vulkan::rvs_probe::run(w as u32, h as u32, &colors, geo, &tags, true)?;
    let (repeat, repeat_ms) =
        plusd_vulkan::rvs_probe::run(w as u32, h as u32, &colors, geo, &tags, true)?;
    if out != repeat {
        return Err("RVS A/A GPU mismatch".into());
    }
    let mut accepted = 0usize;
    let mut native = 0usize;
    let mut native_nonanchor = 0usize;
    let mut accepted_nonanchor = 0usize;
    let mut max_oracle = 0f32;
    let mut errors = Vec::new();
    let mut sum = 0f64;
    let mut thresholds = [0usize; 4];
    let limits = [0.002, 0.005, 0.01, 0.02];
    let mut guarded: [Vec<f32>; 4] = std::array::from_fn(|_| Vec::new());
    for (i, p) in out.iter().enumerate() {
        let is_anchor = (i % w).is_multiple_of(2) && (i / w).is_multiple_of(2);
        match cpu.pixel(i % w, i / w) {
            Some(c) => {
                if p[3] != 1. || p[..3].iter().any(|v| !v.is_finite()) || tags[i][0] == 0 {
                    return Err(format!("RVS acceptance mismatch at {i}").into());
                }
                let mut worst = 0f32;
                for k in 0..3 {
                    max_oracle = max_oracle.max((p[k] - c[k]).abs());
                    worst = worst.max((p[k] - signal[i][k]).abs());
                }
                accepted += 1;
                if !is_anchor {
                    accepted_nonanchor += 1;
                    errors.push(worst);
                    sum += f64::from(worst);
                    if let Some(span) = anchor_span(w, h, i % w, i / w, &anchors, &guides) {
                        for (j, limit) in limits.iter().enumerate() {
                            if span <= *limit {
                                guarded[j].push(worst);
                            }
                        }
                    }
                    for (j, limit) in [0.001, 0.005, 0.01, 0.02].into_iter().enumerate() {
                        thresholds[j] += usize::from(worst <= limit);
                    }
                }
            }
            None => {
                if *p != [0.; 4] {
                    return Err(format!("RVS invalid GPU acceptance at {i}").into());
                }
                native += 1;
                if tags[i][0] != 0 && !is_anchor {
                    native_nonanchor += 1;
                }
            }
        }
    }
    if max_oracle > 1e-6 || errors.is_empty() || accepted + native != n {
        return Err("capture exam mismatch".into());
    }
    errors.sort_by(f32::total_cmp);
    let p95 = errors[(errors.len() - 1) * 95 / 100];
    let p99 = errors[(errors.len() - 1) * 99 / 100];
    let peak = *errors.last().unwrap();
    let signal_peak = signal
        .iter()
        .flat_map(|v| v[..3].iter())
        .copied()
        .fold(0f32, f32::max);
    let relative_budget = signal_peak * 0.005;
    let relative_fail = errors.iter().filter(|v| **v > relative_budget).count();
    let mut guard_lines = Vec::new();
    for (limit, mut e) in limits.into_iter().zip(guarded) {
        e.sort_by(f32::total_cmp);
        let (p95, max, bad) = if e.is_empty() {
            (0., 0., 0)
        } else {
            (
                e[(e.len() - 1) * 95 / 100],
                *e.last().unwrap(),
                e.iter().filter(|v| **v > 0.01).count(),
            )
        };
        guard_lines.push(format!("anchor_span={limit:.3} retained={} native_fallback_added={} p95={p95:.8} max={max:.8} error_gt_0.01={bad} relative_fail={}",e.len(),accepted_nonanchor-e.len(),e.iter().filter(|v|**v>relative_budget).count()));
    }
    let guard_report = guard_lines.join("\n");
    Ok(format!(
        "RVS CAPTURE AUDIT {w}x{h} identity_classes={} face_mode={face_mode} receivers={receivers} anchors_total={} anchors_receivers={anchor_receivers} accepted={accepted} accepted_nonanchor={accepted_nonanchor} native_total={native} native_receiver_nonanchor={native_nonanchor}\nGPU CPU max_abs={max_oracle} AA_exact=true dispatch_ms={ms:.6},{repeat_ms:.6}\nSignal reference max_channel abs (reconstructed nonanchors only) mean={:.8} p95={p95:.8} p99={p99:.8} max={peak:.8}\nSignal peak={signal_peak:.8} relative_budget_0.5pct={relative_budget:.8} relative_fail={relative_fail}\nThreshold counts 0.001/0.005/0.01/0.02={thresholds:?}; offline only; confirm face topology and capture quantization\n{guard_report}",
        ids.len(),
        anchors.len(),
        sum / errors.len() as f64
    ))
}

#[test]
fn packet_guard() {
    assert!(decode(0, 1, &[]).is_err());
    assert!(decode(2, 2, &[0; 48]).is_err());
    assert!(decode(1921, 1, &[]).is_err());
    assert_eq!(decode(1, 1, &[0; 48]).unwrap().len(), 3);
    let mut bad = [0u8; 48];
    bad[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(decode(1, 1, &bad).is_err());
}

#[test]
fn anchor_guard_does_not_need_target_color() {
    let g = Guide {
        surface: 1,
        depth: 1.,
        normal: [0., 0., 1.],
        protected: false,
    };
    let guides = vec![g; 49];
    let mut colors = vec![[0.2; 3]; 16];
    assert_eq!(anchor_span(7, 7, 3, 3, &colors, &guides), Some(0.));
    colors[5][0] = 0.7;
    assert_eq!(anchor_span(7, 7, 3, 3, &colors, &guides), Some(0.5));
    assert_eq!(anchor_span(7, 7, 0, 0, &colors, &guides), None);
}
