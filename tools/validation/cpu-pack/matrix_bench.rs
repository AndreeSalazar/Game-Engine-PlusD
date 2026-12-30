//! N03 candidate isolated benchmark vs the actual glam library used by PlusD animation.
use glam::Mat4;
use std::{hint::black_box, path::Path, time::Instant};
type M = [[f32; 4]; 4];
unsafe extern "C" {
    fn plusd_mat4_win64(a: *const M, b: *const M, c: *mut M, n: usize);
}
#[inline(never)]
fn scalar(a: &[M], b: &[M], c: &mut [M]) {
    for ((a, b), c) in a.iter().zip(b).zip(c) {
        for col in 0..4 {
            for row in 0..4 {
                c[col][row] = a[0][row] * b[col][0]
                    + a[1][row] * b[col][1]
                    + a[2][row] * b[col][2]
                    + a[3][row] * b[col][3];
            }
        }
    }
}
#[inline(never)]
fn glam_pack(a: &[M], b: &[M], c: &mut [M]) {
    for ((a, b), c) in a.iter().zip(b).zip(c) {
        *c = (Mat4::from_cols_array_2d(a) * Mat4::from_cols_array_2d(b)).to_cols_array_2d();
    }
}
#[inline(never)]
fn nasm(a: &[M], b: &[M], c: &mut [M]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), c.len());
    // SAFETY: AVX2 checked, equal lengths and disjoint Rust borrows, leaf writes 64 bytes per row.
    unsafe {
        plusd_mat4_win64(a.as_ptr(), b.as_ptr(), c.as_mut_ptr(), a.len());
    }
}
fn load(path: &Path) -> Vec<M> {
    let bytes = std::fs::read(path).unwrap();
    let w = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|a| u32::from_le_bytes(*a))
        .collect::<Vec<_>>();
    assert!(w.len() >= 9);
    let count = w[1] as usize;
    let joints = w[2] as usize;
    let frames = w[3] as usize;
    let start = 9 + 5 * count;
    let len = 12 * joints * frames;
    assert!(joints > 0 && frames > 0 && start + len <= w.len());
    w[start..start + len]
        .as_chunks::<12>()
        .0
        .iter()
        .map(|v| {
            let f = v.map(f32::from_bits);
            // Existing palette carries 3 affine rows; reconstruct 4 homogeneous columns.
            [
                [f[0], f[4], f[8], 0.],
                [f[1], f[5], f[9], 0.],
                [f[2], f[6], f[10], 0.],
                [f[3], f[7], f[11], 1.],
            ]
        })
        .collect()
}
fn err(a: &[M], b: &[M]) -> (f32, f32) {
    let (mut ma, mut mr) = (0f32, 0f32);
    for (x, y) in a
        .iter()
        .flatten()
        .flatten()
        .zip(b.iter().flatten().flatten())
    {
        assert!(x.is_finite() && y.is_finite());
        let d = (x - y).abs();
        ma = ma.max(d);
        mr = mr.max(d / x.abs().max(y.abs()).max(1.));
    }
    (ma, mr)
}
fn main() {
    assert!(std::is_x86_feature_detected!("avx2"));
    let p = std::env::args_os().nth(1).unwrap();
    let src = load(Path::new(&p));
    assert!(!src.is_empty());
    println!(
        "source_mats={},n,scalar_us,glam_us,nasm_us,max_abs_scalar_nasm,max_rel_glam_nasm",
        src.len()
    );
    for n in [1, 32, 128, 1024, 16384] {
        let a = (0..n).map(|i| src[i % src.len()]).collect::<Vec<_>>();
        let b = (0..n)
            .map(|i| src[(i * 17 + 1) % src.len()])
            .collect::<Vec<_>>();
        let mut result = vec![[[0.; 4]; 4]; n];
        let mut reference = result.clone();
        let mut g = result.clone();
        scalar(&a, &b, &mut reference);
        glam_pack(&a, &b, &mut g);
        nasm(&a, &b, &mut result);
        let e = err(&reference, &result);
        let eg = err(&g, &result);
        assert!(e.1 < 2e-6 && eg.1 < 2e-6, "matrix error {e:?} {eg:?}");
        let iters = (300_000 / n).clamp(8, 10_000);
        let mut samples: [Vec<f64>; 3] = std::array::from_fn(|_| vec![]);
        for r in 0..8 {
            let order = if r % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] };
            for mode in order {
                let t = Instant::now();
                for _ in 0..iters {
                    match mode {
                        0 => scalar(black_box(&a), black_box(&b), black_box(&mut result)),
                        1 => glam_pack(black_box(&a), black_box(&b), black_box(&mut result)),
                        _ => nasm(black_box(&a), black_box(&b), black_box(&mut result)),
                    }
                    black_box(&result);
                }
                samples[mode].push(t.elapsed().as_secs_f64() * 1e6 / iters as f64);
            }
        }
        for s in &mut samples {
            s.sort_by(f64::total_cmp);
        }
        let m = samples.each_ref().map(|s| (s[3] + s[4]) / 2.);
        println!(
            "{n},{:.4},{:.4},{:.4},{:.8},{:.8}",
            m[0], m[1], m[2], e.0, eg.1
        );
    }
}
