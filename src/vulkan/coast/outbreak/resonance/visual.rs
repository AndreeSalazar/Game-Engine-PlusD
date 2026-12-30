//! Artist profile authored in Blender. The simulation owns time and positions.
use super::{IMPACT, Pulse, V, fx::Batch, smooth};
use serde::Deserialize;
use std::f32::consts::TAU;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Visual {
    version: u8,
    rays: u32,
    ray_length: f32,
    ray_width: f32,
    arc_width: f32,
    jitter: f32,
    warmth: f32,
    pub(super) debris_scale: f32,
}
fn hash(mut n: u32) -> f32 {
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
impl Visual {
    pub(super) fn valid(&self) -> bool {
        self.version == 1
            && (32..=128).contains(&self.rays)
            && (0.2..=2.0).contains(&self.ray_length)
            && (0.005..=0.04).contains(&self.ray_width)
            && (0.01..=0.05).contains(&self.arc_width)
            && (0.0..=0.5).contains(&self.jitter)
            && (0.0..=1.).contains(&self.warmth)
            && (0.75..=2.).contains(&self.debris_scale)
    }
    fn rgb(&self, id: u32, energy: f32) -> V {
        let base = if id.is_multiple_of(13) {
            [3.0, 1.9, 0.8]
        } else if id.is_multiple_of(4) {
            [2.4, 0.35 + self.warmth * 0.9, 0.11]
        } else {
            [2.1, 0.028, 0.105]
        };
        base.map(|x| x * energy)
    }
    pub(super) fn discharge(&self, pulse: &Pulse, fx: &mut Batch) {
        let age = f32::from(pulse.state.tick) - f32::from(IMPACT);
        if !(1.0..19.0).contains(&age) {
            return;
        }
        let ctr = pulse.center();
        let (s, c) = pulse.state.yaw.sin_cos();
        let u = age / 19.;
        let fade = 1. - smooth(u);
        // Corona: staggered, irregular radial ribbons originate at the mouth.
        for id in 0..self.rays {
            let h = hash(id + 71);
            let a = TAU * id as f32 / self.rays as f32 + (h - 0.5) * self.jitter;
            let (sn, cs) = a.sin_cos();
            let rad = 0.42 + 2.0 * u + h * self.jitter;
            let len = self.ray_length * (0.28 + 0.72 * hash(id + 91)) * fade;
            let along = 0.3 + 2.4 * u + hash(id + 103) * self.jitter;
            fx.spark(
                [
                    ctr[0] + cs * c * rad - s * along,
                    ctr[1] + sn * rad,
                    ctr[2] - cs * s * rad - c * along,
                ],
                [cs * c * len, sn * len, -cs * s * len],
                self.ray_width * (0.3 + 0.7 * h) * fade,
                self.rgb(id, 0.55 + 0.45 * fade),
            );
        }
        // Broken arcs replace the regular teeth. Thin emissive ribbons, not a row of solid pyramids.
        for band in 0u32..3 {
            let u = (age - band as f32 * 2.0) / 17.;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let fade = (1. - u).powi(2);
            let r = pulse.range * u;
            let point = |j: u32| {
                let a = (j as f32 / 54. - 0.5) * 1.62;
                let rad = r * (1. + self.jitter * 0.12 * (a * 21. + band as f32).sin());
                let (sn, cs) = (pulse.state.yaw + a).sin_cos();
                [
                    pulse.state.player[0] - sn * rad,
                    0.09 + band as f32 * 0.035 + 0.22 * (1. - u).powi(2),
                    pulse.state.player[1] - cs * rad,
                ]
            };
            for j in 0..54 {
                if ((j / 9) + band).is_multiple_of(4) {
                    continue;
                }
                let a = point(j);
                let b = point(j + 1);
                let width = self.arc_width * fade * (0.55 + 0.45 * hash(j + band * 61));
                let rgb = self.rgb(if band == 0 { 4 } else { 1 }, fade);
                fx.ribbon(a, b, width, rgb);
            }
        }
    }
}
