//! Perspective AABB classification with reusable conservative f64 planes.
//! No GPU, camera policy or allocation dependencies; invalid inputs fall back to caller.
pub type Camera = [[f32; 4]; 4];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    Outside,
    Partial,
    Inside,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Rust,
    Nasm,
}
pub struct Prepared {
    camera: Camera,
    n: [[f64; 4]; 3],
    a: [[f64; 4]; 3],
    backend: Backend,
}
impl Prepared {
    pub fn new(camera: Camera, requested: Backend) -> Option<Self> {
        let aspect = f64::from(camera[0][3]);
        let focal = f64::from(camera[1][3]);
        if !camera.iter().flatten().all(|v| v.is_finite())
            || aspect <= 0.
            || focal <= 0.
            || camera[2][3] < 0.
        {
            return None;
        }
        let n = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let axis = 1 + j / 2;
                let scale = if axis == 1 {
                    aspect / focal
                } else {
                    1. / focal
                };
                scale * f64::from(camera[3][i])
                    + (if j % 2 == 0 { -1. } else { 1. }) * f64::from(camera[axis][i])
            })
        });
        let a = n.map(|r| r.map(f64::abs));
        #[cfg(plusd_nasm_frustum_win64)]
        let backend = if requested == Backend::Nasm && crate::ffi::available() {
            Backend::Nasm
        } else {
            Backend::Rust
        };
        #[cfg(not(plusd_nasm_frustum_win64))]
        let backend = {
            let _ = requested;
            Backend::Rust
        };
        Some(Self {
            camera,
            n,
            a,
            backend,
        })
    }
    pub fn backend(&self) -> Backend {
        self.backend
    }
    pub fn coverage(&self, lo: [f32; 3], hi: [f32; 3]) -> Option<Coverage> {
        if (0..3).any(|i| !lo[i].is_finite() || !hi[i].is_finite() || lo[i] > hi[i]) {
            return None;
        }
        let c: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(lo[i]) + f64::from(hi[i])) * 0.5 - f64::from(self.camera[0][i])
        });
        let h: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(hi[i]) - f64::from(lo[i])) * 0.5
                + (f64::from(lo[i].abs().max(hi[i].abs()).max(self.camera[0][i].abs())) * 1e-6)
                    .max(0.05)
        });
        let mid: f64 = (0..3).map(|i| c[i] * f64::from(self.camera[3][i])).sum();
        let rad: f64 = (0..3)
            .map(|i| h[i] * f64::from(self.camera[3][i].abs()))
            .sum();
        let near = f64::from(self.camera[2][3]).max(0.);
        let far = f64::from(self.camera[3][3]);
        if mid + rad < near || mid - rad > far {
            return Some(Coverage::Outside);
        }
        let inside = mid - rad >= near && mid + rad <= far;
        let sides = self.sides(&c, &h);
        Some(match sides {
            0 => Coverage::Outside,
            2 if inside => Coverage::Inside,
            _ => Coverage::Partial,
        })
    }
    fn sides(&self, c: &[f64; 3], h: &[f64; 3]) -> u32 {
        #[cfg(plusd_nasm_frustum_win64)]
        if self.backend == Backend::Nasm {
            return crate::ffi::frustum_sides(&self.n, &self.a, c, h);
        }
        let mut fully = true;
        for j in 0..4 {
            let m: f64 = (0..3).map(|i| c[i] * self.n[i][j]).sum();
            let r: f64 = (0..3).map(|i| h[i] * self.a[i][j]).sum();
            if m + r < 0. {
                return 0;
            }
            fully &= m - r >= 0.;
        }
        if fully { 2 } else { 1 }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_matches_rust_and_fallback() {
        for angle in 0..360 {
            let a = (angle as f32).to_radians();
            let c = [
                [0., 1., 0., 1.7],
                [a.cos(), 0., a.sin(), 1.2],
                [0., 1., 0., 0.1],
                [-a.sin(), 0., a.cos(), 150.],
            ];
            let r = Prepared::new(c, Backend::Rust).unwrap();
            let n = Prepared::new(c, Backend::Nasm).unwrap();
            #[cfg(plusd_nasm_frustum_win64)]
            if crate::ffi::available() {
                assert_eq!(n.backend(), Backend::Nasm);
            }
            #[cfg(not(plusd_nasm_frustum_win64))]
            assert_eq!(n.backend(), Backend::Rust);
            for i in -128..128 {
                let x = i as f32 * 0.125;
                let lo = [x, -0.1, 0.1];
                let hi = [x + 0.025, 0.1, 10.];
                assert_eq!(r.coverage(lo, hi), n.coverage(lo, hi));
            }
            assert!(r.coverage([f32::NAN; 3], [1.; 3]).is_none());
            assert!(r.coverage([2.; 3], [1.; 3]).is_none());
        }
        assert!(Prepared::new([[0.; 4]; 4], Backend::Nasm).is_none());
    }
}
