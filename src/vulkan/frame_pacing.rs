//! Wall intervals between redraw starts, including the wait for the next frame.
//! Only active during bounded profiling runs. Never allocate per redraw.
use std::time::{Duration, Instant};

const WARMUP: u32 = 120;
const MAX: u32 = 100_000;
const MAX_SOAK: u32 = 864_000;
const MAX_WINDOW: u32 = 7200;

/// Preserve an absolute cadence across small scheduler overshoots.
/// Never attempt a burst after a missed deadline; re-anchor after half a period.
pub(super) fn next_deadline(
    now: Instant,
    previous: Option<Instant>,
    period: Duration,
    phase_locked: bool,
) -> Instant {
    if phase_locked && let Some(deadline) = previous {
        let next = deadline + period;
        if next >= now + period / 2 {
            return next;
        }
    }
    now + period
}
#[cfg(test)]
#[test]
fn phase_locked_deadline_avoids_drift_and_burst() {
    let a = Instant::now();
    let p = Duration::from_micros(16667);
    let late = a + Duration::from_micros(350);
    assert_eq!(next_deadline(late, Some(a), p, true), a + p);
    assert_eq!(next_deadline(late, Some(a), p, false), late + p);
    let stall = a + p * 2;
    assert_eq!(next_deadline(stall, Some(a), p, true), stall + p);
    assert_eq!(next_deadline(a, None, p, true), a + p);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exam {
    Measure,
    Profile,
    Validate,
}

struct ExamInputs {
    max_fps: u16,
    limit: u32,
    pacing: bool,
    fixed_input: bool,
    capture_or_trace: bool,
    validation: bool,
    gpu_timings: bool,
}

impl Exam {
    fn check(self, i: ExamInputs) -> Result<(), &'static str> {
        if i.max_fps != 0 || !(1..=MAX).contains(&i.limit) || !i.fixed_input || i.capture_or_trace {
            return Err(
                "UNCAPPED requiere cap=0, cuadros acotados, entrada fija y sin captura/readback/trace",
            );
        }
        match self {
            Self::Measure
                if i.pacing && i.limit >= WARMUP + 2 && !i.validation && !i.gpu_timings =>
            {
                Ok(())
            }
            Self::Profile
                if i.pacing && i.limit >= WARMUP + 2 && !i.validation && i.gpu_timings =>
            {
                Ok(())
            }
            Self::Validate if i.validation && !i.gpu_timings => Ok(()),
            _ => Err("UNCAPPED measure/profile/validate requieren instrumentación separada"),
        }
    }
}

