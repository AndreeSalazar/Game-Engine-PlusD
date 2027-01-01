//! RVS: conservative spatial reconstruction and LV quality admission.
//! No API/driver dependencies. A rejected pixel must be drawn natively.
#![no_std]

pub mod output_spatial;
pub mod pixel_scales;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Native,
    Medium,
    Far,
}

#[derive(Clone, Copy, Debug)]
pub struct Quality {
    pub near: f32,
    pub far: f32,
    pub margin: f32,
    pub error_limit_px: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub distance: f32,
    pub error_px: f32,
    pub priority: bool,
    pub edge: bool,
    pub dynamic: bool,
    pub disocclusion: bool,
    pub valid_guides: bool,
    pub epoch: u64,
    pub guide_epoch: u64,
    pub lod_qualified: bool,
    pub vrs_qualified: bool,
    pub rvs_qualified: bool,
    pub previous: Tier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub tier: Tier,
    pub lod: bool,
    pub vrs: bool,
    pub rvs: bool,
}

pub const NATIVE: Decision = Decision {
    tier: Tier::Native,
    lod: false,
    vrs: false,
    rvs: false,
};

/// Explicit signal boundary. Spatial RVS is not a general denoiser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    DirectOpaque,
    StochasticRadiance,
    Specular,
    Transparent,
    Volumetric,
    Ui,
    Unknown,
}

/// Until qualified independently, only direct opaque color may enter RVS.
/// Other passes retain their native or dedicated reconstruction route.
pub fn choose_for_signal(signal: Signal, region: Region, q: Quality) -> Decision {
    if signal != Signal::DirectOpaque {
        return NATIVE;
    }
    choose(region, q)
}

/// Measured whole-route admission, not a shading-count estimate.
/// The caller must separately certify visual/temporal stability and current workload.
#[derive(Clone, Copy, Debug)]
pub struct CostEvidence {
    pub samples: u32,
    pub workload_matches: bool,
    pub quality_certified: bool,
    pub generation: u64,
    pub native_median_ms: f32,
    pub native_p95_ms: f32,
    pub candidate_median_ms: f32,
    pub candidate_p95_ms: f32,
    pub max_error: f32,
    pub error_budget: f32,
}
impl CostEvidence {
    pub fn qualifies(self, generation: u64) -> bool {
        let times = [
            self.native_median_ms,
            self.native_p95_ms,
            self.candidate_median_ms,
            self.candidate_p95_ms,
        ];
        self.samples >= 20
            && self.workload_matches
            && self.quality_certified
            && generation != 0
            && self.generation == generation
            && times.iter().all(|v| v.is_finite() && *v > 0.)
            && self.native_p95_ms >= self.native_median_ms
            && self.candidate_p95_ms >= self.candidate_median_ms
            && self.max_error.is_finite()
            && self.error_budget.is_finite()
            && self.max_error >= 0.
            && self.max_error <= self.error_budget
            && self.candidate_median_ms <= 0.97 * self.native_median_ms
            && self.candidate_p95_ms <= 0.97 * self.native_p95_ms
    }
}
/// Demote only RVS on inadequate measured evidence; qualified LOD/VRS survive.
pub fn choose_measured(
    signal: Signal,
    mut region: Region,
    q: Quality,
    evidence: Option<CostEvidence>,
) -> Decision {
    region.rvs_qualified &= evidence.is_some_and(|e| e.qualifies(region.epoch));
    choose_for_signal(signal, region, q)
}

