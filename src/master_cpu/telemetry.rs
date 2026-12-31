//! Fixed-size telemetry windows for the host. No OS polling or Vulkan calls.
//! The caller must correlate CPU/GPU timings with the same presented frame.
#![forbid(unsafe_code)]
use super::adaptive::{Limit, Window};

const N: usize = 120;
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub id: u64,
    pub interval_us: u32,
    // CPU wall time of critical preparation, not summed CPU thread time.
    pub cpu_critical_us: Option<u32>,
    // Correlated timestamp query duration, not GPU usage percentage.
    pub gpu_us: Option<u32>,
    // Cause established by caller's actual instrumentation; never infer from percentages.
    pub cause: Limit,
    pub pressure: bool,
    pub headroom: bool,
}
const EMPTY: Frame = Frame {
    id: 0,
    interval_us: 0,
    cpu_critical_us: None,
    gpu_us: None,
    cause: Limit::Unknown,
    pressure: false,
    headroom: false,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantiles {
    pub p50: u32,
    pub p95: u32,
    pub p99: u32,
    pub max: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub first: u64,
    pub last: u64,
    pub interval: Quantiles,
    pub cpu: Option<Quantiles>,
    pub gpu: Option<Quantiles>,
    pub late: u16,
    pub cause: Limit,
}
#[derive(Debug, Clone, Copy)]
pub struct Update {
    pub accepted: bool,
    // Pressure immediately sends a decision, even before 120 samples.
    pub decision: Option<Window>,
    pub summary: Option<Summary>,
}
pub struct Probe {
    frames: [Frame; N],
    count: usize,
    last: Option<u64>,
    deadline: u32,
}
fn quantiles(f: &[Frame; N], get: impl Fn(Frame) -> Option<u32>) -> Option<Quantiles> {
    let mut v = [0u32; N];
    for (dst, sample) in v.iter_mut().zip(f) {
        *dst = get(*sample)?;
    }
    v.sort_unstable();
    let at = |p: usize| v[(N * p).div_ceil(100) - 1];
    Some(Quantiles {
        p50: at(50),
        p95: at(95),
        p99: at(99),
        max: at(100),
    })
}
impl Probe {
    pub fn new(deadline_us: u32) -> Option<Self> {
        (deadline_us > 0).then_some(Self {
            frames: [EMPTY; N],
            count: 0,
            last: None,
            deadline: deadline_us,
        })
    }
    fn invalid(&self, pressure: bool) -> Window {
        Window {
            valid_frames: 0,
            p95_us: 0,
            deadline_us: self.deadline,
            limit: Limit::Unknown,
            memory_pressure: pressure,
            headroom_verified: false,
        }
    }
    pub fn push(&mut self, f: Frame) -> Update {
        let mut out = Update {
            accepted: false,
            decision: None,
            summary: None,
        };
        // Replay/out-of-order telemetry invalidates an incomplete window. A new
        // Probe must be created on frame-counter restart/device recreation.
        if self.last.is_some_and(|last| f.id <= last) {
            self.count = 0;
            out.decision = Some(self.invalid(false));
            return out;
        }
        if self
            .last
            .is_some_and(|last| last.checked_add(1) != Some(f.id))
        {
            self.count = 0;
            out.decision = Some(self.invalid(false));
        }
        self.last = Some(f.id);
        if f.pressure {
            out.decision = Some(Window {
                valid_frames: 0,
                p95_us: 0,
                deadline_us: self.deadline,
                limit: Limit::Unknown,
                memory_pressure: true,
                headroom_verified: false,
            });
        }
        if f.interval_us == 0 || f.cpu_critical_us == Some(0) || f.gpu_us == Some(0) {
            self.count = 0;
            out.decision = Some(self.invalid(f.pressure));
            return out;
        }
        self.frames[self.count] = f;
        self.count += 1;
        out.accepted = true;
        if self.count != N {
            return out;
        }
        self.count = 0;
        let interval =
            quantiles(&self.frames, |f| Some(f.interval_us)).expect("all intervals provided");
        let cpu = quantiles(&self.frames, |f| f.cpu_critical_us);
        let gpu = quantiles(&self.frames, |f| f.gpu_us);
        // Partial, mixed or uncorrelated windows must not assert a cause.
        let first = self.frames[0].cause;
        let cause =
            if self.frames.iter().all(|f| f.cause == first) && cpu.is_some() && gpu.is_some() {
                first
            } else {
                Limit::Unknown
            };
        let pressure = self.frames.iter().any(|f| f.pressure);
        let headroom = cpu.is_some()
            && gpu.is_some()
            && !pressure
            && self.frames.iter().all(|f| f.headroom)
            && cpu.is_some_and(|q| u64::from(q.p95) * 100 < u64::from(self.deadline) * 70)
            && gpu.is_some_and(|q| u64::from(q.p95) * 100 < u64::from(self.deadline) * 70);
        out.summary = Some(Summary {
            first: self.frames[0].id,
            last: f.id,
            interval,
            cpu,
            gpu,
            late: self
                .frames
                .iter()
                .filter(|f| f.interval_us > self.deadline)
                .count() as u16,
            cause,
        });
        out.decision = Some(Window {
            valid_frames: N as u16,
            p95_us: interval.p95,
            deadline_us: self.deadline,
            limit: cause,
            memory_pressure: pressure,
            headroom_verified: headroom,
        });
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{adaptive::Controller, profile::*};
    fn sample(id: u64) -> Frame {
        Frame {
            id,
            interval_us: 1000 + id as u32,
            cpu_critical_us: Some(800),
            gpu_us: Some(700),
            cause: Limit::Cpu,
            pressure: false,
            headroom: true,
        }
    }
    #[test]
    fn nearest_rank_and_late() {
        let mut p = Probe::new(1100).unwrap();
        for id in 1..120 {
            assert!(p.push(sample(id)).summary.is_none());
        }
        let summary = p.push(sample(120)).summary.unwrap();
        assert_eq!(
            summary.interval,
            Quantiles {
                p50: 1060,
                p95: 1114,
                p99: 1119,
                max: 1120
            }
        );
        assert_eq!(summary.cpu.unwrap().p95, 800);
        assert_eq!(summary.gpu.unwrap().p95, 700);
        assert_eq!(summary.late, 20);
        assert_eq!((summary.first, summary.last), (1, 120));
    }
    #[test]
    fn incomplete_never_fabricates_cause() {
        let mut p = Probe::new(16667).unwrap();
        for id in 1..120 {
            p.push(sample(id));
        }
        let mut f = sample(120);
        f.gpu_us = None;
        let out = p.push(f);
        let s = out.summary.unwrap();
        assert_eq!(s.cause, Limit::Unknown);
        assert_eq!(s.gpu, None);
        assert!(!out.decision.unwrap().headroom_verified);
    }
    #[test]
    fn mixed_cause_unknown() {
        let mut p = Probe::new(16667).unwrap();
        for id in 1..120 {
            p.push(sample(id));
        }
        let mut f = sample(120);
        f.cause = Limit::Gpu;
        assert_eq!(p.push(f).summary.unwrap().cause, Limit::Unknown);
    }
    #[test]
    fn gaps_and_duplicates_restart() {
        let mut p = Probe::new(16667).unwrap();
        for id in 1..100 {
            p.push(sample(id));
        }
        assert!(!p.push(sample(99)).accepted);
        for id in 200..319 {
            assert!(p.push(sample(id)).summary.is_none());
        }
        assert_eq!(p.push(sample(319)).summary.unwrap().first, 200);
    }
    #[test]
    fn invalid_timing_rejected_but_pressure_immediate() {
        let mut p = Probe::new(16667).unwrap();
        let mut f = sample(1);
        f.interval_us = 0;
        f.pressure = true;
        let out = p.push(f);
        assert!(!out.accepted);
        assert!(out.decision.unwrap().memory_pressure);
        assert!(out.summary.is_none());
        assert!(!p.push(f).accepted);
        assert!(!p.push(f).decision.unwrap().memory_pressure);
    }
    #[test]
    fn gpu_and_cpu_headroom_independent() {
        let mut p = Probe::new(16667).unwrap();
        let mut out = p.push(sample(0));
        for id in 1..120 {
            let mut f = sample(id);
            f.gpu_us = Some(13000);
            out = p.push(f);
        }
        assert!(!out.decision.unwrap().headroom_verified);
        // CPU and GPU timings do not get added into a false deadline.
        assert_eq!(out.summary.unwrap().gpu.unwrap().p95, 13000);
    }
    #[test]
    fn complete_windows_drive_controller_and_immediate_pressure() {
        let plan = cpu_plan(
            Cpu {
                logical: Some(12),
                topology: Topology::Homogeneous { physical: 6 },
            },
            Request::Standard,
            60,
        );
        let mut c = Controller::new(plan);
        let mut p = Probe::new(16667).unwrap();
        for id in 1..=240 {
            let mut f = sample(id);
            f.interval_us = 16000;
            f.cpu_critical_us = Some(15000);
            let o = p.push(f);
            if let Some(w) = o.decision {
                c.observe(w);
            }
        }
        assert_eq!(c.admission().workers, 3);
        let mut f = sample(241);
        f.pressure = true;
        let o = p.push(f);
        assert_eq!(c.observe(o.decision.unwrap()).workers, 0);
    }
    #[test]
    fn lost_frames_reset_controller_streak() {
        let plan = cpu_plan(
            Cpu {
                logical: Some(12),
                topology: Topology::Homogeneous { physical: 6 },
            },
            Request::Standard,
            60,
        );
        let mut c = Controller::new(plan);
        let mut p = Probe::new(16667).unwrap();
        for id in (1..=120).chain(150..270) {
            let mut f = sample(id);
            f.interval_us = 16000;
            f.cpu_critical_us = Some(15000);
            if let Some(w) = p.push(f).decision {
                c.observe(w);
            }
        }
        assert_eq!(c.admission().workers, 4);
    }
    #[test]
    fn deadline_required() {
        assert!(Probe::new(0).is_none());
    }
}
