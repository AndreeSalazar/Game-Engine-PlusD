//! A small interactable authored room; no portal or separate level.
use super::{
    scene::{AnyError, Scene},
    walk::{Obstacle, Walk},
};

const DOOR: [f32; 2] = [0.23, 2.64];
const OPEN: f32 = 1.50;
const LID: [f32; 2] = [1.01, -1.34];
const CHEST: [f32; 3] = [-2.05, 1.04, -1.0];
const LANTERN: [f32; 3] = [2.52, 1.66, -1.25];
const ENTRY: [f32; 2] = [1.01, 4.8];
const APPROACH: [f32; 2] = [1.05, 0.30];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Use {
    Door,
    Chest,
    Lantern,
}
impl Use {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Door => "puerta",
            Self::Chest => "baúl",
            Self::Lantern => "farol",
        }
    }
}

pub(super) struct Room {
    origin: [f32; 3],
    door: f32,
    door_open: bool,
    chest: f32,
    chest_open: bool,
    lamp: f32,
    lamp_on: bool,
    tick: Option<std::time::Instant>,
    walls: [Obstacle; 9],
}

impl Room {
    pub(super) fn new(scene: &Scene) -> Result<Self, AnyError> {
        let [x, z] = scene.refuge_position;
        let floor = scene.floor([x, z]).ok_or("missing refuge floor")?;
        Ok(Self::at([x, floor, z]))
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
            chest: 0.0,
            chest_open: false,
            lamp: 1.0,
            lamp_on: true,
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
        out.extend(self.leaf(self.door));
    }

    fn tick(&mut self, dt: f32, eye: [f32; 2]) {
        let approach =
            |x: f32, goal: f32, speed: f32| x + (goal - x).clamp(-speed * dt, speed * dt);
        let next = approach(self.door, if self.door_open { OPEN } else { 0.0 }, 2.9);
        if (next - self.door).abs() > 0.00001 && self.leaf(next).iter().any(|o| o.intersects(eye)) {
            // A closing leaf cannot trap the player; retry only after another use.
            if !self.door_open {
                self.door_open = true;
            }
        } else {
            self.door = next;
        }
        self.chest = approach(self.chest, if self.chest_open { 1.14 } else { 0.0 }, 3.4);
        self.lamp = approach(self.lamp, if self.lamp_on { 1.0 } else { 0.0 }, 5.7);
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
        }
        Some(what)
    }

    pub(super) fn packet(&self, active: bool) -> [[f32; 4]; 3] {
        if !active {
            return [[0.0; 4]; 3];
        }
        let [x, y, z] = self.origin;
        [
            [x, y, z, self.lamp],
            [x + DOOR[0], z + DOOR[1], self.door.cos(), self.door.sin()],
            [y + LID[0], z + LID[1], self.chest.cos(), self.chest.sin()],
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