/// Admission for direct opaque/background color only. Other passes stay native.
pub fn choose(region: Region, q: Quality) -> Decision {
    if [
        q.near,
        q.far,
        q.margin,
        q.error_limit_px,
        region.distance,
        region.error_px,
    ]
    .iter()
    .any(|v| !v.is_finite() || *v < 0.0)
        || q.near <= 0.0
        || q.far <= q.near
        || q.margin >= q.near.min((q.far - q.near) * 0.5)
        || region.priority
        || region.edge
        || region.dynamic
        || region.disocclusion
        || !region.valid_guides
        || region.epoch == 0
        || region.epoch != region.guide_epoch
        || region.error_px > q.error_limit_px
        || region.distance < q.near
        || (region.previous == Tier::Native && region.distance < q.near + q.margin)
    {
        return NATIVE;
    }
    if region.distance >= q.far
        && (region.previous == Tier::Far || region.distance >= q.far + q.margin)
        && region.lod_qualified
        && region.rvs_qualified
    {
        return Decision {
            tier: Tier::Far,
            lod: true,
            vrs: false,
            rvs: true,
        };
    }
    if region.lod_qualified || region.vrs_qualified {
        return Decision {
            tier: Tier::Medium,
            lod: region.lod_qualified,
            vrs: region.vrs_qualified,
            rvs: false,
        };
    }
    NATIVE
}

#[derive(Clone, Copy, Debug)]
pub struct Guide {
    /// Stable identity of receiver AND material. Zero means missing/sky.
    pub surface: u32,
    /// Positive linear depth in consistent world units.
    pub depth: f32,
    pub normal: [f32; 3],
    pub protected: bool,
}
impl Guide {
    fn valid(self) -> bool {
        let norm = self.normal.iter().map(|v| v * v).sum::<f32>();
        !self.protected
            && self.surface != 0
            && self.depth.is_finite()
            && self.depth > 0.0
            && (0.98..=1.02).contains(&norm)
    }
    fn compatible(self, other: Self) -> bool {
        self.valid()
            && other.valid()
            && self.surface == other.surface
            && (self.depth - other.depth).abs() <= 0.01_f32.max(0.005 * self.depth.min(other.depth))
            && self
                .normal
                .iter()
                .zip(other.normal)
                .map(|(a, b)| a * b)
                .sum::<f32>()
                >= 0.98
    }
}

pub type Color = [f32; 3];

/// A sparse, current-frame opaque color layer. Sample (i,j) is full pixel
/// (2*i,2*j), not an average spanning possibly different surfaces.
/// The consumer must render any None at full rate; never display it as black.
pub struct Reconstruction<'a> {
    width: usize,
    height: usize,
    guide: &'a [Guide],
    color: &'a [Color],
    fresh: bool,
}

impl<'a> Reconstruction<'a> {
    pub fn new(
        width: usize,
        height: usize,
        guide: &'a [Guide],
        color: &'a [Color],
        epoch: u64,
        source_epoch: u64,
    ) -> Option<Self> {
        let n = width.checked_mul(height)?;
        if width == 0
            || height == 0
            || n > 16_777_216
            || n != guide.len()
            || width.div_ceil(2).checked_mul(height.div_ceil(2))? != color.len()
        {
            return None;
        }
        Some(Self {
            width,
            height,
            guide,
            color,
            fresh: epoch != 0 && epoch == source_epoch,
        })
    }

