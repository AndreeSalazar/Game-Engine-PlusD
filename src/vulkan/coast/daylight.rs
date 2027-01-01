use serde::Deserialize;

#[derive(Deserialize)]
pub struct Daylight {
    pub weather: String,
    pub hour: u8,
    dir: [f32; 3],
    dir_col: [f32; 3],
    sky_col: [f32; 3],
    dir_strength: f32,
    ambient: f32,
    cloud_cover: f32,
    exposure_ev: f32,
}

impl Daylight {
    pub(super) fn valid(&self) -> bool {
        self.hour < 24
            && (0.98..=1.02).contains(&self.dir.iter().map(|v| v * v).sum::<f32>())
            && self
                .dir_col
                .iter()
                .chain(&self.sky_col)
                .chain([&self.cloud_cover])
                .all(|v| (0.0..=1.0).contains(v))
            && (0.0..=5.0).contains(&self.ambient)
            && (0.0..=16.0).contains(&self.dir_strength)
            && (-8.0..=8.0).contains(&self.exposure_ev)
    }

    pub fn packed(&self, tone_map: bool, composition: bool) -> [u32; 5] {
        let rgba = |rgb: [f32; 3], alpha: f32| {
            u32::from_le_bytes(
                [rgb[0], rgb[1], rgb[2], alpha].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
            )
        };
        // Strength classes from the W_MOD_precip_* modules in the local timecycle.
        let rain: u32 = match self.weather.as_str() {
            "drizzle" | "thunderstorm" => 3,
            "shower" | "rain" | "hurricane" => 5,
            _ => 0,
        };
        // Bit 31 is independent of bits 27..29 (screen-space precipitation).
        let ground_fog = u32::from(self.weather == "ground_fog") << 31;
        [
            rgba(self.dir.map(|x| 0.5 * x + 0.5), 0.0)
                | ground_fog
                | ((1 + u32::from(tone_map) + 4 * u32::from(!composition) + (rain << 3)) << 24),
            rgba(self.dir_col, self.cloud_cover),
            rgba(
                self.sky_col,
                self.ambient
                    .max(0.22 * (1.0 - smoothstep(-0.12, 0.16, self.dir[1])))
                    / 5.0,
            ),
            self.dir_strength.to_bits(),
            self.exposure_ev.to_bits(),
        ]
    }
    pub fn title(&self, tone_map: bool, composition: bool) -> String {
        format!(
            "PlusD · Costa · {} {:02}:00 · F7 clima · F8 hora · F9 tonos {} · F10 efectos {}",
            self.weather,
            self.hour,
            if tone_map { "activos" } else { "lineales" },
            if composition { "activos" } else { "base" }
        )
    }
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[test]
fn ground_fog_does_not_request_screen_rain_or_change_the_sun() {
    let mut sky = Daylight {
        weather: "clear".into(),
        hour: 20,
        dir: [0., 1., 0.],
        dir_col: [1.; 3],
        sky_col: [0.4; 3],
        dir_strength: 1.,
        ambient: 0.5,
        cloud_cover: 0.9,
        exposure_ev: 0.,
    };
    let clear = sky.packed(true, true)[0];
    sky.weather = "ground_fog".into();
    let mist = sky.packed(true, true)[0];
    assert_eq!(mist ^ clear, 1 << 31);
    assert_eq!((mist >> 27) & 7, 0);
    sky.weather = "rain".into();
    assert_eq!(sky.packed(true, true)[0] >> 27, 5);
}
