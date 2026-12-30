//! C07-L bounded diagnostic: milestones inside process, first presented replay motion.
//! First present is not automatically time-to-interactive.
use std::time::Instant;
pub(super) struct Audit {
    start: Instant,
    enabled: bool,
    first_prepared: bool,
    first_presented: bool,
    pending_motion: Option<u32>,
    motion_presented: bool,
}
impl Audit {
    pub(super) fn new(start: Instant) -> Self {
        Self {
            start,
            enabled: std::env::var("PLUSD_LOAD_AUDIT").as_deref() == Ok("1"),
            first_prepared: false,
            first_presented: false,
            pending_motion: None,
            motion_presented: false,
        }
    }
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }
    pub(super) fn mark(&self, phase: &str) {
        if self.enabled {
            eprintln!(
                "C07_LOAD phase={phase} elapsed_us={}",
                self.start.elapsed().as_micros()
            );
        }
    }
    pub(super) fn prepared(
        &mut self,
        frame: u32,
        before: Option<[f32; 2]>,
        after: Option<[f32; 2]>,
        replay: bool,
    ) {
        if !self.enabled {
            return;
        }
        if !self.first_prepared {
            self.first_prepared = true;
            self.mark("first_scene_prepared");
        }
        if replay
            && frame < 42
            && !self.motion_presented
            && let (Some(a), Some(b)) = (before, after)
            && a.iter().chain(&b).all(|v| v.is_finite())
            && (a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 1e-5
        {
            self.pending_motion = Some(frame);
        }
    }
    pub(super) fn presented(&mut self, frame: u32) {
        if !self.enabled {
            return;
        }
        if !self.first_presented {
            self.first_presented = true;
            self.mark("first_present_returned");
        }
        if !self.motion_presented && self.pending_motion.take() == Some(frame) {
            self.motion_presented = true;
            self.mark("first_scripted_motion_presented");
        }
    }
    pub(super) fn failed_frame(&mut self) {
        self.pending_motion = None;
    }
}
#[test]
fn movement_requires_presented_same_frame() {
    let mut a = Audit {
        start: Instant::now(),
        enabled: true,
        first_prepared: false,
        first_presented: false,
        pending_motion: None,
        motion_presented: false,
    };
    a.prepared(0, Some([0., 0.]), Some([0., 0.1]), true);
    a.failed_frame();
    a.presented(0);
    assert!(!a.motion_presented);
    a.prepared(1, Some([0., 0.]), Some([0., 0.1]), false);
    a.presented(1);
    assert!(!a.motion_presented);
    a.prepared(2, Some([0., 0.]), Some([0., 0.1]), true);
    a.presented(2);
    assert!(a.motion_presented);
}
