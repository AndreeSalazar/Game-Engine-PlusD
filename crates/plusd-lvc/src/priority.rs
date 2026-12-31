//! Shared LVC admission. Frustum conservative AABB, projected error, budget.
use crate::{Chain, Policy, Tier, View};
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub basis: [[f64; 3]; 4],
    pub focal: f64,
    pub width: u32,
    pub height: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Projection {
    pub view: View,
    pub visible: bool,
    pub footprint: f64,
}
/// Camera-centred pixel rectangle clipped to the actual viewport.
struct ScreenRect {
    lo: [f64; 2],
    hi: [f64; 2],
}
impl ScreenRect {
    fn empty() -> Self {
        Self {
            lo: [f64::INFINITY; 2],
            hi: [f64::NEG_INFINITY; 2],
        }
    }
    fn empty_rect(&self) -> bool {
        self.lo[0] > self.hi[0]
    }
    fn include(&mut self, point: [f64; 3], scale: f64) {
        for (axis, coordinate) in point.into_iter().take(2).enumerate() {
            let px = coordinate / point[2] * scale;
            self.lo[axis] = self.lo[axis].min(px);
            self.hi[axis] = self.hi[axis].max(px);
        }
    }
    fn visible_area(&self, width: u32, height: u32) -> Option<f64> {
        let half = [f64::from(width) * 0.5, f64::from(height) * 0.5];
        let size: [f64; 2] = std::array::from_fn(|axis| {
            self.hi[axis].min(half[axis]) - self.lo[axis].max(-half[axis])
        });
        // Treat a boundary-touching box as visible conservatively.
        if self.empty_rect() || size.iter().any(|v| !v.is_finite() || *v < 0.) {
            return None;
        }
        Some(size[0].max(1.) * size[1].max(1.))
    }
}
impl Camera {
    /// The reflected observer uses the same mirrored basis as Vulkan Planar.
    /// This is a conservative demand hint, not proof that water is visible.
    pub fn reflected(mut self, level: f64) -> Option<Self> {
        if !level.is_finite() {
            return None;
        }
        self.basis[0][1] = 2. * level - self.basis[0][1];
        for axis in &mut self.basis[1..] {
            axis[1] = -axis[1];
        }
        Some(self)
    }

    /// Choose the most demanding projected error and footprint of either view.
    /// Only objects above the plane can contribute to the reflected pass.
    pub fn project_with_reflection(
        self,
        bounds: [[f32; 3]; 2],
        level: Option<f64>,
    ) -> Option<Projection> {
        let direct = self.project(bounds)?;
        let Some(mirror) = level
            .filter(|l| f64::from(bounds[1][1]) > *l)
            .and_then(|l| self.reflected(l))
            .and_then(|c| c.project(bounds))
            .filter(|p| p.visible)
        else {
            return Some(direct);
        };
        if !direct.visible {
            return Some(mirror);
        }
        Some(Projection {
            view: if direct.view.near_depth_m <= mirror.view.near_depth_m {
                direct.view
            } else {
                mirror.view
            },
            visible: true,
            footprint: direct.footprint.max(mirror.footprint),
        })
    }

