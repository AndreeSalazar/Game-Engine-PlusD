//! Player impacts, pushes and targeting.
use super::*;

impl Lab {
    pub fn push_view(&mut self, walk: &Walk) -> bool {
        if !self.displayed.is_some_and(|i| self.can_interact(i)) {
            return false;
        }
        let (eye, yaw, pitch) = walk.view();
        let ray = View::from_eye(eye, yaw, pitch).forward;
        let Some(site) = self.displayed.and_then(|index| self.sites[index].as_mut()) else {
            return false;
        };
        let hit = site
            .pieces()
            .filter_map(|p| {
                let distance = if self.cells || self.volume {
                    site.raycast_prism(p.id, eye, ray, 2.8)
                } else {
                    slab(p.bounds(), eye, ray).filter(|d| *d <= 2.8)
                };
                distance.map(|d| (p.id, d))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((id, _)) = hit
            && let Some(impulse) = Impulse::new([ray[0], 0.0, ray[2]], 430.0)
        {
            let moved = site.push(id, impulse);
            self.poses_dirty |= moved;
            if moved && let Some(index) = self.displayed {
                self.role_dirty[index] = true;
            }
            return moved;
        }
        false
    }

    pub(super) fn apply_impact(
        &mut self,
        scene: &Scene,
        point: [f32; 3],
        cut_point: [f32; 3],
        target: usize,
    ) -> BreakReport {
        let Some(index) = self.displayed else {
            return BreakReport::default();
        };
        if !self.can_interact(index) {
            return BreakReport::default();
        }
        self.last_cut = None;
        self.volume_timing_ms = None;
        self.last_impact = Some(point);
        let Some(site) = self.sites[index].as_mut() else {
            return BreakReport::default();
        };
        if matches!(
            site.body_role(target),
            Some(BodyRole::Fixed | BodyRole::Visual)
        ) {
            return BreakReport::default();
        }
        if let Some(pressure) = self.structural_pressure_pa
            && let Some(set) = &self.wall
        {
            for (id, area) in set.asset(index).support_pressure_areas() {
                site.set_support_force(id, pressure * area);
            }
            return BreakReport::default();
        }
        if self.structural_load.is_some() {
            return BreakReport {
                broken_bonds: site.withdraw_support_at(cut_point, -4.2),
                ..Default::default()
            };
        }
        let mut report = site.fracture(point, self.impact_power);
        self.poses_dirty |= report.detached > 0 || report.chipped > 0;
        let parent = site.pieces().nth(target).filter(|p| p.dynamic);
        if self.live_cut
            && self.split_counts[index] < MAX_LIVE_CUTS
            && let Some(set) = self.wall.as_ref().filter(|s| s.procedural())
            && let Some(parent) = parent
            && let Ok([x, y, z]) = Self::origin(scene, index)
        {
            let origin = [x, y, z + 2.20];
            let local = if self.volume
                && let Some(q) = site.orientation_3d(target)
            {
                let pivot = parent.original.center();
                let delta =
                    std::array::from_fn(|i| cut_point[i] - parent.translation[i] - pivot[i]);
                let inverse = [-q[0], -q[1], -q[2], q[3]];
                let relative = rotate(inverse, delta);
                std::array::from_fn(|i| pivot[i] + relative[i] - origin[i])
            } else {
                std::array::from_fn(|i| cut_point[i] - origin[i] - parent.translation[i])
            };
            let wall = self.revisions[index].get_or_insert_with(|| set.asset(index).clone());
            if self.volume {
                let start = Instant::now();
                let variation = self.cut_variation[index]
                    ^ (self.split_counts[index] as u32).wrapping_mul(0x85eb_ca6b);
                let cut = wall.prepare_volumes(
                    target,
                    local,
                    self.profiles,
                    self.impact_power,
                    variation,
                );
                let cooked = Instant::now();
                if let Some(cut) = cut
                    && let Some(specs) = cut.physics(origin)
                    && let Some(ids) = site.split_volumes(
                        target,
                        &specs,
                        cut_point,
                        (0.23 * self.impact_power).min(1.75),
                    )
                {
                    let mut report = wall.commit_volumes(cut, &ids);
                    report["variation"] = serde_json::json!(variation);
                    self.last_cut = Some(report);
                    self.volume_timing_ms = Some([
                        (cooked - start).as_secs_f64() * 1000.0,
                        cooked.elapsed().as_secs_f64() * 1000.0,
                    ]);
                }
            } else if self.cells {
                if let Some(cut) =
                    wall.prepare_cells(target, local, self.profiles, self.impact_power)
                {
                    let specs = cut.physics(origin);
                    if let Some(ids) = site.split_prisms(
                        target,
                        &specs,
                        cut_point,
                        (0.21 * self.impact_power).min(1.65),
                    ) {
                        self.last_cut = Some(wall.commit_cells(cut, &ids));
                    }
                }
            } else if let Some(cut) =
                wall.prepare_cut(target, local, self.profiles, self.impact_power)
            {
                let (children, axis) = cut.physics(origin);
                if let Some(new_id) = site.split_detached(
                    target,
                    children,
                    axis,
                    (0.18 * self.impact_power).min(1.45),
                ) {
                    self.last_cut = Some(wall.commit_cut(cut, new_id));
                }
            }
            if self.last_cut.is_some() {
                self.split_counts[index] += 1;
                self.topology_dirty = true;
                if report.cue.is_none() && parent.material.debris() != Debris::None {
                    report.cue = Some(FractureCue {
                        point: cut_point,
                        debris: parent.material.debris(),
                        strength: (self.impact_power / 6.0).clamp(0.12, 1.0),
                    });
                }
            }
        }
        if let Some(p) = &mut self.proximity {
            let changed = report.detached > 0 || report.chipped > 0 || report.broken_bonds > 0;
            p[index].changed |= changed;
            self.role_dirty[index] |= changed || site.moving() > 0;
        }
        if let Some(cue) = report.cue {
            self.burst = Some((cue, Instant::now()));
        }
        report
    }

    pub fn hit_view(&mut self, scene: &Scene, walk: &Walk) -> BreakReport {
        self.last_cut = None;
        let (eye, yaw, pitch) = walk.view();
        let ray = View::from_eye(eye, yaw, pitch).forward;
        let Some(site) = self
            .displayed
            .filter(|&i| self.can_interact(i))
            .and_then(|i| self.sites[i].as_ref())
        else {
            return BreakReport::default();
        };
        let reach = if self.proximity.is_some() {
            PROX_HIT_M
        } else {
            8.0
        };
        let Some((id, distance)) = site
            .pieces()
            .filter_map(|p| {
                let distance = if self.cells || self.volume {
                    site.raycast_prism(p.id, eye, ray, reach)
                } else {
                    slab(p.bounds(), eye, ray)
                };
                distance.map(|d| (p.id, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            return BreakReport::default();
        };
        let point = std::array::from_fn(|i| eye[i] + ray[i] * (distance - 0.22).max(0.0));
        let cut_point = std::array::from_fn(|i| eye[i] + ray[i] * distance);
        self.apply_impact(scene, point, cut_point, id)
    }

    pub fn hit_test(&mut self, scene: &Scene, index: usize, ground: f32) -> BreakReport {
        let [x, z] = Self::anchor(scene, index);
        let [dx, dy] = self.preview_hit.offsets();
        let point = [x + dx, ground + dy, z + 2.85];
        let Some(target) = self.sites[index]
            .as_ref()
            .into_iter()
            .flat_map(Structure::pieces)
            .min_by(|a, b| {
                a.bounds()
                    .distance_sq(point)
                    .total_cmp(&b.bounds().distance_sq(point))
            })
        else {
            return BreakReport::default();
        };
        self.apply_impact(scene, point, point, target.id)
    }
}
