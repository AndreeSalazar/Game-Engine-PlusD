//! Grounded outdoor camera for the Nieves ash viewer, separate from benchmark cameras.
use plusd_window::Key;
use std::time::Instant;

const SPEED: f32 = 3.8;
const EYE_HEIGHT: f32 = 1.72;
const OVERVIEW_HEIGHT: f32 = 7.5;
const RADIUS: f32 = 0.31;
// The paged terrain window extends about 190 m from its center.
const LIMIT: f32 = 88.0;
const MAX_FRAME_S: f32 = 0.05;

#[derive(Clone, Copy)]
pub(super) struct Obstacle {
    pub(super) min: [f32; 2],
    pub(super) max: [f32; 2],
}

impl Obstacle {
    pub(super) fn intersects(self, point: [f32; 2]) -> bool {
        (0..2).all(|a| point[a] > self.min[a] - RADIUS && point[a] < self.max[a] + RADIUS)
    }
}

pub(super) struct Walk {
    anchor: [f32; 2],
    point: [f32; 2],
    floor: f32,
    yaw: f32,
    pitch: f32,
    overview: bool,
    eye_height: f32,
    held: [bool; 8],
    tick: Option<Instant>,
    support_y: f32,
    support_tick: Option<Instant>,
    boot_impact: Option<(Instant, f32)>,
}
impl Walk {
    pub(super) fn new(anchor: [f32; 2], point: [f32; 2], floor: f32) -> Self {
        Self {
            anchor,
            point,
            floor,
            yaw: 0.0,
            pitch: 0.1,
            overview: false,
            eye_height: EYE_HEIGHT,
            held: [false; 8],
            tick: None,
            support_y: 0.0,
            support_tick: None,
            boot_impact: None,
        }
    }

    pub(super) fn view(&self) -> ([f32; 3], f32, f32) {
        (
            [
                self.point[0],
                self.floor
                    + if self.overview {
                        OVERVIEW_HEIGHT
                    } else {
                        self.eye_height + self.support_y - self.boot_drop()
                    },
                self.point[1],
            ],
            self.yaw,
            self.pitch,
        )
    }