    pub fn project(self, bounds: [[f32; 3]; 2]) -> Option<Projection> {
        if self.width == 0
            || self.height == 0
            || !self.focal.is_finite()
            || self.focal <= 0.
            || self.basis.iter().flatten().any(|x| !x.is_finite())
            || (0..3).any(|i| {
                !bounds[0][i].is_finite()
                    || !bounds[1][i].is_finite()
                    || bounds[0][i] > bounds[1][i]
            })
        {
            return None;
        }
        // Clip the transformed box against the eye plane before perspective
        // division. The resulting screen rectangle is a conservative coverage
        // bound, not a count of actually shaded pixels or a visibility query.
        let corners: [[f64; 3]; 8] = std::array::from_fn(|i| {
            let d: [f64; 3] =
                std::array::from_fn(|a| f64::from(bounds[(i >> a) & 1][a]) - self.basis[0][a]);
            std::array::from_fn(|a| (0..3).map(|j| d[j] * self.basis[a + 1][j]).sum())
        });
        if corners.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let near_depth = corners.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let mut rect = ScreenRect::empty();
        const EYE_PLANE: f64 = 0.01;
        let scale = f64::from(self.height) * self.focal * 0.5;
        for (i, &a) in corners.iter().enumerate() {
            if a[2] >= EYE_PLANE {
                rect.include(a, scale);
            }
            // Every AABB edge exactly once; intersections at positive depth
            // avoid both negative-depth projection and division by zero.
            for axis in 0..3 {
                if i & (1 << axis) != 0 {
                    continue;
                }
                let b = corners[i | (1 << axis)];
                if (a[2] < EYE_PLANE) != (b[2] < EYE_PLANE) {
                    let t = (EYE_PLANE - a[2]) / (b[2] - a[2]);
                    let point = [
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        EYE_PLANE,
                    ];
                    rect.include(point, scale);
                }
            }
        }
        // Extremely close geometry within the 1 cm guard must not demote.
        // Preserve the conservative prior behaviour when no corner reaches
        // the numerical clip but the box crosses the positive eye plane.
        let tiny_depth =
            rect.empty_rect() && corners.iter().any(|p| p[2] > 0.) && near_depth <= EYE_PLANE && {
                let aspect = f64::from(self.width) / f64::from(self.height);
                let horizontal = aspect / self.focal;
                let vertical = 1. / self.focal;
                [
                    (0, -1., horizontal),
                    (0, 1., horizontal),
                    (1, -1., vertical),
                    (1, 1., vertical),
                ]
                .into_iter()
                .all(|(axis, sign, slope)| corners.iter().any(|p| sign * p[axis] <= slope * p[2]))
            };
        let coverage = if tiny_depth {
            Some(f64::from(self.width) * f64::from(self.height))
        } else {
            rect.visible_area(self.width, self.height)
        };
        let visible = coverage.is_some();
        let view = View {
            near_depth_m: if visible { near_depth } else { 1e9 },
            height_px: self.height,
            vertical_fov_rad: 2. * (1. / self.focal).atan(),
        };
        view.pixels_per_metre().ok()?;
        let footprint = coverage.unwrap_or(0.);
        Some(Projection {
            view,
            visible,
            footprint,
        })
    }
}
#[test]
fn mirrored_projection_preserves_an_offscreen_reflection() {
    let (s, c) = 30_f64.to_radians().sin_cos();
    let camera = Camera {
        basis: [[-12., 1.5, -5.], [1., 0., 0.], [0., c, -s], [0., -s, -c]],
        focal: 3.,
        width: 1280,
        height: 720,
    };
    let bounds = [[-14.925, 0., -29.925], [-9.075, 16.515, -24.075]];
    assert!(!camera.project(bounds).unwrap().visible);
    let mirrored = camera.project_with_reflection(bounds, Some(0.018)).unwrap();
    assert!(mirrored.visible && mirrored.footprint > 100.);
    assert!(
        !camera
            .project_with_reflection(bounds, None)
            .unwrap()
            .visible
    );
    assert!(
        !camera
            .project_with_reflection(bounds, Some(100.))
            .unwrap()
            .visible
    );
}

