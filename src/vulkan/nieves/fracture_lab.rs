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

mod interaction;
mod presentation;
mod residency;
mod simulation;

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
