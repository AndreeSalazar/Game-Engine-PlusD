//! RVS CPU reference exam, intentionally no window or GPU.
use plusd_rvs::{Color, Guide, Reconstruction};

pub fn run() -> Result<String, Box<dyn std::error::Error>> {
    let (w, h) = (129usize, 73usize);
    let guide = |x: usize, y: usize| Guide {
        surface: if x < 65 { 1 } else { 2 },
        depth: if x < 65 { 10. } else { 22. },
        normal: [0., 0., 1.],
        protected: (62..=67).contains(&x) || y.is_multiple_of(17),
    };
    let reference = |x: usize, y: usize| -> Color {
        let f = if x < 65 { 0.0 } else { 0.25 };
        [f + x as f32 / 256., y as f32 / 128., 0.5]
    };
    let guides: Vec<_> = (0..h)
        .flat_map(|y| (0..w).map(move |x| guide(x, y)))
        .collect();
    let anchors: Vec<_> = (0..h)
        .step_by(2)
        .flat_map(|y| (0..w).step_by(2).map(move |x| reference(x, y)))
        .collect();
    let frame = Reconstruction::new(w, h, &guides, &anchors, 1, 1).ok_or("RVS packet rejected")?;
    let stale =
        Reconstruction::new(w, h, &guides, &anchors, 2, 1).ok_or("RVS stale packet shape")?;
    let (mut reconstructed, mut native) = (0usize, 0usize);
    let mut max_error = 0.0_f32;
    for y in 0..h {
        for x in 0..w {
            if stale.pixel(x, y).is_some() {
                return Err("stale reference accepted".into());
            }
            match frame.pixel(x, y) {
                Some(c) => {
                    if guide(x, y).protected {
                        return Err("protected pixel reconstructed".into());
                    }
                    let expected = reference(x, y);
                    for i in 0..3 {
                        max_error = max_error.max((c[i] - expected[i]).abs());
                    }
                    reconstructed += 1;
                }
                None => native += 1,
            }
        }
    }
    if max_error > 1e-7 || reconstructed == 0 || native == 0 {
        return Err("RVS oracle mismatch".into());
    }
    Ok(format!(
        "RVS CPU ORACLE: {w}x{h}; anchors={}; accepted={reconstructed}; native_required={native}; max_abs_error={max_error}; stale_rejected={}; gpu_executed=false",
        anchors.len(),
        w * h
    ))
}

#[test]
fn exam() {
    assert!(run().is_ok());
}

