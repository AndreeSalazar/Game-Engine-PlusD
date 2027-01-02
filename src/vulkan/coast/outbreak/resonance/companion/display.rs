use super::super::{fx::Batch, gesture::Pose, smooth};
use super::{Mode, Point, Profile, Pulse, State, V};
use std::f32::consts::TAU;
pub(super) const OPEN: f32 = 0.62;
fn mix(a: f32, b: f32, w: f32) -> f32 {
    a + (b - a) * w
}
fn blend(a: V, b: V, w: f32) -> V {
    std::array::from_fn(|i| mix(a[i], b[i], w))
}
fn angle(a: f32, b: f32, w: f32) -> f32 {
    a + (b - a).sin().atan2((b - a).cos()) * w
}
// Leave two simulation ticks for the wrist to open before casting off.
fn release(t: f32) -> f32 {
    smooth((t - 2.) / 8.)
}
fn receive(u: f32) -> f32 {
    smooth((u - 0.54) / 0.46)
}
fn local(p: Point, yaw: f32, side: f32, up: f32, ahead: f32) -> V {
    let (s, c) = yaw.sin_cos();
    [p[0] + side * c - ahead * s, up, p[1] - side * s - ahead * c]
}
impl State {
    pub(super) fn return_time(&self) -> u16 {
        if self.giant { 48 } else { 21 }
    }
    fn action(&self, c: &Profile, alpha: f32) -> Option<(usize, f32)> {
        let t = self.age as f32 + alpha;
        Some(match self.mode {
            Mode::Held if c.continuous_grip && self.shot > 0 => {
                // The first and third tick coincide at the ready pose. A burst
                // can restart after two ticks without resetting the wrists.
                let age = f32::from(8 - self.shot) + alpha;
                (0, (age + 0.7) / 8.7)
            }
            Mode::Held if self.shot > 0 => (
                0,
                [0., 0.92, 0.79, 0.64, 0.54, 0.44, 0.31, 0.23, 0.16][self.shot as usize],
            ),
            Mode::Held if c.continuous_grip && self.reload > 0. && self.reload_start > 0. => {
                let left = (self.reload - self.reload_step * alpha).max(0.);
                (2, (1. - left / self.reload_start).clamp(0., 1.))
            }
            Mode::Held if self.reload > 0. => (2, 1. - self.reload),
            Mode::Held => return None,
            Mode::Approach => (1, (t / 20.).min(0.5)),
            // A call can interrupt the first ten ticks, while the support
            // hand is still opening. Finish Offer at its shared waiting pose
            // before handing over to the empty-handed part of Receive.
            Mode::Return
                if c.continuous_grip && self.flight_age.saturating_sub(self.age) < 10 && t < 6. =>
            {
                let start = self.flight_age.saturating_sub(self.age) as f32 / 20.;
                (1, mix(start, 0.5, smooth(t / 6.)))
            }
            Mode::Return => (3, 0.3 + 0.7 * t / self.return_time() as f32),
            _ => (1, 0.5),
        })
    }
    fn held(&self, c: &Profile, p: Point, yaw: f32, alpha: f32) -> Pose {
        let (slot, u) = self.action(c, alpha).unwrap_or((0, 0.));
        let sample = (u * 49.).clamp(0., 49.);
        let path = &c.paths[slot];
        let [x, y, z, h, v] = if c.continuous_grip {
            let lo = sample as usize;
            let a = path[lo];
            let b = path[(lo + 1).min(49)];
            std::array::from_fn(|i| {
                if i == 3 {
                    angle(a[i], b[i], sample.fract())
                } else {
                    mix(a[i], b[i], sample.fract())
                }
            })
        } else {
            path[sample.round() as usize]
        };
        Pose {
            center: local(p, yaw, x, y, z),
            heading: yaw + h,
            pitch: v,
            scale: 0.976,
            jaw: 0.05
                + if self.shot > 0 {
                    0.32 * ((self.shot as f32 - alpha) / 8.).powi(3)
                } else {
                    0.22 * (u * TAU * 3.).sin().abs()
                },
        }
    }
    fn food(&self) -> Point {
        let index = if matches!(self.mode, Mode::Belch | Mode::Wait) {
            self.next.saturating_sub(1)
        } else {
            self.next
        };
        self.scraps[index.min(self.count.saturating_sub(1))]
    }
    pub(super) fn pose(&self, c: &Profile, p: Point, yaw: f32, alpha: f32) -> Pose {
        let mut q = self.held(c, p, yaw, alpha);
        if self.mode == Mode::Held {
            return q;
        }
        let t = self.age as f32 + alpha;
        if self.mode == Mode::Return {
            let u = t / self.return_time() as f32;
            let lift = smooth(u / 0.37);
            let catch = receive(u);
            // A large weapon folds before reaching the shoulder. Its jaw and
            // yaw settle while the last part of the arc is still visible.
            let fold = if self.peak > 1. {
                smooth((u - 0.51) / 0.425)
            } else {
                catch
            };
            let peak = if self.giant {
                local(p, yaw, 2., 13.2, 29.)
            } else {
                local(p, yaw, 1.2, 1.85 + self.peak * 0.46, 2.6)
            };
            q.center = blend(blend(self.from, peak, lift), q.center, catch);
            q.center[1] += catch * (1. - catch) * 1.14;
            q.scale = mix(mix(self.from_scale, self.peak, lift), q.scale, fold);
            q.heading = angle(angle(self.from_heading, yaw + 1.48, lift), q.heading, fold);
            q.pitch = mix(mix(self.from_pitch, 0.16, lift), q.pitch, fold);
            q.jaw = mix(mix(self.from_jaw, OPEN, lift), 0.05, fold);
            return q;
        }
        let fly = if self.mode == Mode::Approach {
            release(t)
        } else {
            1.
        };
        let u = if self.mode == Mode::Eat {
            t / c.bite_ticks as f32
        } else {
            0.
        };
        let mut target = self.food();
        if self.mode == Mode::Eat && self.next > 0 {
            let prev = self.scraps[self.next - 1];
            target = std::array::from_fn(|i| mix(prev[i], target[i], smooth(u / 0.55)));
        }
        let belch = if self.mode == Mode::Belch {
            smooth(t / 4.) * (1. - smooth((t - 5.) / 12.))
        } else {
            0.
        };
        let drop = (u * std::f32::consts::PI).sin().powi(2);
        // Feed changes the visible volume before the bite commits. Inventory
        // still changes exactly once, on the fixed step in advance_companion.
        let fullness = (self.full as f32 + smooth((u - 0.42) / 0.58)) / c.capacity as f32;
        let size = if self.mode == Mode::Belch {
            mix(2.31 + 0.29 * belch, 1.15, smooth((t - 4.) / 13.))
        } else {
            1.15 + 1.16 * fullness + 0.35 * drop
        };
        let bob = 0.1 * ((self.flight_age as f32 + alpha) * 0.58).sin();
        let at = [
            target[0] + size * 0.32,
            1.43 + bob - drop * 0.38 + 0.62 * belch,
            target[1] + 0.21,
        ];
        q.center = blend(q.center, at, fly);
        let bow = 4. * fly * (1. - fly);
        q.center[0] += 0.48 * bow * yaw.cos();
        q.center[2] -= 0.48 * bow * yaw.sin();
        q.center[1] += bow * 0.84;
        q.heading = angle(q.heading, 1.13, fly);
        q.pitch = mix(q.pitch, -0.42 - 0.43 * drop + belch, fly) + 0.29 * bow;
        q.scale = mix(q.scale, size, fly);
        q.jaw = mix(0.05, 0.32 + 0.91 * drop + 0.84 * belch, fly);
        q
    }
}
impl Pulse {
    pub(in super::super) fn companion_attachment_weight(&self, alpha: f32) -> f32 {
        if self.companion.is_none() {
            return 0.;
        }
        let a = &self.state.autonomous;
        let t = a.age as f32 + alpha;
        match a.mode {
            Mode::Held => 1.,
            Mode::Approach => 1. - release(t),
            Mode::Return => {
                let start = a.flight_age.saturating_sub(a.age) as f32;
                let opening = (1. - release(start)) * (1. - smooth(t / 6.));
                opening + receive(t / a.return_time() as f32)
            }
            _ => 0.,
        }
    }
    pub(in super::super) fn companion_phase(&self, alpha: f32) -> Option<f32> {
        let c = self.companion.as_ref()?;
        let (slot, u) = self.state.autonomous.action(c, alpha)?;
        Some((4. + slot as f32 + u.min(0.9999)) / 8.)
    }
    pub(in super::super) fn companion_frame(&self, alpha: f32) -> Option<V> {
        let a = &self.state.autonomous;
        if self.companion.is_none() || self.active() {
            return None;
        }
        let t = a.age as f32 + alpha.clamp(0., 1.);
        let w = match a.mode {
            Mode::Held if a.shot > 0 && self.continuous_grip() => {
                let u = f32::from(8 - a.shot) + alpha.clamp(0., 1.);
                let drive = smooth(u / 0.56) * (1. - smooth((u - 0.56) / 1.44));
                return Some([0.057 * drive, 0.013 * drive, 0.]);
            }
            Mode::Held => return None,
            Mode::Approach => smooth(t / 10.),
            Mode::Return => {
                smooth((a.flight_age as f32 + alpha) / 10.)
                    * (1. - receive(t / a.return_time() as f32))
            }
            _ => 1.,
        };
        let sky = if a.giant { smooth(t / 18.) * w } else { 0. };
        Some([1.1 * w + 2.5 * sky, 0.29 * w + 2.12 * sky, 0.25 * w])
    }
    pub(in super::super) fn companion_anchor(&self, alpha: f32) -> Option<(V, f32)> {
        let q = self.state.autonomous.held(
            self.companion.as_ref()?,
            self.state.player,
            self.state.yaw,
            alpha,
        );
        Some((q.center, q.scale))
    }
    pub(in super::super) fn companion_pose(&self, alpha: f32) -> Option<Pose> {
        let c = self.companion.as_ref()?;
        if self.active() {
            return None;
        }
        let a = &self.state.autonomous;
        a.action(c, alpha)?;
        Some(a.pose(c, self.state.player, self.state.yaw, alpha))
    }
    /// A compact yellow status glyph, not a change to the model or its actions.
    pub(in super::super) fn hunger_marker(&self, ammo: u8, b: &mut Batch<'_>) {
        if !self.hungry(ammo) {
            return;
        }
        let Some(c) = &self.companion else {
            return;
        };
        let q = self
            .state
            .autonomous
            .held(c, self.state.player, self.state.yaw, 0.);
        let [x, y, z] = self.socket_center(q.center);
        let (s, k) = self.state.yaw.sin_cos();
        // Two opposing amber arcs; the open center stays clear of the model.
        let organic = c.hunger_style == super::HungerStyle::Organic;
        let phase = TAU * (self.state.autonomous.age % 48) as f32 / 48.;
        let breath = if organic { phase.sin() } else { 0. };
        let yellow = [2.85 + 0.20 * breath, 1.75 + 0.19 * breath, 0.045];
        let point = |side: f32, theta: f32| {
            let u = 0.22 + side * (0.125 + 0.012 * breath) * theta.cos();
            [
                x + k * u,
                y + 0.31 + (0.125 - 0.006 * breath) * theta.sin(),
                z - s * u,
            ]
        };
        for side in [-1., 1.] {
            for j in 0..8 {
                let a = -0.86 + 1.72 * j as f32 / 8.;
                let end = -0.86 + 1.72 * (j + 1) as f32 / 8.;
                let taper = if organic {
                    0.007 + 0.005 * (((j as f32 + 0.5) / 8.) * std::f32::consts::PI).sin()
                } else {
                    0.010
                };
                b.filament(point(side, a), point(side, end), taper, yellow);
            }
        }
    }
    pub(in super::super) fn companion_effects(&self, q: &Pose, b: &mut Batch<'_>, alpha: f32) {
        let Some(c) = &self.companion else { return };
        let a = &self.state.autonomous;
        let t = a.age as f32 + alpha;
        let mount = self.placement(q, alpha);
        let point = |x: f32, y: f32, z: f32| mount.point([z, -x, y]);
        let mouth = point(0., 0., 0.43);
        if matches!(a.mode, Mode::Approach | Mode::Return)
            && self.visual_socket.is_some()
            && c.continuous_grip
        {
            self.grip_lines(
                &mount,
                [mount.center; 2],
                1. - self.companion_attachment_weight(alpha),
                b,
            );
        }
        let red = [3.8, 0.027, 0.09];
        let gold = [5.1, 1.33, 0.34];
        let cyan = [0.12, 1.65, 2.2];
        if a.mode == Mode::Held {
            if c.pressure_waves && a.shot > 0 {
                super::super::pressure::muzzle(b, point, f32::from(8 - a.shot) + alpha);
            }
            if a.shot >= 7 {
                let elapsed = f32::from(8 - a.shot) + alpha;
                let k = (1. - smooth(elapsed / 2.)).powi(2);
                for j in 0..13 {
                    let (s, v) = (TAU * j as f32 / 13.).sin_cos();
                    let tip = point(s * 0.22 * k, v * 0.22 * k, 0.44 + 0.12 * (j % 4) as f32 * k);
                    b.filament(mouth, tip, 0.024 * k, if j % 2 == 0 { gold } else { red });
                }
                b.filament(mouth, point(0., 0., 0.47 + k * 0.78), 0.054 * k, gold);
            } else if a.reload > 0. && (!c.continuous_grip || a.shot == 0) {
                let reload = if c.continuous_grip {
                    1. - a.action(c, alpha).map_or(0., |(_, u)| u)
                } else {
                    a.reload
                };
                if c.pressure_waves {
                    // A small pressure lock crosses the sliding palm on contact.
                    let lock = ((1. - reload) * 49. - 33.) / 7.;
                    if (0.0..1.).contains(&lock) {
                        let r = 0.084 + 0.15 * lock;
                        let ring = |j: usize| {
                            let (sn, cs) = (j as f32 * TAU / 26. + lock).sin_cos();
                            point(r * cs, r * sn, 0.205 + lock * 0.08)
                        };
                        for j in 0..26 {
                            if j % 13 < 10 {
                                b.filament(ring(j), ring(j + 1), 0.011 * (1. - lock), gold);
                            }
                        }
                    }
                }
                for j in 0..28 {
                    let u = (j as f32 / 28. - reload * 1.5).rem_euclid(1.);
                    let (s, v) = (u * TAU * 2. + reload * 11.).sin_cos();
                    b.spark(
                        point(s * 0.119, v * 0.119, 0.36 - 0.56 * u),
                        [0.; 3],
                        0.013,
                        if j % 3 == 0 { cyan } else { red },
                    );
                }
            }
            return;
        }
        if matches!(a.mode, Mode::Approach | Mode::Eat) {
            for (j, &[x, z]) in a.scraps[..a.count].iter().enumerate().skip(a.next) {
                for k in 0..24 {
                    let f = k as f32 / 24.;
                    let u = if a.mode == Mode::Eat && j == a.next {
                        smooth((t / c.bite_ticks as f32 - 0.27 * f) / 0.66)
                    } else {
                        0.
                    };
                    let (s, v) = (f * TAU * 5. + u * 7.).sin_cos();
                    let mut pos = blend([x + s * 0.62, 0.08 + f * 0.23, z + v * 0.46], mouth, u);
                    pos[1] += u * (1. - u) * (1.5 + f);
                    b.spark(
                        pos,
                        [0., 0.032 + u * 0.076, 0.],
                        0.048 * (1. - u),
                        if k % 4 == 0 { gold } else { red },
                    );
                }
            }
        }
        let air = a.mode == Mode::Belch && t >= 3.;
        if air || (a.mode == Mode::Return && a.giant && t < 0.84 * a.return_time() as f32) {
            for band in 0..3 {
                let u = if air {
                    (t - 3. - band as f32 * 2.) / 10.
                } else {
                    (t * 0.042 + band as f32 / 3.).fract()
                };
                if !(0.0..1.).contains(&u) {
                    continue;
                }
                let ring = |j: usize| {
                    let angle = j as f32 * TAU / 56.;
                    let r = (0.18 + u * 0.66) * (1. + 0.065 * (angle * 7. + t).sin());
                    point(
                        r * angle.cos(),
                        r * angle.sin(),
                        if air { 0.48 + u * 1.85 } else { u - 0.32 },
                    )
                };
                for j in 0..56 {
                    if j % 9 == 0 {
                        continue;
                    }
                    let fade = if air {
                        1.
                    } else {
                        1. - smooth((t / a.return_time() as f32 - 0.67) / 0.17)
                    };
                    b.filament(
                        ring(j),
                        ring(j + 1),
                        fade * q.scale * 0.011 * (1. - u),
                        if air {
                            [0.71, 1.84, 0.16]
                        } else if band == 0 {
                            cyan
                        } else {
                            red
                        },
                    );
                }
            }
        }
    }
}
