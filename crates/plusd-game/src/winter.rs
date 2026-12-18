//! Renderer-independent prototype of a seeded winter front.
pub const WEATHER_HZ: u32 = 10;
pub const WINTER_DEMO_SECONDS: u32 = 64;
const STEPS: u32 = WEATHER_HZ * WINTER_DEMO_SECONDS;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WinterSample {
    pub snowfall: f32,
    pub fresh_snow_mm: f32,
    /// Cumulative snow available for deposition; it never decreases during melt.
    pub deposition_mm: f32,
    pub wetness: f32,
    pub seconds: f32,
}

/// The prototype advances independently of render FPS and never advances past the demo.
/// Keeping the owner above streaming means loading another sector does not reset its weather.
pub struct WinterFront {
    tick: u32,
    seed: u32,
    forecast: u32,
    snow_mm: f32,
    deposition_mm: f32,
    wetness: f32,
}

impl WinterFront {
    pub const fn new(seed: u32) -> Self {
        Self {
            tick: 0,
            seed,
            forecast: 0,
            snow_mm: 0.0,
            deposition_mm: 0.0,
            wetness: 0.0,
        }
    }

    /// Forecast zero keeps the reference scenario. Other forecasts can split
    /// the front or move its timing; a seed and forecast still reproduce a run.
    pub fn forecast(seed: u32, forecast: u32) -> Self {
        Self {
            forecast,
            ..Self::new(seed)
        }
    }

    fn factors(&self) -> (f32, f32) {
        let t = self.tick as f32 / WEATHER_HZ as f32;
        let onset = curve(t, 4.0, 14.0);
        let clearing = 1.0 - curve(t, 23.0, 34.0);
        let gust_tick = self.tick / 27;
        let sub = (self.tick % 27) as f32 / 27.0;
        let a = gust(self.seed, gust_tick);
        let b = gust(self.seed, gust_tick + 1);
        let gust = a + (b - a) * curve(sub, 0.0, 1.0);
        if self.forecast == 0 {
            return (onset * clearing * gust, curve(t, 32.0, 44.0));
        }
        let pattern = self.seed.rotate_left(7) ^ self.forecast.wrapping_mul(0x9e3779b9);
        let onset = 2.5 + (pattern & 7) as f32;
        let crest = onset + 6.0 + ((pattern >> 3) & 7) as f32;
        let clear = crest + 4.0 + ((pattern >> 6) & 7) as f32;
        let first = curve(t, onset, crest) * (1.0 - curve(t, clear, clear + 6.0));
        let returns = (pattern >> 9) & 1 == 1;
        let second = if returns {
            0.73 * curve(t, clear + 7.0, clear + 10.0)
                * (1.0 - curve(t, clear + 12.0, clear + 17.0))
        } else {
            0.0
        };
        let warm = clear + if returns { 15.0 } else { 5.0 };
        (first.max(second) * gust, curve(t, warm, warm + 9.0))
    }

    /// Advance to elapsed tenths of a second. Repeated frames or old timestamps do not
    /// integrate the same snowfall twice. Running the whole scenario costs at most 640 steps.
    pub fn advance_to(&mut self, tick: u32) -> WinterSample {
        while self.tick < tick.min(STEPS) {
            self.tick += 1;
            let (snowfall, thaw) = self.factors();
            let melt = self.snow_mm.min(thaw * 1.05 / WEATHER_HZ as f32);
            let deposited = snowfall * 1.20 / WEATHER_HZ as f32;
            self.snow_mm = (self.snow_mm + deposited - melt).clamp(0.0, 40.0);
            self.deposition_mm += deposited;
            let drying = if self.tick >= 490 { 0.046 } else { 0.007 };
            self.wetness =
                (self.wetness + melt * 0.063 - drying / WEATHER_HZ as f32).clamp(0.0, 1.0);
        }
        WinterSample {
            snowfall: self.factors().0,
            fresh_snow_mm: self.snow_mm,
            deposition_mm: self.deposition_mm,
            wetness: self.wetness,
            seconds: self.tick as f32 / WEATHER_HZ as f32,
        }
    }
}

fn curve(x: f32, lo: f32, hi: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn gust(seed: u32, tick: u32) -> f32 {
    let bits = (seed ^ tick.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x7feb_352d);
    let bits = (bits ^ (bits >> 16)).wrapping_mul(0x846c_a68b);
    0.69 + 0.30 * ((bits ^ (bits >> 16)) & 65535) as f32 / 65535.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clear_snowfall_and_thaw_have_distinct_surface_states() {
        let mut weather = WinterFront::new(8941);
        let start = weather.advance_to(0);
        assert_eq!(
            [start.snowfall, start.fresh_snow_mm, start.wetness],
            [0.0; 3]
        );
        let storm = weather.advance_to(220);
        assert!(storm.snowfall > 0.65 && storm.fresh_snow_mm > 8.0);
        let thaw = weather.advance_to(490);
        assert_eq!(thaw.snowfall, 0.0);
        assert!(thaw.fresh_snow_mm < storm.fresh_snow_mm && thaw.wetness > 0.4);
        assert!(thaw.deposition_mm >= storm.deposition_mm);
        assert!(weather.advance_to(u32::MAX).wetness < thaw.wetness);
    }

    #[test]
    fn forecasts_change_the_timeline_but_repeat_exactly() {
        let mut a = WinterFront::forecast(8941, 3);
        let mut b = WinterFront::forecast(8941, 3);
        let mut c = WinterFront::forecast(8941, 4);
        let mut differ = false;
        for tick in (10..=640).step_by(10) {
            let sample = a.advance_to(tick);
            assert_eq!(sample, b.advance_to(tick));
            differ |= sample != c.advance_to(tick);
        }
        assert!(differ);
    }

    #[test]
    fn the_same_seed_and_tick_give_the_same_trace_at_any_frame_cadence() {
        let mut batched = WinterFront::new(8941);
        let mut frequent = WinterFront::new(8941);
        for tick in 0..280 {
            frequent.advance_to(tick);
        }
        let checkpoint = frequent.advance_to(280);
        assert_eq!(batched.advance_to(280), checkpoint);
        assert_eq!(batched.advance_to(5), checkpoint);
        assert_ne!(WinterFront::new(9900).advance_to(280), checkpoint);
    }
}
