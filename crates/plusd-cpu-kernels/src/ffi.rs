//! Only ABI boundary. Do not put domain, IO, allocation policies or GPU calls here.
use crate::pack::{Packed, Uv, Vertex};
unsafe extern "C" {
    fn plusd_pack_win64(v: *const Vertex, uv: *const Uv, out: *mut Packed, n: usize);
}
pub(crate) fn available() -> bool {
    std::is_x86_feature_detected!("avx2")
}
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
