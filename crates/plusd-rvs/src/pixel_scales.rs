//! Escalas-Píxeles. Admission for *regional* reductions, not global
//! display modes. The native reference is mandatory; a low-error example
//! from another generation is not evidence about the current tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scale {
    Native,
    P900,
    P720,
    P480,
    P240,
}
impl Scale {
    pub const fn display_relative(self) -> (u8, u8) {
        match self {
            Self::Native => (1, 1),
            Self::P900 => (5, 6),
            Self::P720 => (2, 3),
            Self::P480 => (4, 9),
            Self::P240 => (2, 9),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub generation: u64,
    pub reference_generation: u64,
    pub protected: bool,
    pub transparent_or_emissive: bool,
    pub silhouette_or_depth_edge: bool,
    pub disocclusion: bool,
    pub footprint_px: f32,
    pub motion_px: f32,
    pub color_span: f32,
    pub guide_error_px: f32,
    pub native_error_rgb8: f32,
    pub stable_frames: u16,
}
/// Conservative starting thresholds, not a calibrated production standard.
/// A diagnostic must supply actual native error for the proposed tier.
/// Sharp features with a large screen footprint remain native regardless
/// of world distance. Restrict 480/240 to stable, low-contrast tiny details.
pub fn admit(r: Region, requested: Scale, previous: Scale) -> Scale {
    if r.generation == 0
        || r.generation != r.reference_generation
        || r.protected
        || r.transparent_or_emissive
        || r.silhouette_or_depth_edge
        || r.disocclusion
        || ![
            r.footprint_px,
            r.motion_px,
            r.color_span,
            r.guide_error_px,
            r.native_error_rgb8,
        ]
        .iter()
        .all(|x| x.is_finite() && *x >= 0.)
        || r.color_span > 1.
        || r.motion_px > 2.
        || r.guide_error_px > 0.75
        || r.native_error_rgb8 > 2.
    {
        return Scale::Native;
    }
    let permitted = if r.footprint_px <= 8.
        && r.motion_px <= 0.1
        && r.color_span <= 0.025
        && r.guide_error_px <= 0.15
        && r.native_error_rgb8 <= 0.5
    {
        Scale::P240
    } else if r.footprint_px <= 24.
        && r.motion_px <= 0.25
        && r.color_span <= 0.06
        && r.guide_error_px <= 0.25
        && r.native_error_rgb8 <= 1.
    {
        Scale::P480
    } else if r.footprint_px <= 64.
        && r.motion_px <= 0.75
        && r.color_span <= 0.18
        && r.guide_error_px <= 0.5
        && r.native_error_rgb8 <= 1.5
    {
        Scale::P720
    } else if r.footprint_px <= 128. && r.color_span <= 0.35 {
        Scale::P900
    } else {
        Scale::Native
    };
    let allowed = permitted.min(requested);
    // Upgrade immediately. Downgrade only after consecutive stable evidence.
    if allowed > previous && r.stable_frames < 8 {
        previous
    } else {
        allowed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const REGION: Region = Region {
        generation: 7,
        reference_generation: 7,
        protected: false,
        transparent_or_emissive: false,
        silhouette_or_depth_edge: false,
        disocclusion: false,
        footprint_px: 4.,
        motion_px: 0.,
        color_span: 0.01,
        guide_error_px: 0.05,
        native_error_rgb8: 0.25,
        stable_frames: 8,
    };
    #[test]
    fn lowest_scale_only_in_tiny_stable_tiles() {
        assert_eq!(admit(REGION, Scale::P240, Scale::Native), Scale::P240);
        assert_eq!(
            admit(
                Region {
                    stable_frames: 7,
                    ..REGION
                },
                Scale::P240,
                Scale::Native
            ),
            Scale::Native
        );
        assert_eq!(
            admit(
                Region {
                    footprint_px: 60.,
                    ..REGION
                },
                Scale::P240,
                Scale::P240
            ),
            Scale::P720
        );
        assert_eq!(
            admit(
                Region {
                    footprint_px: 500.,
                    ..REGION
                },
                Scale::P240,
                Scale::P240
            ),
            Scale::Native
        );
    }
    #[test]
    fn native_recovery_overrides_hysteresis() {
        for r in [
            Region {
                protected: true,
                ..REGION
            },
            Region {
                transparent_or_emissive: true,
                ..REGION
            },
            Region {
                silhouette_or_depth_edge: true,
                ..REGION
            },
            Region {
                disocclusion: true,
                ..REGION
            },
            Region {
                reference_generation: 6,
                ..REGION
            },
            Region {
                motion_px: 5.,
                ..REGION
            },
            Region {
                native_error_rgb8: 3.,
                ..REGION
            },
            Region {
                guide_error_px: f32::NAN,
                ..REGION
            },
        ] {
            assert_eq!(admit(r, Scale::P240, Scale::P240), Scale::Native);
        }
    }
}