#[derive(Clone, Copy, Debug)]
pub struct Demand {
    pub id: usize,
    pub active: Tier,
    pub desired: Tier,
    pub class: u8,
    pub gains: [f64; 3],
    pub bytes: [u64; 3],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: usize,
    pub tier: Tier,
    pub requested: Tier,
    pub overlap: u64,
}
impl Demand {
    pub fn make(
        id: usize,
        chain: Chain,
        policy: Policy,
        active: Tier,
        actual: Projection,
        predicted: Option<Projection>,
    ) -> Option<Self> {
        let desired = policy
            .desired(chain, active, actual.view, predicted.map(|p| p.view))
            .ok()?;
        let prediction = predicted.filter(|p| p.visible);
        let desired = if !actual.visible && prediction.is_none() {
            Tier::Low
        } else {
            desired
        };
        let class = if desired > active {
            if actual.visible {
                0
            } else if prediction.is_some() {
                1
            } else {
                3
            }
        } else if !actual.visible {
            2
        } else {
            3
        };
        // Actual visibility always determines the admission class. Forecast
        // can increase gain within that class, but discount its uncertainty.
        // A visible giant about to enter the centre must not be ranked by its
        // present sliver alone; an invisible forecast never outranks visible.
        let score = |projection: Projection| -> Option<f64> {
            let p = projection.view.pixels_per_metre().ok()?.min(1e9);
            Some(p * projection.footprint.sqrt())
        };
        let actual_score = if actual.visible { score(actual)? } else { 0. };
        let forecast_score = match prediction {
            Some(f) => score(f)? * 0.5,
            None => 0.,
        };
        let gain_scale = actual_score.max(forecast_score);
        let error = chain.variant(active).error_m;
        let gains =
            Tier::ALL.map(|t| ((error - chain.variant(t).error_m).max(0.) * gain_scale).min(1e15));
        Some(Self {
            id,
            active,
            desired,
            class,
            gains,
            bytes: Tier::ALL.map(|t| chain.variant(t).bytes),
        })
    }
}
/// Artistic preference, bounded so it cannot replace visibility or budgets.
/// Age favours waiting visible requests within their existing priority class.
pub fn authored_weight(d: &mut Demand, importance: f64, wait_seconds: f64) -> bool {
    if !(0.5..=2.).contains(&importance) || !wait_seconds.is_finite() || wait_seconds < 0. {
        return false;
    }
    if d.desired > d.active && d.class <= 1 {
        let weight = importance * (1. + 0.5 * (wait_seconds / 2.).min(1.));
        d.gains = d.gains.map(|x| x * weight);
    }
    true
}
/// Optional silhouette/shadow retention only for an already resident medium
/// or high off-screen object. Never requests a hidden promotion from low.
pub fn retain_medium(d: &mut Demand, enabled: bool) {
    if enabled && d.class == 2 && d.active >= Tier::Medium && d.desired == Tier::Low {
        d.desired = Tier::Medium.min(d.active);
    }
}

/// A spatial threshold alone oscillates when camera/light relevance flickers.
/// Delay optional demotions until a stable interval; promotions remain immediate.
pub fn defer_demotion(d: &mut Demand, seconds: f64) {
    if d.desired < d.active && (!seconds.is_finite() || seconds < 0.35) {
        d.desired = d.active;
    }
}

