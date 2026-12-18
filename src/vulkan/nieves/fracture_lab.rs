//! Interactive fracture fixture: streamed procedural shelter + render/physics snapshot.
#[path = "ruins_save.rs"]
mod ruins_save;

use super::{
    scene::{AnyError, Scene},
    walk::{Obstacle, Walk},
};
use plusd_destruction::activation::{Phase, Proximity};
use plusd_destruction::rubble_role::{BodyRole, RetiredRole};
use plusd_destruction::{
    Bounds, BreakReport, Debris, FractureCue, Impulse, MAX_PIECES, Material, Profiles, STEP_HZ,
    Structure, chipped_faces,
};
use plusd_scene::View;
use plusd_vulkan::{FractureBurst, Present};
use plusd_window::Window;
use std::time::Instant;

const LAYER: usize = 817;
const CHIPPED_LAYER: usize = 818;
const SUPPORT_LAYER: usize = 819;
const SPAWN_M: f32 = 17.0;
const RETAIN_M: f32 = 26.0;
const TARGET_X: f32 = -0.85;
pub(super) const DISTANT_PROBE_M: f32 = 40.0;
const PROX_HIT_M: f32 = 3.0;

type PreparedWall = Result<Structure, String>;

struct ProximitySite {
    bands: Proximity,
    job: Option<std::sync::mpsc::Receiver<PreparedWall>>,
    prepared: Option<Structure>,
    changed: bool,
    coarse: Option<Bounds>,
    prepared_count: u32,
}

impl Default for ProximitySite {
    fn default() -> Self {
        Self {
            bands: Proximity::new([24.0, 12.0, 6.5], [28.0, 15.0, 8.0]).unwrap(),
            job: None,
            prepared: None,
            changed: false,
            coarse: None,
            prepared_count: 0,
        }
    }
}
const MAX_LIVE_CUTS: usize = 8;

