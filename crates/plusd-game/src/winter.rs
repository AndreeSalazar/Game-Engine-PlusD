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
    pub wind_mps: f32,
    pub wind_travel_m: f32,
    pub cloud_cover: f32,
    pub high_cloud_travel_m: f32,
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
    wind_scale: f32,
    wind_travel_m: f32,
    dynamic: bool,
    cloud_cover: f32,
    high_cloud_travel_m: f32,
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
            wind_scale: 1.0,
            wind_travel_m: 0.0,
            dynamic: false,
            cloud_cover: 0.22,
            high_cloud_travel_m: 0.0,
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

    /// A session-keyed sequence of irregular, possibly overlapping fronts.
    /// The regression timeline remains available through forecast().
    pub fn dynamic(seed: u32, session: u32) -> Self {
        Self {
            dynamic: true,
            forecast: session,
            ..Self::new(seed)
        }
    }

    fn nearby_fronts(&self) -> f32 {
        let seconds = self.tick as f32 / WEATHER_HZ as f32;
        let cell = self.tick / (36 * WEATHER_HZ);
        let seed = self.seed ^ self.forecast.wrapping_mul(0x9e37_79b9);
        let wave = |n: u32| {
            let hash = hash_u32(seed ^ n.wrapping_mul(0x846c_a68b));
            let start = n as f32 * 36.0 + 2.0 + ((hash >> 4) & 15) as f32 * 0.82;
            let length = 19.0 + ((hash >> 8) & 31) as f32 * 0.83;
            let onset = 5.0 + ((hash >> 15) & 7) as f32 * 0.68;
            let taper = 5.5 + ((hash >> 19) & 7) as f32 * 0.83;
            let amplitude = if n > 0 && hash & 7 == 0 {
                0.20
            } else if n == 0 {
                0.81 + ((hash >> 23) & 7) as f32 * 0.025
            } else {
                0.43 + ((hash >> 23) & 15) as f32 * 0.037
            };
            amplitude
                * curve(seconds, start, start + onset)
                * (1.0 - curve(seconds, start + length - taper, start + length))
        };
        let previous = if cell == 0 { 0.0 } else { wave(cell - 1) };
        (wave(cell) + previous).min(1.0)
    }

    /// Set before advancing so the accumulated trajectory stays continuous.
    pub fn with_wind_scale(mut self, scale: f32) -> Self {
        if self.tick == 0 && scale.is_finite() {
            self.wind_scale = scale.clamp(0.5, 3.0);
        }
        self
    }

    fn wind_speed(&self, snowfall: f32) -> f32 {
        let gust_tick = self.tick / 17;
        let t = curve((self.tick % 17) as f32 / 17.0, 0.0, 1.0);
        let seed = self.seed ^ self.forecast.rotate_left(9) ^ 0x578f_33bd;
        let a = gust(seed, gust_tick);
        let b = gust(seed, gust_tick + 1);
        let wind_gust = ((a + (b - a) * t) - 0.69) / 0.30;
        self.wind_scale * (0.92 + 4.35 * snowfall + 1.05 * wind_gust)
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
        if self.dynamic {
            let front = self.nearby_fronts();
            let squall = curve(gust, 0.71, 0.96);
            return (
                front * (0.55 + 0.45 * squall),
                1.0 - curve(front, 0.08, 0.47),
            );
        }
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
    /// integrate the same snowfall twice. The reference front is limited to 640 steps;
    /// live callers advance incrementally on the same weather clock.
    pub fn advance_to(&mut self, tick: u32) -> WinterSample {
        let target = if self.dynamic { tick } else { tick.min(STEPS) };
        while self.tick < target {
            let prior_wind = self.wind_speed(self.factors().0);
            self.tick += 1;
            let (snowfall, thaw) = self.factors();
            self.wind_travel_m +=
                (prior_wind + self.wind_speed(snowfall)) * 0.5 / WEATHER_HZ as f32;
            if self.dynamic {
                let cover = 0.23 + 0.68 * self.nearby_fronts();
                self.cloud_cover += (cover - self.cloud_cover) * 0.040;
                self.high_cloud_travel_m += (8.4 + 5.2 * self.cloud_cover + 1.0 * snowfall)
                    * self.wind_scale
                    / WEATHER_HZ as f32;
            }
            let melt = self.snow_mm.min(thaw * 1.05 / WEATHER_HZ as f32);
            let deposited = snowfall * 1.20 / WEATHER_HZ as f32;
            self.snow_mm = (self.snow_mm + deposited - melt).clamp(0.0, 40.0);
            // A bounded delivery factor for windborne snow into recesses, not added snowfall.
            self.deposition_mm += deposited * (0.40 + 0.60 * self.wind_scale);
            let drying = if self.dynamic {
                0.008 + 0.042 * thaw
            } else if self.tick >= 490 {
                0.046
            } else {
                0.007
            };
            self.wetness =
                (self.wetness + melt * 0.063 - drying / WEATHER_HZ as f32).clamp(0.0, 1.0);
        }
        let snowfall = self.factors().0;
        WinterSample {
            snowfall,
            fresh_snow_mm: self.snow_mm,
            deposition_mm: self.deposition_mm,
            wetness: self.wetness,
            seconds: self.tick as f32 / WEATHER_HZ as f32,
            wind_mps: self.wind_speed(snowfall),
            wind_travel_m: self.wind_travel_m,
            cloud_cover: self.cloud_cover,
            high_cloud_travel_m: self.high_cloud_travel_m,
        }
    }
}

