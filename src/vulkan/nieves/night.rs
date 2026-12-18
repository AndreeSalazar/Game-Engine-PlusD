//! Independent solar clock and bounded scene-driven eye adaptation for Nieves.
use std::time::Instant;

pub(super) struct Look {
    pub fog: bool,
    pub pools: bool,
    pub art: bool,
    pub mask: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Light {
    pub hour: f32,
    pub night: f32,
    direction: [f32; 3],
    moon: [f32; 3],
    key: [f32; 3],
    ambient: [f32; 3],
    strength: f32,
    sky_gain: f32,
    cloud: f32,
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let d = v[0].hypot(v[1]).hypot(v[2]);
    v.map(|x| x / d)
}

impl Light {
    pub(super) fn sample(hour: f32, cloud: f32, storm: f32) -> Self {
        let hour = hour.rem_euclid(24.0);
        let time = (hour - 6.0) / 24.0 * std::f32::consts::TAU;
        let elevation = time.sin();
        let twilight = smooth(-0.32, 0.19, elevation);
        let day = smooth(0.0, 0.55, elevation);
        let sun_height = 0.035 + (elevation * 0.72).max(0.0);
        let sun = norm([time.cos() * 0.73, sun_height, 0.68]);
        let moon_t = (hour - 23.0) / 24.0 * std::f32::consts::TAU;
        let moon = norm([0.58 - moon_t.sin() * 0.40, 0.30 + 0.11 * moon_t.cos(), 0.90]);
        // One existing shadow map. Switch caster direction only while both keys are dark.
        let solar = smooth(-0.055, 0.37, elevation);
        let lunar = 1.0 - smooth(-0.38, -0.055, elevation);
        let live_moon = elevation < -0.055;
        let haze = (0.55 * cloud + 0.45 * storm).clamp(0.0, 1.0);
        Self {
            hour,
            night: 1.0 - twilight,
            moon,
            cloud,
            direction: if live_moon { moon } else { sun },
            key: if live_moon {
                [0.58, 0.73, 1.0]
            } else {
                blend([1.0, 0.48, 0.22], [1.0, 0.94, 0.84], day)
            },
            ambient: blend(
                [0.48, 0.64, 0.93],
                blend([0.88, 0.70, 0.70], [0.84, 0.92, 1.0], day),
                twilight,
            ),
            strength: if live_moon {
                0.31 * lunar * (1.0 - 0.82 * haze)
            } else {
                0.96 * solar * (1.0 - 0.42 * haze)
            },
            sky_gain: (0.16 + 0.28 * twilight + 0.46 * day) * (1.0 - 0.24 * haze),
        }
    }

    pub(super) fn packed(self, ev: f32) -> [u32; 5] {
        let pack = |rgb: [f32; 3], a: f32| {
            u32::from_le_bytes(
                [rgb[0], rgb[1], rgb[2], a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
            )
        };
        [
            pack(self.direction.map(|a| 0.5 + 0.5 * a), 0.0) | (1 << 24),
            pack(self.key, self.cloud),
            pack(self.ambient, self.sky_gain / 5.0),
            self.strength.to_bits(),
            ev.to_bits(),
        ]
    }

    pub(super) fn packet(self, base: f32, weather: f32, travel: f32, look: Look) -> [[f32; 4]; 2] {
        [
            [self.night, base, weather, travel],
            [
                self.moon[0],
                self.moon[1],
                self.moon[2],
                f32::from(look.fog)
                    + 2.0 * f32::from(look.pools)
                    + 4.0 * f32::from(look.art)
                    + 8.0 * f32::from(look.mask),
            ],
        ]
    }

    pub(super) fn target_ev(self, room: f32) -> f32 {
        (self.night * 0.20 - room.clamp(0.0, 1.0) * (0.18 + 0.56 * self.night)).clamp(-0.75, 0.25)
    }
}

#[derive(Default)]
pub(super) struct Eye {
    ev: Option<f32>,
    last: Option<Instant>,
}

impl Eye {
    pub(super) fn update(&mut self, now: Instant, target: f32) -> f32 {
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |old| now.saturating_duration_since(old).as_secs_f32())
            .min(0.12);
        let next = step_ev(self.ev.unwrap_or(target), target, dt);
        self.ev = Some(next);
        next
    }
}

fn step_ev(ev: f32, target: f32, dt: f32) -> f32 {
    // Entering light adapts faster than stepping back into darkness.
    let tau = if target < ev { 0.38 } else { 1.35 };
    ev + (target - ev) * (1.0 - (-dt / tau).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_cycle_and_direct_key_handoff() {
        assert!(Light::sample(12.0, 0.0, 0.0).strength > 0.9);
        let a = Light::sample(22.0, 0.0, 0.0);
        let b = Light::sample(46.0, 0.0, 0.0);
        assert_eq!(a.packed(0.0), b.packed(0.0));
        assert!(a.strength > Light::sample(22.0, 0.92, 0.9).strength);
        let mut previous = Light::sample(0.0, 0.0, 0.0);
        for i in 1..=2400 {
            let current = Light::sample(i as f32 / 100.0, 0.0, 0.0);
            assert!((current.sky_gain - previous.sky_gain).abs() < 0.01);
            assert!((current.strength - previous.strength).abs() < 0.01);
            previous = current;
        }
    }
    #[test]
    fn exposure_is_bounded_and_eases_faster_into_light() {
        let l = Light::sample(22.0, 0.0, 0.0);
        let outside = l.target_ev(0.0);
        let inside = l.target_ev(1.0);
        let first = step_ev(outside, inside, 0.1);
        let leaving = step_ev(inside, outside, 0.1);
        assert!(inside < first && first < outside && inside < leaving && leaving < outside);
        assert!(outside - first > leaving - inside);
        assert!(step_ev(inside, outside, 6.0) > outside - 0.012);
    }
}