    /// Bilinear reconstruction only when every contributing anchor is
    /// compatible with the full-resolution guide. No cross-edge blending.
    pub fn pixel(&self, x: usize, y: usize) -> Option<Color> {
        if !self.fresh || x >= self.width || y >= self.height {
            return None;
        }
        let g = self.guide[y * self.width + x];
        if !g.valid() {
            return None;
        }
        let sw = self.width.div_ceil(2);
        let sh = self.height.div_ceil(2);
        let x0 = x / 2;
        let y0 = y / 2;
        let x1 = (x0 + 1).min(sw - 1);
        let y1 = (y0 + 1).min(sh - 1);
        // The last odd pixel has no right/bottom anchor. Do not extrapolate.
        if (x % 2 == 1 && x0 == x1) || (y % 2 == 1 && y0 == y1) {
            return None;
        }
        let fx = (x % 2) as f32 * 0.5;
        let fy = (y % 2) as f32 * 0.5;
        let mut result = [0.0; 3];
        for (ax, ay, w) in [
            (x0, y0, (1.0 - fx) * (1.0 - fy)),
            (x1, y0, fx * (1.0 - fy)),
            (x0, y1, (1.0 - fx) * fy),
            (x1, y1, fx * fy),
        ] {
            if w == 0.0 {
                continue;
            }
            let a = self.guide[(2 * ay) * self.width + 2 * ax];
            let c = self.color[ay * sw + ax];
            if !g.compatible(a) || c.iter().any(|v| !v.is_finite() || *v < 0.0) {
                return None;
            }
            for i in 0..3 {
                result[i] += w * c[i];
            }
        }
        result.iter().all(|v| v.is_finite()).then_some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const G: Guide = Guide {
        surface: 1,
        depth: 3.0,
        normal: [0., 0., 1.],
        protected: false,
    };
    const Q: Quality = Quality {
        near: 20.,
        far: 100.,
        margin: 5.,
        error_limit_px: 0.5,
    };
    const R: Region = Region {
        distance: 120.,
        error_px: 0.3,
        priority: false,
        edge: false,
        dynamic: false,
        disocclusion: false,
        valid_guides: true,
        epoch: 2,
        guide_epoch: 2,
        lod_qualified: true,
        vrs_qualified: true,
        rvs_qualified: true,
        previous: Tier::Medium,
    };
    #[test]
    fn signal_contract_rejects_unqualified_passes() {
        for signal in [
            Signal::StochasticRadiance,
            Signal::Specular,
            Signal::Transparent,
            Signal::Volumetric,
            Signal::Ui,
            Signal::Unknown,
        ] {
            assert_eq!(choose_for_signal(signal, R, Q), NATIVE);
        }
        assert_eq!(choose_for_signal(Signal::DirectOpaque, R, Q), choose(R, Q));
    }
    #[test]
    fn measured_route_rejects_regression_stale_and_unqualified() {
        let mut ev = CostEvidence {
            samples: 20,
            workload_matches: true,
            quality_certified: true,
            generation: 2,
            native_median_ms: 0.089568,
            native_p95_ms: 0.090080,
            candidate_median_ms: 0.096032,
            candidate_p95_ms: 0.096768,
            max_error: 0.00000495,
            error_budget: 0.00003767,
        };
        assert!(!ev.qualifies(2));
        assert!(!choose_measured(Signal::DirectOpaque, R, Q, Some(ev)).rvs);
        ev.candidate_median_ms = 0.08;
        ev.candidate_p95_ms = 0.082;
        assert!(ev.qualifies(2));
        assert!(choose_measured(Signal::DirectOpaque, R, Q, Some(ev)).rvs);
        assert!(!ev.qualifies(3));
        assert!(!choose_measured(Signal::DirectOpaque, R, Q, None).rvs);
        ev.quality_certified = false;
        assert!(!ev.qualifies(2));
        ev.quality_certified = true;
        ev.max_error = f32::NAN;
        assert!(!ev.qualifies(2));
    }
    #[test]
    fn far() {
        let d = choose(R, Q);
        assert_eq!(d.tier, Tier::Far);
        assert!(d.rvs && !d.vrs);
    }
    #[test]
    fn near_and_priority() {
        for r in [
            Region { distance: 19., ..R },
            Region {
                priority: true,
                ..R
            },
            Region { edge: true, ..R },
            Region {
                error_px: 0.51,
                ..R
            },
        ] {
            assert_eq!(choose(r, Q), NATIVE);
        }
    }
    #[test]
    fn revoked() {
        for r in [
            Region {
                guide_epoch: 1,
                ..R
            },
            Region { dynamic: true, ..R },
            Region {
                disocclusion: true,
                ..R
            },
            Region {
                valid_guides: false,
                ..R
            },
        ] {
            assert_eq!(choose(r, Q), NATIVE);
        }
    }
    #[test]
    fn thresholds() {
        assert_eq!(
            choose(
                Region {
                    distance: 24.,
                    previous: Tier::Native,
                    ..R
                },
                Q
            ),
            NATIVE
        );
        assert_eq!(
            choose(
                Region {
                    distance: 102.,
                    ..R
                },
                Q
            )
            .tier,
            Tier::Medium
        );
        assert_eq!(
            choose(
                Region {
                    distance: 102.,
                    previous: Tier::Far,
                    ..R
                },
                Q
            )
            .tier,
            Tier::Far
        );
        assert_eq!(
            choose(
                Region {
                    distance: 99.,
                    previous: Tier::Far,
                    ..R
                },
                Q
            )
            .tier,
            Tier::Medium
        );
    }
    #[test]
    fn lack_of_evidence() {
        assert_eq!(
            choose(
                Region {
                    lod_qualified: false,
                    vrs_qualified: false,
                    ..R
                },
                Q
            ),
            NATIVE
        );
        assert_eq!(
            choose(
                Region {
                    rvs_qualified: false,
                    ..R
                },
                Q
            )
            .tier,
            Tier::Medium
        );
    }
    #[test]
    fn invalid_threshold() {
        assert_eq!(
            choose(
                Region {
                    distance: f32::NAN,
                    ..R
                },
                Q
            ),
            NATIVE
        );
        assert_eq!(choose(R, Quality { margin: 50., ..Q }), NATIVE);
    }
    #[test]
    fn gradient() {
        let colors = [[0.; 3], [2.; 3], [4.; 3], [6.; 3]];
        let guides = [G; 9];
        let f = Reconstruction::new(3, 3, &guides, &colors, 1, 1).unwrap();
        assert_eq!(f.pixel(1, 1), Some([3.; 3]));
        assert_eq!(f.pixel(2, 2), Some([6.; 3]));
    }
    #[test]
    fn incompatible_anchor() {
        let mut guides = [G; 9];
        guides[2].surface = 2;
        let colors = [[1.; 3]; 4];
        let f = Reconstruction::new(3, 3, &guides, &colors, 1, 1).unwrap();
        assert_eq!(f.pixel(1, 0), None);
        assert_eq!(f.pixel(0, 0), Some([1.; 3]));
    }
    #[test]
    fn protected() {
        let mut guides = [G; 9];
        guides[4].protected = true;
        let colors = [[1.; 3]; 4];
        let f = Reconstruction::new(3, 3, &guides, &colors, 1, 1).unwrap();
        assert_eq!(f.pixel(1, 1), None);
    }
    #[test]
    fn depth_and_normal() {
        for other in [
            Guide { depth: 4., ..G },
            Guide {
                normal: [1., 0., 0.],
                ..G
            },
        ] {
            let mut guides = [G; 9];
            guides[2] = other;
            let colors = [[1.; 3]; 4];
            let f = Reconstruction::new(3, 3, &guides, &colors, 1, 1).unwrap();
            assert_eq!(f.pixel(1, 0), None);
        }
    }
    #[test]
    fn even_last_pixel() {
        let guides = [G; 4];
        let colors = [[1.; 3]];
        let f = Reconstruction::new(2, 2, &guides, &colors, 1, 1).unwrap();
        assert_eq!(f.pixel(0, 0), Some([1.; 3]));
        assert_eq!(f.pixel(1, 1), None);
    }
    #[test]
    fn stale() {
        let guides = [G; 9];
        let colors = [[1.; 3]; 4];
        let f = Reconstruction::new(3, 3, &guides, &colors, 2, 1).unwrap();
        assert_eq!(f.pixel(0, 0), None);
    }
    #[test]
    fn invalid_input() {
        assert!(Reconstruction::new(usize::MAX, 2, &[], &[], 1, 1).is_none());
        assert!(Reconstruction::new(3, 3, &[G; 8], &[[1.; 3]; 4], 1, 1).is_none());
    }
    #[test]
    fn bad_color() {
        let guides = [G; 9];
        let colors = [[f32::NAN; 3]; 4];
        let f = Reconstruction::new(3, 3, &guides, &colors, 1, 1).unwrap();
        assert_eq!(f.pixel(0, 0), None);
    }
}
