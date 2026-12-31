//! Backend-neutral contracts for artistic effects, not game simulation.
#![forbid(unsafe_code)]
pub mod budget;
pub mod motion;
pub mod pool;

pub type Vec3 = [f32; 3];
