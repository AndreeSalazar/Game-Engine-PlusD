//! Bounded world-space particle channel.
use super::Present;
impl<W> Present<W> {
    pub fn set_smoke_trail(
        &mut self,
        value: Option<super::SmokeTrail>,
    ) -> Result<(), crate::core::Error> {
        if value.is_some_and(|v| !v.valid()) {
            return Err(crate::core::Error::Unsupported(
                "contrato de rastro de humo",
            ));
        }
        if let Some(t) = self.terrain.as_mut() {
            if value.is_some() && t.frame.snow.is_none() {
                t.frame.snow = Some(crate::pipeline::Pipeline::new_snow(
                    &self.device,
                    self.swapchain.format(),
                    t.frame.geometry.view,
                    &t.previous_pose,
                )?);
                eprintln!("SMOKE_TRAIL_PIPELINE ready");
            }
            t.smoke_trail = value;
        }
        Ok(())
    }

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

#[cfg(test)]
mod smoke_tests {
    use super::super::SmokeTrail;

    #[test]
    fn smoke_trail_bounds_are_explicit() {
        let good = SmokeTrail {
            origin: [0.0, 1.0, 2.0],
            radius: 0.2,
            seconds: 1.2,
            strength: 0.9,
            probe_lighting: true,
        };
        assert!(good.valid());
        assert_eq!(SmokeTrail::INSTANCES, 48);
        assert!(
            !SmokeTrail {
                origin: [f32::NAN, 0.0, 0.0],
                ..good
            }
            .valid()
        );
        assert!(
            !SmokeTrail {
                radius: 0.0,
                ..good
            }
            .valid()
        );
        assert!(
            !SmokeTrail {
                seconds: 4.0,
                ..good
            }
            .valid()
        );
        assert!(
            !SmokeTrail {
                strength: 1.1,
                ..good
            }
            .valid()
        );
    }
}
