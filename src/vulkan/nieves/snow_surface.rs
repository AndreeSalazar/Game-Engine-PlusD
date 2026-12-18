//! Response of a boot at its point of contact. The material is recorded with the print.
use plusd_game::WinterSample;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Auto,
    Powder,
    Crust,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Surface {
    pub(super) mode: Mode,
    pub(super) weather: Option<WinterSample>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Foley {
    Powder,
    Packed,
    Crust,
}

impl Surface {
    pub(super) fn hardness(self, packed: f32, [x, z]: [f32; 2]) -> f32 {
        match self.mode {
            Mode::Powder => 0.05,
            Mode::Crust => 0.97,
            Mode::Auto => {
                // Gentle world-space differences; repeated steps and equivalent weather agree.
                let exposure =
                    0.5 + 0.5 * (x * 0.121 + z * 0.213).sin() * (x * 0.047 - z * 0.137).cos();
                let (fresh, wet) = self.weather.map_or((0.0, 0.0), |s| {
                    (
                        (s.fresh_snow_mm / 13.0).clamp(0.0, 1.0),
                        s.wetness.clamp(0.0, 1.0),
                    )
                });
                (0.16 + packed * 0.57 + exposure * 0.24 + wet * 0.11 - fresh * 0.59).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Landing {
    pub(super) hardness: f32,
    pub(super) pressure: f32,
    pub(super) sink: f32,
    pub(super) cover: Option<[f32; 3]>,
}
impl Surface {
    pub(super) fn land(
        self,
        packed: f32,
        p: [f32; 2],
        pressure: f32,
        lee: Option<f32>,
        local_cover: Option<[f32; 3]>,
    ) -> Landing {
        let loose = lee.map_or(0.0, |h| ((h - 0.018) / 0.17).clamp(0.0, 1.0));
        let mut hardness = self.hardness(packed, p);
        if self.mode == Mode::Auto {
            // The same wall bank that raises the support holds loose powder.
            // A visibly thick lee deposit can overlie the old packed path.
            hardness = hardness * (1.0 - 0.78 * loose) + 0.10 * loose;
        }
        let cover = lee.map(|h| [packed, 1.0, h]).or(local_cover);
        let depth = 0.085 * pressure.clamp(0.72, 1.18) * (1.0 - 0.74 * hardness);
        let grip = cover.map_or(0.46, |[_, edge, h]| edge * (h / 0.115).clamp(0.12, 1.0));
        Landing {
            hardness,
            pressure,
            sink: depth * (1.0 - 0.29 * packed) * grip,
            cover,
        }
    }
}

pub(super) fn foley(hardness: f32) -> Foley {
    if hardness < 0.43 {
        Foley::Powder
    } else if hardness < 0.79 {
        Foley::Packed
    } else {
        Foley::Crust
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_footfall_is_softer_where_the_snow_has_depth() {
        let surface = Surface::default();
        let hard = surface.land(0.91, [3.0, 4.0], 0.97, None, None);
        let lee = surface.land(0.91, [3.0, 4.0], 0.97, Some(0.26), None);
        assert!(lee.sink > hard.sink * 2.0);
        assert_eq!(foley(lee.hardness), Foley::Powder);
        assert_ne!(foley(hard.hardness), Foley::Powder);
        assert_eq!(lee.cover, Some([0.91, 1.0, 0.26]));
    }
    #[test]
    fn snowfall_softens_a_packed_path_and_controls_stay_fixed() {
        let p = [-0.08, 21.0];
        let dry = Surface::default().hardness(1.0, p);
        let fresh = Surface {
            mode: Mode::Auto,
            weather: Some(WinterSample {
                snowfall: 0.73,
                fresh_snow_mm: 14.0,
                deposition_mm: 14.0,
                wetness: 0.0,
                seconds: 25.0,
                wind_mps: 4.5,
                wind_travel_m: 70.0,
                cloud_cover: 0.61,
                high_cloud_travel_m: 180.0,
            }),
        }
        .hardness(1.0, p);
        assert!(dry - fresh > 0.45);
        assert_eq!(foley(fresh), Foley::Powder);
        assert_eq!(
            foley(
                Surface {
                    mode: Mode::Crust,
                    weather: None
                }
                .hardness(0.0, p)
            ),
            Foley::Crust
        );
        assert_eq!(
            foley(
                Surface {
                    mode: Mode::Powder,
                    weather: None
                }
                .hardness(1.0, p)
            ),
            Foley::Powder
        );
    }
}
