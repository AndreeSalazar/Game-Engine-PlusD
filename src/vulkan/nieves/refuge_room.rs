//! A small interactable authored room; no portal or separate level.
use super::{
    scene::{AnyError, Scene},
    walk::{Obstacle, Walk},
};

const DOOR: [f32; 2] = [0.23, 2.64];
const OPEN: f32 = 1.50;
const LID: [f32; 2] = [1.01, -1.34];
const CHEST: [f32; 3] = [-2.05, 1.04, -1.0];
const CUP_TRAVEL: f32 = -0.46;
const MAP: [f32; 3] = [1.96, 1.42, -1.01];
const LANTERN: [f32; 3] = [2.52, 1.66, -1.25];
const ENTRY: [f32; 2] = [1.01, 4.8];
const APPROACH: [f32; 2] = [1.05, 0.30];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Use {
    Door,
    Chest,
    Lantern,
    Cup,
    Case,
    Map,
}
impl Use {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Door => "puerta",
            Self::Chest => "baúl",
            Self::Lantern => "farol",
            Self::Cup => "taza",
            Self::Case => "caja de herramientas",
            Self::Map => "mapa",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DoorCue {
    Unlatch,
    Latch,
}
#[derive(Clone, Copy)]
pub(super) struct Draft {
    pub(super) gain: f32,
    pub(super) tone: f32,
    pub(super) opening: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PracticalView {
    Approach,
    Porch,
    Beacon,
    Floor,
    FloorSide,
    Relay,
}

impl PracticalView {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Approach => "approach",
            Self::Porch => "porch",
            Self::Beacon => "beacon",
            Self::Floor => "floor",
            Self::FloorSide => "floor-side",
            Self::Relay => "relay",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FocusView {
    Entry,
    Desk,
    Return,
}
impl FocusView {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Desk => "desk",
            Self::Return => "return",
        }
    }
}

pub(super) struct Room {
    origin: [f32; 3],
    door: f32,
    door_open: bool,
    cue: Option<DoorCue>,
    chest: f32,
    chest_open: bool,
    lamp: f32,
    lamp_on: bool,
    reading_map: bool,
    cup: f32,
    cup_enabled: bool,
    cup_moved: bool,
    case_slide: f32,
    case_moved: bool,
    tick: Option<std::time::Instant>,
    walls: [Obstacle; 9],
}

impl Room {
    pub(super) fn new(scene: &Scene) -> Result<Self, AnyError> {
        let [x, z] = scene.refuge_position;
        let floor = scene.floor([x, z]).ok_or("missing refuge floor")?;
        let mut room = Self::at([x, floor, z]);
        room.cup_enabled = scene.has_refuge_cup();
        Ok(room)
    }

    fn at([x, y, z]: [f32; 3]) -> Self {
        let block = |[a, b, c, d]: [f32; 4]| Obstacle {
            min: [x + a, z + b],
            max: [x + c, z + d],
        };
        Self {
            origin: [x, y, z],
            door: 0.0,
            door_open: false,
            cue: None,
            chest: 0.0,
            chest_open: false,
            lamp: 1.0,
            lamp_on: true,
            reading_map: false,
            cup: 0.0,
            cup_enabled: true,
            cup_moved: false,
            case_slide: 0.0,
            case_moved: false,
            tick: None,
            walls: [
                block([-4.0, -2.58, 4.0, -2.40]),
                block([-4.02, -2.58, -3.82, 2.58]),
                block([3.82, -2.58, 4.02, 2.58]),
                block([-4.02, 2.42, 0.22, 2.64]),
                block([1.69, 2.42, 4.02, 2.64]),
                block([-3.58, -0.055, -2.28, 1.985]), // bunk
                block([-2.69, -1.35, -1.41, -0.65]),  // chest
                block([1.48, -1.59, 3.06, -0.79]),    // workbench
                block([-1.04, -2.25, -0.29, -1.60]),  // stove
            ],
        }
    }

