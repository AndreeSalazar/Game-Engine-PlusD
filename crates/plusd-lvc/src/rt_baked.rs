//! RT-Baked hybrid admission. This is visual policy only: gameplay/physics
//! owns the exact interior membership and collisions. No rays or assets here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revision {
    pub sector: u64,
    pub generation: u64,
}
impl Revision {
    fn valid(self) -> bool {
        self.sector != 0 && self.generation != 0
    }
}
/// Content identity supplied by the asset/loader owner. Revision changes on
/// geometry/material/UV2 mutations; lighting_basis changes with bake inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakeKey {
    pub revision: Revision,
    pub lighting_basis: u64,
    pub recipe: u64,
}
impl BakeKey {
    fn valid(self) -> bool {
        self.revision.valid() && self.lighting_basis != 0 && self.recipe != 0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Outside,
    Inside,
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    StaticOpaque,
    DynamicOrViewDependent,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Baked,
    Hybrid,
    Dynamic,
    RasterFallback,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Distant,
    Near,
    Inside,
    UnknownMembership,
    NonStatic,
    InvalidBake,
    DynamicUnavailable,
    Discontinuity,
    Transition,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decision {
    pub route: Route,
    /// Diffuse indirect interpolation only. Specular, moving shadows, direct
    /// lighting and gameplay stay outside this policy. Fallback is never baked.
    pub dynamic_weight: f64,
    pub request_dynamic: bool,
    /// This is a residency hint, not permission to destroy a resource in flight.
    pub may_retire_dynamic: bool,
    pub reason: Reason,
}
#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub expected: BakeKey,
    pub baked: Option<BakeKey>,
    pub dynamic: Option<Revision>,
    pub surface: Surface,
    pub membership: Membership,
    /// True when an explicit interaction is underway even outside the room.
    pub interacting: bool,
    /// Conservative AABB, NOT a collision hull. Must cover the entire sector.
    pub bounds: [[f64; 3]; 2],
    pub player: [f64; 3],
    pub camera: [f64; 3],
    /// Optional endpoint of a short forecast. Swept segment is tested, not just endpoint.
    pub forecast: Option<[f64; 3]>,
    /// Caller supplies true for teleport/cut and invalidates temporal history.
    pub cut: bool,
    pub dt: f64,
}
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    near: f64,
    far: f64,
    prefetch: f64,
    fade: f64,
}
impl Policy {
    pub fn new(near: f64, far: f64, prefetch: f64, fade: f64) -> Option<Self> {
        (near.is_finite()
            && far.is_finite()
            && prefetch.is_finite()
            && near >= 0.
            && near < far
            && far < prefetch
            && prefetch <= 100_000.
            && (0.05..=3.).contains(&fade))
        .then_some(Self {
            near,
            far,
            prefetch,
            fade,
        })
    }
}
/// State must be kept by the scene adapter per sector, never by camera alone.
#[derive(Default, Debug, Clone, Copy)]
pub struct State {
    previous: Option<(BakeKey, f64)>,
}
fn finite(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() <= 1.0e12)
}
fn bounds_valid(b: [[f64; 3]; 2]) -> bool {
    finite(b[0]) && finite(b[1]) && (0..3).all(|i| b[0][i] <= b[1][i])
}
fn distance(b: [[f64; 3]; 2], p: [f64; 3]) -> f64 {
    (0..3)
        .map(|i| {
            let d = p[i] - p[i].clamp(b[0][i], b[1][i]);
            d * d
        })
        .sum::<f64>()
        .sqrt()
}
/// Conservative Chebyshev-expanded box intersects forecast segment. A false
/// positive only requests earlier loading; it cannot reduce actual detail.
fn swept(b: [[f64; 3]; 2], a: [f64; 3], z: [f64; 3], margin: f64) -> bool {
    let (mut enter, mut exit) = (0.0f64, 1.0f64);
    for i in 0..3 {
        let d = z[i] - a[i];
        let lo = b[0][i] - margin;
        let hi = b[1][i] + margin;
        if d == 0. {
            if a[i] < lo || a[i] > hi {
                return false;
            }
            continue;
        }
        let t0 = (lo - a[i]) / d;
        let t1 = (hi - a[i]) / d;
        enter = enter.max(t0.min(t1));
        exit = exit.min(t0.max(t1));
        if enter > exit {
            return false;
        }
    }
    true
}
impl State {
    pub fn reset(&mut self) {
        self.previous = None;
    }
    fn full(&mut self, key: BakeKey, ready: bool, reason: Reason) -> Decision {
        self.previous = Some((key, 1.));
        Decision {
            route: if ready {
                Route::Dynamic
            } else {
                Route::RasterFallback
            },
            dynamic_weight: 1.,
            request_dynamic: true,
            may_retire_dynamic: false,
            reason,
        }
    }
    pub fn update(&mut self, p: Policy, i: Input) -> Decision {
        let ready = i.expected.revision.valid() && i.dynamic == Some(i.expected.revision);
        if !i.expected.valid()
            || !bounds_valid(i.bounds)
            || !finite(i.player)
            || !finite(i.camera)
            || i.cut
            || !(0.0..=0.25).contains(&i.dt)
        {
            self.reset();
            return self.full(i.expected, ready, Reason::Discontinuity);
        }
        if i.membership == Membership::Inside || i.interacting {
            return self.full(i.expected, ready, Reason::Inside);
        }
        if i.membership == Membership::Unknown {
            return self.full(i.expected, ready, Reason::UnknownMembership);
        }
        if i.surface != Surface::StaticOpaque {
            return self.full(i.expected, ready, Reason::NonStatic);
        }
        if i.baked != Some(i.expected) {
            return self.full(i.expected, ready, Reason::InvalidBake);
        }
        let nearest = distance(i.bounds, i.player).min(distance(i.bounds, i.camera));
        // Even a conservative bounds touch requires native quality. It does
        // not assert that the player is inside or alter collision state.
        if nearest <= p.near {
            return self.full(i.expected, ready, Reason::Near);
        }
        let predictive = i
            .forecast
            .is_none_or(|z| !finite(z) || swept(i.bounds, i.player, z, p.prefetch));
        let prefetch = nearest <= p.prefetch || predictive;
        let x = ((p.far - nearest) / (p.far - p.near)).clamp(0., 1.);
        let target = x * x * (3. - 2. * x);
        if target > 0. && !ready {
            return self.full(i.expected, false, Reason::DynamicUnavailable);
        }
        // Approach can raise quality immediately according to screen-space
        // distance; only demotion is rate limited. If resources were lost,
        // far baked is valid and cannot blend a nonexistent dynamic source.
        let prior = self
            .previous
            .filter(|(key, _)| *key == i.expected)
            .map_or(target, |(_, v)| v);
        let weight = if ready {
            target.max((prior - i.dt / p.fade).max(0.))
        } else {
            0.
        };
        self.previous = Some((i.expected, weight));
        let (route, reason) = if weight >= 1. {
            (Route::Dynamic, Reason::Near)
        } else if weight > 0. {
            (Route::Hybrid, Reason::Transition)
        } else {
            (Route::Baked, Reason::Distant)
        };
        Decision {
            route,
            dynamic_weight: weight,
            request_dynamic: prefetch || weight > 0.,
            may_retire_dynamic: !prefetch && weight == 0.,
            reason,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn policy() -> Policy {
        Policy::new(5., 20., 32., 0.5).unwrap()
    }
    fn input(x: f64) -> Input {
        let expected = BakeKey {
            revision: Revision {
                sector: 1,
                generation: 1,
            },
            lighting_basis: 1,
            recipe: 1,
        };
        Input {
            expected,
            baked: Some(expected),
            dynamic: Some(expected.revision),
            surface: Surface::StaticOpaque,
            membership: Membership::Outside,
            interacting: false,
            bounds: [[0., 0., 0.], [10., 6., 10.]],
            player: [x, 1., 5.],
            camera: [x, 2., 5.],
            forecast: Some([x, 1., 5.]),
            cut: false,
            dt: 1. / 60.,
        }
    }
    #[test]
    fn near_inside_and_far() {
        let mut s = State::default();
        let p = policy();
        let a = s.update(p, input(100.));
        assert_eq!(a.route, Route::Baked);
        assert!(a.may_retire_dynamic);
        let a = s.update(p, input(25.));
        assert_eq!(a.route, Route::Hybrid);
        assert!((a.dynamic_weight - 7. / 27.).abs() < 1e-12);
        let a = s.update(p, input(11.));
        assert_eq!(a.route, Route::Dynamic);
        let mut i = input(100.);
        i.membership = Membership::Inside;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
    }
    #[test]
    fn exact_membership_authoritative_and_unknown() {
        let mut s = State::default();
        let p = policy();
        let mut i = input(100.);
        i.membership = Membership::Unknown;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
        i.membership = Membership::Inside;
        i.dynamic = None;
        let d = s.update(p, i);
        assert_eq!(d.route, Route::RasterFallback);
        assert_eq!(d.reason, Reason::Inside);
        assert_eq!(d.dynamic_weight, 1.);
        assert!(d.request_dynamic && !d.may_retire_dynamic);
    }
    #[test]
    fn camera_and_interaction_prioritize() {
        let mut s = State::default();
        let p = policy();
        let mut i = input(100.);
        i.camera = [5., 2., 5.];
        assert_eq!(s.update(p, i).route, Route::Dynamic);
        i.camera = i.player;
        i.interacting = true;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
    }
    #[test]
    fn forecast_crosses_entire_building() {
        let mut s = State::default();
        let mut i = input(-100.);
        i.forecast = Some([100., 1., 5.]);
        i.dynamic = None;
        let d = s.update(policy(), i);
        assert_eq!(d.route, Route::Baked);
        assert!(d.request_dynamic);
        assert!(!d.may_retire_dynamic);
    }
    #[test]
    fn forecast_does_not_lower_visual_quality() {
        let mut i = input(25.);
        i.forecast = Some([100., 1., 5.]);
        assert_eq!(State::default().update(policy(), i).route, Route::Hybrid);
    }
    #[test]
    fn demotion_is_time_bounded_and_retires_only_when_safe() {
        let mut s = State::default();
        let p = policy();
        s.update(p, input(2.));
        let mut prior = 1.;
        for _ in 0..31 {
            let d = s.update(p, input(100.));
            assert!(d.dynamic_weight <= prior && prior - d.dynamic_weight <= 1. / 30. + 1e-12);
            if d.dynamic_weight > 0. {
                assert!(!d.may_retire_dynamic);
            }
            prior = d.dynamic_weight;
        }
        assert_eq!(prior, 0.);
        assert!(s.update(p, input(100.)).may_retire_dynamic);
    }
    #[test]
    fn unavailable_and_stale_resources() {
        let mut s = State::default();
        let p = policy();
        let mut i = input(25.);
        i.dynamic = None;
        assert_eq!(s.update(p, i).route, Route::RasterFallback);
        i = input(100.);
        i.expected.lighting_basis += 1;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
        i.dynamic = Some(Revision {
            sector: 2,
            generation: 1,
        });
        assert_eq!(s.update(p, i).route, Route::RasterFallback);
    }
    #[test]
    fn dynamic_surface_and_cut() {
        let mut s = State::default();
        let p = policy();
        let mut i = input(100.);
        i.surface = Surface::DynamicOrViewDependent;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
        i = input(100.);
        i.cut = true;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
        i.cut = false;
        i.dt = f64::NAN;
        assert_eq!(s.update(p, i).route, Route::Dynamic);
    }
    #[test]
    fn reject_bad_policy_and_bounds() {
        assert!(Policy::new(10., 5., 32., 0.5).is_none());
        assert!(Policy::new(5., 20., 32., f64::NAN).is_none());
        let mut i = input(100.);
        i.bounds[1][0] = -1.;
        let mut s = State::default();
        assert_eq!(s.update(policy(), i).route, Route::Dynamic);
        i.bounds[1][0] = 10.;
        i.player[0] = f64::NAN;
        i.dynamic = None;
        assert_eq!(s.update(policy(), i).route, Route::RasterFallback);
    }
    #[test]
    fn separate_sector_identity() {
        let p = policy();
        let mut a = State::default();
        let mut b = State::default();
        let mut second = input(100.);
        second.expected.revision.sector = 2;
        second.baked = Some(second.expected);
        second.dynamic = Some(second.expected.revision);
        assert_eq!(a.update(p, input(2.)).route, Route::Dynamic);
        assert_eq!(b.update(p, second).route, Route::Baked);
        second.membership = Membership::Inside;
        assert_eq!(b.update(p, second).route, Route::Dynamic);
    }
    #[test]
    fn smooth_spatial_ramp() {
        let p = policy();
        let mut s = State::default();
        let mut last = 0.;
        for n in (0..=1500).rev() {
            let x = 15. + f64::from(n) * 0.01;
            let q = s.update(p, input(x));
            assert!(q.dynamic_weight >= last && q.dynamic_weight - last <= 0.00101);
            last = q.dynamic_weight;
        }
        assert_eq!(last, 1.);
    }
}
