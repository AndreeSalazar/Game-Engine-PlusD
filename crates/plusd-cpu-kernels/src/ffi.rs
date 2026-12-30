//! Only ABI boundary. Do not put domain, IO, allocation policies or GPU calls here.
#[cfg(plusd_nasm_win64)]
use crate::pack::{Packed, Uv, Vertex};
#[cfg(plusd_nasm_win64)]
unsafe extern "C" {
    fn plusd_pack_win64(v: *const Vertex, uv: *const Uv, out: *mut Packed, n: usize);
}
pub(crate) fn available() -> bool {
    std::is_x86_feature_detected!("avx2")
}
#[cfg(plusd_nasm_win64)]
pub(crate) fn pack(v: &[Vertex], uv: Option<&[Uv]>, out: &mut Vec<Packed>, reuse: bool) -> bool {
    if !available() || uv.is_some_and(|u| u.len() != v.len()) {
        return false;
    }
    if reuse {
        out.resize(v.len(), [0.; 17]);
        // SAFETY: AVX2 detected, UV length same as vertex count, exclusive output resized.
        // The Win64 leaf writes 68 bytes per row, reads exactly 40+12 bytes, no alias.
        unsafe {
            plusd_pack_win64(
                v.as_ptr(),
                uv.map_or(std::ptr::null(), |u| u.as_ptr()),
                out.as_mut_ptr(),
                v.len(),
            );
        }
    } else {
        out.clear();
        out.reserve_exact(v.len());
        // SAFETY: reserved v.len() rows; every byte written by leaf before set_len.
        // CPU checked, no alias between output and source; ABI uses volatile registers only.
        unsafe {
            plusd_pack_win64(
                v.as_ptr(),
                uv.map_or(std::ptr::null(), |u| u.as_ptr()),
                out.as_mut_ptr(),
                v.len(),
            );
            out.set_len(v.len());
        }
    }
    true
}

#[cfg(plusd_nasm_ash2_win64)]
unsafe extern "C" {
    fn plusd_ash2_decode_win64(
        bytes: *const u8,
        vertices: *mut crate::ash::Vertex,
        uv: *mut crate::ash::Uv,
        n: usize,
    ) -> u32;
}
#[cfg(plusd_nasm_ash2_win64)]
pub(crate) fn decode_ash2(
    bytes: &[u8],
    vertices: &mut [crate::ash::Vertex],
    uv: &mut [crate::ash::Uv],
) -> Result<(), crate::ash::DecodeError> {
    use crate::ash::DecodeError;
    if !available()
        || vertices.len() != uv.len()
        || vertices.len().checked_mul(48) != Some(bytes.len())
    {
        return Err(DecodeError::Length);
    }
    // SAFETY: AVX2 checked, exact nonaliasing buffers, 48 bytes input/36+12 output per row.
    // The Win64 leaf tests finite exponent bits before writing a row; only 0/1 returned.
    let ok = unsafe {
        plusd_ash2_decode_win64(
            bytes.as_ptr(),
            vertices.as_mut_ptr(),
            uv.as_mut_ptr(),
            vertices.len(),
        )
    };
    if ok == 1 {
        Ok(())
    } else {
        Err(DecodeError::NonFinite)
    }
}

#[cfg(plusd_nasm_bounds_win64)]
unsafe extern "C" {
    fn plusd_bounds_win64(
        v: *const crate::bounds::Vertex,
        indices: *const u32,
        n: usize,
        out: *mut crate::bounds::Bounds3,
    );
}
#[cfg(plusd_nasm_bounds_win64)]
pub(crate) fn bounds(
    input: &crate::bounds::Indexed<'_>,
    per_batch: usize,
) -> Option<Vec<crate::bounds::Bounds3>> {
    if !available() || per_batch == 0 {
        return None;
    }
    let mut out = Vec::new();
    for chunk in input.indices().chunks(per_batch) {
        let mut result = std::mem::MaybeUninit::<crate::bounds::Bounds3>::uninit();
        // SAFETY: Indexed construction checked finite xyz and every index; chunk nonempty.
        // ABI repr(C) has exactly six f32; leaf writes each, no alias; AVX2 detected.
        unsafe {
            plusd_bounds_win64(
                input.vertices().as_ptr(),
                chunk.as_ptr(),
                chunk.len(),
                result.as_mut_ptr(),
            );
            out.push(result.assume_init());
        }
    }
    Some(out)
}
#[cfg(plusd_nasm_frustum_win64)]
unsafe extern "C" {
    fn plusd_frustum_sides_win64(
        n: *const [[f64; 4]; 3],
        a: *const [[f64; 4]; 3],
        c: *const [f64; 3],
        h: *const [f64; 3],
    ) -> u32;
}
#[cfg(plusd_nasm_frustum_win64)]
pub(crate) fn frustum_sides(
    n: &[[f64; 4]; 3],
    a: &[[f64; 4]; 3],
    c: &[f64; 3],
    h: &[f64; 3],
) -> u32 {
    // SAFETY: Prepared selects this path only with AVX2 detected. Four immutable
    // fixed-size arrays, all initialized; leaf reads exactly those bytes and writes no memory.
    unsafe { plusd_frustum_sides_win64(n, a, c, h) }
}