    pub(super) fn world_xz(&self, [x, z]: [f32; 2]) -> [f32; 2] {
        [self.origin[0] + x, self.origin[2] + z]
    }
    fn world(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| self.origin[i] + p[i])
    }
    fn local(&self, [x, z]: [f32; 2]) -> [f32; 2] {
        [x - self.origin[0], z - self.origin[2]]
    }
    pub(super) fn inside(&self, p: [f32; 2]) -> bool {
        let [x, z] = self.local(p);
        x.abs() < 3.82 && z.abs() < 2.42
    }

    pub(super) fn walking_surface(&self, p: [f32; 2]) -> super::wet_trail::Floor {
        use super::wet_trail::Floor;
        if self.inside(p) {
            Floor::Wood
        } else if self.height(p).is_some() {
            Floor::Stone
        } else {
            Floor::Snow
        }
    }

    pub(super) fn floor(&self, scene: &Scene, p: [f32; 2]) -> Option<f32> {
        self.height(p).or_else(|| scene.floor(p))
    }

    fn height(&self, p: [f32; 2]) -> Option<f32> {
        let [x, z] = self.local(p);
        let lift = if x.abs() < 4.02 && (-2.58..=2.73).contains(&z) {
            0.5
        } else if (0.0..=1.93).contains(&x) && (2.73..=4.06).contains(&z) {
            ((4.06 - z) / (4.06 - 2.73)) * 0.5
        } else {
            return None;
        };
        Some(self.origin[1] + lift)
    }

    fn leaf(&self, angle: f32) -> [Obstacle; 5] {
        let (s, c) = angle.sin_cos();
        std::array::from_fn(|i| {
            let from =
                self.world_xz([DOOR[0] + c * 0.29 * i as f32, DOOR[1] - s * 0.29 * i as f32]);
            let to = self.world_xz([
                DOOR[0] + c * 0.29 * (i + 1) as f32,
                DOOR[1] - s * 0.29 * (i + 1) as f32,
            ]);
            Obstacle {
                min: std::array::from_fn(|j| from[j].min(to[j]) - 0.059),
                max: std::array::from_fn(|j| from[j].max(to[j]) + 0.059),
            }
        })
    }

    pub(super) fn obstacles(&self, out: &mut Vec<Obstacle>) {
        out.extend_from_slice(&self.walls);
        if self.cup_enabled {
            out.push(Obstacle {
                min: self.world_xz([3.05, -1.58]),
                max: self.world_xz([3.86, -0.80]),
            });
        }
        out.extend(self.leaf(self.door));
    }

