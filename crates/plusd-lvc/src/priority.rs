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
impl Camera {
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
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for i in 0..8 {
            let d: [f64; 3] =
                std::array::from_fn(|a| f64::from(bounds[(i >> a) & 1][a]) - self.basis[0][a]);
            for a in 0..3 {
                let v = (0..3).map(|j| d[j] * self.basis[a + 1][j]).sum::<f64>();
                lo[a] = lo[a].min(v);
                hi[a] = hi[a].max(v);
            }
        }
        if lo.iter().chain(&hi).any(|v| !v.is_finite()) {
            return None;
        }
        let aspect = f64::from(self.width) / f64::from(self.height);
        let ymax = hi[2] / self.focal;
        let xmax = ymax * aspect;
        let visible =
            hi[2] > 0. && lo[0] <= xmax && hi[0] >= -xmax && lo[1] <= ymax && hi[1] >= -ymax;
        let view = View {
            near_depth_m: if visible { lo[2] } else { 1e9 },
            height_px: self.height,
            vertical_fov_rad: 2. * (1. / self.focal).atan(),
        };
        let p = view.pixels_per_metre().ok()?;
        let footprint = if !visible {
            0.
        } else if !p.is_finite() {
            f64::from(self.width) * f64::from(self.height)
        } else {
            ((hi[0] - lo[0]) * p).clamp(1., f64::from(self.width))
                * ((hi[1] - lo[1]) * p).clamp(1., f64::from(self.height))
        };
        Some(Projection {
            view,
            visible,
            footprint,
        })
    }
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
        let (p, area) = if actual.visible {
            (actual.view.pixels_per_metre().ok()?, actual.footprint)
        } else if let Some(f) = prediction {
            (f.view.pixels_per_metre().ok()?, f.footprint)
        } else {
            (0., 0.)
        };
        let p = p.min(1e9);
        let error = chain.variant(active).error_m;
        let gains = Tier::ALL
            .map(|t| ((error - chain.variant(t).error_m).max(0.) * p).min(1e9) * area.sqrt());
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
