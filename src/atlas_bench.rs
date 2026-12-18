//! Request-to-present timing for the Atlas diagnostic route.
use std::time::{Duration, Instant};

const SETTLE_FRAMES: u8 = 10;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const MAX_CYCLES: u16 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    Origin,
    Near,
    Far,
}

impl Stop {
    pub(crate) fn from_world([x, _]: [f64; 2]) -> Self {
        if x.abs() < 512.0 {
            Self::Near
        } else if x < 1_000_000.0 {
            Self::Far
        } else {
            Self::Origin
        }
    }

    pub(crate) fn world(self) -> [f64; 2] {
        match self {
            Self::Origin => [0.0, 0.0],
            Self::Near => [1024.0, -16.0],
            Self::Far => [2_060_000.0, -2_060_000.0],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Near => "near",
            Self::Far => "far",
        }
    }
}

pub(crate) struct Jump {
    stop: Stop,
    pub(crate) from: [f64; 2],
    target: [f64; 2],
    pub(crate) requested: Instant,
    pub(crate) activated: Option<JumpBuild>,
    last_frame: Option<Instant>,
    frame_gaps_ms: Vec<f64>,
}

pub(crate) struct JumpBuild {
    pub(crate) workers: usize,
    pub(crate) generated: usize,
    pub(crate) mesh_build_ms: u128,
}

impl Jump {
    pub(crate) fn new(from: [f64; 2], requested: Instant) -> Self {
        let stop = Stop::from_world(from);
        Self::to(from, stop.world(), requested)
    }

    pub(crate) fn to(from: [f64; 2], target: [f64; 2], requested: Instant) -> Self {
        Self {
            stop: Stop::from_world(from),
            from,
            target,
            requested,
            activated: None,
            last_frame: None,
            frame_gaps_ms: Vec::new(),
        }
    }

    pub(crate) fn submitted_frame(&mut self, at: Instant) {
        if let Some(previous) = self.last_frame.replace(at) {
            self.frame_gaps_ms
                .push((at - previous).as_secs_f64() * 1000.0);
        }
    }

    pub(crate) fn seed_frame(&mut self, at: Instant) {
        self.last_frame = Some(at);
    }

    pub(crate) fn frame_gaps(&self) -> &[f64] {
        &self.frame_gaps_ms
    }

    pub(crate) fn target(&self) -> [f64; 2] {
        self.target
    }
}

#[derive(Default)]
struct Visits {
    visited: bool,
    first: Option<f64>,
    repeats: Vec<f64>,
}

pub(crate) struct Samples {
    runs: [Visits; 3],
}

impl Samples {
    pub(crate) fn new(spawn: Option<[f64; 2]>) -> Self {
        Self {
            runs: [Stop::Origin, Stop::Near, Stop::Far].map(|stop| Visits {
                visited: spawn == Some(stop.world()),
                ..Visits::default()
            }),
        }
    }

    pub(crate) fn record(&mut self, mut jump: Jump, presented: Instant) {
        let Some(build) = &jump.activated else { return };
        jump.frame_gaps_ms.sort_unstable_by(f64::total_cmp);
        let [x, z] = jump.target();
        let elapsed = (presented - jump.requested).as_secs_f64() * 1000.0;
        let visit = self.runs[jump.stop as usize].record(elapsed);
        println!(
            "{}",
            serde_json::json!({
                "type": "atlas_jump", "stop": jump.stop.label(), "visit": visit,
                "from_m": jump.from, "target_m": [x,z],
                "distance_m": (x - jump.from[0]).hypot(z - jump.from[1]),
                "request_to_present_ms": elapsed,
                "mesh_build_ms": build.mesh_build_ms,
                "pages_generated": build.generated,
                "workers_used": build.workers,
                "frame_gap_count": jump.frame_gaps_ms.len(),
                "frame_gap_p95_ms": percentile(&jump.frame_gaps_ms, 95),
                "frame_gap_max_ms": jump.frame_gaps_ms.last(),
            })
        );
    }

