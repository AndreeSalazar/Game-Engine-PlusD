//! World-space accents for authored tower actions. No particle simulation or gameplay events.
use super::{Mode, Run, ease};
use plusd_vulkan::Present;
use std::f32::consts::TAU;

// Training only. Sector tiles end at 255, vegetation and encounter layers at 259.
const ACCENTS: usize = 260;
type Point = [f32; 3];
const BLACK: Point = [0.005, 0.004, 0.019];
const VERMILION: Point = [2.45, 0.024, 0.059];
const AMBER: Point = [4.0, 1.28, 0.21];

#[derive(Default)]
pub(super) struct Ink {
    vertices: Vec<[f32; 10]>,
    indices: Vec<u32>,
}

impl Ink {
    fn stroke(&mut self, a: Point, b: Point, width: Point, color: Point) {
        let base = self.vertices.len() as u32;
        let mid =
            |s: f32| -> Point { std::array::from_fn(|i| a[i] * 0.64 + b[i] * 0.36 + width[i] * s) };
        for p in [a, mid(1.), b, mid(-1.)] {
            self.vertices.push([
                p[0], p[1], p[2], 0., 1., 0., 436., color[0], color[1], color[2],
            ]);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0].map(|i| base + i));
    }

    fn pressure(&mut self, point: impl Fn(f32, f32, f32) -> Point, t: f32) {
        let power = ease(t / 0.73);
        let burst = ease((t - 0.93) / 0.16) * (1. - ease((t - 1.10) / 0.53));
        for sign in [1., -1.] {
            // Offset the slivers from the silhouette. They converge as the chin rises.
            if burst > 0. {
                for i in 0..18 {
                    let f = i as f32;
                    let angle = (f - 7.5) * 0.132;
                    let (s, c) = angle.sin_cos();
                    let ray = |r: f32| point(sign * r * c, 1.23 + s * r, 0.34 + f * 0.009);
                    let start = 0.41 + 0.26 * (f * 5.33).sin().abs() + (1. - burst) * 0.41;
                    let width = burst * (0.024 + 0.016 * (f * 3.82).cos());
                    self.stroke(
                        ray(start),
                        ray(start + burst * (0.66 + 0.52 * (f * 4.5).sin())),
                        [-sign * s * width, c * width, 0.],
                        match i % 7 {
                            0 => AMBER,
                            3 | 5 => VERMILION,
                            _ => BLACK,
                        },
                    );
                }
            }
            for k in 0..3 {
                let f = k as f32;
                let curve = |u: f32| {
                    point(
                        sign * (0.12 + u * (0.79 + 0.16 * f + 0.68 * burst)) * power,
                        0.97 + u * (0.36 + 0.31 * f + burst * 0.42)
                            + (u * 5.3 + t * 5.5 + f).sin() * u * 0.18,
                        0.23 + u * 0.32 + f * 0.04,
                    )
                };
                for i in 0..11 {
                    let u = i as f32 / 11.;
                    let w = (0.025 + 0.037 * burst) * (1. - u) * power;
                    self.stroke(
                        curve(u),
                        curve(u + 0.126),
                        [0., w, 0.],
                        if k == 2 && i % 3 != 0 {
                            VERMILION
                        } else {
                            BLACK
                        },
                    );
                }
            }
        }
    }

    fn ring(&mut self, [x, y, z]: Point, progress: f32) {
        let r = 0.18 + 1.93 * (1. - (1. - progress).powi(2));
        for i in 0..30 {
            let a = i as f32 * TAU / 30.;
            let (s, c) = a.sin_cos();
            let d = r * (1. + 0.044 * (a * 7.).sin());
            let line = |v: f32| [x + v.sin() * d, y + 0.037, z + v.cos() * d];
            let w = (1. - progress) * 0.055;
            self.stroke(
                line(a),
                line(a + 0.23),
                [w * s, 0., w * c],
                if i % 4 == 0 { AMBER } else { VERMILION },
            );
            if i % 2 == 0 {
                let tip = d + 0.15 + 0.37 * (1. - progress);
                self.stroke(
                    line(a),
                    [
                        x + s * tip,
                        y + 0.08 + (1. - progress) * (0.35 + 0.26 * (a * 9.).cos()),
                        z + c * tip,
                    ],
                    [w * c, 0., -w * s],
                    BLACK,
                );
            }
        }
    }
}

