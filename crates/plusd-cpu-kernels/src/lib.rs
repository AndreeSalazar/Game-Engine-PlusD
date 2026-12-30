//! CPU kernels independent of the renderer. All public interfaces are safe Rust.
#![deny(unsafe_code)]
pub mod ash;
#[cfg(any(plusd_nasm_win64, plusd_nasm_ash2_win64))]
#[allow(unsafe_code)]
mod ffi;
pub mod pack;
