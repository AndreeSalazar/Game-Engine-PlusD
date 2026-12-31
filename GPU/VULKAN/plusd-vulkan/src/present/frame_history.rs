//! Snapshot of the exact settings of the preceding submitted preview frame.
use super::CameraData;
#[derive(Clone, Copy)]
pub(super) struct FrameHistory {
    pub(super) camera: CameraData,
    pub(super) daylight: [u32; 5],
    pub(super) material_view: u32,
    pub(super) seconds: f32,
    pub(super) actor: [f32; 7],
    pub(super) action: f32,
}