impl Run {
    pub(in crate::session) fn upload<W>(
        &mut self,
        present: &mut Present<W>,
        xz: [f32; 2],
        face: f32,
    ) -> Result<(), plusd_vulkan::Error> {
        self.draw_accents(xz, face);
        if self.ink.vertices.is_empty() {
            if present.world_layer_indices(ACCENTS).is_some() {
                present.release_world_layer(ACCENTS)?;
            }
        } else {
            present.load_world_layer(ACCENTS, &self.ink.vertices, &self.ink.indices)?;
        }
        Ok(())
    }

    fn draw_accents(&mut self, [x, z]: [f32; 2], face: f32) {
        self.ink.vertices.clear();
        self.ink.indices.clear();
        if !self.expressive {
            return;
        }
        let y = self.height;
        let (s, c) = face.sin_cos();
        let point = |u: f32, h: f32, v: f32| [x + u * c + v * s, y + h, z - u * s + v * c];
        if self.charge > 0.08 {
            self.ink.pressure(point, self.charge);
        }
        if self.mode == Mode::Land {
            self.ink.ring([x, y, z], (self.age / 0.29).min(1.));
        }
        if matches!(self.mode, Mode::Rise | Mode::Orbit) {
            let (sn, cs) = self.theta.sin_cos();
            let r = x.hypot(z);
            let orbit = self.mode == Mode::Orbit;
            for i in 0..15 {
                let k = i as f32;
                let u = (self.phase * 2. + k * 0.377).fract();
                let arc = |t: f32| {
                    let d = if orbit {
                        self.theta - t * self.side * 0.39
                    } else {
                        self.theta + 0.039 * (k * 7.).sin()
                    };
                    let dr = r - 0.55 + 0.086 * (k * 5.).sin() + t * 0.14;
                    [
                        dr * d.sin(),
                        y + 0.75 + 0.56 * (k * 17.).cos() - t * if orbit { 0.57 } else { 1.8 },
                        dr * d.cos(),
                    ]
                };
                let w = 0.016 * (1. - u);
                self.ink.stroke(
                    arc(u),
                    arc(u + 0.09 + 0.25 * (1. - u)),
                    [cs * w, w, -sn * w],
                    if i % 3 == 0 { VERMILION } else { AMBER },
                );
            }
        }
        if self.spin() && self.mode == Mode::Air && self.age < 0.66 {
            let t = self.age / 0.66;
            for j in 0..2 {
                let helix = |a: f32| {
                    let b = TAU * (a + 0.50 * j as f32);
                    point(
                        0.76 * b.sin(),
                        1. + 0.43 * b.cos() + 0.29 * (a - t),
                        0.63 * b.cos(),
                    )
                };
                for i in 0..16 {
                    let u = i as f32 / 16.;
                    let a = t * 1.8 - u * 0.42;
                    let w = (1. - u) * (1. - t) * 0.059;
                    self.ink.stroke(
                        helix(a),
                        helix(a - 0.038),
                        [0., w, 0.],
                        if j == 0 { VERMILION } else { BLACK },
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_empty_outside_authored_moves() {
        let mut run = Run {
            expressive: true,
            ..Default::default()
        };
        for (mode, charge, kicked) in [
            (Mode::Floor, 1.2, false),
            (Mode::Rise, 0., false),
            (Mode::Orbit, 0., false),
            (Mode::Air, 0., true),
            (Mode::Land, 0., true),
        ] {
            run.mode = mode;
            run.charge = charge;
            run.flight = if kicked { 0.76 } else { 0. };
            run.draw_accents([0., 4.94], 0.27);
            let n = run.ink.vertices.len();
            assert!((1..=408).contains(&n));
            assert!(run.ink.vertices.iter().flatten().all(|v| v.is_finite()));
            assert!(run.ink.indices.iter().all(|&i| (i as usize) < n));
        }
        run.mode = Mode::Roof;
        run.draw_accents([0.; 2], 0.);
        assert!(run.ink.vertices.is_empty() && run.ink.indices.is_empty());
    }
}