    pub(super) fn draft(&self, eye: [f32; 3]) -> Draft {
        let [x, z] = self.local([eye[0], eye[2]]);
        let smooth = |lo: f32, hi: f32, v: f32| {
            let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // Blend through the threshold; don't toggle the whole wind bed at an invisible line.
        let inner = (1.0 - smooth(3.74, 4.05, x.abs()))
            * (1.0 - smooth(2.36, 2.87, z.abs()))
            * smooth(0.43, 0.68, eye[1] - self.origin[1])
            * (1.0 - smooth(3.18, 3.61, eye[1] - self.origin[1]));
        // Aperture is the uncovered width of the actual rotating leaf, not the target state.
        let opening = ((1.0 - self.door.cos()) / 0.93).clamp(0.0, 1.0);
        let distance = (x - 0.955).hypot(z - 2.64);
        let reach = 1.0 - smooth(0.25, 4.35, distance);
        let through = opening.sqrt() * (0.37 + 0.63 * reach);
        let closed_hiss = 0.055 + 0.023 * reach;
        Draft {
            gain: 1.0 - inner * (1.0 - (closed_hiss + 0.69 * through)),
            tone: 1.0 - inner * (0.98 - 0.88 * through),
            opening,
        }
    }

    pub(super) fn take_cue(&mut self) -> Option<DoorCue> {
        self.cue.take()
    }

    pub(super) fn tick(&mut self, dt: f32, eye: [f32; 2]) {
        let approach =
            |x: f32, goal: f32, speed: f32| x + (goal - x).clamp(-speed * dt, speed * dt);
        let next = approach(self.door, if self.door_open { OPEN } else { 0.0 }, 2.9);
        if (next - self.door).abs() > 0.00001 && self.leaf(next).iter().any(|o| o.intersects(eye)) {
            // A closing leaf cannot trap the player; retry only after another use.
            if !self.door_open {
                self.door_open = true;
            }
        } else {
            if self.door <= 0.006 && next > 0.006 {
                self.cue = Some(DoorCue::Unlatch);
            } else if self.door > 0.006 && next <= 0.006 && !self.door_open {
                self.cue = Some(DoorCue::Latch);
            }
            self.door = next;
        }
        self.chest = approach(self.chest, if self.chest_open { 1.14 } else { 0.0 }, 3.4);
        self.lamp = approach(self.lamp, if self.lamp_on { 1.0 } else { 0.0 }, 5.7);
        self.cup = approach(self.cup, f32::from(self.cup_moved), 2.6);
        self.case_slide = approach(self.case_slide, f32::from(self.case_moved), 2.5);
    }

    pub(super) fn frame(&mut self, eye: [f32; 2], scripted: bool) {
        let now = std::time::Instant::now();
        let real = self
            .tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.06));
        self.tick(if scripted { 1.0 / 60.0 } else { real }, eye);
    }

    fn target(&self, walk: &Walk) -> Option<Use> {
        let (eye, yaw, pitch) = walk.view();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let direction = [-sy * cp, -sp, -cy * cp];
        let [x, z] = self.local([eye[0], eye[2]]);
        let (sd, cd) = self.door.sin_cos();
        let door = self.world([DOOR[0] + cd * 0.73, 1.60, DOOR[1] - sd * 0.73]);
        let inside = self.inside([eye[0], eye[2]]);
        [
            (
                Use::Door,
                door,
                0.68,
                (-0.85..2.75).contains(&x) && (0.9..5.05).contains(&z),
            ),
            (Use::Chest, self.world(CHEST), 0.57, inside),
            (Use::Lantern, self.world(LANTERN), 0.36, inside),
            (
                Use::Cup,
                self.world(self.cup_center()),
                0.115,
                inside && self.cup_enabled,
            ),
            (
                Use::Case,
                self.world(self.case_center()),
                0.158,
                inside && self.cup_enabled,
            ),
            (Use::Map, self.world(MAP), 0.25, inside),
        ]
        .into_iter()
        .filter_map(|(which, p, radius, available)| {
            let rel: [f32; 3] = std::array::from_fn(|i| p[i] - eye[i]);
            let dot = rel.iter().zip(direction).map(|(a, b)| a * b).sum::<f32>();
            let side = rel.iter().map(|v| v * v).sum::<f32>() - dot * dot;
            (available && (0.12..3.0).contains(&dot) && side < radius * radius)
                .then_some((dot, which))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, which)| which)
    }

    pub(super) fn interact(&mut self, walk: &Walk) -> Option<Use> {
        let what = self.target(walk)?;
        match what {
            Use::Door => self.door_open = !self.door_open,
            Use::Chest => self.chest_open = !self.chest_open,
            Use::Lantern => self.lamp_on = !self.lamp_on,
            Use::Cup => self.cup_moved = !self.cup_moved,
            Use::Case => self.case_moved = !self.case_moved,
            Use::Map => self.reading_map = true,
        }
        Some(what)
    }

    pub(super) fn reading_map(&self) -> bool {
        self.reading_map
    }

    pub(super) fn close_map(&mut self) {
        self.reading_map = false;
    }

    pub(super) fn route_packet(&self, scene: &Scene, active: bool) -> [[f32; 4]; 2] {
        if !active || !self.reading_map {
            return [[0.0; 4]; 2];
        }
        let near = scene.origins[0];
        // The crossing spawns the player 22 m from the destination frame.
        let arrival = scene.targets[1].map(|v| v as f32);
        let [rx, rz] = scene.relay_position;
        [
            [self.origin[0], self.origin[2], near[0], near[1]],
            [
                near[0] + (rx - arrival[0]),
                near[1] + (rz - arrival[1]),
                1.0,
                0.0,
            ],
        ]
    }

    pub(super) fn map_camera(&mut self, scene: &Scene, open: bool) -> Result<Walk, AnyError> {
        let p = self.world_xz([1.70, 0.05]);
        let mut walk = Walk::new(p, p, self.floor(scene, p).ok_or("missing map probe floor")?);
        walk.set_photo_pose(1.72, 0.0);
        self.aim(&mut walk, self.world(MAP), 1.72);
        if self.interact(&walk) != Some(Use::Map) || !self.reading_map || walk.position() != p {
            return Err("refuge map ray missed the paper".into());
        }
        if !open {
            self.close_map();
        }
        Ok(walk)
    }

    pub(super) fn lamp_camera(
        &mut self,
        scene: &Scene,
        on: bool,
        side: bool,
    ) -> Result<Walk, AnyError> {
        self.lamp = if on { 1.0 } else { 0.0 };
        self.lamp_on = on;
        let p = self.world_xz(if side { [0.89, -0.05] } else { [2.23, 0.82] });
        let mut walk = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing lamp probe floor")?,
        );
        walk.set_photo_pose(1.53, 0.0);
        self.aim(&mut walk, self.world([2.37, 1.28, -1.39]), 1.53);
        Ok(walk)
    }

    pub(super) fn door_camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        let p = self.world_xz([1.35, 0.99]);
        let mut walk = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing door probe floor")?,
        );
        walk.face(self.world_xz([0.94, 2.64]));
        walk.set_photo_pose(1.28, 0.15);
        Ok(walk)
    }

    pub(super) fn adaptation_weight(&self, eye: [f32; 3], powered: bool) -> f32 {
        // Use the same threshold envelope as sound, but not the current wind profile.
        let [x, z] = self.local([eye[0], eye[2]]);
        let smooth = |a: f32, b: f32, v: f32| {
            let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let inner = (1.0 - smooth(3.73, 4.07, x.abs()))
            * (1.0 - smooth(2.28, 3.20, z.abs()))
            * smooth(0.42, 0.87, eye[1] - self.origin[1])
            * (1.0 - smooth(3.1, 3.55, eye[1] - self.origin[1]));
        // The energized radio bay keeps a reference value even if the amber
        // lantern is switched off. Avoid lifting all dark surfaces at once.
        let source = 0.22 + 0.78 * self.lamp;
        inner * if powered { source.max(0.69) } else { source }
    }

    pub(super) fn night_camera(&mut self, scene: &Scene, open: bool) -> Result<Walk, AnyError> {
        let mut door = self.door_camera(scene)?;
        if open {
            self.aim_door(&mut door);
            if self.interact(&door) != Some(Use::Door) {
                return Err("night scene could not open the door".into());
            }
            for _ in 0..55 {
                self.tick(1.0 / 60.0, door.position());
            }
            if self.door < OPEN - 0.01 {
                return Err("night door could not clear its latch".into());
            }
        }
        let p = self.world_xz([0.77, 2.04]);
        let mut shot = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing night camera floor")?,
        );
        shot.face(scene.origins[0]);
        shot.set_photo_pose(1.35, 0.08);
        Ok(shot)
    }

    pub(super) fn focus_camera(
        &mut self,
        scene: &Scene,
        view: FocusView,
    ) -> Result<Walk, AnyError> {
        self.night_camera(scene, true)?;
        let entry = self.world_xz([1.12, 3.24]);
        let mut walk = Walk::new(
            entry,
            entry,
            self.floor(scene, entry).ok_or("missing approach floor")?,
        );
        walk.set_photo_pose(1.51, 0.0);
        if view != FocusView::Entry {
            let mut obstacles = Vec::new();
            self.obstacles(&mut obstacles);
            let mut route = vec![[1.10, 2.09], [1.18, 0.33]];
            if view == FocusView::Return {
                route.push([0.79, 1.96]);
            }
            for local in route {
                let goal = self.world_xz(local);
                if !(0..115)
                    .any(|_| walk.guide(goal, 1.0 / 60.0, &obstacles, |p| self.floor(scene, p)))
                {
                    return Err("focus route was blocked at the threshold or desk".into());
                }
            }
        }
        self.aim(&mut walk, self.world([1.97, 1.59, -1.20]), 1.51);
        Ok(walk)
    }

    pub(super) fn practical_camera(
        &mut self,
        scene: &Scene,
        view: PracticalView,
    ) -> Result<Walk, AnyError> {
        self.practical_camera_offset(scene, view, 0.0)
    }

    /// Diagnostic camera travel around the fixed porch pose, not player movement.
    pub(super) fn practical_camera_offset(
        &mut self,
        scene: &Scene,
        view: PracticalView,
        offset: f32,
    ) -> Result<Walk, AnyError> {
        let (mut p, target, height) = match view {
            PracticalView::Approach => ([4.08, 11.72], [1.20, 1.38, 2.73], 1.66),
            PracticalView::Porch => ([2.99, 6.14], [1.63, 2.04, 2.74], 1.57),
            PracticalView::Beacon => ([6.35, 5.30], [2.48, 0.89, 3.76], 1.57),
            PracticalView::Floor => ([-0.89, 1.54], [1.83, 1.22, -0.92], 1.59),
            PracticalView::FloorSide => ([-0.26, 1.71], [1.89, 1.18, -0.96], 1.59),
            PracticalView::Relay => return Err("relay practical uses the tower pose".into()),
        };
        if !matches!(
            view,
            PracticalView::Approach | PracticalView::Porch | PracticalView::Beacon
        ) {
            self.lamp_on = false;
            self.lamp = 0.0;
        }
        if offset != 0.0 {
            if view != PracticalView::Porch || !offset.is_finite() || offset.abs() > 0.60 {
                return Err("invalid porch camera sweep offset".into());
            }
            p[0] += offset;
        }
        let p = self.world_xz(p);
        let mut camera = Walk::new(
            p,
            p,
            self.floor(scene, p)
                .ok_or("missing practical camera floor")?,
        );
        camera.set_photo_pose(height, 0.0);
        self.aim(&mut camera, self.world(target), height);
        Ok(camera)
    }

    pub(super) fn studio_camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        let p = self.world_xz([-0.83, 1.53]);
        let mut shot = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing studio camera floor")?,
        );
        shot.set_photo_pose(1.62, 0.0);
        self.aim(&mut shot, self.world([2.11, 1.71, -1.29]), 1.62);
        Ok(shot)
    }

    pub(super) fn studio_walk(
        &self,
        scene: &Scene,
        walk: &mut Walk,
        t: f32,
        obstacles: &mut Vec<Obstacle>,
    ) {
        obstacles.clear();
        self.obstacles(obstacles);
        let p = self.world_xz([
            -0.83 + 1.20 * (t * 1.84).sin(),
            1.53 - 1.65 * t.min(1.67) / 1.67,
        ]);
        walk.guide(p, 1.0 / 60.0, obstacles, |p| self.floor(scene, p));
        self.aim(walk, self.world([2.11, 1.71, -1.29]), 1.62);
    }

    pub(super) fn art_camera(&mut self, scene: &Scene, close: bool) -> Result<Walk, AnyError> {
        let _ = self.night_camera(scene, true)?;
        let local = if close { [3.45, 8.28] } else { [6.70, 14.6] };
        let p = self.world_xz(local);
        let mut shot = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing art camera floor")?,
        );
        let height = if close { 2.62 } else { 1.67 };
        shot.set_photo_pose(height, 0.0);
        self.aim(
            &mut shot,
            self.world(if close {
                [1.3, 0.42, 4.86]
            } else {
                [1.65, 1.82, 1.3]
            }),
            height,
        );
        Ok(shot)
    }

    pub(super) fn aim_door(&self, walk: &mut Walk) {
        let (sd, cd) = self.door.sin_cos();
        self.aim(
            walk,
            self.world([DOOR[0] + cd * 0.73, 1.60, DOOR[1] - sd * 0.73]),
            1.28,
        );
    }

    pub(super) fn cup_shift(&self) -> f32 {
        self.cup * self.cup * (3.0 - 2.0 * self.cup) * CUP_TRAVEL
    }

    fn cup_center(&self) -> [f32; 3] {
        let [x, y, z] = super::refuge_art::CUP_CENTER;
        [x + self.cup_shift(), y, z]
    }

    pub(super) fn cup_camera(
        &mut self,
        scene: &Scene,
        moved: bool,
        side: bool,
    ) -> Result<Walk, AnyError> {
        let p = self.world_xz(if side { [3.24, 0.35] } else { [2.64, 0.23] });
        let mut view = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing cup camera floor")?,
        );
        view.set_photo_pose(1.27, 0.0);
        if moved {
            self.aim(&mut view, self.world(self.cup_center()), 1.27);
            if self.interact(&view) != Some(Use::Cup) {
                return Err("cup interaction was blocked".into());
            }
        }
        self.aim(&mut view, self.world([2.65, 1.416, -1.03]), 1.27);
        Ok(view)
    }

    pub(super) fn case_offset(&self) -> f32 {
        let t = self.case_slide;
        t * t * (3.0 - 2.0 * t) * super::refuge_art::CASE_SLIDE
    }

    pub(super) fn lamp_gain(&self) -> f32 {
        self.lamp
    }

    fn case_center(&self) -> [f32; 3] {
        let [x, y, z] = super::refuge_art::CORNER_CASE;
        [x + self.case_offset(), y, z]
    }

    pub(super) fn corner_camera(
        &mut self,
        scene: &Scene,
        moved: bool,
        warm: bool,
        side: bool,
    ) -> Result<Walk, AnyError> {
        let p = self.world_xz(if side { [3.22, 0.31] } else { [2.18, 0.23] });
        let height = 1.34;
        let mut view = Walk::new(
            p,
            p,
            self.floor(scene, p).ok_or("missing corner camera floor")?,
        );
        view.set_photo_pose(height, 0.0);
        if !warm {
            self.aim(&mut view, self.world(LANTERN), height);
            if self.interact(&view) != Some(Use::Lantern) {
                return Err("corner shot could not switch off the farol".into());
            }
        }
        if moved {
            self.aim(&mut view, self.world(self.case_center()), height);
            if self.interact(&view) != Some(Use::Case) {
                return Err("corner shot could not move the case".into());
            }
        }
        self.aim(&mut view, self.world([3.43, 1.56, -1.21]), height);
        Ok(view)
    }

    pub(super) fn packet(
        &self,
        active: bool,
        cup_shadow: bool,
        case_shadow: bool,
    ) -> [[f32; 4]; 4] {
        if !active {
            return [[0.0; 4]; 4];
        }
        let [x, y, z] = self.origin;
        [
            [x, y, z, self.lamp],
            [x + DOOR[0], z + DOOR[1], self.door.cos(), self.door.sin()],
            [y + LID[0], z + LID[1], self.chest.cos(), self.chest.sin()],
            [
                self.cup_shift(),
                f32::from(cup_shadow && self.cup_enabled),
                self.case_offset(),
                f32::from(case_shadow && self.cup_enabled),
            ],
        ]
    }

    pub(super) fn start(&self) -> [f32; 2] {
        self.world_xz(ENTRY)
    }

    fn aim(&self, walk: &mut Walk, target: [f32; 3], camera_height: f32) {
        walk.face([target[0], target[2]]);
        let eye = walk.view().0;
        let run = (target[0] - eye[0]).hypot(target[2] - eye[2]);
        walk.set_photo_pose(camera_height, (eye[1] - target[1]).atan2(run));
    }

    pub(super) fn check(
        &mut self,
        scene: &Scene,
        walk: &mut Walk,
        obstacles: &[Obstacle],
        phase: &mut u8,
        frames: u32,
    ) -> Result<bool, AnyError> {
        let goal = self.world_xz(APPROACH);
        if frames > 480 {
            return Err("refuge traversal did not finish".into());
        }
        match *phase {
            0 => {
                walk.guide(goal, 1.0 / 60.0, obstacles, |p| self.floor(scene, p));
                if frames >= 49 {
                    let z = self.local(walk.position())[1];
                    if !(2.87..3.16).contains(&z) {
                        return Err("closed refuge door did not block the walk".into());
                    }
                    self.aim(walk, self.world([0.96, 1.56, 2.64]), 1.72);
                    if self.interact(walk) != Some(Use::Door) {
                        return Err("door interaction missed".into());
                    }
                    *phase = 1;
                }
            }
            1 => {
                if self.door >= 1.43
                    && walk.guide(goal, 1.0 / 60.0, obstacles, |p| self.floor(scene, p))
                {
                    if !self.inside(walk.position()) {
                        return Err("refuge entry did not reach the interior".into());
                    }
                    *phase = 2;
                }
            }
            2 if walk.guide(self.world_xz([0.21, 0.02]), 1.0 / 60.0, obstacles, |p| {
                self.floor(scene, p)
            }) =>
            {
                self.aim(walk, self.world(CHEST), 1.72);
                if self.interact(walk) != Some(Use::Chest) {
                    return Err("chest interaction missed".into());
                }
                self.aim(walk, self.world(LANTERN), 1.72);
                if self.interact(walk) != Some(Use::Lantern) {
                    return Err("lantern interaction missed".into());
                }
                *phase = 3;
            }
            3 if self.lamp <= 0.01 && self.chest >= 1.11 => {
                if self.interact(walk) != Some(Use::Lantern) {
                    return Err("lantern relight missed".into());
                }
                *phase = 4;
            }
            4 if self.lamp >= 0.99
                && walk.guide(self.world_xz([1.44, 1.35]), 1.0 / 60.0, obstacles, |p| {
                    self.floor(scene, p)
                }) =>
            {
                let [x, z] = self.local(walk.position());
                println!(
                    "{}",
                    serde_json::json!({"type":"nieves_refugio_interior","door_blocked":true,
                    "walked_inside":true,"floor_m":0.5,"local_xz":[x,z],"chest_open":true,"lantern_off_on":true})
                );
                self.aim(walk, self.world([-0.20, 1.33, -2.20]), 1.72);
                *phase = 5;
            }
            _ => {}
        }
        Ok(*phase == 5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_blocked_door_never_plays_latch_and_a_sealed_door_muffles_wind() {
        let mut r = Room::at([0.0; 3]);
        r.door_open = true;
        let listener = [1.35, 1.8, 0.34];
        let closed = r.draft(listener);
        r.tick(0.06, [9.0, 9.0]);
        assert_eq!(r.take_cue(), Some(DoorCue::Unlatch));
        assert!(r.draft(listener).gain > closed.gain);
        for _ in 0..30 {
            r.tick(0.06, [9.0, 9.0]);
        }
        let open = r.draft(listener);
        assert!(open.gain > closed.gain * 4.0 && open.tone > closed.tone * 4.0);
        r.door_open = false;
        r.tick(0.02, [0.37, 1.70]);
        assert!(r.door_open && r.take_cue().is_none());
        r.door_open = false;
        for _ in 0..35 {
            r.tick(0.03, [9.0, 9.0]);
        }
        assert_eq!(r.take_cue(), Some(DoorCue::Latch));
        assert_eq!(r.draft(listener).opening, 0.0);
        r.tick(0.06, [9.0, 9.0]);
        assert!(r.take_cue().is_none());
    }
    #[test]
    fn open_door_allows_a_round_trip_and_side_wall_blocks() {
        let mut room = Room::at([0.0; 3]);
        room.door = OPEN;
        let mut walls = Vec::new();
        room.obstacles(&mut walls);
        let path = |p| Some(room.height(p).unwrap_or(0.0));
        let mut walk = Walk::new([0.0; 2], ENTRY, 0.0);
        for _ in 0..120 {
            if walk.guide(APPROACH, 1.0 / 60.0, &walls, path) {
                break;
            }
        }
        assert!(room.inside(walk.position()));
        for _ in 0..120 {
            if walk.guide([8.0, 0.30], 1.0 / 60.0, &walls, path) {
                break;
            }
        }
        assert!(room.inside(walk.position()));
        for _ in 0..120 {
            if walk.guide(APPROACH, 1.0 / 60.0, &walls, path) {
                break;
            }
        }
        for _ in 0..120 {
            if walk.guide(ENTRY, 1.0 / 60.0, &walls, path) {
                break;
            }
        }
        assert!(!room.inside(walk.position()));
        assert!(walk.position()[1] > 4.75);
    }

    #[test]
    fn a_powered_plafon_does_not_lift_the_entire_room_when_the_farol_is_off() {
        let mut room = Room::at([0.0; 3]);
        room.lamp = 0.0;
        assert!(room.adaptation_weight([1.30, 1.65, 0.40], true) > 0.65);
        assert!(room.adaptation_weight([1.30, 1.65, 0.40], false) < 0.25);
        assert_eq!(room.adaptation_weight([1.30, 1.65, 3.50], true), 0.0);
    }

    #[test]
    fn corner_case_and_farol_are_independent_and_return_is_solid() {
        let mut room = Room::at([0.0; 3]);
        let p = [2.18, 0.23];
        let mut walk = Walk::new(p, p, 0.50);
        walk.set_photo_pose(1.34, 0.0);
        room.aim(&mut walk, LANTERN, 1.34);
        assert_eq!(room.interact(&walk), Some(Use::Lantern));
        room.aim(&mut walk, room.case_center(), 1.34);
        assert_eq!(room.interact(&walk), Some(Use::Case));
        for _ in 0..60 {
            room.tick(1.0 / 60.0, p);
        }
        assert_eq!(room.lamp_gain(), 0.0);
        let packet = room.packet(true, true, true);
        assert_eq!(packet[3][2], super::super::refuge_art::CASE_SLIDE);
        assert_eq!(packet[3][3], 1.0);
        assert_eq!(room.packet(true, true, false)[3][2], packet[3][2]);
        room.aim(&mut walk, room.case_center(), 1.34);
        assert_eq!(room.interact(&walk), Some(Use::Case));
        for _ in 0..60 {
            room.tick(1.0 / 60.0, p);
        }
        assert_eq!(room.case_offset(), 0.0);
        assert_eq!(room.lamp_gain(), 0.0);
        let mut walls = Vec::new();
        room.obstacles(&mut walls);
        assert!(walls.iter().any(|w| w.intersects([3.55, -1.10])));
    }

    #[test]
    fn cup_can_slide_and_return_without_opening_the_map_or_farol() {
        let mut room = Room::at([0.0; 3]);
        let p = [2.64, 0.23];
        let mut walk = Walk::new(p, p, 0.5);
        walk.set_photo_pose(1.27, 0.0);
        room.aim(&mut walk, room.cup_center(), 1.27);
        assert_eq!(room.interact(&walk), Some(Use::Cup));
        room.tick(0.06, p);
        assert!((CUP_TRAVEL..0.0).contains(&room.cup_shift()));
        for _ in 0..60 {
            room.tick(1.0 / 60.0, p);
        }
        assert_eq!(
            room.packet(true, true, false)[3],
            [CUP_TRAVEL, 1.0, 0.0, 0.0]
        );
        assert_eq!(room.packet(false, true, false)[3], [0.0; 4]);
        room.aim(&mut walk, room.cup_center(), 1.27);
        assert_eq!(room.interact(&walk), Some(Use::Cup));
        for _ in 0..60 {
            room.tick(1.0 / 60.0, p);
        }
        assert_eq!(room.cup_shift(), 0.0);
        assert!(room.lamp_on && !room.reading_map);
    }

    #[test]
    fn map_and_lamp_have_separate_targets() {
        let mut room = Room::at([0.0; 3]);
        let p = [1.70, 0.05];
        let mut walk = Walk::new([0.0; 2], p, 0.5);
        room.aim(&mut walk, MAP, 1.72);
        assert_eq!(room.interact(&walk), Some(Use::Map));
        assert!(room.reading_map() && room.lamp_on);
        room.close_map();
        assert!(!room.reading_map());
        assert_eq!(walk.position(), p);
        room.aim(&mut walk, LANTERN, 1.72);
        assert_eq!(room.interact(&walk), Some(Use::Lantern));
        assert!(!room.reading_map() && !room.lamp_on);
    }

    #[test]
    fn leaf_blocks_closed_threshold_and_leaves_room_when_open() {
        let mut room = Room::at([0.0; 3]);
        let eye = [1.0, 3.0];
        assert!(room.leaf(0.0).iter().any(|o| o.intersects([1.0, 2.8])));
        assert!(!room.leaf(OPEN).iter().any(|o| o.intersects([1.0, 2.8])));
        room.door_open = true;
        for _ in 0..45 {
            room.tick(1.0 / 60.0, eye);
        }
        assert_eq!(room.door, OPEN);
        let z = room.height([1.0, 3.4]).unwrap();
        assert!((0.22..0.28).contains(&z));
        assert_eq!(room.height([1.0, 1.0]), Some(0.5));
    }
}
