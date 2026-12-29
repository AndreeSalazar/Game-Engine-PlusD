//! Wall intervals between redraw starts, including the wait for the next frame.
//! Only active during bounded profiling runs. Never allocate per redraw.
use std::time::{Duration, Instant};

const WARMUP: u32 = 120;
const MAX: u32 = 100_000;

pub(super) struct Probe {
    last: Option<Instant>,
    warmup: u32,
    periods: Vec<Duration>,
    prepare: Vec<Duration>,
    wait: Vec<Duration>,
    remainder: Vec<Duration>,
    draw_wait: Vec<Duration>,
    target: usize,
}

impl Probe {
    pub(super) fn from_env(limit: u32) -> Result<Option<Self>, &'static str> {
        if std::env::var_os("PLUSD_FRAME_PACING").is_none() {
            return Ok(None);
        }
        if !(WARMUP + 2..=MAX).contains(&limit) {
            return Err("PLUSD_FRAME_PACING requiere PLUSD_VK_FRAMES entre 122 y 100000");
        }
        Ok(Some(Self::new(limit)))
    }

    fn new(limit: u32) -> Self {
        let target = (limit - WARMUP - 1) as usize;
        Self {
            last: None,
            warmup: WARMUP,
            periods: Vec::with_capacity(target),
            prepare: Vec::with_capacity(target),
            wait: Vec::with_capacity(target),
            remainder: Vec::with_capacity(target),
            draw_wait: Vec::with_capacity(target),
            target,
        }
    }

    pub(super) fn begin(&mut self, now: Instant) {
        if self.warmup > 0 {
            self.warmup -= 1;
        } else if let Some(start) = self.last.replace(now)
            && self.periods.len() < self.target
        {
            self.periods.push(now.duration_since(start));
        }
    }

    pub(super) fn prepared(&mut self, wait: Duration) {
        if let Some(start) = self.last
            && self.prepare.len() < self.target
        {
            let elapsed = start.elapsed();
            self.prepare.push(elapsed);
            self.wait.push(wait);
            self.remainder.push(elapsed.saturating_sub(wait));
        }
    }

    pub(super) fn drawn(&mut self, wait: Duration) {
        if self.last.is_some() && self.draw_wait.len() < self.target {
            self.draw_wait.push(wait);
        }
    }

    pub(super) fn report(&mut self) {
        let n = self.periods.len();
        if n == 0 {
            return;
        }
        let seconds = self.periods.iter().sum::<Duration>().as_secs_f64();
        self.periods.sort_unstable();
        self.prepare.sort_unstable();
        self.wait.sort_unstable();
        self.remainder.sort_unstable();
        self.draw_wait.sort_unstable();
        let late = self
            .periods
            .iter()
            .filter(|v| v.as_secs_f64() > 1. / 60.)
            .count();
        let p = |q| percentile_ms(&self.periods, q);
        eprintln!(
            "PlusD pacing: warmup={WARMUP} samples={n} fps={:.2} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3} over_60hz={late} prepare_p95_ms={:.3} fence_p95_ms={:.3} remainder_p95_ms={:.3} draw_fence_p95_ms={:.3}",
            n as f64 / seconds,
            p(50),
            p(95),
            p(99),
            p(100),
            percentile_ms(&self.prepare, 95),
            percentile_ms(&self.wait, 95),
            percentile_ms(&self.remainder, 95),
            percentile_ms(&self.draw_wait, 95)
        );
    }
}

fn percentile_ms(sorted: &[Duration], percent: usize) -> f64 {
    if sorted.is_empty() {
        return 0.;
    }
    sorted[(sorted.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1000.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_loading_and_bound_sampling() {
        let mut probe = Probe::new(WARMUP + 4);
        let start = Instant::now();
        for _ in 0..WARMUP {
            probe.begin(start);
        }
        for ms in [1000, 1010, 1021, 1061, 1091] {
            probe.begin(start + Duration::from_millis(ms));
        }
        assert_eq!(probe.periods.len(), 3);
        assert_eq!(percentile_ms(&probe.periods, 50), 11.);
        assert_eq!(percentile_ms(&probe.periods, 99), 40.);
        assert_eq!(percentile_ms(&[], 95), 0.);
    }
}
