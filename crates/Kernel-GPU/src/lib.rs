//! GPU work selection adapted from the indirect coordinator in TELAR 3D.
#![no_std]

/// WGSL terrain selector. Takes a view and validated page records and writes
/// tightly packed indexed draw arguments for the same resident index buffer.
pub const TERRAIN_VISIBILITY: &str = include_str!("../shaders/compute/terrain_visibility.wgsl");
