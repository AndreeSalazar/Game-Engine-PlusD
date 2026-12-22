//! Wall creation, streaming, persistence and residency.
use super::*;

impl Lab {
    pub fn set_cut_variation(&mut self, first: u32) {
        self.cut_variation = [first; 2];
    }

    pub fn enable_proximity(&mut self) {
        self.proximity = Some(std::array::from_fn(|_| ProximitySite::default()));
    }

    pub fn verify_restored_ruin(
        &self,
        gpu: &Present<Window>,
        scene: &Scene,
        index: usize,
        pos: [f32; 2],
        distant: bool,
    ) -> Result<serde_json::Value, AnyError> {
        let p = &self
            .proximity
            .as_ref()
            .ok_or("restore check needs proximity")?[index];
        let mut blocks = Vec::new();
        self.block_walk(scene, pos, &mut blocks);
        let indices = gpu
            .world_layer_indices(LAYER)
            .ok_or("restored ruin has no render mesh")?;
        if !p.changed || blocks.is_empty() != distant || self.burst.is_some() || self.generated != 0
        {
            return Err("restored ruin has the wrong collision or was regenerated".into());
        }
        Ok(serde_json::json!({
            "type":"nieves_ruins_restored","colliders":blocks.len(),"sector0":self.ruins_probe(index)?,
            "render_indices":indices, "distant":distant,
        }))
    }

    pub fn proximity_data(&self, index: usize) -> Option<serde_json::Value> {
        let p = &self.proximity.as_ref()?[index];
        let site = self.sites[index].as_ref();
        Some(serde_json::json!({
            "type": "nieves_proximity", "sector": index, "phase": p.bands.phase().label(),
            "render_resident": self.displayed == Some(index), "changed": p.changed,
            "cut_variation":self.cut_variation[index],
            "layout":self.wall.as_ref().and_then(|w| w.asset(index).look()),
            "material":self.wall.as_ref().map(|w| format!("{:?}", w.asset(index).material())),
            "preparations": p.prepared_count, "installed": site.is_some(),
            "moving": site.map_or(0, Structure::moving), "sleeping": site.map_or(0, Structure::sleeping),
            "collider": if self.displayed != Some(index) || p.bands.phase() == Phase::Distant { "none" }
                else if p.changed || p.bands.phase() == Phase::Active { "pieces" } else { "shell" },
        }))
    }

    pub(super) fn update_proximity(
        &mut self,
        scene: &Scene,
        index: usize,
        distance: f32,
    ) -> Result<bool, AnyError> {
        let p = &mut self.proximity.as_mut().expect("proximity enabled")[index];
        let before = p.bands.phase();
        let wall = self.wall.as_ref().ok_or("proximity needs a wall")?;
        let asset = wall.asset(index);
        if p.coarse.is_none() && distance.is_finite() {
            let [x, y, z] = Self::origin(scene, index)?;
            p.coarse = Some(asset.intact_bounds([x, y, z + 2.20]));
        }
        if let Some(job) = &p.job {
            match job.try_recv() {
                Ok(result) => {
                    p.job = None;
                    p.prepared = Some(result?);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err("proximity wall preparation stopped unexpectedly".into());
                }
            }
        }
        let after = p.bands.update(
            distance,
            self.sites[index].is_some() || p.prepared.is_some(),
        );
        if after >= Phase::Prepare
            && p.job.is_none()
            && p.prepared.is_none()
            && self.sites[index].is_none()
        {
            let [x, y, z] = Self::origin(scene, index)?;
            let profiles = self.profiles;
            let generated = wall.procedural();
            let asset = asset.clone();
            let (send, recv) = std::sync::mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("nieves-wall-prepare".into())
                .spawn(move || {
                    let _ = send.send(Self::prepare_rigid_wall(
                        &asset,
                        [x, y, z + 2.20],
                        profiles,
                        generated,
                    ));
                })?;
            p.job = Some(recv);
            p.prepared_count += 1;
        }
        if after >= Phase::Armed && self.sites[index].is_none() {
            self.sites[index] = p.prepared.take();
            if self.sites[index].is_some() {
                self.generated += 1;
                self.poses_dirty = true;
            }
        }
        Ok(before != after)
    }

