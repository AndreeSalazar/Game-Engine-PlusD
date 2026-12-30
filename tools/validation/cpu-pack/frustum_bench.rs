use std::{hint::black_box, path::Path, time::Instant};
type ShadowCameraData = [[f32; 4]; 4];
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Coverage {
    Outside,
    Partial,
    Inside,
}
#[derive(Clone, Copy)]
struct Batch {
    lo: [f32; 3],
    hi: [f32; 3],
    bounded: bool,
}
include!(env!("PLUSD_FRUSTUM_ORACLE"));
type Planes = [[f64; 4]; 3];
unsafe extern "C" {
    fn plusd_frustum_sides_win64(
        n: *const Planes,
        a: *const Planes,
        c: *const [f64; 3],
        h: *const [f64; 3],
    ) -> u32;
}
struct Prepared {
    camera: ShadowCameraData,
    valid: bool,
    perspective: bool,
    n: Planes,
    a: Planes,
}
impl Prepared {
    fn new(camera: ShadowCameraData) -> Self {
        let aspect = f64::from(camera[0][3]);
        let focal = f64::from(camera[1][3]);
        let valid = camera.iter().flatten().all(|v| v.is_finite());
        let perspective = aspect > 0. && focal > 0. && camera[2][3] >= 0.;
        let n = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let axis = 1 + j / 2;
                let scale = if axis == 1 {
                    aspect / focal
                } else {
                    1. / focal
                };
                scale * f64::from(camera[3][i])
                    + if j % 2 == 0 { -1. } else { 1. } * f64::from(camera[axis][i])
            })
        });
        let a = n.map(|r| r.map(f64::abs));
        Self {
            camera,
            valid,
            perspective,
            n,
            a,
        }
    }
    #[inline(never)]
    fn coverage(&self, b: &Batch, native: bool) -> Coverage {
        if !b.bounded || !self.valid {
            return Coverage::Partial;
        }
        // Ortho and invalid projection remain in the unchanged oracle.
        if !self.perspective {
            return b.coverage(&self.camera);
        }
        let c: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(b.lo[i]) + f64::from(b.hi[i])) * 0.5 - f64::from(self.camera[0][i])
        });
        let h: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(b.hi[i]) - f64::from(b.lo[i])) * 0.5
                + (f64::from(
                    b.lo[i]
                        .abs()
                        .max(b.hi[i].abs())
                        .max(self.camera[0][i].abs()),
                ) * 1e-6)
                    .max(0.05)
        });
        let mid: f64 = (0..3).map(|i| c[i] * f64::from(self.camera[3][i])).sum();
        let rad: f64 = (0..3)
            .map(|i| h[i] * f64::from(self.camera[3][i].abs()))
            .sum();
        let near = f64::from(self.camera[2][3]).max(0.);
        let far = f64::from(self.camera[3][3]);
        if mid + rad < near || mid - rad > far {
            return Coverage::Outside;
        }
        let depth_inside = mid - rad >= near && mid + rad <= far;
        let sides = if native {
            // SAFETY: caller checks AVX; fixed-size, immutable, initialized disjoint arrays.
            unsafe { plusd_frustum_sides_win64(&self.n, &self.a, &c, &h) }
        } else {
            let mut fully = true;
            for j in 0..4 {
                let m: f64 = (0..3).map(|i| c[i] * self.n[i][j]).sum();
                let r: f64 = (0..3).map(|i| h[i] * self.a[i][j]).sum();
                if m + r < 0. {
                    return Coverage::Outside;
                }
                fully &= m - r >= 0.;
            }
            if fully { 2 } else { 1 }
        };
        match sides {
            0 => Coverage::Outside,
            2 if depth_inside => Coverage::Inside,
            _ => Coverage::Partial,
        }
    }
}
fn load(p: &Path) -> Vec<Batch> {
    let bytes = std::fs::read(p).unwrap();
    assert_eq!(&bytes[..4], b"ASH2");
    let word = |off| u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
    let nv = word(4);
    let ni = word(8);
    assert_eq!(bytes.len(), 12 + nv * 48 + ni * 4);
    let mut out = vec![];
    for i in (0..ni).step_by(384) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for j in i..(i + 384).min(ni) {
            let v = word(12 + nv * 48 + j * 4);
            assert!(v < nv);
            for k in 0..3 {
                let a = f32::from_bits(word(12 + v * 48 + k * 4) as u32);
                assert!(a.is_finite());
                lo[k] = lo[k].min(a);
                hi[k] = hi[k].max(a);
            }
        }
        out.push(Batch {
            lo,
            hi,
            bounded: true,
        });
    }
    out
}
fn main() {
    assert!(std::is_x86_feature_detected!("avx2"));
    let p = std::env::args_os().nth(1).unwrap();
    let mut boxes = vec![];
    for file in std::fs::read_dir(p).unwrap() {
        let path = file.unwrap().path();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("loading-")
            && path.extension().is_some_and(|x| x == "ashmesh")
        {
            boxes.extend(load(&path));
        }
    }
    assert!(!boxes.is_empty());
    let real = boxes.len();
    // Independent adversarial bounds: edge intersections, large coordinates and unbounded.
    for i in 0..1024 {
        let x = (i as f32 - 512.) * 0.03125;
        boxes.push(Batch {
            lo: [x, -0.01, 0.1],
            hi: [x + 0.02, 0.01, 1.],
            bounded: i % 47 != 0,
        });
    }
    boxes.push(Batch {
        lo: [1e20; 3],
        hi: [1e20; 3],
        bounded: true,
    });
    let mut cameras = (0..360)
        .map(|i| {
            let a = (i as f32).to_radians();
            [
                [0., 1.5, 0., 16. / 9.],
                [a.cos(), 0., a.sin(), 1.2],
                [0., 1., 0., if i % 11 == 0 { -1. } else { 0.1 }],
                [-a.sin(), 0., a.cos(), 150.],
            ]
        })
        .collect::<Vec<_>>();
    let mut nan = cameras[1];
    nan[1][3] = f32::NAN;
    cameras.push(nan);
    let mut zero = cameras[1];
    zero[1][3] = 0.;
    cameras.push(zero);
    let mut negative = cameras[1];
    negative[0][3] = -1.;
    cameras.push(negative);
    let mut counts = [0usize; 3];
    for cam in &cameras {
        let prep = Prepared::new(*cam);
        for b in &boxes {
            let want = b.coverage(cam);
            assert_eq!(want, prep.coverage(b, false));
            assert_eq!(want, prep.coverage(b, true));
            counts[want as usize] += 1;
        }
    }
    println!(
        "real_bounds={real},total_bounds={},comparisons={},outside={},partial={},inside={}",
        boxes.len(),
        boxes.len() * cameras.len(),
        counts[0],
        counts[1],
        counts[2]
    );
    println!("round,mode,ns_per_box,digest");
    for round in 0..6 {
        for m in if round % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] } {
            let t = Instant::now();
            let mut sum = 0usize;
            for cam in &cameras {
                let c = black_box(cam);
                let prepared = Prepared::new(*c);
                for b in black_box(&boxes[..real]) {
                    let result = if m == 0 {
                        b.coverage(c)
                    } else {
                        prepared.coverage(b, m == 2)
                    };
                    sum = sum.wrapping_add(result as usize);
                }
            }
            println!(
                "{round},{m},{:.3},{}",
                t.elapsed().as_nanos() as f64 / (real * cameras.len()) as f64,
                black_box(sum)
            );
        }
    }
}
