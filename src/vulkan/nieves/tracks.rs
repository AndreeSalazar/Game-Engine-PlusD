//! Recent boot prints are procedural scene data, not terrain mesh edits.
use super::scene::Scene;
use std::time::Instant;

pub(super) struct Tracks {
    marks: [[[f32; 4]; 2]; 16],
    placed: [Option<Instant>; 16],
    tail: usize,
    travelled: f32,
    pub(super) steps: usize,
}

impl Default for Tracks {
    fn default() -> Self {
        Self {
            marks: [[[0.0; 4]; 2]; 16],
            placed: [None; 16],
            tail: 0,
            travelled: 0.0,
            steps: 0,
        }
    }
}

impl Tracks {
    pub(super) fn clear(&mut self) {
        self.placed.fill(None);
        self.travelled = 0.0;
    }

    pub(super) fn step(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        now: Instant,
        scene: &Scene,
    ) -> Option<f32> {
        let [dx, dz] = [to[0] - from[0], to[1] - from[1]];
        let dist = dx.hypot(dz);
        self.travelled += dist;
        if dist <= 0.001 || self.travelled < 0.58 {
            return None;
        }
        self.travelled %= 0.58;
        let direction = [dx / dist, dz / dist];
        let side = if self.steps.is_multiple_of(2) {
            0.12
        } else {
            -0.12
        };
        let step = [to[0] + direction[1] * side, to[1] - direction[0] * side];
        let y = scene.floor(step)?;
        self.marks[self.tail] = [
            [step[0], y, step[1], 0.0],
            [direction[0], direction[1], 1.0, 0.0],
        ];
        self.placed[self.tail] = Some(now);
        self.tail = (self.tail + 1) % self.marks.len();
        self.steps += 1;
        Some(scene.packed_snow(step))
    }

    pub(super) fn snapshot(&self, now: Instant) -> [[[f32; 4]; 2]; 16] {
        let mut result = self.marks;
        for (mark, placed) in result.iter_mut().zip(self.placed) {
            mark[1][2] = placed.map_or(0.0, |t| {
                (1.0 - (now.saturating_duration_since(t).as_secs_f32() - 13.0).max(0.0) / 10.0)
                    .max(0.0)
            });
        }
        result
    }
}
