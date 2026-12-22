//! GPU upload, overlays, telemetry and visual effects.
use super::*;

impl Lab {
    pub fn upload(&mut self, gpu: &mut Present<Window>, scene: &Scene) -> Result<(), AnyError> {
        if self.topology_dirty
            && let Some(index) = self.displayed
        {
            self.reload_wall_meshes(gpu, scene, index)?;
            self.poses_dirty = true;
        }
        self.upload_support_overlay(gpu)?;
        if !self.poses_dirty {
            return Ok(());
        }
        let mut poses = [[0.0; 4]; MAX_PIECES];
        let mut rolls = [[0.0; 4]; MAX_PIECES];
        let mut rigid = [[[0.0; 4]; 2]; MAX_PIECES];
        if let Some(site) = self.displayed.and_then(|i| self.sites[i].as_ref()) {
            let opened = self.wall.is_some() && site.pieces().any(|p| p.dynamic);
            for p in site.pieces() {
                if self.volume
                    && let Some(q) = site.orientation_3d(p.id)
                {
                    let [x, y, z] = p.original.center();
                    rigid[p.id] = [[x, y, z, 1.0], q];
                } else if self.collapse && p.roll != 0.0 {
                    let [x, y, _] = p.original.center();
                    let (s, c) = p.roll.sin_cos();
                    rolls[p.id] = [x, y, s, c];
                }
                let detail = !(self.collapse && p.material == Material::Masonry && !p.chipped);
                poses[p.id] = [
                    p.translation[0],
                    p.translation[1],
                    p.translation[2],
                    if opened && p.dynamic && detail && self.chip_mesh.is_some() {
                        4.0
                    } else if opened {
                        3.0
                    } else if p.chipped && self.use_chips {
                        2.0
                    } else {
                        1.0
                    },
                ];
            }
        }
        if let Some(index) = self.displayed
            && self.proximity.is_some()
            && self.sites[index].is_none()
            && let Some(wall) = &self.wall
        {
            for pose in poses.iter_mut().take(wall.asset(index).fragment_count()) {
                pose[3] = 1.0;
            }
        }
        // Retain a prepared CPU mesh, but submit no fractured geometry until it is needed.
        if !self.chip_uploaded
            && poses.iter().any(|p| p[3] == 2.0 || p[3] == 4.0)
            && let Some(chips) = &self.chip_mesh
        {
            gpu.load_world_layer(CHIPPED_LAYER, &chips.vertices, &chips.indices)?;
            self.chip_uploaded = true;
        }
        gpu.set_fracture_poses(&poses);
        if self.volume {
            gpu.set_fracture_rigid(&rigid);
        } else if self.collapse {
            gpu.set_fracture_rolls(&rolls);
        }
        self.poses_dirty = false;
        Ok(())
    }