fn curve(x: f32, lo: f32, hi: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash_u32(mut value: u32) -> u32 {
    value = (value ^ (value >> 16)).wrapping_mul(0x7feb_352d);
    value = (value ^ (value >> 15)).wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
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
    fn live_fronts_continue_past_the_reference_and_replay_from_a_session_key() {
        let mut a = WinterFront::dynamic(8941, 17);
        let mut b = WinterFront::dynamic(8941, 17);
        let mut c = WinterFront::dynamic(8941, 91);
        let mut prior = a.advance_to(0);
        let mut quiet_after_start = false;
        let mut storm_after_64 = false;
        for tick in 1..1800 {
            let next = a.advance_to(tick);
            assert!((next.snowfall - prior.snowfall).abs() < 0.035);
            assert!((next.cloud_cover - prior.cloud_cover).abs() < 0.034);
            assert!(next.wind_travel_m >= prior.wind_travel_m);
            assert!(next.high_cloud_travel_m >= prior.high_cloud_travel_m);
            assert!(next.deposition_mm >= prior.deposition_mm);
            quiet_after_start |= tick > 180 && next.snowfall < 0.16;
            storm_after_64 |= tick > 640 && next.snowfall > 0.46;
            prior = next;
        }
        assert!(quiet_after_start && storm_after_64);
        assert_eq!(prior, b.advance_to(1799));
        assert_ne!(prior, c.advance_to(1799));
    }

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
    fn wind_changes_speed_travel_and_delivery_without_creating_snowfall() {
        let mut calm = WinterFront::new(8941).with_wind_scale(0.5);
        let mut gust = WinterFront::new(8941).with_wind_scale(2.0);
        let [a, b] = [calm.advance_to(220), gust.advance_to(220)];
        assert_eq!(a.snowfall, b.snowfall);
        assert_eq!(a.fresh_snow_mm, b.fresh_snow_mm);
        assert!((b.wind_mps / a.wind_mps - 4.0).abs() < 1e-5);
        assert!((b.wind_travel_m / a.wind_travel_m - 4.0).abs() < 1e-5);
        assert!(b.deposition_mm > a.deposition_mm);
        let next = gust.advance_to(221);
        assert!(
            (next.wind_travel_m - b.wind_travel_m - (next.wind_mps + b.wind_mps) * 0.05).abs()
                < 0.0001
        );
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
