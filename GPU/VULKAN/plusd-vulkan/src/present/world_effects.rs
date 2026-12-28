//! Bounded world-space particle channel.
use super::Present;
impl<W> Present<W> {
    /// Bounded independent world emitters, without replacing the historical
    /// single fracture/snow/boot channels.
    pub fn set_world_bursts(
        &mut self,
        values: &[super::WorldBurst],
    ) -> Result<(), crate::core::Error> {
        if let Some(t) = self.terrain.as_mut() {
            t.world_bursts.fill(None);
            for (slot, b) in t
                .world_bursts
                .iter_mut()
                .zip(values.iter().copied().filter(|value| {
                    let b = &value.burst;
                    (0.25..=32.0).contains(&value.scale)
                        && value.flavor <= 3
                        && b.origin.iter().all(|v| v.is_finite())
                        && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                        && b.ground.is_finite()
                        && b.ground <= b.origin[1]
                        && (0.0..2.5).contains(&b.seconds)
                        && (0.01..=1.0).contains(&b.strength)
                }))
            {
                *slot = Some(b);
            }
            // Coast has no winter pipeline by default. Allocate only when the
            // first valid emitter arrives; preserve it through resize.
            if t.frame.snow.is_none() && t.world_bursts.iter().any(Option::is_some) {
                t.frame.snow = Some(crate::pipeline::Pipeline::new_snow(
                    &self.device,
                    self.swapchain.format(),
                    t.frame.geometry.view,
                    &t.previous_pose,
                )?);
                eprintln!("WORLD_VFX_PIPELINE ready");
            }
        }
        Ok(())
    }
}