    pub(super) fn prepare_rigid_wall(
        asset: &super::super::fracture_asset::Asset,
        origin: [f32; 3],
        profiles: Profiles,
        generated: bool,
    ) -> PreparedWall {
        let mut body = asset
            .structure(origin, profiles)
            .map_err(|e| e.to_string())?
            .with_rigid3()
            .with_material_spall();
        if generated {
            body = body.with_impact_field(asset.signature().0);
        }
        let hulls = asset
            .rigid_hulls()
            .ok_or("source pieces must have valid convex 3D hulls")?;
        for (id, hull) in hulls.into_iter().enumerate() {
            if !body.set_rigid_hull(id, hull) {
                return Err("initial rigid hull could not be attached".into());
            }
        }
        Ok(body)
    }

    pub(super) fn can_interact(&self, index: usize) -> bool {
        self.proximity
            .as_ref()
            .is_none_or(|p| p[index].bands.phase() == Phase::Active)
    }

    pub fn anchor(scene: &Scene, i: usize) -> [f32; 2] {
        let [x, z] = scene.origins[i];
        if i == 0 {
            [x + 12.4, z - 9.0]
        } else {
            [x - 12.4, z - 10.0]
        }
    }
    pub fn test_point(scene: &Scene, i: usize, z: f32) -> [f32; 2] {
        let [x, a] = Self::anchor(scene, i);
        [x + TARGET_X, a + z]
    }

    pub(super) fn origin(scene: &Scene, index: usize) -> Result<[f32; 3], AnyError> {
        let [x, z] = Self::anchor(scene, index);
        let mut y = f32::NEG_INFINITY;
        // The shelter's shallow foundation is placed on the highest corner
        // of this small author-selected pad, never inside the terrain.
        for dx in [-2.7, 0.0, 2.7] {
            for dz in [-2.45, 0.0, 2.45] {
                y = y.max(
                    scene
                        .floor([x + dx, z + dz])
                        .ok_or("invalid fracture pad")?,
                );
            }
        }
        Ok([x, y, z])
    }

    pub fn set_variety(
        &mut self,
        input: super::super::fracture_asset::Variety,
        generation: u32,
    ) -> Result<(), AnyError> {
        let walls = [
            input.generate(0, generation)?,
            input.generate(1, generation)?,
        ];
        self.wall = Some(WallSet::Generated(walls));
        self.variety = Some(input);
        self.generations = [generation; 2];
        Ok(())
    }
    pub(super) fn build_wall(
        &self,
        scene: &Scene,
        index: usize,
        wall: &super::super::fracture_asset::Asset,
        generated: bool,
    ) -> Result<Structure, AnyError> {
        let [x, y, z] = Self::origin(scene, index)?;
        let origin = [x, y, z + 2.20];
        let body = if let Some(stress) = self.structural_load {
            let mut body = wall.load_structure(origin, self.profiles, stress)?;
            if self.structural_reserve {
                body.give_support_reserve(0.90);
            }
            body
        } else {
            wall.structure(origin, self.profiles)?
        };
        let body = if generated {
            body.with_impact_field(wall.signature().0)
        } else {
            body
        };
        if self.volume {
            let hulls = wall
                .rigid_hulls()
                .ok_or("source pieces must have valid convex 3D hulls")?;
            let mut body = body.with_rigid3().with_material_spall();
            for (id, hull) in hulls.into_iter().enumerate() {
                if !body.set_rigid_hull(id, hull) {
                    return Err("initial rigid hull could not be attached".into());
                }
            }
            Ok(body)
        } else if self.collapse {
            Ok(body.with_tumble().with_material_spall())
        } else {
            Ok(body)
        }
    }

    pub(super) fn build(&self, scene: &Scene, index: usize) -> Result<Structure, AnyError> {
        if let Some(set) = &self.wall {
            return self.build_wall(scene, index, set.asset(index), set.procedural());
        }
        let origin = Self::origin(scene, index)?;
        Structure::shelter_with_profiles(
            scene.seed.wrapping_add((index as u32 + 1) * 7411),
            origin,
            self.profiles,
        )
        .ok_or_else(|| "invalid shelter recipe".into())
    }

