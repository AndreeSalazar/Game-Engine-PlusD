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