pub(super) enum WallSet {
    Fixed(super::fracture_asset::Asset),
    Generated([super::fracture_asset::Asset; 2]),
}
impl WallSet {
    fn asset(&self, index: usize) -> &super::fracture_asset::Asset {
        match self {
            Self::Fixed(a) => a,
            Self::Generated(a) => &a[index],
        }
    }
    fn procedural(&self) -> bool {
        matches!(self, Self::Generated(_))
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum HitPosition {
    #[default]
    Route,
    Left,
    Center,
    Right,
    High,
}
impl HitPosition {
    pub(super) fn offsets(self) -> [f32; 2] {
        match self {
            Self::Route => [TARGET_X, 0.87],
            Self::Left => [-1.75, 0.87],
            Self::Center => [0.0, 0.87],
            Self::Right => [1.75, 0.87],
            Self::High => [0.0, 1.65],
        }
    }
}

struct ChipMesh {
    vertices: Vec<[f32; 10]>,
    indices: Vec<u32>,
}

pub(super) struct Lab {
    sites: [Option<Structure>; 2],
    proximity: Option<[ProximitySite; 2]>,
    pub rubble_roles: bool,
    role_dirty: [bool; 2],
    revisions: [Option<super::fracture_asset::Asset>; 2],
    split_counts: [usize; 2],
    cut_variation: [u32; 2],
    topology_dirty: bool,
    poses_dirty: bool,
    variety: Option<super::fracture_asset::Variety>,
    generations: [u32; 2],
    pub live_cut: bool,
    pub cells: bool,
    pub volume: bool,
    pub structural_load: Option<f64>,
    pub structural_reserve: bool,
    pub structural_pressure_pa: Option<f64>,
    pub support_overlay: bool,
    support_overlay_key: Option<(usize, usize, usize, u64)>,
    support_peak_tick_ms: f64,
    pub volume_timing_ms: Option<[f64; 2]>,
    peak_out_of_plane: f32,
    pub last_cut: Option<serde_json::Value>,
    displayed: Option<usize>,
    pub generated: usize,
    pub contacts: u32,
    pub angular_contacts: u32,
    pub transfers: u32,
    peak_roll: f32,
    pub collapse: bool,
    pub snow_reactive: bool,
    snow: [super::rubble::RubbleSnow; 2],
    pub use_eyes: bool,
    pub use_chips: bool,
    pub profiles: Profiles,
    pub wall: Option<WallSet>,
    pub impact_power: f32,
    pub preview_hit: HitPosition,
    last_impact: Option<[f32; 3]>,
    chip_mesh: Option<ChipMesh>,
    chip_uploaded: bool,
    clock: Option<Instant>,
    debt: f32,
    burst: Option<(FractureCue, Instant)>,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            sites: [None, None],
            proximity: None,
            rubble_roles: false,
            role_dirty: [false; 2],
            revisions: [None, None],
            split_counts: [0; 2],
            cut_variation: [0; 2],
            topology_dirty: false,
            poses_dirty: true,
            variety: None,
            generations: [0; 2],
            live_cut: true,
            cells: false,
            volume: false,
            structural_load: None,
            structural_reserve: false,
            structural_pressure_pa: None,
            support_overlay: false,
            support_overlay_key: None,
            support_peak_tick_ms: 0.0,
            volume_timing_ms: None,
            peak_out_of_plane: 0.0,
            last_cut: None,
            displayed: None,
            generated: 0,
            contacts: 0,
            angular_contacts: 0,
            transfers: 0,
            peak_roll: 0.0,
            collapse: false,
            snow_reactive: false,
            snow: std::array::from_fn(|_| Default::default()),
            use_eyes: true,
            use_chips: true,
            profiles: Profiles::default(),
            wall: None,
            impact_power: 5.5,
            preview_hit: HitPosition::Route,
            last_impact: None,
            chip_mesh: None,
            chip_uploaded: false,
            clock: None,
            debt: 0.0,
            burst: None,
        }
    }
}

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

    fn update_proximity(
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

    fn prepare_rigid_wall(
        asset: &super::fracture_asset::Asset,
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

    fn can_interact(&self, index: usize) -> bool {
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

    fn origin(scene: &Scene, index: usize) -> Result<[f32; 3], AnyError> {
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
        input: super::fracture_asset::Variety,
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
    fn build_wall(
        &self,
        scene: &Scene,
        index: usize,
        wall: &super::fracture_asset::Asset,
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

    fn build(&self, scene: &Scene, index: usize) -> Result<Structure, AnyError> {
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

    fn render_structure(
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

    fn reload_wall_meshes(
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
        self.snow[index] = super::rubble::RubbleSnow::default();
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

    fn physics_resident(&self, index: usize) -> bool {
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

    fn upload_support_overlay(&mut self, gpu: &mut Present<Window>) -> Result<(), AnyError> {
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

    fn role_data(site: &Structure) -> serde_json::Value {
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

    pub fn add_snow_marks(&self, marks: &mut [super::rubble::Mark; 16], filled: &mut [f32; 16]) {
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
        deep_snow_patch: Option<super::deep_snow::Patch>,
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

    fn apply_impact(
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

#[derive(Default)]
pub(super) struct FractureCheck {
    stage: u8,
    frames: u32,
    pub report: BreakReport,
    pub blocked_at: Option<[f32; 2]>,
    pub detour: bool,
    route: std::collections::VecDeque<[f32; 2]>,
    push_probe: Option<(usize, usize)>,
    pub push_m: Option<f32>,
    seen_phases: u8,
}

impl FractureCheck {
    pub fn frame(
        &mut self,
        lab: &mut Lab,
        scene: &Scene,
        walk: &mut Walk,
        obstacles: &[Obstacle],
    ) -> Result<bool, AnyError> {
        const DT: f32 = 1.0 / 60.0;
        self.frames += 1;
        let points = |z| Lab::test_point(scene, 0, z);
        let height = |p| scene.floor(p);
        if self.stage <= 1
            && let Some(p) = &lab.proximity
        {
            let phase = p[0].bands.phase();
            let bit = 1 << phase as u8;
            if lab.counts().2 != 0 || p[0].changed {
                return Err("approaching the wall activated bodies without impact".into());
            }
            if phase == Phase::Armed && self.seen_phases & bit == 0 {
                let ground = scene
                    .floor(Lab::anchor(scene, 0))
                    .ok_or("proximity check floor")?;
                let before = lab.counts();
                let hit = lab.hit_test(scene, 0, ground);
                if hit.detached != 0
                    || hit.chipped != 0
                    || hit.broken_bonds != 0
                    || before != lab.counts()
                {
                    return Err("strong impact reached a wall in the arming band".into());
                }
            }
            self.seen_phases |= bit;
        }
        if lab.wall.is_none()
            && self.push_probe.is_none()
            && let Some(site) = &mut lab.sites[0]
        {
            let id = site
                .pieces()
                .find(|p| p.free_prop && p.material == Material::Timber)
                .map(|p| p.id)
                .ok_or("missing free timber prop")?;
            let before = site.intact_bonds();
            if !site.push(
                id,
                Impulse::new([1.0, 0.0, 0.0], 430.0).expect("fixed impulse"),
            ) {
                return Err("free prop did not accept the push".into());
            }
            self.push_probe = Some((id, before));
        }
        match self.stage {
            0 => {
                if walk.guide(points(3.28), DT, obstacles, height) {
                    self.stage = 1;
                    self.frames = 0;
                }
            }
            1 => {
                if walk.guide(points(0.5), DT, obstacles, height) {
                    return Err("intact shelter did not block the actual walking camera".into());
                }
                if self.frames >= 38 {
                    let [_, z] = walk.position();
                    if (z - Lab::anchor(scene, 0)[1]) < 2.35 || lab.generated != 1 {
                        return Err("shelter did not stream before blocking the path".into());
                    }
                    if lab.wall.is_none() {
                        let (id, expected_bonds) = self.push_probe.ok_or("no push probe")?;
                        let site = lab.sites[0].as_ref().ok_or("no spawned site")?;
                        let displacement =
                            site.pieces().nth(id).ok_or("no push prop")?.translation[0];
                        if site.intact_bonds() != expected_bonds || displacement < 0.25 {
                            return Err(format!(
                                "push did not move freely or changed bonds: {displacement:.3} m"
                            )
                            .into());
                        }
                        self.push_m = Some(displacement);
                    }
                    self.blocked_at = Some(walk.position());
                    let ground = scene
                        .floor(Lab::anchor(scene, 0))
                        .ok_or("fracture check ground")?;
                    if lab.proximity.is_some() {
                        if self.seen_phases != 0b1111 || !lab.can_interact(0) {
                            return Err(format!(
                                "proximity check skipped a band: {:04b}",
                                self.seen_phases
                            )
                            .into());
                        }
                        let initial = lab.counts();
                        let full = lab.impact_power;
                        lab.impact_power = 0.25;
                        let weak = lab.hit_test(scene, 0, ground);
                        lab.impact_power = full;
                        if weak.detached != 0
                            || weak.chipped != 0
                            || weak.broken_bonds != 0
                            || initial != lab.counts()
                        {
                            return Err("weak impact changed the wall".into());
                        }
                        println!(
                            "{}",
                            serde_json::json!({
                                "type": "nieves_proximity_control", "phases": self.seen_phases,
                                "dynamic_before": initial.2, "weak_detached": weak.detached, "armed_strong_rejected": true,
                            })
                        );
                    }
                    self.report = lab.hit_test(scene, 0, ground);
                    if self.report.detached == 0
                        && !(lab.structural_load.is_some() && self.report.broken_bonds > 0)
                    {
                        return Err("fracture check detached no pieces".into());
                    }
                    self.stage = 2;
                    self.frames = 0;
                }
            }
            2 => {
                if self.frames >= 184 {
                    if lab.structural_load.is_some() && lab.counts().2 == 0 {
                        return Err(
                            "support cut did not yield a visible collapse in this fixture".into(),
                        );
                    }
                    self.stage = 3;
                    self.frames = 0;
                }
            }
            3 => {
                if lab.collapse || walk.guide(points(3.28), DT, obstacles, height) {
                    let start = walk.position();
                    self.route = if let Some(route) = breach_route::<27, 23>(scene, lab, start) {
                        route
                    } else if lab.collapse {
                        self.detour = true;
                        breach_route::<67, 39>(scene, lab, start)
                            .ok_or("no walkable detour around rubble")?
                    } else {
                        return Err("rubble left no passable opening".into());
                    };
                    self.stage = 4;
                    self.frames = 0;
                }
            }
            _ => {
                if let Some(&goal) = self.route.front()
                    && walk.guide(goal, DT, obstacles, height)
                {
                    self.route.pop_front();
                }
                if self.route.is_empty() {
                    if lab.contacts == 0 {
                        return Err("debris did not make any physical contacts".into());
                    }
                    return Ok(true);
                }
            }
        }
        if self.frames
            > if self.detour && self.stage == 4 {
                1100
            } else {
                510
            }
        {
            return Err(format!(
                "fracture walking check stalled in stage {} at {:?}",
                self.stage,
                walk.position()
            )
            .into());
        }
        Ok(false)
    }
}

// Test-only route search. It never disables a collider or teleports the player.
// Samples share the same body clearance as Walk::guide; the actual walking
// camera must then follow every waypoint through the live debris.
fn breach_route<const W: usize, const H: usize>(
    scene: &Scene,
    lab: &Lab,
    start: [f32; 2],
) -> Option<std::collections::VecDeque<[f32; 2]>> {
    use std::collections::VecDeque;
    const STEP: f32 = 0.18;
    let [cx, cz] = Lab::anchor(scene, 0);
    let grid = [cx - (W as f32 / 2.0) * STEP, cz + 0.42];
    let point = |i: usize| {
        [
            grid[0] + (i % W) as f32 * STEP,
            grid[1] + (i / W) as f32 * STEP,
        ]
    };
    let mut free = vec![false; W * H];
    let mut boxes = Vec::with_capacity(96);
    for (i, allowed) in free.iter_mut().enumerate() {
        let p = point(i);
        boxes.clear();
        boxes.extend_from_slice(&scene.obstacles);
        lab.block_walk(scene, p, &mut boxes);
        *allowed = scene.floor(p).is_some() && !boxes.iter().any(|o| o.intersects(p));
    }
    let dist = |i| {
        let [x, z] = point(i);
        (x - start[0]).hypot(z - start[1])
    };
    let root = (0..W * H)
        .filter(|&i| free[i] && dist(i) < 0.31)
        .min_by(|a, b| dist(*a).total_cmp(&dist(*b)))?;
    let mut parent = vec![usize::MAX; W * H];
    parent[root] = root;
    let mut wait = VecDeque::from([root]);
    while let Some(i) = wait.pop_front() {
        let (x, z) = (i % W, i / W);
        if z <= 2 {
            let mut at = i;
            let mut route = VecDeque::from([point(at)]);
            while at != root {
                at = parent[at];
                route.push_front(point(at));
            }
            return Some(route);
        }
        for (dx, dz) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
            let [a, b] = [x as isize + dx, z as isize + dz];
            if !(0..W as isize).contains(&a) || !(0..H as isize).contains(&b) {
                continue;
            }
            let child = b as usize * W + a as usize;
            if free[child] && parent[child] == usize::MAX {
                parent[child] = i;
                wait.push_back(child);
            }
        }
    }
    None
}

fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let axis = [q[0], q[1], q[2]];
    let t = cross(axis, v).map(|n| 2.0 * n);
    let u = cross(axis, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + u[i])
}

fn avatar(scene: &Scene, [x, z]: [f32; 2]) -> Bounds {
    let y = scene.floor([x, z]).unwrap_or_default();
    Bounds {
        min: [x - 0.30, y + 0.06, z - 0.30],
        max: [x + 0.30, y + 1.78, z + 0.30],
    }
}

fn slab(bounds: Bounds, eye: [f32; 3], ray: [f32; 3]) -> Option<f32> {
    let [mut low, mut high] = [0.0_f32, 8.0_f32];
    for i in 0..3 {
        if ray[i].abs() < 1e-5 {
            if eye[i] < bounds.min[i] || eye[i] > bounds.max[i] {
                return None;
            }
        } else {
            let a = (bounds.min[i] - eye[i]) / ray[i];
            let b = (bounds.max[i] - eye[i]) / ray[i];
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        }
    }
    (low <= high).then_some(low)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_and_hit_inverse_use_the_same_quaternion_convention() {
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let q = [h, 0.0, 0.0, h];
        let local = [0.0, 1.0, 0.0];
        let world = rotate(q, local);
        assert!((world[2] - 1.0).abs() < 1e-6 && world[1].abs() < 1e-6);
        let restored = rotate([-h, 0.0, 0.0, h], world);
        assert!((restored[1] - 1.0).abs() < 1e-6 && restored[2].abs() < 1e-6);
    }
    #[test]
    fn debug_pointer_respects_distance_and_stays_on_nearest_face() {
        let b = Bounds {
            min: [-1.0, 0.0, -1.0],
            max: [1.0; 3],
        };
        assert_eq!(slab(b, [0.0, 0.5, 5.0], [0.0, 0.0, -1.0]), Some(4.0));
        assert!(slab(b, [0.0, 2.0, 5.0], [0.0, 0.0, -1.0]).is_none());
        assert!(slab(b, [0.0, 0.5, 11.0], [0.0, 0.0, -1.0]).is_none());
    }
}
