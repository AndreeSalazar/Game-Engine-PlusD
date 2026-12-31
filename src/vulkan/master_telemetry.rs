//! Opt-in correlation of existing Vulkan timestamps with host preparation.
//! No additional GPU commands, fence waits or process polling.
#![forbid(unsafe_code)]
use game_plusd::{
    adaptive::Limit,
    telemetry::{Frame, Probe, Summary},
};
use std::time::{Duration, Instant};

const WARMUP: u32 = 120;
#[derive(Clone, Copy)]
struct Pending {
    id: u32,
    start: Instant,
    prepare: Option<u32>,
}
pub struct HostProbe {
    deadline: u32,
    probe: Probe,
    pending: Option<Pending>,
}
fn us(d: Duration) -> Option<u32> {
    u32::try_from(d.as_micros()).ok().filter(|v| *v > 0)
}
fn gpu_us(sample: Option<[f64; 4]>) -> Option<u32> {
    let s = sample?;
    if s.iter().any(|v| !v.is_finite() || *v < 0.) {
        return None;
    }
    let value = s.iter().sum::<f64>() * 1000.;
    if value >= 1. && value <= f64::from(u32::MAX) {
        Some(value.round() as u32)
    } else {
        None
    }
}
impl HostProbe {
    pub fn new(target_hz: u16) -> Option<Self> {
        if !(30..=240).contains(&target_hz) {
            return None;
        }
        let deadline = 1_000_000u32.div_ceil(u32::from(target_hz));
        Some(Self {
            deadline,
            probe: Probe::new(deadline)?,
            pending: None,
        })
    }
    pub fn reset(&mut self) {
        self.pending = None;
        self.probe = Probe::new(self.deadline).expect("validated deadline");
    }
    // Called after a successful terrain present; GPU timings refer to the
    // PREVIOUS submission. Wall interval is prior redraw start -> this start.
    // Out-of-date/resize paths call reset and discard the unmatched sample.
    pub fn presented(
        &mut self,
        id: u32,
        start: Instant,
        prepare: Option<Duration>,
        previous_gpu: Option<[f64; 4]>,
    ) -> Option<Summary> {
        let current = Pending {
            id,
            start,
            prepare: prepare.and_then(us),
        };
        let previous = self.pending.replace(current)?;
        if previous.id.checked_add(1) != Some(id) {
            self.reset();
            self.pending = Some(current);
            return None;
        }
        if previous.id < WARMUP {
            return None;
        }
        let Some(interval) = start.checked_duration_since(previous.start).and_then(us) else {
            self.reset();
            self.pending = Some(current);
            return None;
        };
        let update = self.probe.push(Frame {
            id: u64::from(previous.id),
            interval_us: interval,
            cpu_critical_us: previous.prepare,
            gpu_us: gpu_us(previous_gpu),
            cause: Limit::Unknown,
            pressure: false,
            headroom: false,
        });
        // Until memory pressure and bottleneck origin are correlated, this is
        // observation only. No controller is invoked and no quota changes.
        update.summary
    }
    pub fn deadline_us(&self) -> u32 {
        self.deadline
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_previous_frame_exact() {
        let base = Instant::now();
        let mut p = HostProbe::new(60).unwrap();
        let mut result = None;
        for id in 0..=240 {
            let prep = Duration::from_micros(1000 + u64::from(id));
            // Distinct data proves previous sample isn't paired to next preparation.
            let gpu = (id > 0).then(|| [f64::from(id - 1) / 1000., 1., 2., 3.]);
            if let Some(s) = p.presented(
                id,
                base + Duration::from_micros(u64::from(id) * 9000),
                Some(prep),
                gpu,
            ) {
                result = Some(s);
            }
        }
        let s = result.unwrap();
        assert_eq!((s.first, s.last), (120, 239));
        assert_eq!(s.interval.p95, 9000);
        assert_eq!(s.cpu.unwrap().p95, 1233);
        assert_eq!(s.gpu.unwrap().p95, 6233);
        assert_eq!(s.cause, Limit::Unknown);
    }
    #[test]
    fn reset_discards_stale_gpu_and_partial_window() {
        let base = Instant::now();
        let mut p = HostProbe::new(60).unwrap();
        for id in 120..200 {
            assert!(
                p.presented(
                    id,
                    base + Duration::from_millis(u64::from(id)),
                    Some(Duration::from_micros(500)),
                    Some([1.; 4])
                )
                .is_none()
            );
        }
        p.reset();
        for id in 200..320 {
            assert!(
                p.presented(
                    id,
                    base + Duration::from_millis(u64::from(id)),
                    Some(Duration::from_micros(500)),
                    Some([9.; 4])
                )
                .is_none()
            );
        }
        let s = p
            .presented(
                320,
                base + Duration::from_millis(320),
                Some(Duration::from_micros(500)),
                Some([9.; 4]),
            )
            .unwrap();
        assert_eq!((s.first, s.last), (200, 319));
        assert_eq!(s.gpu.unwrap().p95, 36000);
    }
    #[test]
    fn missing_gpu_keeps_cpu_and_interval() {
        let base = Instant::now();
        let mut p = HostProbe::new(60).unwrap();
        let mut out = None;
        for id in 120..=240 {
            if let Some(s) = p.presented(
                id,
                base + Duration::from_millis(u64::from(id)),
                Some(Duration::from_micros(500)),
                if id == 180 { None } else { Some([1.; 4]) },
            ) {
                out = Some(s);
            }
        }
        let s = out.unwrap();
        assert!(s.gpu.is_none());
        assert_eq!(s.cpu.unwrap().p95, 500);
        assert_eq!(s.interval.p95, 1000);
    }
    #[test]
    fn invalid_gpu_and_deadline() {
        assert!(HostProbe::new(0).is_none());
        assert!(HostProbe::new(250).is_none());
        assert_eq!(HostProbe::new(144).unwrap().deadline_us(), 6945);
        assert_eq!(gpu_us(Some([f64::NAN, 1., 2., 3.])), None);
        assert_eq!(gpu_us(Some([-1., 1., 2., 3.])), None);
        assert_eq!(gpu_us(Some([0.; 4])), None);
    }
    #[test]
    fn gaps_break_pair() {
        let base = Instant::now();
        let mut p = HostProbe::new(60).unwrap();
        p.presented(120, base, None, None);
        assert!(
            p.presented(122, base + Duration::from_millis(10), None, Some([1.; 4]))
                .is_none()
        );
        assert_eq!(p.pending.unwrap().id, 122);
    }
}
