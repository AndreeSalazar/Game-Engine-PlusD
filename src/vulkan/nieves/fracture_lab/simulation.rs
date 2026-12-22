//! Physics stepping and per-frame simulation.
use super::*;

impl Lab {
    pub(super) fn physics_resident(&self, index: usize) -> bool {
        self.proximity
            .as_ref()
            .is_none_or(|p| p[index].bands.phase() != Phase::Distant)
    }

    pub fn simulated_tick(&mut self, scene: &Scene, player: [f32; 2]) {
        let Some(index) = self.displayed.filter(|&i| self.physics_resident(i)) else {
            return;
        };
        let Some(site) = self.sites[index].as_mut() else {
            return;
        };
        if site.moving() > 0 || site.support_active() {
            self.poses_dirty = true;
            let obstacles = [avatar(scene, player)];
            let start = site.support_active().then(Instant::now);
            let before = site.support_failures().len();
            let result = site.step(|p| scene.floor(p), &obstacles);
            if let Some(start) = start {
                self.support_peak_tick_ms = self
                    .support_peak_tick_ms
                    .max(start.elapsed().as_secs_f64() * 1000.0);
            }
            if let Some(failure) = site.support_failures().get(before)
                && let (Some(a), Some(b)) = (
                    site.pieces().nth(failure.ids[0]),
                    site.pieces().nth(failure.ids[1]),
                )
                && a.material.debris() != Debris::None
            {
                let (ac, bc) = (a.original.center(), b.original.center());
                let point = std::array::from_fn(|i| (ac[i] + bc[i]) * 0.5);
                self.burst = Some((
                    FractureCue {
                        point,
                        debris: a.material.debris(),
                        strength: (failure.ratio as f32 * 0.24).clamp(0.15, 0.95),
                    },
                    Instant::now(),
                ));
            }
            self.contacts = self.contacts.saturating_add(result.contacts);
            self.angular_contacts = self
                .angular_contacts
                .saturating_add(result.angular_contacts);
            self.transfers = self.transfers.saturating_add(result.transfers);
            if self.collapse {
                for p in site.pieces().filter(|p| p.dynamic) {
                    self.peak_roll = self.peak_roll.max(p.roll.abs());
                    if self.volume
                        && let Some(q) = site.orientation_3d(p.id)
                    {
                        self.peak_out_of_plane = self
                            .peak_out_of_plane
                            .max(2.0 * q[0].hypot(q[1]).clamp(0.0, 1.0).asin());
                    }
                }
            }
        }
        if self.rubble_roles && self.role_dirty[index] && site.moving() == 0 {
            self.role_dirty[index] = false;
            let retired = site.retire_rubble(|volume, bounds| {
                let span: [f32; 3] = std::array::from_fn(|i| bounds.max[i] - bounds.min[i]);
                let c = bounds.center();
                let low = [
                    [c[0], c[2]],
                    [bounds.min[0], bounds.min[2]],
                    [bounds.min[0], bounds.max[2]],
                    [bounds.max[0], bounds.min[2]],
                    [bounds.max[0], bounds.max[2]],
                ]
                .into_iter()
                .all(|p| scene.floor(p).is_some_and(|y| bounds.max[1] - y <= 0.60));
                if volume <= 0.028 && span[0].max(span[2]) <= 0.75 && low {
                    Some(RetiredRole::Visual)
                } else if volume >= 0.18 {
                    Some(RetiredRole::Fixed)
                } else {
                    None
                }
            });
            if retired > 0 {
                println!("{}", Self::role_data(site));
            }
        }
        if self.snow_reactive {
            self.snow[index].tick(site, |p| scene.floor(p));
        }
    }

    pub fn frame(&mut self, scene: &Scene, player: [f32; 2], now: Instant) {
        let elapsed = self
            .clock
            .replace(now)
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        self.debt = (self.debt + elapsed.min(0.05)).min(0.05);
        let step = 1.0 / STEP_HZ as f32;
        while self.debt >= step {
            self.simulated_tick(scene, player);
            self.debt -= step;
        }
    }
}
