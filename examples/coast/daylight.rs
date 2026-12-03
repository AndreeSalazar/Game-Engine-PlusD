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
    pub fn packed(&self) -> [u32; 5] {
        let rgba = |rgb: [f32; 3], alpha: f32| {
            u32::from_le_bytes(
                [rgb[0], rgb[1], rgb[2], alpha].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
            )
        };
        [
            rgba(self.dir.map(|x| 0.5 * x + 0.5), 1.0),
            rgba(self.dir_col, self.cloud_cover),
            rgba(self.sky_col, self.ambient / 5.0),
            self.dir_strength.to_bits(),
            self.exposure_ev.to_bits(),
        ]
    }
    pub fn title(&self) -> String {
        format!(
            "PlusD · Costa · {} {:02}:00 · F7 clima · F8 hora",
            self.weather, self.hour
        )
    }
}
