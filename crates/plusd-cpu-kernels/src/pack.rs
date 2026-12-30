//! CPU vertex packing experiment. Only the opt-in Win64 leaf routine uses unsafe.
use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    time::Instant,
};
pub type Vertex = [f32; 10];
pub type Uv = [f32; 3];
pub type Packed = [f32; 17];
const RETAIN_BYTES: usize = 8 * 1024 * 1024;
thread_local! {static SCRATCH:RefCell<Vec<Packed>>=const{RefCell::new(Vec::new())};}
#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Rust,
    ReuseRust,
    Nasm,
    ReuseNasm,
}
impl Mode {
    fn from_env() -> Self {
        match std::env::var("PLUSD_CPU_PACK").as_deref() {
            Ok("reuse-rust") => Self::ReuseRust,
            Ok("nasm") => Self::Nasm,
            Ok("reuse-nasm") => Self::ReuseNasm,
            _ => Self::Rust,
        }
    }
    fn reuse(self) -> bool {
        matches!(self, Self::ReuseRust | Self::ReuseNasm)
    }
    fn effective(self) -> Self {
        if matches!(self, Self::Nasm | Self::ReuseNasm) && !nasm_available() {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("PlusD CPU pack: NASM/AVX2 unavailable, Rust fallback"));
            return if self.reuse() {
                Self::ReuseRust
            } else {
                Self::Rust
            };
        }
        self
    }
}
fn nasm_available() -> bool {
    #[cfg(plusd_nasm_win64)]
    {
        crate::ffi::available()
    }
    #[cfg(not(plusd_nasm_win64))]
    {
        false
    }
}
fn rust_original(v: &[Vertex], uv: Option<&[Uv]>) -> Vec<Packed> {
    v.iter()
        .enumerate()
        .map(|(i, vertex)| {
            let mut r = [0.; 17];
            r[..10].copy_from_slice(vertex);
            r[14..].copy_from_slice(&uv.map_or([-1., -1., 0.], |u| u[i]));
            r
        })
        .collect()
}
fn rust_into(v: &[Vertex], uv: Option<&[Uv]>, out: &mut [Packed]) {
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
pub struct PackedLease {
    data: Vec<Packed>,
    reuse: bool,
}
impl Deref for PackedLease {
    type Target = [Packed];
    fn deref(&self) -> &Self::Target {
        &self.data
    }
}
impl DerefMut for PackedLease {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}
impl Drop for PackedLease {
    fn drop(&mut self) {
        if self.reuse && self.data.capacity() <= RETAIN_BYTES / std::mem::size_of::<Packed>() {
            let mut data = std::mem::take(&mut self.data);
            data.clear();
            let _ = SCRATCH.try_with(|s| {
                if let Ok(mut old) = s.try_borrow_mut()
                    && old.capacity() < data.capacity()
                {
                    *old = data;
                }
            });
        }
    }
}
fn pack_mode(v: &[Vertex], uv: Option<&[Uv]>, requested: Mode) -> PackedLease {
    assert!(uv.is_none_or(|u| u.len() == v.len()));
    let mode = requested.effective();
    let reuse = mode.reuse();
    let mut data = if reuse {
        SCRATCH
            .try_with(|s| std::mem::take(&mut *s.borrow_mut()))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    match mode {
        Mode::Rust => data = rust_original(v, uv),
        Mode::ReuseRust => {
            data.resize(v.len(), [0.; 17]);
            rust_into(v, uv, &mut data);
        }
        Mode::Nasm | Mode::ReuseNasm => {
            #[cfg(plusd_nasm_win64)]
            if !crate::ffi::pack(v, uv, &mut data, reuse) {
                data = rust_original(v, uv);
            }
            #[cfg(not(plusd_nasm_win64))]
            {
                data = rust_original(v, uv);
            }
        }
    }
    PackedLease { data, reuse }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackError {
    UvLength,
}
pub fn try_pack_mode(
    v: &[Vertex],
    uv: Option<&[Uv]>,
    mode: Mode,
) -> Result<PackedLease, PackError> {
    if uv.is_some_and(|u| u.len() != v.len()) {
        return Err(PackError::UvLength);
    }
    Ok(pack_mode(v, uv, mode))
}
pub fn pack(v: &[Vertex], uv: Option<&[Uv]>) -> Result<PackedLease, PackError> {
    let requested = Mode::from_env();
    let start = std::env::var_os("PLUSD_CPU_PACK_AUDIT")
        .is_some()
        .then(Instant::now);
    let out = try_pack_mode(v, uv, requested)?;
    if let Some(timer) = start {
        eprintln!(
            "C07_CPU_PACK mode={:?} vertices={} uv={} elapsed_ns={}",
            requested.effective(),
            v.len(),
            uv.is_some(),
            timer.elapsed().as_nanos()
        );
    }
    Ok(out)
}
#[test]
fn rejects_unequal_uv() {
    assert!(matches!(
        try_pack_mode(&[[0.; 10]], Some(&[]), Mode::Nasm),
        Err(PackError::UvLength)
    ));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_modes_bit_identical() {
        for n in [0, 1, 2, 3, 7, 32, 33, 1024, 32768] {
            let v = (0..n)
                .map(|i| [i as f32, -0., 2., 3., 4., 5., 438., 0., 0.5, 1.])
                .collect::<Vec<_>>();
            let u = vec![[0.5, -0., 1.]; n];
            for uv in [None, Some(u.as_slice())] {
                let reference = rust_original(&v, uv);
                for mode in [Mode::Rust, Mode::ReuseRust, Mode::Nasm, Mode::ReuseNasm] {
                    let data = pack_mode(&v, uv, mode);
                    assert!(
                        reference
                            .iter()
                            .zip(data.iter())
                            .all(|(a, b)| a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits()))
                    );
                    assert_eq!(reference.len(), data.len());
                }
            }
        }
    }
}
