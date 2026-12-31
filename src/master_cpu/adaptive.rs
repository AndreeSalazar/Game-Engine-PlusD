//! Adaptation of optional CPU work, never critical game ticks.
#![forbid(unsafe_code)]
use super::profile::CpuPlan;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Cpu,
    Gpu,
    Unknown,
}
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub valid_frames: u16,
    pub p95_us: u32,
    pub deadline_us: u32,
    pub limit: Limit,
    pub memory_pressure: bool,
    // False if telemetry/resources are stale or queue is under backpressure.
    pub headroom_verified: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Admission {
    pub workers: u32,
    pub optional_us: u32,
}
pub struct Controller {
    profile: CpuPlan,
    workers: u32,
    high: u8,
    low: u8,
    pressure: bool,
}
impl Controller {
    pub fn new(profile: CpuPlan) -> Self {
        Self {
            workers: profile.initial_workers,
            profile,
            high: 0,
            low: 0,
            pressure: false,
        }
    }
    pub fn admission(&self) -> Admission {
        let optional_us = if self.pressure || self.profile.initial_workers == 0 || self.workers == 0
        {
            0
        } else {
            // A reduced worker quota also reduces wall-time admission. At recovery
            // never grant more microseconds than the original profile ceiling.
            (u64::from(self.profile.optional_us)
                * u64::from(self.workers.min(self.profile.initial_workers))
                / u64::from(self.profile.initial_workers)) as u32
        };
        Admission {
            workers: if self.pressure { 0 } else { self.workers },
            optional_us,
        }
    }
    pub fn observe(&mut self, w: Window) -> Admission {
        if w.memory_pressure {
            self.pressure = true;
            self.high = 0;
            self.low = 0;
            return self.admission();
        }
        if w.valid_frames != 120 || w.deadline_us == 0 || w.p95_us == 0 {
            self.high = 0;
            self.low = 0;
            return self.admission();
        }
        let ratio = u64::from(w.p95_us) * 100;
        let deadline = u64::from(w.deadline_us);
        if w.limit == Limit::Cpu && ratio > deadline * 90 {
            self.high = self.high.saturating_add(1);
            self.low = 0;
            if self.high >= 2 {
                self.workers = self.workers.saturating_sub(1);
                self.high = 0;
            }
        } else if w.headroom_verified && ratio < deadline * 70 && w.limit != Limit::Gpu {
            self.high = 0;
            self.low = self.low.saturating_add(1);
            if self.low >= 3 {
                if self.pressure {
                    self.pressure = false;
                } else {
                    self.workers = self.workers.saturating_add(1).min(self.profile.max_workers);
                }
                self.low = 0;
            }
        } else {
            self.high = 0;
            self.low = 0;
        }
        self.admission()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::*;
    fn controller() -> Controller {
        Controller::new(cpu_plan(
            Cpu {
                logical: Some(12),
                topology: Topology::Homogeneous { physical: 6 },
            },
            Request::Standard,
            60,
        ))
    }
    fn w(p95: u32, limit: Limit) -> Window {
        Window {
            valid_frames: 120,
            p95_us: p95,
            deadline_us: 16667,
            limit,
            memory_pressure: false,
            headroom_verified: true,
        }
    }
    #[test]
    fn two_high_three_low() {
        let mut c = controller();
        let hi = w(16000, Limit::Cpu);
        let lo = w(9000, Limit::Cpu);
        assert_eq!(c.observe(hi).workers, 4);
        assert_eq!(c.observe(hi).workers, 3);
        assert_eq!(c.admission().optional_us, 1500);
        assert_eq!(c.observe(lo).workers, 3);
        assert_eq!(c.observe(lo).workers, 3);
        assert_eq!(c.observe(lo).workers, 4);
    }
    #[test]
    fn gpu_bound_not_cpu_penalty() {
        let mut c = controller();
        for _ in 0..8 {
            assert_eq!(c.observe(w(30000, Limit::Gpu)).workers, 4);
        }
    }
    #[test]
    fn stale_breaks_streak() {
        let mut c = controller();
        let hi = w(16000, Limit::Cpu);
        c.observe(hi);
        let mut invalid = hi;
        invalid.valid_frames = 119;
        c.observe(invalid);
        assert_eq!(c.observe(hi).workers, 4);
    }
    #[test]
    fn memory_pause_not_drop_critical() {
        let mut c = controller();
        let mut p = w(9000, Limit::Cpu);
        p.memory_pressure = true;
        assert_eq!(
            c.observe(p),
            Admission {
                workers: 0,
                optional_us: 0
            }
        );
        let mut missing = w(9000, Limit::Unknown);
        missing.headroom_verified = false;
        for _ in 0..5 {
            assert_eq!(c.observe(missing).workers, 0);
        }
        let lo = w(9000, Limit::Cpu);
        assert_eq!(c.observe(lo).workers, 0);
        assert_eq!(c.observe(lo).workers, 0);
        assert_eq!(c.observe(lo).workers, 4);
    }
    #[test]
    fn bounded_increase_and_decrease() {
        let mut c = controller();
        for _ in 0..50 {
            c.observe(w(9000, Limit::Cpu));
        }
        assert_eq!(
            c.admission(),
            Admission {
                workers: 6,
                optional_us: 2000
            }
        );
        for _ in 0..50 {
            c.observe(w(30000, Limit::Cpu));
        }
        assert_eq!(
            c.admission(),
            Admission {
                workers: 0,
                optional_us: 0
            }
        );
    }
}
