//! Bounded sector-local boot trail; only nearby marks reach the shared GPU packet.
use super::{scene::Scene, snow_surface::Surface};
use std::time::Instant;

const GPU_MARKS: usize = 16;
const SECTOR_CAPACITY: usize = 256;
pub(super) type Mark = [[f32; 4]; 2];

pub(super) struct Step {
    pub(super) point: [f32; 3],
    pub(super) hardness: f32,
    pub(super) landing: super::snow_surface::Landing,
    pub(super) foot: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Stride {
    pub(super) at: [f32; 2],
    pub(super) dir: [f32; 2],
    pub(super) pressure: f32,
    pub(super) foot: usize,
}

#[derive(Clone, Copy)]
struct Impression {
    mark: Mark,
    placed: Instant,
    deposited_mm: f32,
    retention: f32,
}

pub(super) struct Tracks {
    sectors: [Vec<Impression>; 2],
    sector: usize,
    deep: bool,
    travelled: f32,
    last_step: Option<(Instant, [f32; 2])>,
    deposition_mm: f32,
    pub(super) steps: usize,
    cadence: usize,
}

fn same_print(mark: &Mark, at: [f32; 2], dir: [f32; 2]) -> bool {
    (at[0] - mark[0][0]).hypot(at[1] - mark[0][2]) < 0.058
        && dir[0] * mark[1][0] + dir[1] * mark[1][1] > 0.84
}

impl Tracks {
    pub(super) fn new(deep: bool) -> Self {
        let capacity = if deep { SECTOR_CAPACITY } else { GPU_MARKS };
        Self {
            sectors: std::array::from_fn(|_| Vec::with_capacity(capacity)),
            sector: 0,
            deep,
            travelled: 0.0,
            last_step: None,
            deposition_mm: 0.0,
            steps: 0,
            cadence: 0,
        }
    }

    pub(super) fn enter_sector(&mut self, sector: usize) {
        if !self.deep {
            self.sectors[self.sector].clear();
        }
        self.sector = sector;
        self.travelled = 0.0;
        self.last_step = None;
    }

    pub(super) fn break_stride(&mut self) {
        self.travelled = 0.0;
        self.last_step = None;
    }

    pub(super) fn set_deposition(&mut self, mm: f32) {
        self.deposition_mm = self.deposition_mm.max(mm);
    }

    pub(super) fn stored(&self) -> [usize; 2] {
        self.sectors.each_ref().map(Vec::len)
    }

    fn lifetimes(&self) -> (f32, f32) {
        if self.deep {
            (95.0, 45.0)
        } else {
            (13.0, 10.0)
        }
    }

    fn place(
        &mut self,
        at: [f32; 2],
        y: f32,
        direction: [f32; 2],
        mut pressure: f32,
        [mut hardness, retention]: [f32; 2],
        now: Instant,
    ) {
        let capacity = if self.deep {
            SECTOR_CAPACITY
        } else {
            GPU_MARKS
        };
        let (hold, fade) = self.lifetimes();
        let marks = &mut self.sectors[self.sector];
        marks.retain(|m| now.saturating_duration_since(m.placed).as_secs_f32() < hold + fade);
        if let Some(index) = marks.iter().position(|m| {
            same_print(&m.mark, at, direction)
                && super::snow_burial::fill_metres(m.retention, m.deposited_mm, self.deposition_mm)
                    < 0.012
        }) {
            let previous = marks.remove(index).mark;
            pressure = (pressure.max(previous[0][3]) + 0.08).min(1.18);
            // A harder repeat cannot fill the depression made by an earlier softer step.
            hardness = hardness.min(-previous[1][3]);
        } else if marks.len() == capacity {
            marks.remove(0);
        }
        marks.push(Impression {
            mark: [
                [at[0], y, at[1], pressure],
                [direction[0], direction[1], 1.0, -hardness],
            ],
            placed: now,
            deposited_mm: self.deposition_mm,
            retention,
        });
    }

    pub(super) fn stride(&mut self, from: [f32; 2], to: [f32; 2], now: Instant) -> Option<Stride> {
        let [dx, dz] = [to[0] - from[0], to[1] - from[1]];
        let dist = dx.hypot(dz);
        self.travelled += dist;
        if dist <= 0.001 || self.travelled < 0.58 {
            return None;
        }
        self.travelled %= 0.58;
        let direction = [dx / dist, dz / dist];
        let foot = self.cadence % 2;
        self.cadence = self.cadence.wrapping_add(1);
        let side = if foot == 0 { 0.12 } else { -0.12 };
        let step = [to[0] + direction[1] * side, to[1] - direction[0] * side];
        let mut pressure = 0.90;
        if let Some((previous, heading)) = self.last_step {
            let dt = now.saturating_duration_since(previous).as_secs_f32();
            if dt >= 0.035 {
                let pace = (0.58 / dt - 1.1).clamp(0.0, 3.0) / 3.0;
                let turn =
                    (1.0 - (heading[0] * direction[0] + heading[1] * direction[1])).clamp(0.0, 1.0);
                pressure = 0.74 + 0.19 * pace + 0.15 * turn;
            }
        }
        self.last_step = Some((now, direction));
        Some(Stride {
            at: step,
            dir: direction,
            pressure,
            foot,
        })
    }