/// One globally serialized transition. Admit overlap, and retain enough
/// margin after promotion for the largest low representation to demote.
pub fn choose(
    demands: &[Demand],
    active_bytes: u64,
    cap: u64,
    demotion_reserve: u64,
) -> Option<Choice> {
    let mut best: Option<(Choice, u8, f64)> = None;
    for d in demands {
        if d.active == d.desired {
            continue;
        }
        let promote = d.desired > d.active;
        let tiers = if promote {
            [d.desired, Tier::Medium]
        } else {
            [d.desired, d.desired]
        };
        for t in tiers {
            if t == d.active || (promote && (t <= d.active || t > d.desired)) {
                continue;
            }
            let b = d.bytes[t as usize];
            let old = d.bytes[d.active as usize];
            let Some(overlap) = active_bytes.checked_add(b) else {
                continue;
            };
            if overlap > cap {
                continue;
            }
            if promote
                && active_bytes
                    .checked_sub(old)
                    .and_then(|s| s.checked_add(b))
                    .and_then(|s| s.checked_add(demotion_reserve))
                    .is_none_or(|s| s > cap)
            {
                continue;
            }
            let score = if promote {
                d.gains[t as usize]
            } else {
                old.saturating_sub(b) as f64
            };
            let candidate = Choice {
                id: d.id,
                tier: t,
                requested: d.desired,
                overlap,
            };
            if best.as_ref().is_none_or(|(prev, cls, g)| {
                d.class < *cls
                    || (d.class == *cls && (score > *g || (score == *g && d.id < prev.id)))
            }) {
                best = Some((candidate, d.class, score));
            }
            break;
        }
    }
    best.map(|x| x.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Variant;
    fn chain(scale: f64) -> Chain {
        Chain::new([
            Variant {
                key: 1,
                error_m: scale,
                bytes: 10,
            },
            Variant {
                key: 2,
                error_m: scale * 0.1,
                bytes: 30,
            },
            Variant {
                key: 3,
                error_m: 0.,
                bytes: 100,
            },
        ])
        .unwrap()
    }
    fn cam() -> Camera {
        Camera {
            basis: [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            focal: 1.,
            width: 1280,
            height: 720,
        }
    }
    #[test]
    fn dominant_far_beats_small_near() {
        let p = Policy::new(2., 1., 0.2).unwrap();
        let small = Demand::make(
            0,
            chain(0.08),
            p,
            Tier::Low,
            cam().project([[-3., -1., -13.], [-1., 1., -11.]]).unwrap(),
            None,
        )
        .unwrap();
        let giant = Demand::make(
            1,
            chain(1.2),
            p,
            Tier::Low,
            cam()
                .project([[-5., -15., -115.], [25., 15., -85.]])
                .unwrap(),
            None,
        )
        .unwrap();
        assert_eq!(small.desired, Tier::Medium);
        assert_eq!(giant.desired, Tier::Medium);
        assert_eq!(choose(&[small, giant], 20, 100, 10).unwrap().id, 1);
    }
    #[test]
    fn offscreen_and_predicted() {
        let behind = cam().project([[-5., -5., 10.], [5., 5., 20.]]).unwrap();
        assert!(!behind.visible);
        let side = cam()
            .project([[100., -5., -20.], [110., 5., -10.]])
            .unwrap();
        assert!(!side.visible);
        let mut c = cam();
        c.basis[0][0] = 107.;
        let predicted = c.project([[100., -5., -20.], [110., 5., -10.]]).unwrap();
        assert!(predicted.visible);
        let d = Demand::make(
            0,
            chain(1.),
            Policy::new(2., 1., 0.2).unwrap(),
            Tier::Low,
            side,
            Some(predicted),
        )
        .unwrap();
        assert_eq!(d.class, 1);
        assert_eq!(d.desired, Tier::High);
    }
    #[test]
    fn global_cap_and_release_margin() {
        let d = Demand {
            id: 1,
            active: Tier::Low,
            desired: Tier::High,
            class: 0,
            gains: [0., 30., 50.],
            bytes: [10, 30, 100],
        };
        assert_eq!(choose(&[d], 20, 60, 10).unwrap().tier, Tier::Medium);
        assert!(choose(&[d], 40, 60, 10).is_none());
        let demote = Demand {
            id: 2,
            active: Tier::High,
            desired: Tier::Low,
            class: 2,
            gains: [0.; 3],
            bytes: [10, 30, 100],
        };
        assert_eq!(choose(&[d, demote], 110, 120, 10).unwrap().id, 2);
    }
    #[test]
    fn artistic_weight_and_wait_are_bounded() {
        let mut d = Demand {
            id: 1,
            active: Tier::Low,
            desired: Tier::Medium,
            class: 0,
            gains: [0., 10., 20.],
            bytes: [10, 30, 100],
        };
        assert!(!authored_weight(&mut d, 3., 1.));
        assert!(!authored_weight(&mut d, 1., f64::NAN));
        assert!(authored_weight(&mut d, 2., 60.));
        assert_eq!(d.gains[1], 30.);
        d.class = 2;
        d.active = Tier::High;
        d.desired = Tier::Low;
        retain_medium(&mut d, true);
        assert_eq!(d.desired, Tier::Medium);
        d.active = Tier::Low;
        d.desired = Tier::Low;
        retain_medium(&mut d, true);
        assert_eq!(d.desired, Tier::Low);
    }
    #[test]
    fn temporal_demotion_never_delays_promotion() {
        let d = Demand {
            id: 0,
            active: Tier::Medium,
            desired: Tier::Low,
            class: 2,
            gains: [0.; 3],
            bytes: [10, 30, 100],
        };
        let mut x = d;
        defer_demotion(&mut x, 0.2);
        assert_eq!(x.desired, Tier::Medium);
        let mut x = d;
        defer_demotion(&mut x, 0.35);
        assert_eq!(x.desired, Tier::Low);
        let mut x = d;
        x.desired = Tier::High;
        defer_demotion(&mut x, 0.);
        assert_eq!(x.desired, Tier::High);
    }
}

#[cfg(test)]
mod screen_tests {
    use super::*;
    fn camera() -> Camera {
        Camera {
            basis: [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            focal: 1.,
            width: 1280,
            height: 720,
        }
    }
    #[test]
    fn edge_clipped_footprint_is_not_whole_object() {
        let p = camera()
            .project([[15., -5., -10.], [25., 5., -10.]])
            .unwrap();
        assert!(p.visible);
        // This box spans 540..900 horizontal pixels relative to center.
        // Only 100 px out of 360 are in the view, times 360 vertical px.
        assert!((p.footprint - 36_000.).abs() < 1e-7, "{p:?}");
    }
    #[test]
    fn giant_occupancy_changes_with_human_pitch() {
        let mut c = camera();
        c.basis[0] = [0., 1.7, 125_000.];
        let b = [[-58_098., 0., -118_689.], [58_098., 180_000., 118_689.]];
        let level = c.project(b).unwrap();
        let pitch = 65_f64.to_radians();
        let (s, cos) = pitch.sin_cos();
        c.basis[2] = [0., cos, s];
        c.basis[3] = [0., s, -cos];
        let up = c.project(b).unwrap();
        assert!(level.visible && up.visible);
        assert!(up.footprint > 300_000.);
        assert!(up.footprint <= 1280. * 720.);
        c.basis[3] = [0., -s, cos];
        c.basis[2] = [0., cos, s];
        assert!(!c.project(b).unwrap().visible);
    }
    #[test]
    fn camera_inside_box_is_high_priority_and_bounded() {
        let p = camera()
            .project([[-100., -100., -100.], [100., 100., 100.]])
            .unwrap();
        assert!(p.visible);
        assert_eq!(p.footprint, 1280. * 720.);
        assert!(p.view.pixels_per_metre().unwrap().is_infinite());
    }
    #[test]
    fn behind_and_outside_edges_do_not_request_visibility() {
        assert!(
            !camera()
                .project([[1., 1., 1.], [10., 10., 100.]])
                .unwrap()
                .visible
        );
        assert!(
            !camera()
                .project([[20., -4., -10.], [100., 4., -5.]])
                .unwrap()
                .visible
        );
    }
    #[test]
    fn near_eye_guard_does_not_promote_an_offscreen_object() {
        let c = camera();
        assert!(
            !c.project([[1., 0., -0.005], [2., 0.002, -0.001]])
                .unwrap()
                .visible
        );
        assert!(
            c.project([[-0.001, -0.001, -0.005], [0.001, 0.001, -0.001]])
                .unwrap()
                .visible
        );
    }
    #[test]
    fn farther_colossal_object_covers_more_than_small_near_object() {
        let c = camera();
        let near = c.project([[-1., -1., -21.], [1., 1., -19.]]).unwrap();
        let big = c
            .project([
                [-60_000., -30_000., -200_000.],
                [60_000., 150_000., -100_000.],
            ])
            .unwrap();
        assert!(big.footprint > near.footprint * 30.);
    }
    #[test]
    fn forecast_supports_edge_sliver_but_cannot_bypass_visibility() {
        use crate::Variant;
        let chain = Chain::new([
            Variant {
                key: 1,
                error_m: 10.,
                bytes: 10,
            },
            Variant {
                key: 2,
                error_m: 1.,
                bytes: 30,
            },
            Variant {
                key: 3,
                error_m: 0.,
                bytes: 100,
            },
        ])
        .unwrap();
        let p = Policy::new(2., 1., 0.2).unwrap();
        let a = camera()
            .project([[17., -5., -10.], [25., 5., -10.]])
            .unwrap();
        let centred = camera()
            .project([[-5., -5., -10.], [5., 5., -10.]])
            .unwrap();
        let off = camera()
            .project([[100., -5., -10.], [110., 5., -10.]])
            .unwrap();
        let base = Demand::make(0, chain, p, Tier::Low, a, None).unwrap();
        let forecast = Demand::make(0, chain, p, Tier::Low, a, Some(centred)).unwrap();
        let speculative = Demand::make(1, chain, p, Tier::Low, off, Some(centred)).unwrap();
        assert!(forecast.gains[2] > base.gains[2]);
        assert_eq!(forecast.class, 0);
        assert_eq!(speculative.class, 1);
        assert_eq!(choose(&[base, speculative], 20, 200, 10).unwrap().id, 0);
    }
}
