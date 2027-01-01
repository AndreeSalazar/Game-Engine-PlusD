//! One opt-in tower sector. No root displacement from clips and no checkpoint writes.
use super::{Session, TerrainView, View};
use std::f32::consts::FRAC_PI_2;
#[path = "traversal/impulse.rs"]
mod impulse;
#[path = "traversal/links.rs"]
mod links;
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
    pub(super) focus: bool,
    expressive: bool,
    links: links::Links,
    charge: f32,
    angle: f32,
    punch_in: f32,
    approach: f32,
    framing: f32,
    lift: f32,
    lean: f32,
    flight: f32,
    ink: impulse::Ink,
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
    fn spin(&self) -> bool {
        self.flight >= 0.56
    }
    // Estimate the descending crossing of the landing plane from the same
    // launch velocity and gravity as step(). Used only to time the pose.
    fn flight_time(&self, wall: f32, floor: impl Fn([f32; 2]) -> f32) -> f32 {
        let crossing = |surface: f32| {
            let drop = (self.height - surface).max(0.);
            (self.speed_y + (self.speed_y.powi(2) + 36. * drop).sqrt()) / 18.
        };
        let below = floor(self.polar(wall));
        let ahead = floor(self.polar(wall + 5. * crossing(below)));
        if ahead > self.height {
            return crossing(below);
        }
        let t = crossing(ahead);
        crossing(floor(self.polar(wall + 5. * t)).min(self.height))
    }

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
            Mode::Floor | Mode::Roof if self.links.sample().is_some() => (6, 0.),
            Mode::Floor | Mode::Roof if self.charge > 0. => {
                let tail = 0.21 * (1. - ((self.charge - 1.75).max(0.) * 3.).cos());
                (7, self.charge.min(1.75) / 1.75 - tail * 0.52)
            }
            Mode::Floor if self.approach > 0. => (6, self.approach),
            Mode::Floor | Mode::Roof => return None,
            Mode::Rise => (0, self.phase.fract()),
            Mode::Orbit => (if self.side > 0. { 1 } else { 2 }, self.phase.fract()),
            Mode::Vault => (3, self.age / 0.46),
            Mode::Air if self.expressive && !self.spin() => {
                (4, 0.87 + 0.13 * ease(-self.speed_y / 8.))
            }
            Mode::Air if self.expressive => (4, self.age / (self.flight * 1.06)),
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
        let guard = self.expressive
            && self.focus
            && matches!(self.mode, Mode::Floor | Mode::Roof)
            && side.hypot(front) < 0.05
            && body.v[0].hypot(body.v[1]) < 0.15;
        if guard && self.framing == 0. {
            // Keep the same side on release, even if movement immediately reverses.
            self.angle = turn(yaw, body.face + 2.94, 1.) - yaw;
        }
        self.links
            .advance(dt, self.mode, self.charge, guard, front, side);
        self.charge = if guard { self.charge + dt } else { 0. };
        let space = self.mode == Mode::Roof || x.hypot(z) > r + 2.5;
        self.framing = (self.framing
            + if guard && space {
                dt / 0.68
            } else {
                -dt / 0.46
            })
        .clamp(0., 1.);
        let punch =
            ease((self.charge - 0.875) / 0.235) * (1. - 0.59 * ease((self.charge - 1.51) / 0.75));
        self.punch_in += (punch - self.punch_in) * (1. - (-23. * dt).exp());
        self.approach = 0.;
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
                    let facing = self.grab && front > 0. && (yaw - self.theta).cos() > 0.56;
                    if self.expressive && facing {
                        self.approach = (1. - (radius - wall) / 1.94).clamp(0., 1.);
                    }
                    if radius <= wall && facing {
                        self.links.cancel();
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
                        self.links.cancel();
                        self.speed_y = 0.;
                        self.flight = 0.;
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
                    self.links.cancel();
                    self.speed_y = 2.8;
                    self.flight = if self.expressive {
                        self.flight_time(wall, floor)
                    } else {
                        0.
                    };
                    body.v = self.polar(5.);
                    self.enter(Mode::Air);
                    return;
                }
                let drive = self.links.drive(side);
                self.side = drive;
                let orbit = side.abs() > 0.1;
                self.enter(if orbit { Mode::Orbit } else { Mode::Rise });
                let horizontal = drive * 8.65;
                let vertical = if orbit { 1.35 } else { 5.4 };
                self.phase = (self.phase + dt * horizontal.hypot(vertical) / 2.48).fract();
                self.theta += dt * horizontal / wall;
                self.height += dt * vertical;
                body.pos = self.polar(wall);
                body.face = turn(
                    body.face,
                    self.theta - drive * FRAC_PI_2,
                    1. - (-21. * dt).exp(),
                );
                body.yaw = turn(body.yaw, self.theta - 0.24 * drive, 1. - (-10. * dt).exp());
                if self.height >= h - 0.65 {
                    self.height = h - 0.65;
                    self.links.cancel();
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
                if self.flight > 0. {
                    body.face = turn(
                        body.face,
                        self.theta - std::f32::consts::PI,
                        1. - (-11. * dt * ease(self.age / 0.4)).exp(),
                    );
                }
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
        self.run.links.enabled = c.animation_director.as_ref().is_some_and(|d| d.has_links());
        self.run.expressive = c
            .animation_director
            .as_ref()
            .is_some_and(|d| d.has_launch_pair());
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
        let response = 1. - (-10. * dt.min(0.1)).exp();
        self.run.lift += (lift - self.run.lift) * response;
        let lift = self.run.lift;
        let bank = if self.run.mode == Mode::Orbit {
            self.run.side
        } else {
            0.
        };
        self.run.lean += (bank - self.run.lean) * response;
        let close = ease(self.run.framing);
        let snap = self.run.punch_in;
        let yaw = self.yaw + self.run.angle * close;
        let pitch = (self.pitch - 0.19 * lift) * (1. - close) - (0.16 - 0.09 * snap) * close;
        let mut view = View::from_eye([0.; 3], yaw, pitch);
        let (sin, cos) = (0.071 * self.run.lean).sin_cos();
        for i in 0..3 {
            let (x, y) = (view.right[i], view.up[i]);
            view.right[i] = cos * x + sin * y;
            view.up[i] = cos * y - sin * x;
        }
        let eye = [
            self.xz[0] + view.right[0] * 0.09 * close * snap,
            y + 1.03 + 0.30 * lift + close * (-0.16 + 0.48 * snap),
            self.xz[1] + view.right[2] * 0.09 * close * snap,
        ];
        let length =
            (self.orbit_distance + 0.35 * lift) * (1. - close) + (1.67 - 0.90 * snap) * close;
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
            // On the tower the feet face the trajectory instead of the camera.
            let (s, c) = body.face.sin_cos();
            let dx = self.xz[0] - previous[0];
            let dz = self.xz[1] - previous[1];
            let scale = (dt * 3.77).max(1e-5);
            d.set_link(self.run.links.sample());
            d.tick(crate::coast::director::MotionInput {
                dt,
                side,
                front,
                turn,
                speed: (dist / scale).min(1.65),
                run: self.run_held || self.run.grab,
                turn_delta: turn * dt * self.controller.turn_speed,
                velocity: [(-dx * s - dz * c) / scale, (dx * c - dz * s) / scale]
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
    #[test]
    fn time_to_surface_decides_spin_without_changing_launch_or_landing() {
        for (start, deck, spin) in [
            (0.2, 0., false),
            (3.5, 3.2, false),
            (6.29, 3.2, true),
            (10., 0., true),
        ] {
            let mut run = Run {
                expressive: true,
                mode: Mode::Rise,
                height: start,
                ..Default::default()
            };
            let mut body = Body {
                pos: [0., 4.94],
                ..Default::default()
            };
            let floor = |[_, z]: [f32; 2]| if z >= 6. { deck } else { 0. };
            let dt = 1. / 120.;
            run.step(&mut body, [4.2, 11.5], [0.; 2], dt, floor);
            assert_eq!(run.spin(), spin);
            assert_eq!(body.v, [0., 5.]);
            for i in 1..200 {
                run.step(&mut body, [4.2, 11.5], [0.; 2], dt, floor);
                if run.mode == Mode::Land {
                    assert!((i as f32 * dt - run.flight).abs() <= dt);
                    break;
                }
            }
            assert_eq!(run.mode, Mode::Land);
            assert_eq!(run.height, deck);
        }
    }
    #[test]
    fn guard_and_last_stride_require_matching_clips_and_release_without_root_motion() {
        for enabled in [false, true] {
            let mut run = Run {
                expressive: enabled,
                focus: true,
                ..Default::default()
            };
            let mut body = Body {
                pos: [0., 14.],
                ..Default::default()
            };
            for _ in 0..240 {
                run.step(&mut body, [4.2, 11.5], [0.; 2], 1. / 120., |_| 0.);
            }
            assert_eq!(body.pos, [0., 14.]);
            assert_eq!(run.pose().map(|v| (v * 8.) as u32), enabled.then_some(7));
            assert_eq!(run.framing, if enabled { 1. } else { 0. });
            run.grab = true;
            let mut loaded = false;
            for _ in 0..220 {
                run.step(&mut body, [4.2, 11.5], [0., 1.], 1. / 120., |_| 0.);
                assert_eq!(run.charge, 0.);
                loaded |= run.pose().is_some_and(|v| (v * 8.) as u32 == 6);
            }
            assert_eq!(run.framing, 0.);
            assert_eq!(loaded, enabled);
            assert_eq!(run.mode, Mode::Rise);
        }
    }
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
