//! Decision-kernel benchmark. Static reference tile distribution is used
//! to generate mixed, synthetic guides; this is not GPU readback/live classification.
use plusd_rvs::pixel_scales::{Region, Scale, admit};
use std::{
    hint::black_box,
    sync::{
        Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Instant,
};
const WARM: usize = 24;
const SAMPLES: usize = 240;
fn dataset(n: usize) -> Vec<Region> {
    // Proportions from the 32x32 MERIDIAN 4K-reference map (2040 tiles):
    // 1187 native, 71 900, 89 720, 398 480, 295 240.
    (0..n)
        .map(|i| {
            let k = (i * 997) % 2040;
            let (protected, footprint, span, err) = if k < 1187 {
                (true, 500., 0.6, 9.)
            } else if k < 1258 {
                (false, 96., 0.25, 1.8)
            } else if k < 1347 {
                (false, 48., 0.15, 1.2)
            } else if k < 1745 {
                (false, 16., 0.04, 0.8)
            } else {
                (false, 4., 0.01, 0.25)
            };
            Region {
                generation: 7,
                reference_generation: 7,
                protected,
                transparent_or_emissive: false,
                silhouette_or_depth_edge: false,
                disocclusion: false,
                footprint_px: footprint,
                motion_px: 0.01,
                color_span: span,
                guide_error_px: 0.05,
                native_error_rgb8: err,
                stable_frames: 8,
            }
        })
        .collect()
}
fn checksum(rows: &[Region], offset: usize) -> u64 {
    rows.iter().enumerate().fold(0_u64, |acc, (i, r)| {
        let choice = black_box(admit(black_box(*r), Scale::P240, Scale::Native));
        acc.wrapping_add(((offset + i) as u64 + 1).wrapping_mul(choice as u64 + 1))
    })
}
fn serial(rows: &[Region], expected: u64) -> Vec<f64> {
    let mut samples = Vec::with_capacity(SAMPLES);
    for i in 0..WARM + SAMPLES {
        let t = Instant::now();
        let result = checksum(rows, 0);
        let elapsed = t.elapsed();
        assert_eq!(result, expected);
        if i >= WARM {
            samples.push(elapsed.as_secs_f64() * 1e6);
        }
    }
    samples
}
fn parallel(rows: &[Region], workers: usize, expected: u64) -> Vec<f64> {
    let gate = Barrier::new(workers + 1);
    let done = Barrier::new(workers + 1);
    let slots: Vec<AtomicU64> = (0..workers).map(|_| AtomicU64::new(0)).collect();
    let mut samples = Vec::with_capacity(SAMPLES);
    thread::scope(|scope| {
        for (lane, slot) in slots.iter().enumerate() {
            let start = rows.len() * lane / workers;
            let end = rows.len() * (lane + 1) / workers;
            let (gate, done) = (&gate, &done);
            scope.spawn(move || {
                for _ in 0..WARM + SAMPLES {
                    gate.wait();
                    let result = checksum(&rows[start..end], start);
                    slot.store(result, Ordering::Release);
                    done.wait();
                }
            });
        }
        for i in 0..WARM + SAMPLES {
            let t = Instant::now();
            gate.wait();
            done.wait();
            let elapsed = t.elapsed();
            let result = slots
                .iter()
                .fold(0_u64, |s, v| s.wrapping_add(v.load(Ordering::Acquire)));
            assert_eq!(result, expected);
            if i >= WARM {
                samples.push(elapsed.as_secs_f64() * 1e6);
            }
        }
    });
    samples
}
fn summarize(n: usize, workers: usize, mut t: Vec<f64>, expected: u64) {
    t.sort_by(f64::total_cmp);
    let at = |p: f64| t[((t.len() - 1) as f64 * p).round() as usize];
    println!(
        "PIXEL_CPU tiles={n} workers={workers} p50_us={:.3} p95_us={:.3} p99_us={:.3} checksum={expected} samples={SAMPLES}",
        at(0.5),
        at(0.95),
        at(0.99)
    );
}
fn main() {
    println!(
        "reference_distribution synthetic; logical workers, no affinity; includes worker wake/sync"
    );
    for n in [2040, 8160, 32400, 129600] {
        let rows = dataset(n);
        let expected = checksum(&rows, 0);
        summarize(n, 1, serial(&rows, expected), expected);
        for workers in [2, 4, 6, 12] {
            summarize(n, workers, parallel(&rows, workers, expected), expected);
        }
    }
}