    pub(super) fn upload_support_overlay(
        &mut self,
        gpu: &mut Present<Window>,
    ) -> Result<(), AnyError> {
        let site = self.displayed.and_then(|i| self.sites[i].as_ref());
        let key = self
            .displayed
            .zip(site.and_then(Structure::support_probe))
            .filter(|_| self.support_overlay)
            .map(|(index, s)| {
                (
                    index,
                    s.input_breaks,
                    s.overload_breaks,
                    s.applied_load_n.to_bits(),
                )
            });
        if self.support_overlay_key == key {
            return Ok(());
        }
        if self.support_overlay_key.take().is_some() {
            gpu.release_world_layer(SUPPORT_LAYER)?;
        }
        let Some(key) = key else {
            return Ok(());
        };
        let Some(site) = site else {
            return Ok(());
        };
        let pieces: Vec<_> = site.pieces().collect();
        let z = pieces
            .iter()
            .map(|p| p.original.max[2])
            .fold(f32::NEG_INFINITY, f32::max)
            + 0.035;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for joint in site
            .support_links()
            .filter(|l| l.alive && l.force_n.abs() > 10.0)
        {
            let [a, b] = joint.ids.map(|i| pieces[i].original.center());
            let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
            let len = dx.hypot(dy);
            if len <= 0.001 {
                continue;
            }
            let ratio = (joint.force_n.abs() / joint.capacity_n) as f32;
            let width = (0.013 + ratio * 0.012).min(0.039);
            let [nx, ny] = [-dy / len * width, dx / len * width];
            let color = if ratio > 1.0 {
                [1.0, 0.045, 0.022]
            } else if ratio > 0.68 {
                [0.98, 0.48, 0.025]
            } else {
                [0.06, 0.74, 0.88]
            };
            let first = vertices.len() as u32;
            for (p, s) in [(a, -1.0), (b, -1.0), (b, 1.0), (a, 1.0)] {
                vertices.push([
                    p[0] + nx * s,
                    p[1] + ny * s,
                    z,
                    0.0,
                    0.0,
                    1.0,
                    12.0,
                    color[0],
                    color[1],
                    color[2],
                ]);
            }
            indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
        if !indices.is_empty() {
            gpu.load_world_layer(SUPPORT_LAYER, &vertices, &indices)?;
        }
        self.support_overlay_key = Some(key);
        Ok(())
    }

    pub(super) fn role_data(site: &Structure) -> serde_json::Value {
        let mut counts = [0; 5];
        for piece in site.pieces() {
            counts[match site.body_role(piece.id).expect("current piece") {
                BodyRole::Attached => 0,
                BodyRole::Active => 1,
                BodyRole::Sleeping => 2,
                BodyRole::Fixed => 3,
                BodyRole::Visual => 4,
            }] += 1;
        }
        serde_json::json!({"type":"nieves_rubble_roles",
            "attached":counts[0],"active":counts[1],"sleeping":counts[2],"fixed":counts[3],
            "visual":counts[4],"colliders":counts[0]+counts[1]+counts[2]+counts[3]})
    }

    pub fn rubble_data(&self, index: usize) -> Option<serde_json::Value> {
        self.sites.get(index)?.as_ref().map(Self::role_data)
    }

    pub fn verify_role_wake(&mut self) -> Result<(), AnyError> {
        let site = self.sites[0].as_mut().ok_or("role check needs the wall")?;
        let first = |target| {
            site.pieces()
                .find(|p| site.body_role(p.id) == Some(target))
                .map(|p| p.id)
                .ok_or("role check did not produce all three settled roles")
        };
        let fixed = first(BodyRole::Fixed)?;
        let visual = first(BodyRole::Visual)?;
        let sleeper = first(BodyRole::Sleeping)?;
        let push = Impulse::new([1.0, 0.0, 0.0], 430.0).unwrap();
        if site.collider_bounds(fixed).is_none()
            || site.collider_bounds(visual).is_some()
            || site.push(fixed, push)
            || site.push(visual, push)
            || !site.push(sleeper, push)
            || site.body_role(sleeper) != Some(BodyRole::Active)
        {
            return Err("fixed, sleeping or visual fragment broke its interaction contract".into());
        }
        println!(
            "{}",
            serde_json::json!({"type":"nieves_role_wake","fixed":fixed,"visual":visual,"awakened":sleeper})
        );
        Ok(())
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        self.displayed
            .and_then(|i| self.sites[i].as_ref())
            .map_or((0, 0, 0), |site| {
                (
                    site.pieces().len(),
                    site.intact_bonds(),
                    site.pieces().filter(|p| p.dynamic).count(),
                )
            })
    }

    pub fn block_walk(&self, scene: &Scene, pos: [f32; 2], obstacles: &mut Vec<Obstacle>) {
        let Some(index) = self.displayed.filter(|&i| self.physics_resident(i)) else {
            return;
        };
        let y = scene.floor(pos).unwrap_or_default();
        if let (Some(index), Some(p)) = (self.displayed, &self.proximity)
            && !p[index].changed
            && p[index].bands.phase() != Phase::Active
        {
            if let Some(b) = p[index]
                .coarse
                .filter(|b| b.max[1] > y + 0.19 && b.min[1] < y + 1.81)
            {
                obstacles.push(Obstacle {
                    min: [b.min[0], b.min[2]],
                    max: [b.max[0], b.max[2]],
                });
            }
            return;
        }
        if let Some(site) = self.sites[index].as_ref() {
            obstacles.extend(
                site.pieces()
                    .filter_map(|p| site.collider_bounds(p.id))
                    .filter(|b| b.max[1] > y + 0.19 && b.min[1] < y + 1.81)
                    .map(|b| Obstacle {
                        min: [b.min[0], b.min[2]],
                        max: [b.max[0], b.max[2]],
                    }),
            );
        }
    }

    pub fn add_snow_marks(
        &self,
        marks: &mut [super::super::rubble::Mark; 16],
        filled: &mut [f32; 16],
    ) {
        if self.snow_reactive
            && let Some(index) = self.displayed
        {
            self.snow[index].insert(marks, filled);
        }
    }

    pub fn snow_mark_count(&self) -> usize {
        self.displayed.map_or(0, |index| self.snow[index].count())
    }

    pub fn rolled_deg(&self) -> f32 {
        self.peak_roll.to_degrees()
    }

    pub fn volume_count(&self) -> usize {
        if !self.volume {
            return 0;
        }
        self.displayed
            .and_then(|i| self.sites[i].as_ref())
            .map_or(0, Structure::volume_count)
    }

    pub fn out_of_plane_deg(&self) -> f32 {
        self.peak_out_of_plane.to_degrees()
    }

    pub fn prism_count(&self) -> usize {
        self.displayed
            .and_then(|i| self.sites[i].as_ref())
            .map_or(0, Structure::prism_count)
    }

    pub fn rest_counts(&self) -> (usize, usize) {
        self.displayed
            .and_then(|i| self.sites[i].as_ref())
            .map_or((0, 0), |site| (site.sleeping(), site.moving()))
    }

    pub fn wake_probe(
        &mut self,
        scene: &Scene,
        player: [f32; 2],
    ) -> Result<serde_json::Value, AnyError> {
        let index = self.displayed.ok_or("missing active collapse")?;
        let site = self.sites[index]
            .as_mut()
            .ok_or("missing collapse physics")?;
        let previous = site.sleeping();
        let p = site
            .pieces()
            .filter(|p| site.is_sleeping(p.id))
            .min_by(|a, b| a.bounds().min[2].total_cmp(&b.bounds().min[2]))
            .ok_or("no resting debris to push; choose a later capture frame")?;
        let before = p.translation;
        let impulse = Impulse::new([0.0, 0.0, -1.0], 430.0).ok_or("invalid wake impulse")?;
        if !site.push(p.id, impulse) || site.is_sleeping(p.id) {
            return Err("sleeping debris did not wake on push".into());
        }
        self.poses_dirty = true;
        for _ in 0..12 {
            self.simulated_tick(scene, player);
        }
        let site = self.sites[index]
            .as_ref()
            .ok_or("missing completed wake probe")?;
        let after = site
            .pieces()
            .nth(p.id)
            .ok_or("reawakened body was lost")?
            .translation;
        Ok(
            serde_json::json!({"id":p.id,"sleeping_before":previous,"woke":true,"probe_ticks":12,
            "offset_before":before,"offset_after":after,"sleeping_after":site.is_sleeping(p.id)}),
        )
    }

    pub fn support_tick_ms(&self) -> Option<f64> {
        self.structural_load.map(|_| self.support_peak_tick_ms)
    }

    pub fn support_data(&self) -> Option<serde_json::Value> {
        let site = self.displayed.and_then(|i| self.sites[i].as_ref())?;
        let s = site.support_probe()?;
        let failures: Vec<_> = site
            .support_failures()
            .iter()
            .map(|f| {
                serde_json::json!({
                    "tick":f.tick, "bond":f.ids, "ratio":f.ratio, "released":f.released,
                })
            })
            .collect();
        let links: Vec<_> = site
            .support_links()
            .map(|l| {
                serde_json::json!({
                    "bond":l.ids,"area_m2":l.area_m2,"vertical_transfer_n":l.force_n,
                    "capacity_n":l.capacity_n,"damage":l.damage,"alive":l.alive
                })
            })
            .collect();
        Some(serde_json::json!({
            "tick":s.tick, "attached_mass_kg":s.attached_mass_kg, "reaction_n":s.foundation_reaction_n, "applied_load_n":s.applied_load_n,
            "peak_ratio":s.peak_ratio, "initial_peak_ratio":s.original_peak_ratio, "hottest_bond":s.hottest_bond,
            "effective_stress_pa":s.effective_stress_pa, "failures":failures,"links":links,
            "input_breaks":s.input_breaks, "withdrawn_support":s.withdrawn_support, "overload_breaks":s.overload_breaks,
            "released_bodies":s.released_bodies, "released_links":s.released_links,
            "last_overload_tick":s.last_overload_tick, "last_overload_bond":s.last_overload_bond,
            "last_overload_ratio":s.last_overload_ratio, "intact_bonds":site.intact_bonds()
        }))
    }

    pub fn frame_data(
        &self,
        frame: u32,
        ticks: u32,
        report: BreakReport,
        effects: bool,
        wake: Option<serde_json::Value>,
    ) -> serde_json::Value {
        let site = self.displayed.and_then(|i| self.sites[i].as_ref());
        let parts:Vec<_>=site.into_iter().flat_map(Structure::pieces).map(|p|{
            let motion=if !p.dynamic {"attached"}
                else if site.is_some_and(|s|s.is_sleeping(p.id)) {"resting"}
                else {"dynamic"};
            serde_json::json!({"id":p.id,"motion":motion,"detached":p.dynamic,
                "center_m":site.and_then(|s|s.collider_bounds(p.id)).unwrap_or_else(||p.bounds()).center(),"offset_m":p.translation,"roll_deg":p.roll.to_degrees(),
                "orientation_xyzw":if self.volume {site.and_then(|s|s.orientation_3d(p.id))}else{None},
                "material":format!("{:?}",p.material),"chipped":p.chipped})
            })
            .collect();
        let pattern = self.displayed.zip(self.wall.as_ref()).map(|(index, set)| {
            let (seed, digest) = set.asset(index).signature();
            serde_json::json!({"sector":index,"procedural":set.procedural(),"effective_seed":seed,
                "look":set.asset(index).look(),"pattern":format!("{digest:016x}")})
        });
        serde_json::json!({"type":"nieves_impact_frame","wall":pattern,
            "mesh_cut":self.last_cut,"mesh_cuts":self.active_cut_count(),"structure_load":self.support_data(),
            "convex_prisms":site.map_or(0,Structure::prism_count),
            "volumetric_fragments":self.volume_count(),"peak_out_of_plane_deg":self.out_of_plane_deg(),"impact_point_m":self.last_impact,"impact_power":self.impact_power,"frame":frame,"fps":60,"physics_ticks":ticks,
            "seconds":f64::from(ticks)/f64::from(STEP_HZ),"contacts_accumulated":self.contacts,
            "bonds_broken":report.broken_bonds,"detached":report.detached,
            "peak_roll_deg":self.rolled_deg(),"angular_contacts":self.angular_contacts,"rubble_transfers":self.transfers,
            "snow_marks":self.snow_mark_count(),"sleeping":self.rest_counts().0,
            "moving":self.rest_counts().1,"wake_probe":wake,
            "particle_candidates":if effects && report.cue.is_some() && ticks < STEP_HZ*5/2 {plusd_vulkan::FractureBurst::CANDIDATES} else {0},
            "pieces":parts})
    }

    pub fn publish_burst(
        &self,
        gpu: &mut Present<Window>,
        scene: &Scene,
        fixed_age: Option<f32>,
        enabled: bool,
        deep_snow_patch: Option<super::super::deep_snow::Patch>,
    ) -> Option<FractureBurst> {
        let value = self.burst.filter(|_| enabled).map(|(hint, start)| {
            let (tint, fibres) = match hint.debris {
                Debris::BrickDust => ([0.47, 0.35, 0.26], false),
                Debris::StoneDust => ([0.51, 0.53, 0.56], false),
                Debris::WoodFibres => ([0.63, 0.41, 0.20], true),
                Debris::None => ([0.0; 3], false),
            };
            FractureBurst {
                origin: hint.point,
                ground: scene
                    .floor([hint.point[0], hint.point[2]])
                    .unwrap_or(hint.point[1] - 0.9)
                    .min(hint.point[1] - 0.05),
                snow_cover: None,
                boot_hardness: 0.0,
                tint,
                fibres,
                seconds: fixed_age.unwrap_or_else(|| start.elapsed().as_secs_f32()),
                strength: hint.strength,
            }
        });
        gpu.set_fracture_burst(value);
        if self.collapse {
            let burst = self
                .displayed
                .filter(|_| enabled && self.snow_reactive)
                .and_then(|i| self.snow[i].burst())
                .map(|mut burst| {
                    burst.snow_cover = deep_snow_patch
                        .and_then(|patch| patch.contact(scene, [burst.origin[0], burst.origin[2]]));
                    burst
                });
            gpu.set_rubble_snow_burst(burst);
            burst.filter(|b| b.seconds < 1.1)
        } else {
            None
        }
    }
}