    pub(super) fn render_structure(
        &self,
        gpu: &mut Present<Window>,
        structure: &Structure,
    ) -> Result<Option<ChipMesh>, AnyError> {
        let mut vertices = Vec::with_capacity(structure.pieces().len() * 24);
        let mut indices = Vec::with_capacity(structure.pieces().len() * 36);
        let mut boxes = Vec::with_capacity(structure.pieces().len());
        let mut chipped_vertices = Vec::new();
        let mut chipped_indices = Vec::new();
        for p in structure.pieces() {
            let mid = p.original.center();
            // Render thin seams while keeping contact bounds flush.
            let min: [f32; 3] =
                std::array::from_fn(|a| (p.original.min[a] - mid[a]) * 0.987 + mid[a]);
            let max: [f32; 3] =
                std::array::from_fn(|a| (p.original.max[a] - mid[a]) * 0.987 + mid[a]);
            boxes.push([[min[0], min[1], min[2], 0.0], [max[0], max[1], max[2], 0.0]]);
            let (base, finish) = match p.material {
                Material::Masonry => ([0.38, 0.29, 0.24], 0.0),
                Material::Stone => ([0.31, 0.34, 0.37], 0.0),
                Material::Timber => ([0.22, 0.115, 0.049], 0.25),
                Material::Steel => ([0.16, 0.22, 0.23], 0.5),
            };
            if self.use_chips {
                let profile = self.profiles.for_material(p.material);
                let seed = p.tone.to_bits() ^ (p.id as u32).wrapping_mul(0x85eb_ca6b);
                for face in chipped_faces(Bounds { min, max }, p.material, profile, seed) {
                    let first = chipped_vertices.len() as u32;
                    let n = face.normal;
                    let interior = f32::from(face.interior) * 0.125;
                    let tint = if face.interior {
                        profile.interior.map(|c| c * (0.85 + 0.18 * p.tone))
                    } else {
                        base.map(|c| c * (0.77 + 0.37 * p.tone))
                    };
                    let len = face.points.len() as u32;
                    for [x, y, z] in face.points {
                        chipped_vertices.push([
                            x,
                            y,
                            z,
                            n[0],
                            n[1],
                            n[2],
                            104.0 + p.id as f32 + finish + interior,
                            tint[0],
                            tint[1],
                            tint[2],
                        ]);
                    }
                    for i in 1..len - 1 {
                        chipped_indices.extend([first, first + i, first + i + 1]);
                    }
                }
            }
            for axis in 0..3 {
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                for side in [false, true] {
                    let start = vertices.len() as u32;
                    let mut normal = [0.0; 3];
                    normal[axis] = if side { 1.0 } else { -1.0 };
                    let tint = base.map(|c| c * (0.77 + 0.37 * p.tone));
                    let tint = if axis == 1 && side && matches!(p.material, Material::Timber) {
                        [0.64, 0.70, 0.76]
                    } else {
                        tint
                    };
                    for [j, k] in [[false, false], [true, false], [true, true], [false, true]] {
                        let mut point = [0.0; 3];
                        point[axis] = if side { max[axis] } else { min[axis] };
                        point[u] = if j { max[u] } else { min[u] };
                        point[v] = if k { max[v] } else { min[v] };
                        vertices.push([
                            point[0],
                            point[1],
                            point[2],
                            normal[0],
                            normal[1],
                            normal[2],
                            40.0 + p.id as f32 + finish,
                            tint[0],
                            tint[1],
                            tint[2],
                        ]);
                    }
                    let order = if side {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [0, 2, 1, 0, 3, 2]
                    };
                    indices.extend(order.map(|id| start + id));
                }
            }
        }
        gpu.load_world_layer(LAYER, &vertices, &indices)?;
        if self.use_eyes {
            gpu.enable_eye_rule(LAYER, &boxes)?;
        }
        Ok((!chipped_indices.is_empty()).then_some(ChipMesh {
            vertices: chipped_vertices,
            indices: chipped_indices,
        }))
    }

    pub(super) fn reload_wall_meshes(
        &mut self,
        gpu: &mut Present<Window>,
        scene: &Scene,
        index: usize,
    ) -> Result<usize, AnyError> {
        let set = self.wall.as_ref().ok_or("missing fracture wall")?;
        let wall = self.revisions[index]
            .as_ref()
            .unwrap_or_else(|| set.asset(index));
        let [x, y, z] = Self::origin(scene, index)?;
        let origin = [x, y, z + 2.20];
        let (vertices, indices) = wall.mesh(origin, self.profiles, false);
        gpu.load_world_layer(LAYER, &vertices, &indices)?;
        if self.chip_uploaded {
            gpu.release_world_layer(CHIPPED_LAYER)?;
        }
        self.chip_uploaded = false;
        self.chip_mesh = if self.use_chips && wall.detailed(self.profiles) {
            let (vertices, indices) = wall.mesh(origin, self.profiles, true);
            Some(ChipMesh { vertices, indices })
        } else {
            None
        };
        self.topology_dirty = false;
        Ok(indices.len() / 3)
    }

