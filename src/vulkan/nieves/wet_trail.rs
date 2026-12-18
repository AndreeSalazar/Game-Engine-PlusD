//! A conserved, bounded amount of snow per boot. The floor packet is independent
//! of the outside snow stamps, so slush cannot appear on other terrain or furniture.
use super::{snow_surface::Landing, tracks::Stride};
use std::time::Instant;

pub(super) const LIMIT: usize = 8;
pub(super) type Packet = [[f32; 4]; LIMIT * 2 + 1];
const STAMP_HOLD: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Floor {
    Snow,
    Stone,
    Wood,
}
#[derive(Clone, Copy)]
struct Mark {
    step: Stride,
    amount: f32,
    time: Instant,
}
#[derive(Clone, Copy)]
struct Load {
    snow: f32,
    time: Instant,
}

#[derive(Default)]
pub(super) struct WetTrail {
    load: [Option<Load>; 2],
    marks: [Option<Mark>; LIMIT],
    cursor: usize,
    pub(super) transfers: u32,
}
impl WetTrail {
    pub(super) fn leave_sector(&mut self) {
        self.load = [None; 2];
    }

    fn load(&self, foot: usize, now: Instant) -> f32 {
        self.load[foot].map_or(0.0, |v| {
            let age = now.saturating_duration_since(v.time).as_secs_f32();
            v.snow * (1.0 - age / 31.0).clamp(0.0, 1.0)
        })
    }
    pub(super) fn snow(&mut self, foot: usize, snow: Landing, now: Instant) {
        // Hard crust clings less. Depth under that same foot also drives snow particles.
        let amount =
            (0.12 + 0.36 * (1.0 - snow.hardness) + 0.42 * (snow.sink / 0.07).clamp(0.0, 1.0))
                * snow.pressure.clamp(0.70, 1.15);
        self.load[foot] = Some(Load {
            snow: (self.load(foot, now) * 0.82 + amount).min(1.0),
            time: now,
        });
    }
    pub(super) fn solid(&mut self, step: Stride, floor: Floor, now: Instant) -> f32 {
        let mut supply = self.load(step.foot, now);
        let transfer = match floor {
            Floor::Stone => supply * 0.19,
            Floor::Wood => supply * (0.51 + 0.10 * step.pressure.clamp(0.0, 1.0)),
            Floor::Snow => 0.0,
        };
        supply -= transfer;
        self.load[step.foot] = (supply >= 0.012).then_some(Load {
            snow: supply,
            time: now,
        });
        if floor == Floor::Wood && transfer >= 0.016 {
            self.marks[self.cursor] = Some(Mark {
                step,
                amount: transfer,
                time: now,
            });
            self.cursor = (self.cursor + 1) % LIMIT;
            self.transfers = self.transfers.saturating_add(1);
        }
        transfer
    }
    pub(super) fn packet(&self, now: Instant, active: bool) -> Packet {
        let mut out = [[0.0; 4]; LIMIT * 2 + 1];
        if !active {
            return out;
        }
        let mut bounds = [f32::MAX, f32::MAX, -f32::MAX, -f32::MAX];
        let mut used = 0;
        for slot in &self.marks {
            let Some(mark) = slot else { continue };
            let age = now.saturating_duration_since(mark.time).as_secs_f32();
            if age >= STAMP_HOLD {
                continue;
            }
            let [x, z] = mark.step.at;
            let age_fraction = (age / STAMP_HOLD).clamp(0.0, 1.0);
            let wet = mark.amount * (1.0 - age_fraction).powi(2);
            let slush = mark.amount * (1.0 - age / 5.3).max(0.0).powi(2);
            out[2 * used + 1] = [x, z, wet, slush];
            let [dx, dz] = mark.step.dir;
            out[2 * used + 2] = [
                dx,
                dz,
                if mark.step.foot == 0 { 1.0 } else { -1.0 },
                mark.step.pressure,
            ];
            used += 1;
            bounds[0] = bounds[0].min(x - 0.26);
            bounds[1] = bounds[1].min(z - 0.26);
            bounds[2] = bounds[2].max(x + 0.26);
            bounds[3] = bounds[3].max(z + 0.26);
        }
        if used > 0 {
            out[0] = bounds;
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shoes_transfer_independently_and_dry_without_renewal() {
        let mut trail = WetTrail::default();
        let t = Instant::now();
        let mut step = Stride {
            at: [1.0, 1.0],
            dir: [0.0, 1.0],
            pressure: 0.95,
            foot: 0,
        };
        assert_eq!(trail.solid(step, Floor::Wood, t), 0.0);
        trail.snow(
            0,
            Landing {
                hardness: 0.18,
                pressure: 0.93,
                sink: 0.058,
                cover: None,
            },
            t,
        );
        assert!(trail.solid(step, Floor::Stone, t) > 0.0);
        assert_eq!(trail.transfers, 0);
        step.foot = 1;
        assert_eq!(trail.solid(step, Floor::Wood, t), 0.0);
        step.foot = 0;
        let first = trail.solid(step, Floor::Wood, t);
        let second = trail.solid(step, Floor::Wood, t);
        assert!(first > 0.20 && second < first);
        assert!(trail.packet(t, true)[1][3] > 0.1);
        assert_eq!(
            trail.packet(t + std::time::Duration::from_secs(7), true)[1][3],
            0.0
        );
        assert_eq!(
            trail.packet(t + std::time::Duration::from_secs(31), true),
            [[0.0; 4]; LIMIT * 2 + 1]
        );
        assert_eq!(trail.packet(t, false), [[0.0; 4]; LIMIT * 2 + 1]);
    }
}