/// Compare every GPU acceptance flag and RGB against the CPU implementation.
pub fn run_gpu() -> Result<String, Box<dyn std::error::Error>> {
    if std::env::var("PLUSD_RVS_EDGE_SAMPLE_EXAM").as_deref() == Ok("1") {
        return gpu_edge_exam();
    }
    let mut lines = Vec::new();
    for (w, h, variant, fresh) in [
        (129usize, 73usize, 0, true),
        (128, 72, 1, true),
        (17, 11, 2, true),
        (129, 73, 0, false),
        (1920, 1080, 3, true),
    ] {
        let mut guides: Vec<_> = (0..h)
            .flat_map(|y| {
                (0..w).map(move |x| Guide {
                    surface: if x < w / 2 { 1 } else { 2 },
                    depth: if x < w / 2 { 10. } else { 22. },
                    normal: [0., 0., 1.],
                    protected: x.abs_diff(w / 2) <= 2 || y.is_multiple_of(17),
                })
            })
            .collect();
        let mut anchors: Vec<Color> = (0..h)
            .step_by(2)
            .flat_map(|y| {
                (0..w).step_by(2).map(move |x| {
                    [
                        x as f32 / 2048.,
                        y as f32 / 2048.,
                        if x < w / 2 { 0.25 } else { 0.5 },
                    ]
                })
            })
            .collect();
        if variant == 1 {
            guides[8 * w + 8].surface = 0;
            guides[12 * w + 12].normal = [1., 0., 0.];
            guides[16 * w + 16].depth = f32::NAN;
            guides[20 * w + 20].normal = [0., 0., f32::INFINITY];
            anchors[3 * w.div_ceil(2) + 3][0] = f32::NAN;
            anchors[5 * w.div_ceil(2) + 5][0] = -0.5;
        }
        if variant == 2 {
            guides[2 * w + 2].depth += 0.2;
            guides[6 * w + 6].normal = [0., 1., 0.];
        }
        let geo: Vec<_> = guides
            .iter()
            .map(|g| [g.normal[0], g.normal[1], g.normal[2], g.depth])
            .collect();
        let tags: Vec<_> = guides
            .iter()
            .map(|g| [g.surface, u32::from(g.protected), 0, 0])
            .collect();
        let colors: Vec<_> = anchors.iter().map(|c| [c[0], c[1], c[2], 0.]).collect();
        let cpu = Reconstruction::new(w, h, &guides, &anchors, 1, u64::from(fresh))
            .ok_or("CPU packet")?;
        let (out, ms) =
            plusd_vulkan::rvs_probe::run(w as u32, h as u32, &colors, &geo, &tags, fresh)?;
        let mut accepted = 0;
        let mut max_error = 0.0f32;
        for (i, p) in out.iter().enumerate() {
            match cpu.pixel(i % w, i / w) {
                Some(c) => {
                    if p[3] != 1. || p[..3].iter().any(|x| !x.is_finite()) {
                        return Err(format!("RVS flag mismatch at {i}").into());
                    }
                    for k in 0..3 {
                        max_error = max_error.max((c[k] - p[k]).abs());
                    }
                    accepted += 1;
                }
                None => {
                    if *p != [0.; 4] {
                        return Err(format!("RVS unsafe acceptance at {i}").into());
                    }
                }
            }
        }
        if max_error > 1e-6
            || (fresh && (accepted == 0 || accepted == w * h))
            || (!fresh && accepted != 0)
        {
            return Err("RVS GPU oracle mismatch".into());
        }
        lines.push(format!("{w}x{h} variant={variant} fresh={fresh} anchors={} accepted={accepted} native={} max_error={max_error} dispatch_ms={ms:.6}",anchors.len(),w*h-accepted));
    }
    Ok(format!(
        "RVS GPU ORACLE: GPU executed; no renderer change\n{}",
        lines.join("\n")
    ))
}

fn gpu_edge_exam() -> Result<String, Box<dyn std::error::Error>> {
    use plusd_vulkan::rvs_probe::run_edge_samples;
    let mut lines = Vec::new();
    for (w, h, phase) in [
        (127, 73, 0),
        (127, 73, 7),
        (385, 217, 15),
        (1920, 1080, 0),
        (1920, 1080, 5),
        (1920, 1080, 10),
        (1920, 1080, 15),
    ] {
        let a = run_edge_samples(w, h, phase, true)?;
        let b = run_edge_samples(w, h, phase, false)?;
        let mut samples = 0u64;
        for (i, (x, y)) in a.pixels.iter().zip(&b.pixels).enumerate() {
            if x[..3] != y[..3] || x[3] != 16. || !matches!(y[3], 1. | 16.) {
                return Err(
                    format!("edge sample mismatch at {w}x{h} phase={phase} index={i}").into(),
                );
            }
            samples += y[3] as u64;
        }
        let full = u64::from(w) * u64::from(h) * 16;
        if samples >= full || samples <= full / 16 {
            return Err("degenerate edge sample candidate".into());
        }
        lines.push(format!("{w}x{h} phase={phase} tiles={} bytes={} cpu_ms={:.6} sample_count={samples}/{full} full_gpu_ms={:.6} selective_gpu_ms={:.6} rgb_exact=true",b.selected_tiles,b.mask_bytes,b.cpu_ms,a.gpu_ms,b.gpu_ms));
    }
    Ok(format!(
        "EDGE SAMPLE GPU ORACLE: analytic geometry, actual subpixel samples, not gameplay\n{}",
        lines.join("\n")
    ))
}
