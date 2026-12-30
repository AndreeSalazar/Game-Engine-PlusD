//! CPU kernels independent of the renderer. All public interfaces are safe Rust.
#![deny(unsafe_code)]
#[cfg(plusd_nasm_win64)]
#[allow(unsafe_code)]
mod ffi;
pub mod pack;
