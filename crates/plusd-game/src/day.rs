#[derive(Clone, Copy)]
pub struct DayConfig {
    pub bed: [f32; 2],
    pub duration_seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NightReport {
    pub fed: bool,
    pub rested: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayStatus {
    Morning,
    Afternoon,
    Night(NightReport),
}

pub(super) struct Day {
    pub config: DayConfig,
    pub assigned: bool,
    elapsed: f32,
}

impl Day {
    pub(super) fn new(config: DayConfig) -> Option<Self> {
        (config.duration_seconds.is_finite() && config.duration_seconds > 0.0).then_some(Self {
            config,
            assigned: false,
            elapsed: 0.0,
        })
    }

    pub(super) fn advance(&mut self, seconds: f32) {
        if seconds.is_finite() && seconds > 0.0 {
            self.elapsed = (self.elapsed + seconds).min(self.config.duration_seconds);
        }
    }

    pub(super) fn ended(&self) -> bool {
        self.elapsed >= self.config.duration_seconds
    }

    pub(super) fn status(&self, fed: bool) -> DayStatus {
        if self.ended() {
            DayStatus::Night(NightReport {
                fed,
                rested: self.assigned,
            })
        } else if self.elapsed >= self.config.duration_seconds * 0.5 {
            DayStatus::Afternoon
        } else {
            DayStatus::Morning
        }
    }
}