fn validate_compose_profile(mode: Option<&str>, family: &str) -> Result<(), &'static str> {
    if mode != Some("profile") {
        return Err("PLUSD_COMPOSE_PROFILE requiere UNCAPPED profile; no mide FPS ni calidad");
    }
    if !matches!(family, "ao" | "bounce" | "sun" | "history_edges" | "bloom") {
        return Err("PLUSD_COMPOSE_PROFILE familia desconocida");
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn compose_profile_excludes_production_and_measurement() {
    for family in ["ao", "bounce", "sun", "history_edges", "bloom"] {
        assert!(validate_compose_profile(Some("profile"), family).is_ok());
        for mode in [None, Some("measure"), Some("validate")] {
            assert!(validate_compose_profile(mode, family).is_err());
        }
    }
    assert!(validate_compose_profile(Some("profile"), "unknown").is_err());
}

fn validate_coverage(
    mode: &str,
    frames: u32,
    capture: bool,
    fixed: bool,
    exam: bool,
) -> Result<(), &'static str> {
    if !mode
        .parse::<u8>()
        .is_ok_and(|value| (1..=18).contains(&value))
        || !(1..=120).contains(&frames)
        || !capture
        || !fixed
        || exam
    {
        return Err(
            "PLUSD_COMPOSE_COVERAGE requiere 1..18, captura PNG, entrada fija, 1..120 cuadros, sin UNCAPPED",
        );
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn coverage_requires_bounded_capture() {
    for mode in ["1", "16", "17", "18"] {
        assert!(validate_coverage(mode, 24, true, true, false).is_ok());
        assert!(validate_coverage(mode, 24, true, true, true).is_err());
        assert!(validate_coverage(mode, 24, false, true, false).is_err());
        assert!(validate_coverage(mode, 24, true, false, false).is_err());
        assert!(validate_coverage(mode, 121, true, true, false).is_err());
    }
    assert!(validate_coverage("0", 24, true, true, false).is_err());
    assert!(validate_coverage("19", 24, true, true, false).is_err());
}

pub(super) fn validate_uncapped(
    max_fps: u16,
    limit: u32,
    pacing: bool,
) -> Result<(), &'static str> {
    if let Some(value) = std::env::var_os("PLUSD_COMPOSE_COVERAGE") {
        validate_coverage(
            &value.to_string_lossy(),
            limit,
            std::env::var_os("PLUSD_VK_CAPTURA_PNG").is_some(),
            std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some(),
            std::env::var_os("PLUSD_UNCAPPED_EXAM").is_some()
                || std::env::var_os("PLUSD_GPU_TIMINGS").is_some()
                || std::env::var_os("PLUSD_COMPOSE_PROFILE").is_some()
                || pacing,
        )?;
    }
    if let Ok(family) = std::env::var("PLUSD_COMPOSE_PROFILE") {
        validate_compose_profile(
            std::env::var("PLUSD_UNCAPPED_EXAM").as_deref().ok(),
            &family,
        )?;
    }
    if std::env::var("PLUSD_SOAK").as_deref() == Ok("1")
        && (!pacing
            || std::env::var_os("PLUSD_UNCAPPED_EXAM").is_some()
            || std::env::var("PLUSD_SOAK_HZ")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
                != Some(max_fps))
    {
        return Err("SOAK requires fixed target cap and separate pacing");
    }
    let mode = match std::env::var("PLUSD_UNCAPPED_EXAM") {
        Err(std::env::VarError::NotPresent) => return Ok(()),
        Ok(s) if s == "measure" => Exam::Measure,
        Ok(s) if s == "profile" => Exam::Profile,
        Ok(s) if s == "validate" => Exam::Validate,
        _ => return Err("PLUSD_UNCAPPED_EXAM admite measure, profile o validate"),
    };
    mode.check(ExamInputs {
        max_fps,
        limit,
        pacing,
        fixed_input: std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some(),
        capture_or_trace: [
            "PLUSD_VK_CAPTURA_PNG",
            "PLUSD_VK_SECUENCIA",
            "PLUSD_VECTOR_GPU_READBACK",
            "PLUSD_VECTOR_TRACE",
            "PLUSD_VK_MEMORY_TRACE",
            "PLUSD_VK_BUDGET_TRACE",
            "PLUSD_VK_FENCE_TRACE",
            "PLUSD_CPU_SHADOW_PREP_QA",
            "PLUSD_VECTOR_STATS",
            "PLUSD_LV_LIFECYCLE_QA",
        ]
        .iter()
        .any(|v| std::env::var_os(v).is_some()),
        validation: std::env::var_os("PLUSD_VK_VALIDATION").is_some(),
        gpu_timings: std::env::var_os("PLUSD_GPU_TIMINGS").is_some(),
    })?;
    eprintln!(
        "PlusD UNCAPPED exam={mode:?} engine_cap={max_fps} frame_limit={limit}; only Measure counts for FPS"
    );
    Ok(())
}

#[derive(Debug)]
struct Soak {
    hz: u16,
    frames: usize,
    windows: u32,
    seconds: f64,
    late: usize,
    severe: usize,
    worst99: f64,
    max: f64,
}
impl Soak {
    fn new(hz: u16) -> Self {
        Self {
            hz,
            frames: 0,
            windows: 0,
            seconds: 0.,
            late: 0,
            severe: 0,
            worst99: 0.,
            max: 0.,
        }
    }
}
pub(super) struct Probe {
    last: Option<Instant>,
    warmup: u32,
    periods: Vec<Duration>,
    prepare: Vec<Duration>,
    wait: Vec<Duration>,
    remainder: Vec<Duration>,
    draw_wait: Vec<Duration>,
    target: usize,
    soak: Option<Soak>,
}

impl Probe {
    pub(super) fn from_env(limit: u32) -> Result<Option<Self>, &'static str> {
        if std::env::var_os("PLUSD_FRAME_PACING").is_none() {
            return Ok(None);
        }
        if std::env::var("PLUSD_SOAK").as_deref() == Ok("1") {
            let hz = std::env::var("PLUSD_SOAK_HZ")
                .map_err(|_| "SOAK requires target Hz")?
                .parse::<u16>()
                .map_err(|_| "invalid SOAK Hz")?;
            let window = std::env::var("PLUSD_SOAK_WINDOW")
                .map_err(|_| "SOAK requires window")?
                .parse::<u32>()
                .map_err(|_| "invalid SOAK window")?;
            if !(30..=240).contains(&hz)
                || !(120..=MAX_WINDOW).contains(&window)
                || !(WARMUP + 2..=MAX_SOAK).contains(&limit)
            {
                return Err("invalid bounded SOAK configuration");
            }
            let mut probe = Self::new(WARMUP + 1 + window);
            probe.soak = Some(Soak::new(hz));
            return Ok(Some(probe));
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
            soak: None,
        }
    }

    pub(super) fn begin(&mut self, now: Instant) {
        if self.soak.is_some() && self.periods.len() == self.target {
            self.flush_soak();
        }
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

    /// Bounded fixed-size windows; no growing telemetry vectors in the long exam.
    /// Global p99 is not inferred from window percentiles.
    fn flush_soak(&mut self) {
        let Some(s) = &mut self.soak else { return };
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
        let deadline = 1. / f64::from(s.hz);
        let late = self
            .periods
            .iter()
            .filter(|d| d.as_secs_f64() > deadline)
            .count();
        let severe = self
            .periods
            .iter()
            .filter(|d| d.as_secs_f64() > 2. * deadline)
            .count();
        let p = |q| percentile_ms(&self.periods, q);
        s.frames += n;
        s.windows += 1;
        s.seconds += seconds;
        s.late += late;
        s.severe += severe;
        s.worst99 = s.worst99.max(p(99));
        s.max = s.max.max(p(100));
        eprintln!(
            "PLUSD_SOAK_WINDOW window={} samples={n} seconds={seconds:.6} fps={:.3} target_hz={} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3} late={late} severe={severe} prepare_p95_ms={:.3} fence_p95_ms={:.3}",
            s.windows,
            n as f64 / seconds,
            s.hz,
            p(50),
            p(95),
            p(99),
            p(100),
            percentile_ms(&self.prepare, 95),
            percentile_ms(&self.wait, 95)
        );
        self.periods.clear();
        self.prepare.clear();
        self.wait.clear();
        self.remainder.clear();
        self.draw_wait.clear();
    }
    pub(super) fn report(&mut self) {
        if self.soak.is_some() {
            self.flush_soak();
            let s = self.soak.as_ref().expect("soak state");
            let fps = if s.seconds > 0. {
                s.frames as f64 / s.seconds
            } else {
                0.
            };
            eprintln!(
                "PLUSD_SOAK_TOTAL samples={} windows={} seconds={:.6} fps={:.3} target_hz={} late={} severe={} worst_window_p99_ms={:.3} max_ms={:.3}",
                s.frames, s.windows, s.seconds, fps, s.hz, s.late, s.severe, s.worst99, s.max
            );
            return;
        }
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
    fn uncapped_rejects_cap_capture_and_mixed_instrumentation() {
        let inputs = || ExamInputs {
            max_fps: 0,
            limit: 3721,
            pacing: true,
            fixed_input: true,
            capture_or_trace: false,
            validation: false,
            gpu_timings: false,
        };
        assert!(Exam::Measure.check(inputs()).is_ok());
        assert!(
            Exam::Measure
                .check(ExamInputs {
                    max_fps: 60,
                    ..inputs()
                })
                .is_err()
        );
        assert!(
            Exam::Measure
                .check(ExamInputs {
                    capture_or_trace: true,
                    ..inputs()
                })
                .is_err()
        );
        assert!(
            Exam::Measure
                .check(ExamInputs {
                    validation: true,
                    ..inputs()
                })
                .is_err()
        );
        assert!(
            Exam::Measure
                .check(ExamInputs {
                    gpu_timings: true,
                    ..inputs()
                })
                .is_err()
        );
        assert!(
            Exam::Measure
                .check(ExamInputs {
                    fixed_input: false,
                    ..inputs()
                })
                .is_err()
        );
        assert!(
            Exam::Measure
                .check(ExamInputs {
                    limit: 120,
                    ..inputs()
                })
                .is_err()
        );
        assert!(
            Exam::Profile
                .check(ExamInputs {
                    gpu_timings: true,
                    ..inputs()
                })
                .is_ok()
        );
        assert!(
            Exam::Validate
                .check(ExamInputs {
                    validation: true,
                    limit: 24,
                    pacing: false,
                    ..inputs()
                })
                .is_ok()
        );
    }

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
    #[test]
    fn soak_windows_preserve_all_intervals_and_memory_bound() {
        let now = Instant::now();
        let mut p = Probe::new(WARMUP + 1 + 120);
        p.soak = Some(Soak::new(120));
        for _ in 0..WARMUP {
            p.begin(now)
        }
        for i in 0..=250u64 {
            p.begin(now + Duration::from_millis(9 * i));
        }
        assert_eq!(p.periods.len(), 10);
        p.flush_soak();
        let s = p.soak.as_ref().unwrap();
        assert_eq!((s.frames, s.windows, s.late, s.severe), (250, 3, 250, 0));
        assert!((s.seconds - 2.25).abs() < 1e-6);
        assert_eq!(s.max, 9.);
        assert!(p.periods.is_empty() && p.periods.capacity() <= 120);
    }
}
