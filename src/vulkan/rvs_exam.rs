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
