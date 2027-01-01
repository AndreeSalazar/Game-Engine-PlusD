//! One opt-in tower sector. No root displacement from clips and no checkpoint writes.
use super::{Session, TerrainView, View};
use std::f32::consts::FRAC_PI_2;
const OFFSET: f32 = 0.74;
#[derive(Default, Debug, Clone, Copy, PartialEq)]
enum Mode {
    #[default]
    Floor,
    Rise,
    Orbit,
    Vault,
    Air,
    Land,
    Roof,
}
#[derive(Default)]
pub(super) struct Run {
    pub(super) grab: bool,
    mode: Mode,
    height: f32,
    theta: f32,
    side: f32,
    age: f32,
    speed_y: f32,
    phase: f32,
    on_roof: bool,
}
fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn turn(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a).sin().atan2((b - a).cos()) * k
}
impl Run {
    fn enter(&mut self, state: Mode) {
        if self.mode != state {
            self.mode = state;
            self.age = 0.;
            eprintln!(
                "PlusD traversal {state:?} height={:.2} angle={:.2}",
                self.height, self.theta
            );
        }
    }
    pub(super) fn pose(&self) -> Option<f32> {
        let (slot, u) = match self.mode {
            Mode::Floor | Mode::Roof => return None,
            Mode::Rise => (0, self.phase.fract()),
            Mode::Orbit => (if self.side > 0. { 1 } else { 2 }, self.phase.fract()),
            Mode::Vault => (3, self.age / 0.46),
            Mode::Air => (4, self.age / 0.82),
            Mode::Land => (5, self.age / 0.29),
        };
        Some((slot as f32 + (6. + 36. * u.clamp(0., 1.)) / 49.) / 8.)
    }
    fn polar(&self, r: f32) -> [f32; 2] {
        [self.theta.sin() * r, self.theta.cos() * r]
    }
    fn land(&mut self, h: f32, roof: bool) {
        self.height = h;
        self.on_roof = roof;
        self.speed_y = 0.;
        self.enter(Mode::Land);
    }
    fn step(
        &mut self,
        body: &mut Body,
        course: [f32; 2],
        cmd: [f32; 2],
        dt: f32,
        floor: impl Fn([f32; 2]) -> f32,
    ) {
        let [r, h] = course;
        let [side, front] = cmd;
        let [x, z] = body.pos;
        let yaw = body.yaw;
        let wall = r + OFFSET;
        self.age += dt;
        match self.mode {
            Mode::Floor | Mode::Roof => {
                let roof = self.mode == Mode::Roof;
                let pace = if self.grab { 6.2 } else { 3.77 };
                let (s, c) = yaw.sin_cos();
                let mult = pace / side.hypot(front).max(1.);
                let goal = [
                    (c * side - s * front) * mult,
                    (-s * side - c * front) * mult,
                ];
                for (v, d) in body.v.iter_mut().zip(goal) {
                    *v += (d - *v) * (1. - (-14. * dt).exp());
                    if v.abs() < 0.01 {
                        *v = 0.;
                    }
                }
                let mut q = [x + body.v[0] * dt, z + body.v[1] * dt];
                let radius = q[0].hypot(q[1]);
                self.theta = q[0].atan2(q[1]);
                if roof {
                    if radius > r - 0.25 {
                        q = self.polar(r - 0.25);
                    }
                    self.height = h;
                } else {
                    if radius <= wall && self.grab && front > 0. && (yaw - self.theta).cos() > 0.56
                    {
                        self.phase = 0.;
                        self.side = 0.;
                        self.enter(Mode::Rise);
                        body.pos = self.polar(wall);
                        body.v = [0.; 2];
                        return;
                    }
                    if radius < r + 0.35 {
                        q = self.polar(r + 0.35);
                    }
                    let next = floor(q);
                    if next > self.height + 0.32 {
                        body.v = [0.; 2];
                        return;
                    }
                    if next < self.height - 0.32 {
                        self.speed_y = 0.;
                        self.enter(Mode::Air);
                    } else {
                        self.height = next;
                    }
                }
                body.pos = q;
                if body.v[0].hypot(body.v[1]) > 0.1 {
                    body.face = turn(
                        body.face,
                        (-body.v[0]).atan2(-body.v[1]),
                        1. - (-14. * dt).exp(),
                    );
                }
            }
            Mode::Rise | Mode::Orbit => {
                if !self.grab || front < 0. {
                    self.speed_y = 2.8;
                    body.v = self.polar(5.);
                    self.enter(Mode::Air);
                    return;
                }
                self.side = side;
                let orbit = side.abs() > 0.1;
                self.enter(if orbit { Mode::Orbit } else { Mode::Rise });
                let horizontal = side * 8.65;
                let vertical = if orbit { 1.35 } else { 5.4 };
                self.phase = (self.phase + dt * horizontal.hypot(vertical) / 2.48).fract();
                self.theta += dt * horizontal / wall;
                self.height += dt * vertical;
                body.pos = self.polar(wall);
                body.face = turn(
                    body.face,
                    self.theta - side * FRAC_PI_2,
                    1. - (-21. * dt).exp(),
                );
                body.yaw = turn(body.yaw, self.theta - 0.24 * side, 1. - (-10. * dt).exp());
                if self.height >= h - 0.65 {
                    self.height = h - 0.65;
                    self.enter(Mode::Vault);
                }
            }
            Mode::Vault => {
                let t = (self.age / 0.46).min(1.);
                self.height = h - 0.65 + 0.65 * ease(t) + 0.69 * (t * std::f32::consts::PI).sin();
                body.pos = self.polar(wall - 1.94 * ease(t));
                body.face = turn(body.face, self.theta, 1. - (-14. * dt).exp());
                body.yaw = turn(body.yaw, self.theta, 1. - (-10. * dt).exp());
                if t >= 1. {
                    self.land(h, true);
                }
            }
            Mode::Air => {
                let old = self.height;
                self.height += self.speed_y * dt - 9. * dt * dt;
                self.speed_y -= 18. * dt;
                let mut q = [x + body.v[0] * dt, z + body.v[1] * dt];
                let mut support = floor(q);
                if q[0].hypot(q[1]) < r + 0.35 || support > old + 0.01 {
                    q = body.pos;
                    body.v = [0.; 2];
                    support = floor(q);
                }
                body.pos = q;
                if self.speed_y <= 0. && self.height <= support {
                    self.land(support, false);
                }
            }
            Mode::Land => {
                body.v = [0.; 2];
                if self.age >= 0.29 {
                    self.enter(if self.on_roof {
                        Mode::Roof
                    } else {
                        Mode::Floor
                    });
                }
            }
        }
    }
}
#[derive(Default)]
struct Body {
    pos: [f32; 2],
    v: [f32; 2],
    yaw: f32,
    face: f32,
}
impl Session {
    pub(super) fn tower_view(
        &mut self,
        course: [f32; 2],
        dt: f32,
        side: f32,
        front: f32,
    ) -> TerrainView {
        let c = self.coast.as_ref().expect("tower sector");
        let mut body = Body {
            pos: self.xz,
            v: self.velocity,
            yaw: self.yaw,
            face: self.actor_delta[3],
        };
        let previous = body.pos;
        let mut time = dt.min(0.1);
        while time > 0. {
            let part = time.min(1. / 120.);
            self.run
                .step(&mut body, course, [side, front], part, |p| c.walk_height(p));
            for (i, v) in body.pos.iter_mut().enumerate() {
                let limit = c.half_extent(i) - 0.5;
                *v = v.clamp(-limit, limit);
            }
            time -= part;
        }
        self.xz = body.pos;
        self.yaw = body.yaw;
        self.velocity = body.v;
        let dist = (previous[0] - self.xz[0]).hypot(previous[1] - self.xz[1]);
        self.walk_time += dist / 3.77;
        self.walk_weight = (dist / (dt * 3.77).max(0.0001)).min(1.);
        self.idle_time += dt;
        let y = self.run.height;
        self.actor_delta = [
            self.xz[0] - c.actor_position[0],
            y - c.actor_position[1],
            self.xz[1] - c.actor_position[2],
            body.face,
        ];
        let lift = match self.run.mode {
            Mode::Rise | Mode::Orbit => {
                ease(self.run.height / 1.65) * (1. - ease((self.run.height - course[1] + 2.6) / 2.))
            }
            _ => 0.,
        };
        let mut view = View::from_eye([0.; 3], self.yaw, self.pitch - 0.19 * lift);
        let eye = [self.xz[0], y + 1.03 + 0.30 * lift, self.xz[1]];
        let length = self.orbit_distance + 0.8 * lift;
        view.eye = eye;
        for j in 1..=32 {
            let d = length * j as f32 / 32.;
            let q: [f32; 3] = std::array::from_fn(|i| eye[i] - view.forward[i] * d);
            if (q[0].hypot(q[2]) < course[0] + 0.14 && q[1] < course[1] + 0.16)
                || q[1] < c.walk_height([q[0], q[2]]) + 0.16
            {
                break;
            }
            view.eye = q;
        }
        let turn = f32::from(u8::from(self.held[4])) - f32::from(u8::from(self.held[5]));
        if let Some(d) = self
            .coast
            .as_mut()
            .and_then(|c| c.animation_director.as_mut())
        {
            d.tick(crate::coast::director::MotionInput {
                dt,
                side,
                front,
                turn,
                speed: self.walk_weight,
                run: self.run_held,
                turn_delta: turn * dt * self.controller.turn_speed,
                velocity: [
                    ((self.xz[0] - previous[0]) * view.forward[0]
                        + (self.xz[1] - previous[1]) * view.forward[2])
                        / (dt * 3.77).max(1e-5),
                    ((self.xz[0] - previous[0]) * view.right[0]
                        + (self.xz[1] - previous[1]) * view.right[2])
                        / (dt * 3.77).max(1e-5),
                ]
                .map(|v| v.clamp(-1., 1.)),
            });
        }
        self.follow_eye = Some(view.eye);
        TerrainView {
            basis: [
                self.free_eye.unwrap_or(view.eye),
                view.right,
                view.up,
                view.forward,
            ],
            focal: 1. / (self.controller.vertical_fov_deg.to_radians() * 0.5).tan(),
            near: 0.08,
            far: 3000.,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn simulate(direction: f32, kick: bool, hz: usize) -> (Run, Body) {
        let mut run = Run {
            grab: true,
            ..Default::default()
        };
        let mut b = Body {
            pos: [0., 14.],
            ..Default::default()
        };
        for f in 0..hz * 7 {
            let t = f as f32 / hz as f32;
            run.grab = !kick || t < 3.35;
            let side = if (149.0 / 60.0..5.25).contains(&t) && (!kick || t < 3.35) {
                direction
            } else {
                0.
            };
            run.step(
                &mut b,
                [4.2, 11.5],
                [
                    side,
                    if t < 5.9 && (!kick || t < 3.35) {
                        1.
                    } else {
                        0.
                    },
                ],
                1. / hz as f32,
                |[x, z]| {
                    if (7.0..=12.).contains(&x.abs()) && z.abs() <= 3. {
                        3.2
                    } else {
                        0.
                    }
                },
            );
            if matches!(run.mode, Mode::Rise | Mode::Orbit) {
                assert!((b.pos[0].hypot(b.pos[1]) - 4.94).abs() < 0.001);
            }
            assert!(run.pose().is_none_or(|p| (0.0..1.).contains(&p)));
        }
        (run, b)
    }
    #[test]
    fn clockwise_and_counterclockwise_reach_roof() {
        for hz in [60, 120] {
            for dir in [-1., 0., 1.] {
                let (r, b) = simulate(dir, false, hz);
                assert_eq!(r.mode, Mode::Roof);
                assert_eq!(r.height, 11.5);
                assert!(b.pos[0].hypot(b.pos[1]) < 4.2);
            }
        }
    }
    #[test]
    fn leaving_wall_lands_on_side_platform() {
        let (r, _) = simulate(1., true, 120);
        assert_eq!(r.mode, Mode::Floor);
        assert_eq!(r.height, 3.2);
    }
}
