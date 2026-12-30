//! Offline benchmark only. No engine integration, no driver access.
use std::{hint::black_box, path::Path, time::Instant};
type Vertex = [f32; 10];
type Uv = [f32; 3];
type Packed = [f32; 17];
unsafe extern "C" {
    fn plusd_pack_win64(v: *const Vertex, uv: *const Uv, out: *mut Packed, n: usize);
}
fn check(v: &[Vertex], uv: Option<&[Uv]>) {
    assert!(uv.is_none_or(|u| u.len() == v.len()));
}
#[inline(never)]
fn rust_original(v: &[Vertex], uv: Option<&[Uv]>) -> Vec<Packed> {
    v.iter()
        .enumerate()
        .map(|(index, vertex)| {
            let mut result = [0.0; 17];
            result[..10].copy_from_slice(vertex);
            let uv = uv.map_or([-1.0, -1.0, 0.0], |u| u[index]);
            result[14..17].copy_from_slice(&uv);
            result
        })
        .collect()
}
#[inline(never)]
fn rust_into(v: &[Vertex], uv: Option<&[Uv]>, out: &mut [Packed]) {
    check(v, uv);
    assert_eq!(out.len(), v.len());
    match uv {
        Some(u) => {
            for ((v, u), d) in v.iter().zip(u).zip(out) {
                *d = [0.; 17];
                d[..10].copy_from_slice(v);
                d[14..].copy_from_slice(u);
            }
        }
        None => {
            for (v, d) in v.iter().zip(out) {
                *d = [0.; 17];
                d[..10].copy_from_slice(v);
                d[14..].copy_from_slice(&[-1., -1., 0.]);
            }
        }
    }
}
#[inline(never)]
fn rust_fast_alloc(v: &[Vertex], uv: Option<&[Uv]>) -> Vec<Packed> {
    check(v, uv);
    let mut out = Vec::with_capacity(v.len());
    match uv {
        Some(u) => {
            for (v, u) in v.iter().zip(u) {
                let mut d = [0.; 17];
                d[..10].copy_from_slice(v);
                d[14..].copy_from_slice(u);
                out.push(d);
            }
        }
        None => {
            for v in v {
                let mut d = [0.; 17];
                d[..10].copy_from_slice(v);
                d[14..].copy_from_slice(&[-1., -1., 0.]);
                out.push(d);
            }
        }
    }
    out
}
#[inline(never)]
fn rust_spare_alloc(v: &[Vertex], uv: Option<&[Uv]>) -> Vec<Packed> {
    check(v, uv);
    let mut out = Vec::<Packed>::with_capacity(v.len());
    let dst = &mut out.spare_capacity_mut()[..v.len()];
    match uv {
        Some(u) => {
            for ((v, u), slot) in v.iter().zip(u).zip(dst) {
                let mut d = [0.; 17];
                d[..10].copy_from_slice(v);
                d[14..].copy_from_slice(u);
                slot.write(d);
            }
        }
        None => {
            for (v, slot) in v.iter().zip(dst) {
                let mut d = [0.; 17];
                d[..10].copy_from_slice(v);
                d[14..].copy_from_slice(&[-1., -1., 0.]);
                slot.write(d);
            }
        }
    }
    // SAFETY: both branches initialize exactly v.len() spare entries; capacity was reserved.
    unsafe {
        out.set_len(v.len());
    }
    out
}
#[inline(never)]
fn nasm_into(v: &[Vertex], uv: Option<&[Uv]>, out: &mut [Packed]) {
    check(v, uv);
    assert_eq!(out.len(), v.len());
    // SAFETY: checked equal lengths, disjoint Rust borrows, CPU feature checked once before all calls.
    unsafe {
        plusd_pack_win64(
            v.as_ptr(),
            uv.map_or(std::ptr::null(), |u| u.as_ptr()),
            out.as_mut_ptr(),
            v.len(),
        );
    }
}
#[inline(never)]
fn nasm_alloc(v: &[Vertex], uv: Option<&[Uv]>) -> Vec<Packed> {
    check(v, uv);
    let mut out = Vec::<Packed>::with_capacity(v.len());
    // SAFETY: capacity is v.len(), every destination byte is written by the leaf routine;
    // no read before set_len and no alias with source. AVX2 checked before all calls.
    unsafe {
        plusd_pack_win64(
            v.as_ptr(),
            uv.map_or(std::ptr::null(), |u| u.as_ptr()),
            out.as_mut_ptr(),
            v.len(),
        );
        out.set_len(v.len());
    }
    out
}
fn bits(a: &[Packed], b: &[Packed]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits()))
}
fn load(path: &Path) -> (Vec<Vertex>, Vec<Uv>) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[..4], b"ASH2");
    let nv = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    let ni = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
    assert_eq!(b.len(), 12 + nv * 48 + ni * 4);
    let mut v = Vec::with_capacity(nv);
    let mut u = Vec::with_capacity(nv);
    for chunk in b[12..12 + nv * 48].chunks_exact(48) {
        let a: [f32; 12] = std::array::from_fn(|i| {
            f32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap())
        });
        v.push([a[0], a[1], a[2], a[3], a[4], a[5], 438., a[6], a[7], a[8]]);
        u.push([a[9], a[10], a[11]]);
    }
    (v, u)
}
fn time(mode: usize, iters: usize, v: &[Vertex], uv: Option<&[Uv]>, out: &mut [Packed]) -> f64 {
    let start = Instant::now();
    for _ in 0..iters {
        match mode {
            0 => {
                rust_into(black_box(v), black_box(uv), black_box(out));
                black_box(&*out);
            }
            1 => {
                nasm_into(black_box(v), black_box(uv), black_box(out));
                black_box(&*out);
            }
            2 => {
                black_box(rust_original(black_box(v), black_box(uv)));
            }
            3 => {
                black_box(nasm_alloc(black_box(v), black_box(uv)));
            }
            4 => {
                black_box(rust_fast_alloc(black_box(v), black_box(uv)));
            }
            5 => {
                black_box(rust_spare_alloc(black_box(v), black_box(uv)));
            }
            _ => unreachable!(),
        }
    }
    start.elapsed().as_secs_f64() * 1e6 / (iters as f64)
}
fn main() {
    assert!(std::is_x86_feature_detected!("avx2"), "AVX2 unavailable");
    let path = std::env::args_os().nth(1).expect("ASH2 fixture");
    let (source, uvsource) = load(Path::new(&path));
    assert!(!source.is_empty());
    let guard = [f32::from_bits(0x12345678); 17];
    for n in [0, 1, 2, 3, 7, 31, 32, 33, 257] {
        let v = (0..n)
            .map(|i| {
                if i == 0 {
                    [-0., 1., -2., 3., 4., 5., 438., 0., 1., 2.]
                } else {
                    source[i % source.len()]
                }
            })
            .collect::<Vec<_>>();
        let u = (0..n)
            .map(|i| uvsource[i % uvsource.len()])
            .collect::<Vec<_>>();
        for uv in [None, Some(u.as_slice())] {
            let reference = rust_original(&v, uv);
            let mut dst = vec![guard; n + 2];
            nasm_into(&v, uv, &mut dst[1..n + 1]);
            assert!(bits(&reference, &dst[1..n + 1]));
            assert!(bits(&[guard], &dst[..1]));
            assert!(bits(&[guard], &dst[n + 1..]));
            assert!(bits(&reference, &nasm_alloc(&v, uv)));
            assert!(bits(&reference, &rust_fast_alloc(&v, uv)));
            assert!(bits(&reference, &rust_spare_alloc(&v, uv)));
            rust_into(&v, uv, &mut dst[1..n + 1]);
            assert!(bits(&reference, &dst[1..n + 1]));
        }
    }
    println!("EQUIVALENCE 18 boundary cases with canaries + all actual workloads");
    println!(
        "n,uv,iterations,rust_into_us,nasm_into_us,rust_alloc_us,nasm_alloc_us,rust_fast_alloc_us,rust_spare_alloc_us,rust_into_min,nasm_into_min,rust_alloc_min,nasm_alloc_min,rust_fast_min,rust_spare_min"
    );
    for n in [256, 4096, source.len(), 262144, 1048576] {
        let v = (0..n).map(|i| source[i % source.len()]).collect::<Vec<_>>();
        let u = (0..n)
            .map(|i| uvsource[i % uvsource.len()])
            .collect::<Vec<_>>();
        let mut out = vec![[0.; 17]; n];
        let iters = (500_000 / n).clamp(3, 2048);
        for uv in [None, Some(u.as_slice())] {
            let reference = rust_original(&v, uv);
            nasm_into(&v, uv, &mut out);
            assert!(bits(&reference, &out));
            assert!(bits(&reference, &nasm_alloc(&v, uv)));
            assert!(bits(&reference, &rust_fast_alloc(&v, uv)));
            assert!(bits(&reference, &rust_spare_alloc(&v, uv)));
            rust_into(&v, uv, &mut out);
            assert!(bits(&reference, &out));
            let mut samples: [Vec<f64>; 6] = std::array::from_fn(|_| Vec::new());
            for r in 0..8 {
                let order = if r % 2 == 0 {
                    [0, 1, 2, 3, 4, 5]
                } else {
                    [5, 4, 3, 2, 1, 0]
                };
                for mode in order {
                    samples[mode].push(time(mode, iters, &v, uv, &mut out));
                }
            }
            for s in &mut samples {
                s.sort_by(f64::total_cmp);
            }
            let med = samples.each_ref().map(|s| (s[3] + s[4]) / 2.);
            let min = samples.each_ref().map(|s| s[0]);
            println!(
                "{n},{},{iters},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                uv.is_some(),
                med[0],
                med[1],
                med[2],
                med[3],
                med[4],
                med[5],
                min[0],
                min[1],
                min[2],
                min[3],
                min[4],
                min[5]
            );
        }
    }
}