    pub(crate) fn summarize(&self) {
        for stop in [Stop::Origin, Stop::Near, Stop::Far] {
            let visits = &self.runs[stop as usize];
            let mut sorted = visits.repeats.clone();
            sorted.sort_unstable_by(f64::total_cmp);
            println!(
                "{}",
                serde_json::json!({
                    "type": "atlas_summary", "stop": stop.label(),
                    "first_visit_ms": visits.first, "repeat_count": sorted.len(),
                    "repeat_p50_ms": percentile(&sorted, 50),
                    "repeat_p95_ms": percentile(&sorted, 95),
                })
            );
        }
    }
}

impl Visits {
    fn record(&mut self, elapsed: f64) -> &'static str {
        if self.visited {
            self.repeats.push(elapsed);
            "repeat"
        } else {
            self.visited = true;
            self.first = Some(elapsed);
            "first"
        }
    }
}

pub(crate) fn percentile(sorted: &[f64], p: usize) -> Option<f64> {
    let rank = (sorted.len() * p).div_ceil(100);
    rank.checked_sub(1).map(|index| sorted[index])
}

pub(crate) struct Schedule {
    remaining: u16,
    idle_frames: u8,
}

impl Schedule {
    pub(crate) fn new(cycles: u16) -> Self {
        Self {
            remaining: 3 * cycles,
            idle_frames: 0,
        }
    }

    /// Called only for a frame that actually reached the renderer's present call.
    pub(crate) fn frame(&mut self, pending: bool, completed: bool) -> Action {
        if completed {
            self.remaining -= 1;
            self.idle_frames = 0;
        }
        if self.remaining == 0 {
            return Action::Finish;
        }
        if pending || completed {
            return Action::Wait;
        }
        self.idle_frames += 1;
        if self.idle_frames >= SETTLE_FRAMES {
            self.idle_frames = 0;
            Action::Jump
        } else {
            Action::Wait
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Wait,
    Jump,
    Finish,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_route_repeats() {
        let mut at = Stop::Origin;
        for expected in [Stop::Near, Stop::Far, Stop::Origin].repeat(2) {
            let jump = Jump::new(at.world(), Instant::now());
            assert_eq!(jump.target(), expected.world());
            assert!(jump.activated.is_none());
            at = expected;
        }
    }

    #[test]
    fn schedule_waits_for_present_and_finishes_after_three_jumps() {
        let mut schedule = Schedule::new(1);
        for sample in 0..3 {
            for _ in 1..SETTLE_FRAMES {
                assert_eq!(schedule.frame(false, false), Action::Wait);
            }
            assert_eq!(schedule.frame(false, false), Action::Jump);
            for _ in 0..SETTLE_FRAMES * 2 {
                assert_eq!(schedule.frame(true, false), Action::Wait);
            }
            let expected = if sample == 2 {
                Action::Finish
            } else {
                Action::Wait
            };
            assert_eq!(schedule.frame(false, true), expected);
        }
    }

    #[test]
    fn separates_previsited_origin_from_first_visits() {
        let mut samples = Samples::new(Some(Stop::Origin.world()));
        let origin = &mut samples.runs[Stop::Origin as usize];
        assert_eq!(origin.record(10.0), "repeat");
        assert_eq!(origin.first, None);
        let near = &mut samples.runs[Stop::Near as usize];
        assert_eq!(near.record(20.0), "first");
        assert_eq!(near.record(30.0), "repeat");
        assert_eq!(near.first, Some(20.0));
        assert_eq!(near.repeats, [30.0]);
    }

    #[test]
    fn measures_only_full_intervals_between_submitted_frames() {
        let now = Instant::now();
        let mut jump = Jump::new(Stop::Origin.world(), now);
        jump.submitted_frame(now + Duration::from_millis(2));
        assert!(jump.frame_gaps_ms.is_empty());
        jump.submitted_frame(now + Duration::from_millis(19));
        assert_eq!(jump.frame_gaps_ms, [17.0]);
    }

    #[test]
    fn percentiles_use_nearest_rank_and_empty_is_null() {
        assert_eq!(percentile(&[], 95), None);
        let samples = [1.0, 2.0, 3.0, 97.0];
        assert_eq!(percentile(&samples, 50), Some(2.0));
        assert_eq!(percentile(&samples, 95), Some(97.0));
    }
}
