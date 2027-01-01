//! Analytic paths in world space. No particles or timers survive an action.
use super::super::{IMPACT, fx::Batch};
use super::{Pose, Pulse, V, smooth};
use std::f32::consts::TAU;
const CORE: V = [4.2, 0.48, 0.19];
const BLOOD: V = [3.1, 0.019, 0.084];
const ICE: V = [0.09, 2.25, 2.9];
impl Pulse {
    pub(in super::super) fn wave(&self, p: &Pose, b: &mut Batch<'_>, alpha: f32) {
        let g = &self.state.gesture;
        let t = f32::from(self.state.tick) + alpha;
        let age = t - f32::from(IMPACT + 1);
        let (s, c) = p.heading.sin_cos();
        let (sp, cp) = p.pitch.sin_cos();
        let local = |x: f32, y: f32, z: f32| {
            let a = cp * z - sp * y;
            [
                p.center[0] + x * c - s * a,
                p.center[1] + y * cp + sp * z,
                p.center[2] - x * s - c * a,
            ]
        };
        // Six tendons unfurl from the jaw plane. On return they wind in reverse.
        let k = self.pullback(alpha);
        let tight = smooth((t - 12.) / 6.) * (1. - smooth(age / 5.));
        for arm in 0..6 {
            let angle = arm as f32 * TAU / 6.;
            let point = |j: usize| {
                let u = j as f32 / 10.;
                let a = angle + u * (1.64 - 2.95 * tight) + 0.17 * t;
                let r = p.scale
                    * (0.165 + u * (0.27 - 0.37 * tight) + 0.044 * (u * 6. + t * 0.38).sin());
                local(r * a.cos(), r * a.sin(), p.scale * (0.29 + u * 0.36))
            };
            for j in 0..10 {
                let w = k * (0.009 + 0.012 * tight) * (1. - j as f32 * 0.078);
                b.filament(
                    point(j),
                    point(j + 1),
                    w,
                    if arm % 3 == 0 { ICE } else { BLOOD },
                );
            }
        }
        let shaped = self.pressure_waves();
        if shaped {
            super::super::pressure::front(b, g, self.range, age);
        }
        if !(0.0..16.).contains(&age) {
            return;
        }
        let sky = g.slot == 3;
        let time = (age / 15.).min(1.);
        let [mut x, mut z] = g.origin;
        if sky && g.count > 0 {
            // Anchor the descending crown on the heaviest actual contact.
            let mut peak = 0.;
            for &[cx, h, cz] in &g.contacts[..g.count] {
                if h > peak {
                    x = cx;
                    z = cz;
                    peak = h;
                }
            }
            for j in 0..18 {
                let a = j as f32 * TAU / 18.;
                let u = (age - (j % 4) as f32 + 1.) / 10.;
                if !(0.0..1.).contains(&u) {
                    continue;
                }
                let arc = |v: f32| {
                    let r = 0.38 + v * v * 3.4;
                    let (s, c) = (a + v * 0.87).sin_cos();
                    [x + c * r, 0.09 + (1. - v * v) * (4.8 + peak), z + s * r]
                };
                for k in 0..4 {
                    let v = (u - 0.056 * k as f32).max(0.);
                    b.filament(
                        arc(v),
                        arc((v - 0.056).max(0.)),
                        (1. - u) * 0.041 / (1. + k as f32),
                        if j % 3 == 0 { CORE } else { BLOOD },
                    );
                }
            }
        }
        // A focused wedge, travelling crescent, opposed pressure fronts or a crown.
        let bands = if shaped { 0 } else { [1, 2, 2, 3][g.slot] };
        for band in 0..bands {
            let u = (age + 1. - band as f32 * 2.) / 14.;
            if !(0.0..1.).contains(&u) {
                continue;
            }
            let radius = self.range * (1. - (1. - u).powi(2));
            let point = |j: usize| {
                let a = j as f32 / 48. - 0.5;
                let sweep = match g.slot {
                    0 => a * 0.85 - g.bias * 0.65,
                    1 => a * 1.42 - 0.42 + 0.84 * u,
                    2 => a * 1.56 * if band == 0 { 1. } else { 0.64 },
                    _ => a * TAU,
                };
                let (sn, cs) = (g.heading + sweep).sin_cos();
                let r =
                    radius * if sky { 0.61 } else { 1. } + (sweep * 13. + age * 0.61).sin() * 0.13;
                let h = 0.06 + (1. - u).powi(3) * if sky { 3.4 } else { 1.2 };
                [
                    x - sn * r,
                    h + 0.12 * (sweep * 9. + age).sin().abs(),
                    z - cs * r,
                ]
            };
            for j in 0..48 {
                if (j + band * 2) % 11 == 0 {
                    continue;
                }
                let a = point(j);
                let end = point(j + 1);
                let w = (1. - u) * (0.05 + 0.011 * (j as f32 * 1.7).cos());
                let tint = [CORE, ICE, BLOOD][band];
                b.filament(a, end, w, tint);
                if j % 3 == 0 {
                    b.spark(a, [0., w * (2. + (j % 7) as f32), 0.], w * 0.62, tint);
                }
            }
        }
        for (id, &[tx, size, tz]) in g.contacts[..g.count].iter().enumerate() {
            let h = size * 1.15;
            let phase = TAU * id as f32 * 0.382;
            let tint = if id % 2 == 0 { CORE } else { BLOOD };
            if age < 7. {
                let source = local(0., 0., p.scale * 0.36);
                let path = |j: usize| {
                    let u = j as f32 / 14.;
                    let w = (u * (1. - u)) * 4.;
                    let a = phase + u * 10. + age * 0.87;
                    let bend = match g.slot {
                        0 => 0.28,
                        1 => 1.35,
                        2 => 0.54,
                        _ => 0.96,
                    };
                    [
                        source[0] + (tx - source[0]) * u + w * bend * a.cos(),
                        source[1]
                            + (h - source[1]) * u
                            + w * (if sky { 2.35 } else { 0.36 } + 0.25 * a.sin()),
                        source[2] + (tz - source[2]) * u + w * bend * a.sin(),
                    ]
                };
                for j in 0..14 {
                    let r = (1. - age / 7.) * (0.042 + 0.014 * (j as f32 + phase).sin());
                    b.filament(path(j), path(j + 1), r, tint);
                }
            }
            let sides = if g.count > 4 { 12 } else { 22 };
            let ring = |j: usize| {
                let angle = phase + j as f32 * TAU / sides as f32;
                let r = (0.23 + 1.75 * smooth(time)) * size;
                [
                    tx + r * angle.cos(),
                    0.055 + (1. - time) * 0.19 * (angle * 4. + age).sin().abs(),
                    tz + r * angle.sin(),
                ]
            };
            for j in 0..sides {
                if j % 7 != 0 {
                    b.filament(
                        ring(j),
                        ring(j + 1),
                        0.027 * (1. - time),
                        if sky { ICE } else { BLOOD },
                    );
                }
            }
        }
    }
}
