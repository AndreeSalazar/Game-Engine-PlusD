//! Bounded snow traces generated from rubble contacts. Each sector owns a ring.
use plusd_destruction::{Bounds, MAX_PIECES, STEP_HZ, Structure};
use plusd_vulkan::FractureBurst;
pub(super) type Mark = [[f32; 4]; 2];
const COUNT: usize = 8;
#[derive(Clone, Copy)]
struct Sample {
    point: [f32; 3],
    ground: bool,
    stamped: [f32; 2],
    tick: u32,
}

pub(super) struct RubbleSnow {
    marks: [Mark; COUNT],
    count: usize,
    cursor: usize,
    last: [Option<Sample>; MAX_PIECES],
    tick: u32,
    burst: Option<([f32; 3], u32, f32)>,
}
impl Default for RubbleSnow {
    fn default() -> Self {
        Self {
            marks: [[[0.0; 4]; 2]; COUNT],
            count: 0,
            cursor: 0,
            last: [None; MAX_PIECES],
            tick: 0,
            burst: None,
        }
    }
}
impl RubbleSnow {
    pub(super) fn tick(&mut self, site: &Structure, floor: impl Fn([f32; 2]) -> Option<f32>) {
        self.tick = self.tick.saturating_add(1);
        if !self.tick.is_multiple_of(5) || site.moving() == 0 {
            return;
        }
        for p in site.pieces().filter(|p| p.dynamic) {
            if let Some(bounds) = site.collider_bounds(p.id) {
                self.contact(p.id, bounds, &floor);
            }
        }
    }
    fn contact(&mut self, id: usize, b: Bounds, floor: &impl Fn([f32; 2]) -> Option<f32>) {
        let [x, _, z] = b.center();
        let Some(y) = floor([x, z]) else {
            return;
        };
        let grounded = b.min[1] <= y + 0.10;
        let previous = self.last[id];
        let mut state = Sample {
            point: [x, b.min[1], z],
            ground: grounded,
            stamped: previous.map_or([x, z], |p| p.stamped),
            tick: self.tick,
        };
        let old = previous.unwrap_or(state);
        let landing = grounded && !old.ground && old.point[1] - b.min[1] > 0.019;
        let [dx, dz] = [x - old.point[0], z - old.point[2]];
        let speed_distance = dx.hypot(dz);
        let distance = (x - old.stamped[0]).hypot(z - old.stamped[1]);
        if grounded && (landing || previous.is_none() || distance > 0.38) {
            state.stamped = [x, z];
            let direction = if speed_distance > 0.008 {
                [dx / speed_distance, dz / speed_distance]
            } else {
                [1.0, 0.0]
            };
            let extent = ((b.max[0] - b.min[0]).max(b.max[2] - b.min[2]) * 0.5).clamp(0.19, 0.65);
            let long = (extent + distance * 0.42).clamp(0.22, 1.20);
            let wide = (extent * 0.67).clamp(0.15, 0.52);
            let strength = (0.56 + distance * 0.40 + if landing { 0.28 } else { 0.0 }).min(1.0);
            let mark = [
                [x, y, z, long],
                [direction[0], direction[1], strength, wide],
            ];
            // A nearly overlapping stamp updates the contact rather than filling the ring.
            if let Some(slot) = self
                .marks
                .iter_mut()
                .find(|m| m[1][2] > 0.0 && (m[0][0] - x).hypot(m[0][2] - z) < 0.25)
            {
                *slot = mark;
            } else {
                self.marks[self.cursor] = mark;
                self.cursor = (self.cursor + 1) % COUNT;
                self.count = (self.count + 1).min(COUNT);
            }
            // One pale dust puff at a time. Drop contacts outrank gentle slides.
            if landing && (self.burst.is_none_or(|(_, t, _)| self.tick - t > 18)) {
                let speed = (old.point[1] - b.min[1]) * STEP_HZ as f32
                    / (self.tick - old.tick).max(1) as f32;
                self.burst = Some((
                    [x, y + 0.105, z],
                    self.tick,
                    (0.17 + speed * 0.075).clamp(0.17, 0.44),
                ));
            }
        }
        self.last[id] = Some(state);
    }
    pub(super) fn insert(&self, packet: &mut [Mark; 16], filled: &mut [f32; 16]) {
        if self.count == 0 {
            return;
        }
        let mut paired = std::array::from_fn::<_, 16, _>(|i| (packet[i], filled[i]));
        paired.sort_by(|a, b| b.0[1][2].total_cmp(&a.0[1][2]));
        for (i, (mark, cover)) in paired.into_iter().enumerate() {
            if i < 16 - self.count {
                packet[i] = mark;
                filled[i] = cover;
            } else {
                packet[i] = self.marks[i - (16 - self.count)];
                filled[i] = 0.0;
            }
        }
    }
    pub(super) fn count(&self) -> usize {
        self.count
    }
    pub(super) fn clear_burst(&mut self) {
        self.burst = None;
    }
    pub(super) fn burst(&self) -> Option<FractureBurst> {
        self.burst.map(|(origin, start, strength)| FractureBurst {
            origin,
            ground: origin[1] - 0.105,
            snow_cover: None,
            boot_hardness: 0.0,
            tint: [0.68, 0.77, 0.86],
            fibres: false,
            seconds: (self.tick - start) as f32 / STEP_HZ as f32,
            strength,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impact_trace_persists_and_keeps_a_separate_boot_slot() {
        let mut marks = RubbleSnow::default();
        let a = Bounds::from_center([0.0, 0.6, 0.0], [0.3, 0.25, 0.2]);
        marks.tick = 5;
        marks.contact(0, a, &|_| Some(0.0));
        marks.tick = 10;
        marks.contact(0, a.translated([0.12, -0.33, 0.0]), &|_| Some(0.0));
        assert_eq!(marks.count(), 1);
        assert!(marks.burst().is_some());
        let mut packet = [[[0.0; 4]; 2]; 16];
        packet[3][1][2] = 1.0;
        let mut fill = [0.0; 16];
        fill[3] = 0.043;
        marks.insert(&mut packet, &mut fill);
        assert_eq!(fill[0], 0.043);
        assert_eq!(fill[15], 0.0);
        assert_eq!(packet[0][1][2], 1.0);
        assert!(packet[15][1][3] > 0.0);
    }
}