    /// Cross the physics radius while retaining the same GPU layer and ruin state.
    pub fn verify_proximity_return(
        &mut self,
        gpu: &mut Present<Window>,
        scene: &Scene,
    ) -> Result<(), AnyError> {
        let snapshot = |lab: &Self| {
            lab.sites[0].as_ref().map(|s| {
                (
                    s.pieces()
                        .map(|p| (p, s.orientation_3d(p.id), s.collider_bounds(p.id)))
                        .collect::<Vec<_>>(),
                    s.intact_bonds(),
                    s.sleeping(),
                    s.moving(),
                    lab.split_counts[0],
                )
            })
        };
        let before = snapshot(self).ok_or("proximity check missing fractured wall")?;
        if before.2 == 0 || before.4 == 0 {
            return Err("proximity check needs sleeping rubble and a live cut".into());
        }
        let layer = gpu
            .world_layer_indices(LAYER)
            .ok_or("ruin has no render layer")?;
        let detail = gpu.world_layer_indices(CHIPPED_LAYER);
        let distant = Self::test_point(scene, 0, DISTANT_PROBE_M);
        self.stream(gpu, scene, 0, distant)?;
        let mut blocks = Vec::new();
        let near = Self::test_point(scene, 0, 3.3);
        self.block_walk(scene, near, &mut blocks);
        self.simulated_tick(scene, distant);
        if self.displayed != Some(0)
            || !blocks.is_empty()
            || gpu.world_layer_indices(LAYER) != Some(layer)
            || gpu.world_layer_indices(CHIPPED_LAYER) != detail
            || snapshot(self).as_ref() != Some(&before)
        {
            return Err("distant ruin lost geometry, kept collision or changed pose".into());
        }
        self.stream(gpu, scene, 0, near)?;
        self.block_walk(scene, near, &mut blocks);
        if self.displayed != Some(0)
            || blocks.is_empty()
            || self.burst.is_some()
            || snapshot(self).as_ref() != Some(&before)
            || self.generated != 1
        {
            return Err("return did not preserve rubble/collision, or replayed the impact".into());
        }
        println!(
            "{}",
            serde_json::json!({
                "type": "nieves_proximity_return", "same_poses": true,
                "replayed_impact": false, "colliders": blocks.len(), "sleeping": before.2,
                "render_resident_at_40m": true, "distant_render_indices": layer,
                "distant_colliders": 0,
            })
        );
        Ok(())
    }

    pub fn active_cut_count(&self) -> usize {
        self.displayed.map_or(0, |index| self.split_counts[index])
    }