    pub(super) fn step(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        now: Instant,
        scene: &Scene,
        surface: Surface,
    ) -> Option<Step> {
        let Stride {
            at: step,
            dir: direction,
            pressure,
            foot,
        } = self.stride(from, to, now)?;
        let y = scene.floor(step)?;
        let packed = scene.packed_snow(step);
        let bank = if self.sector == 0 && scene.snow_step_response {
            scene
                .lee_snow_contact
                .get()
                .and_then(|g| g.sample(step, surface.weather.map_or(0.0, |w| w.fresh_snow_mm)))
        } else {
            None
        };
        let patch = scene
            .drift_patches
            .and_then(|p| p[self.sector].contact(scene, step));
        let landing = surface.land(packed, step, pressure, bank, patch);
        let hardness = landing.hardness;
        let retention = if self.deep {
            super::snow_burial::retention(scene, step, y)
        } else {
            0.0
        };
        self.place(step, y, direction, pressure, [hardness, retention], now);
        self.steps += 1;
        Some(Step {
            point: [step[0], y, step[1]],
            hardness,
            landing,
            foot,
        })
    }

    pub(super) fn stamp_probe(
        &mut self,
        at: [f32; 2],
        y: f32,
        hardness: f32,
        now: Instant,
        retention: f32,
    ) {
        self.place(at, y, [0.0, -1.0], 1.0, [hardness, retention], now);
    }

    pub(super) fn snapshot(
        &self,
        now: Instant,
        eye: [f32; 2],
    ) -> ([Mark; GPU_MARKS], [f32; GPU_MARKS]) {
        let mut result = [Mark::default(); GPU_MARKS];
        let mut fill = [0.0; GPU_MARKS];
        let (hold, fade) = self.lifetimes();
        // One extra candidate sets a soft fade boundary when more than 16 are nearby.
        let mut nearest = [(f32::INFINITY, Mark::default(), 0.0); GPU_MARKS + 1];
        for imprint in &self.sectors[self.sector] {
            let age = now.saturating_duration_since(imprint.placed).as_secs_f32();
            let strength = (1.0 - (age - hold).max(0.0) / fade).max(0.0);
            let mut mark = imprint.mark;
            let burial = super::snow_burial::fill_metres(
                imprint.retention,
                imprint.deposited_mm,
                self.deposition_mm,
            );
            let depth_upper_bound = 0.108 * (1.0 + 0.74 * mark[1][3]);
            if burial * 0.74 >= depth_upper_bound {
                continue;
            }
            let distance = (eye[0] - mark[0][0]).hypot(eye[1] - mark[0][2]);
            if distance > 23.0 || strength <= 0.0 || distance >= nearest[GPU_MARKS].0 {
                continue;
            }
            mark[1][2] = strength;
            let slot = nearest.partition_point(|(d, _, _)| *d <= distance);
            nearest.copy_within(slot..GPU_MARKS, slot + 1);
            nearest[slot] = (distance, mark, burial);
        }
        let boundary = nearest[GPU_MARKS].0;
        for ((out, filled), (d, mut mark, burial)) in result.iter_mut().zip(&mut fill).zip(nearest)
        {
            if d.is_finite() {
                mark[1][2] *= ((boundary - d) / 0.65).clamp(0.0, 1.0);
                *out = mark;
                *filled = burial;
            }
        }
        (result, fill)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_coincident_boots_with_the_same_direction_merge() {
        let print = [[0.0, 0.0, 0.0, 0.9], [0.0, 1.0, 1.0, 0.0]];
        assert!(same_print(&print, [0.021, 0.019], [0.0, 1.0]));
        assert!(!same_print(&print, [0.10, 0.0], [0.0, 1.0]));
        assert!(!same_print(&print, [0.005, 0.0], [1.0, 0.0]));
        assert!(!same_print(&print, [0.0, 0.0], [0.0, -1.0]));
        let t = Instant::now();
        let mut trail = Tracks::new(true);
        for _ in 0..20 {
            trail.place([0.0, 0.0], 4.0, [0.0, 1.0], 0.9, [0.31, 1.0], t);
        }
        assert_eq!(trail.stored(), [1, 0]);
        assert_eq!(trail.snapshot(t, [0.0, 0.0]).0[0][0][3], 1.18);
        trail.place([0.0, 0.0], 4.0, [0.0, 1.0], 0.90, [0.96, 1.0], t);
        assert_eq!(trail.snapshot(t, [0.0, 0.0]).0[0][1][3], -0.31);
    }
    #[test]
    fn nearby_marks_return_with_the_sector_without_exceeding_budget() {
        use std::time::Duration;
        let t = Instant::now();
        let mut trail = Tracks::new(true);
        for i in 0..300 {
            trail.place([i as f32 * 0.6, 0.0], 4.0, [1.0, 0.0], 0.9, [0.82, 1.0], t);
        }
        assert_eq!(trail.stored(), [256, 0]);
        let eye = [30.0, 0.0];
        let late = t + Duration::from_secs(48);
        let on = trail.snapshot(late, eye);
        assert!((on.0[0][0][0] - 30.0).abs() < 0.0001);
        assert!(on.0[0][1][2] > 0.0);
        assert_eq!(on.0[0][1][3], -0.82);
        trail.enter_sector(1);
        assert_eq!(trail.snapshot(late, eye).0, [Mark::default(); GPU_MARKS]);
        trail.enter_sector(0);
        assert_eq!(trail.snapshot(late, eye), on);
        assert_eq!(
            trail.snapshot(t + Duration::from_secs(141), eye).0,
            [Mark::default(); GPU_MARKS]
        );
    }
}
