//! CPU kernels independent of the renderer. All public interfaces are safe Rust.
#![deny(unsafe_code)]
pub mod ash;
pub mod bounds;
#[cfg(any(
    plusd_nasm_win64,
    plusd_nasm_ash2_win64,
    plusd_nasm_bounds_win64,
    plusd_nasm_frustum_win64
))]
#[allow(unsafe_code)]
mod ffi;
pub mod frustum;
pub mod pack;
