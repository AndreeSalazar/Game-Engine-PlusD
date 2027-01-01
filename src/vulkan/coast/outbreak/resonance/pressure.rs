//! Render-only pressure fronts. The muzzle flare follows the current socket;
//! the large front stays at the position recorded when the cast connected.
use super::{V, fx::Batch, gesture::Gesture, smooth};
use std::f32::consts::{PI, TAU};

const EMBER: V = [5.6, 0.93, 0.32];
const VEIN: V = [3.8, 0.012, 0.098];
const MIST: V = [0.21, 2.38, 3.24];

pub(super) fn muzzle(b: &mut Batch<'_>, point: impl Fn(f32, f32, f32) -> V, age: f32) {
    // A compact, split air cuff followed by a short red aftershock.
    for layer in 0..2 {
        let u = (age - 0.55 * layer as f32) / 2.65;
        if !(0.0..1.).contains(&u) {
            continue;
        }
        let fade = 1. - smooth(u);
        let edge = |j: usize| {
            let theta = TAU * j as f32 / 32. + 0.47 * u;
            let (s, c) = theta.sin_cos();
            let r = 0.115 + (0.44 - 0.19 * layer as f32) * (1. - (1. - u).powi(2));
            let r = r * (1. + 0.079 * (theta * 6. - 5. * u).sin());
            point(r * c, r * s * 0.83, 0.49 + 1.63 * u + 0.09 * s)
        };
        for j in 0..32 {
            if (j + layer * 3) % 8 < 2 {
                continue;
            }
            let tint = if layer == 0 { EMBER } else { VEIN };
            b.filament(edge(j), edge(j + 1), 0.023 * fade, tint);
            if j % 8 == 4 {
                let p = edge(j);
                let next = point(0., 0., 0.6 + u * 2.);
                let drift = std::array::from_fn(|i| (p[i] - next[i]) * 0.48);
                b.spark(p, drift, 0.018 * fade, MIST);
            }
        }
    }
}

pub(super) fn front(b: &mut Batch<'_>, g: &Gesture, range: f32, age: f32) {
    if !(0.0..21.).contains(&age) {
        return;
    }
    let [mut x, mut z] = g.origin;
    let mut peak = 0.;
    if g.slot == 3 {
        for &[cx, h, cz] in &g.contacts[..g.count] {
            if h > peak {
                (x, peak, z) = (cx, h, cz);
            }
        }
    }
    let yaw = g.heading - g.bias * 0.52;
    let (sin, cos) = yaw.sin_cos();
    let world = |side: f32, up: f32, ahead: f32| {
        [
            x + side * cos - ahead * sin,
            up,
            z - ahead * cos - side * sin,
        ]
    };
    for layer in 0..2 {
        let echo = layer == 1;
        let u = (age - if echo { 3. } else { 0. }) / [12., 15., 14., 18.][g.slot];
        if !(0.0..1.).contains(&u) {
            continue;
        }
        let progress = 1. - (1. - u).powi(2);
        let radius = range * (0.06 + 0.94 * progress) * if echo { 0.70 } else { 1. };
        let fade = 1. - smooth((u - 0.25) / 0.75);
        let crest = |j: usize| {
            let v = j as f32 / 44.;
            let w = v * 2. - 1.;
            let ripple = (v * TAU * 7. - 9. * u).sin() * 0.078;
            let lift = if echo { 0.40 } else { 1. };
            match g.slot {
                0 => {
                    // Bore. An upright shock cone driven along the line of aim.
                    let (s, c) = (v * TAU + u * 2.7).sin_cos();
                    let r = 0.28 + 1.57 * progress + ripple;
                    world(c * r, 1.28 + s * r * 0.64, radius - c * 0.28)
                }
                1 => {
                    // Shear. Two tilted scythes cross in opposite directions.
                    let dir = if echo { -1. } else { 1. };
                    let (s, c) = (0.81 * w + dir * (progress - 0.5) * 0.64).sin_cos();
                    let h = 0.12 + (1. - u) * (1.55 + dir * w * 1.43 + ripple);
                    world(s * radius, h, c * radius)
                }
                2 => {
                    // Close burst. The gap between the two raised lobes keeps
                    // the centre of the crosshair readable in third person.
                    let (s, c) = (w * 1.26).sin_cos();
                    let crest = (w.abs() * PI).sin().powi(2);
                    let h = 0.13 + lift * (0.34 + 1.66 * crest) * (1. - u) + ripple;
                    let r = radius * (0.72 + 0.15 * crest);
                    world(s * r, h, c * r)
                }
                _ => {
                    // Aerial cast. Collapse around the largest contact, then
                    // roll along the floor leaving the hit point unobstructed.
                    let (s, c) = (v * TAU + 0.63 * u).sin_cos();
                    let fall = 1. - smooth(u / 0.43);
                    let r = radius * 0.48 * (1. - fall * 0.62);
                    world(s * r, 0.14 + fall * (3.65 + peak) + ripple, c * r)
                }
            }
        };
        for j in 0..44 {
            if (j + layer * 3) % 11 == 0 || (g.slot == 2 && (21..23).contains(&j)) {
                continue;
            }
            let a = crest(j);
            let end = crest(j + 1);
            let w = (0.058 + 0.022 * (j as f32 * 0.53 + u * 3.).cos()) * fade;
            let color = if echo {
                VEIN
            } else if g.slot == 3 || j % 11 < 3 {
                MIST
            } else {
                EMBER
            };
            b.filament(a, end, if echo { w * 0.69 } else { w }, color);
            // Serrations taper backwards into a dark red tail. Keep empty
            // sections so that an enemy is still visible through the wave.
            if j % 3 != 1 && fade > 0.02 {
                let spread = (0.04 + 0.12 * (j as f32 * 4.17).sin().abs()) * fade;
                let tail = [
                    a[0] + (x - a[0]) * spread,
                    (a[1] - (0.19 + 1.4 * spread) * fade).max(0.048),
                    a[2] + (z - a[2]) * spread,
                ];
                let mid: V = std::array::from_fn(|k| a[k] * 0.29 + end[k] * 0.71);
                let first = b.0.len() as u32;
                for (point, rgb) in [(a, VEIN), (mid, VEIN), (tail, [0.13, 0.002, 0.023])] {
                    b.0.push([
                        point[0], point[1], point[2], 0., 1., 0., 436., rgb[0], rgb[1], rgb[2],
                    ]);
                }
                b.1.extend([first, first + 1, first + 2, first + 2, first + 1, first]);
            }
            // Rain kicked up at the footprint of the moving front.
            if g.slot != 0 && a[1] < 2.25 {
                b.ribbon(
                    [a[0], 0.055, a[2]],
                    [end[0], 0.055, end[2]],
                    w * 1.69,
                    if echo { MIST } else { VEIN },
                );
            }
            if j % 4 == 2 {
                let drift = [
                    (a[0] - x) * 0.038,
                    (0.16 + 0.22 * (j as f32).cos().abs()) * fade,
                    (a[2] - z) * 0.038,
                ];
                b.spark(a, drift, w * 0.44, color);
            }
        }
    }
}
