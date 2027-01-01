//! Presentation-only post-layer collision correction. No world mutations.
use plusd_animation::{
    CollisionFrame, CollisionRecipe, ContactFrame, Director, JointPalette, Matrix, PoseCollision,
};
pub(super) struct CollisionGuard {
    guard: PoseCollision,
    pose: Vec<Matrix>,
    enabled: bool,
    audit: bool,
    gallery: bool,
    frames: u32,
    hit_frames: u32,
    accepted: u32,
    rejected: u32,
    fallbacks: u32,
    baked_frames: u32,
    before: f32,
    after: f32,
}
impl CollisionGuard {
    pub(super) fn new(d: &Director, recipe: CollisionRecipe) -> Result<Self, &'static str> {
        Ok(Self {
            guard: PoseCollision::new(d, recipe)?,
            pose: vec![[[0.; 4]; 4]; d.pose().len()],
            enabled: std::env::var("PLUSD_ANIMATION_COLLISION").as_deref() != Ok("0"),
            audit: std::env::var_os("PLUSD_ANIMATION_COLLISION_AUDIT").is_some(),
            gallery: std::env::var_os("PLUSD_ANIMATION_COLLISION_GALLERY").is_some(),
            frames: 0,
            hit_frames: 0,
            accepted: 0,
            rejected: 0,
            fallbacks: 0,
            baked_frames: 0,
            before: 0.,
            after: 0.,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply(
        &mut self,
        palette: &JointPalette,
        rows: &mut [[f32; 12]],
        base: &[Matrix],
        baked: bool,
        upper_applied: bool,
        frame: Option<ContactFrame>,
        gallery: bool,
    ) {
        if !self.enabled || (gallery && !self.gallery) {
            return;
        }
        let result = (|| -> Result<_, &'static str> {
            if baked || upper_applied {
                palette.recover_pose(rows, &mut self.pose)?;
            } else {
                if self.pose.len() != base.len() {
                    return Err("collision pose mismatch");
                }
                self.pose.copy_from_slice(base);
            }
            let world = frame.map(|f| CollisionFrame {
                origin: f.origin,
                yaw: f.yaw,
            });
            let report = self.guard.correct(&mut self.pose, world)?;
            if report.accepted > 0 {
                palette.write_selected_rows(&self.pose, rows, self.guard.changed())?;
            }
            Ok(report)
        })();
        self.frames = self.frames.saturating_add(1);
        self.baked_frames = self.baked_frames.saturating_add(u32::from(baked));
        match result {
            Ok(r) => {
                self.hit_frames = self
                    .hit_frames
                    .saturating_add(u32::from(r.before.count > 0));
                self.accepted = self.accepted.saturating_add(r.accepted);
                self.rejected = self.rejected.saturating_add(r.rejected);
                self.before += r.before.total;
                self.after += r.after.total;
            }
            Err(err) => {
                if self.fallbacks == 0 {
                    eprintln!("Animation collision preserved original rows: {err}");
                }
                self.fallbacks = self.fallbacks.saturating_add(1);
            }
        }
        if self.audit && self.frames.is_multiple_of(60) {
            eprintln!(
                "Animation collision frames={} hit={} corrections={} rejected={} fallback={} baked={} before={:.6} after={:.6}",
                self.frames,
                self.hit_frames,
                self.accepted,
                self.rejected,
                self.fallbacks,
                self.baked_frames,
                self.before,
                self.after
            );
        }
    }
}