    pub(super) fn snow_support(&mut self, now: Instant, above_ground: f32) {
        let dt = self.support_tick.replace(now).map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.050)
        });
        self.support_y +=
            (above_ground.clamp(0.0, 0.45) - self.support_y) * (1.0 - (-dt * 13.0).exp());
    }

    pub(super) fn snow_land(&mut self, now: Instant, sink: f32) {
        self.boot_impact = Some((now, (sink * 0.60).min(0.052)));
    }

    fn boot_drop(&self) -> f32 {
        self.boot_impact.map_or(0.0, |(start, depth)| {
            let t = Instant::now()
                .saturating_duration_since(start)
                .as_secs_f32();
            if t >= 0.21 {
                0.0
            } else {
                let q = (t / 0.063).min(1.0);
                let settle = ((0.21 - t) / 0.147).clamp(0.0, 1.0);
                depth * q * q * (3.0 - 2.0 * q) * settle * settle
            }
        })
    }

    pub(super) fn face(&mut self, target: [f32; 2]) {
        self.yaw = (self.point[0] - target[0]).atan2(self.point[1] - target[1]);
    }

    pub(super) fn set_photo_pose(&mut self, height: f32, pitch: f32) {
        self.eye_height = height;
        self.pitch = pitch;
    }

    pub(super) fn position(&self) -> [f32; 2] {
        self.point
    }

    pub(super) fn clear_input(&mut self) {
        self.held.fill(false);
        self.tick = None;
    }

    pub(super) fn key(&mut self, key: Key, pressed: bool, repeat: bool) {
        let index = match key {
            Key::W => 0,
            Key::S => 1,
            Key::D => 2,
            Key::A => 3,
            Key::Left => 4,
            Key::Right => 5,
            Key::Down => 6,
            Key::Up => 7,
            Key::F6 if pressed && !repeat => {
                self.overview = !self.overview;
                return;
            }
            _ => return,
        };
        self.held[index] = pressed;
    }

    pub(super) fn look_mouse(&mut self, delta: [f64; 2]) {
        if !delta.into_iter().all(f64::is_finite) {
            return;
        }
        let [x, y] = delta.map(|v| v.clamp(-400.0, 400.0) as f32 * 0.0026);
        self.yaw = (self.yaw - x).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + y).clamp(-1.30, 1.30);
    }

    pub(super) fn frame(
        &mut self,
        now: Instant,
        obstacles: &[Obstacle],
        height: impl Fn([f32; 2]) -> Option<f32>,
    ) {
        let dt = self
            .tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(MAX_FRAME_S));
        let axis = |a: usize, b: usize| f32::from(self.held[a]) - f32::from(self.held[b]);
        self.yaw = (self.yaw + axis(4, 5) * 1.65 * dt).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + axis(6, 7) * 1.1 * dt).clamp(-1.30, 1.30);
        let [forward, side] = [axis(0, 1), axis(2, 3)];
        let speed = SPEED * dt / forward.hypot(side).max(1.0);
        let (sin, cos) = self.yaw.sin_cos();
        self.step(
            [
                (-sin * forward + cos * side) * speed,
                (-cos * forward - sin * side) * speed,
            ],
            obstacles,
            height,
        );
    }

    pub(super) fn guide(
        &mut self,
        goal: [f32; 2],
        dt: f32,
        obstacles: &[Obstacle],
        height: impl Fn([f32; 2]) -> Option<f32>,
    ) -> bool {
        let [dx, dz] = [goal[0] - self.point[0], goal[1] - self.point[1]];
        let distance = dx.hypot(dz);
        if distance < 0.035 {
            return true;
        }
        let desired = (-dx).atan2(-dz);
        let turn = (desired - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        self.yaw += turn.clamp(-dt * 3.0, dt * 3.0);
        let stride = (SPEED * dt.min(MAX_FRAME_S)).min(distance);
        self.step(
            [dx / distance * stride, dz / distance * stride],
            obstacles,
            height,
        );
        false
    }

    fn step(
        &mut self,
        delta: [f32; 2],
        obstacles: &[Obstacle],
        height: impl Fn([f32; 2]) -> Option<f32>,
    ) {
        if delta == [0.0; 2] {
            return;
        }
        let valid = |from: [f32; 2], to: [f32; 2], floor: f32| {
            if (0..2).any(|i| (to[i] - self.anchor[i]).abs() > LIMIT)
                || obstacles.iter().any(|o| o.intersects(to))
            {
                return None;
            }
            let h = height(to)?;
            let run = (to[0] - from[0]).hypot(to[1] - from[1]);
            // Follow plausible ground grades; don't climb a cliff or snap through a drop.
            (h.is_finite() && (h - floor).abs() < 0.12 + run * 0.95).then_some(h)
        };
        let next = [self.point[0] + delta[0], self.point[1] + delta[1]];
        if let Some(h) = valid(self.point, next, self.floor) {
            self.point = next;
            self.floor = h;
            return;
        }
        // Let a diagonal input slide along an exterior wall instead of sticking.
        for (i, d) in delta.into_iter().enumerate() {
            if d == 0.0 {
                continue;
            }
            let mut next = self.point;
            next[i] += d;
            if let Some(h) = valid(self.point, next, self.floor) {
                self.point = next;
                self.floor = h;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collision_slides_and_ground_limits_reject_cliffs_and_edge_of_window() {
        let mut w = Walk::new([0.0; 2], [0.0; 2], 0.0);
        let wall = [Obstacle {
            min: [0.45, -2.0],
            max: [1.5, 2.0],
        }];
        let ground = |p: [f32; 2]| Some(p[1] * 0.1);
        w.step([0.19, 0.19], &wall, ground);
        assert_eq!(w.position(), [0.0, 0.19]);
        assert!((w.view().0[1] - 1.739).abs() < 1e-5);
        w.step([0.0, 0.19], &[], |_| Some(1.0));
        assert_eq!(w.position(), [0.0, 0.19]);
        let mut edge = Walk::new([0.0; 2], [87.92, 0.0], 0.0);
        edge.step([0.19, 0.0], &[], |_| Some(0.0));
        assert_eq!(edge.position(), [87.92, 0.0]);
    }

    #[test]
    fn diagonal_speed_is_limited_and_focus_loss_stops_motion() {
        let mut w = Walk::new([0.0; 2], [0.0; 2], 0.0);
        let start = Instant::now();
        w.key(Key::W, true, false);
        w.key(Key::D, true, false);
        w.frame(start, &[], |_| Some(0.0));
        w.frame(start + std::time::Duration::from_millis(50), &[], |_| {
            Some(0.0)
        });
        let [x, z] = w.position();
        assert!((x.hypot(z) - SPEED * 0.05).abs() < 1e-5);
        w.clear_input();
        w.frame(start + std::time::Duration::from_secs(1), &[], |_| {
            Some(0.0)
        });
        assert_eq!(w.position(), [x, z]);
    }
}