    pub fn stream(
        &mut self,
        gpu: &mut Present<Window>,
        scene: &Scene,
        index: usize,
        eye: [f32; 2],
    ) -> Result<(), AnyError> {
        let [x, z] = Self::anchor(scene, index);
        let distance = (eye[0] - x).hypot(eye[1] - z);
        let proximity = self.proximity.is_some();
        let announce = if proximity {
            if let Some(old) = self.displayed.filter(|old| *old != index) {
                self.update_proximity(scene, old, f32::INFINITY)?;
            }
            self.update_proximity(scene, index, distance)?
        } else {
            false
        };
        if self
            .displayed
            .is_some_and(|active| active != index || !proximity && distance > RETAIN_M)
        {
            gpu.release_world_layer(LAYER)?;
            if self.chip_uploaded {
                gpu.release_world_layer(CHIPPED_LAYER)?;
            }
            self.chip_uploaded = false;
            self.chip_mesh = None;
            self.topology_dirty = false;
            self.displayed = None;
            self.burst = None;
            self.clock = None;
            self.debt = 0.0;
        }
        // Fracture visuals belong to the current terrain sector, not the physics radius.
        if self.displayed.is_none() && (proximity || distance < SPAWN_M) {
            if self.proximity.is_none() && self.sites[index].is_none() {
                self.sites[index] = Some(self.build(scene, index)?);
                self.generated += 1;
            }
            if let Some(set) = &self.wall {
                let (seed, digest) = set.asset(index).signature();
                let procedural = set.procedural();
                let look = set.asset(index).look().cloned();
                let wall = self.revisions[index]
                    .as_ref()
                    .unwrap_or_else(|| set.asset(index));
                let interior = wall.interior_count();
                let fragments = wall.fragment_count();
                let triangles = self.reload_wall_meshes(gpu, scene, index)?;
                let (pieces, joints, _) = self.sites[index]
                    .as_ref()
                    .map(|s| (s.pieces().len(), s.intact_bonds(), s.moving()))
                    .unwrap_or((fragments, 0, 0));
                println!(
                    "{}",
                    serde_json::json!({"type":"nieves_glb_wall","sector":index,
                    "pieces":pieces,"intact_joints":joints,"triangles":triangles,
                    "interior_faces":interior,"procedural":procedural,"mesh_cuts":self.split_counts[index],
                    "look":look,"effective_seed":seed,"pattern":format!("{digest:016x}")})
                );
            } else {
                self.chip_mesh =
                    self.render_structure(gpu, self.sites[index].as_ref().expect("site built"))?;
            }
            self.displayed = Some(index);
            self.poses_dirty = true;
            self.upload(gpu, scene)?;
        }
        if announce {
            if !self.physics_resident(index) {
                self.burst = None;
                self.snow[index].clear_burst();
                self.debt = 0.0;
                self.clock = None;
            }
            println!("{}", self.proximity_data(index).expect("proximity data"));
        }
        Ok(())
    }

    pub fn set_reset(
        &mut self,
        gpu: &mut Present<Window>,
        scene: &Scene,
        walk: &Walk,
    ) -> Result<bool, AnyError> {
        let Some(index) = self.displayed else {
            return Ok(false);
        };
        if !self.can_interact(index) {
            return Ok(false);
        }
        let generation = self.generations[index].wrapping_add(1);
        let variant = self
            .variety
            .as_ref()
            .map(|v| v.generate(index, generation))
            .transpose()?;
        let next = if let Some(asset) = &variant {
            self.build_wall(scene, index, asset, true)?
        } else {
            self.build(scene, index)?
        };
        let player = avatar(scene, walk.position());
        if next.pieces().any(|p| p.bounds().overlaps(player)) {
            return Ok(false);
        }
        if self.chip_uploaded {
            gpu.release_world_layer(CHIPPED_LAYER)?;
        }
        self.chip_uploaded = false;
        self.sites[index] = Some(next);
        self.topology_dirty = self.revisions[index].take().is_some();
        self.poses_dirty = true;
        if let Some(asset) = variant
            && let Some(WallSet::Generated(walls)) = &mut self.wall
        {
            let (seed, digest) = asset.signature();
            println!(
                "{}",
                serde_json::json!({"type":"nieves_wall_rebuilt","sector":index,
                "look":asset.look(),"material":format!("{:?}",asset.material()),
                "effective_seed":seed,"pattern":format!("{digest:016x}")})
            );
            if let Some(p) = &mut self.proximity {
                let [x, y, z] = Self::origin(scene, index)?;
                p[index].coarse = Some(asset.intact_bounds([x, y, z + 2.20]));
            }
            walls[index] = asset;
            self.generations[index] = generation;
            self.topology_dirty = true;
        }
        self.split_counts[index] = 0;
        if self.volume {
            self.cut_variation[index] = self.cut_variation[index].wrapping_add(1);
        }
        self.role_dirty[index] = false;
        if let Some(p) = &mut self.proximity {
            p[index].changed = false;
        }
        if self.support_overlay_key.take().is_some() {
            gpu.release_world_layer(SUPPORT_LAYER)?;
        }
        self.support_peak_tick_ms = 0.0;
        self.snow[index] = super::super::rubble::RubbleSnow::default();
        self.last_cut = None;
        self.volume_timing_ms = None;
        self.peak_out_of_plane = 0.0;
        self.last_impact = None;
        self.burst = None;
        self.clock = None;
        self.debt = 0.0;
        self.upload(gpu, scene)?;
        Ok(true)
    }
}
