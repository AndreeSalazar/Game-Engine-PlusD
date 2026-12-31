//! Reusable host policy contracts for PlusD executables. No renderer dependencies.
#![forbid(unsafe_code)]
#[path = "master_cpu/adaptive.rs"]
pub mod adaptive;
#[path = "master_cpu/profile.rs"]
pub mod profile;
#[path = "master_cpu/telemetry.rs"]
pub mod telemetry;

#[path = "master_cpu/memory.rs"]
pub mod memory;
