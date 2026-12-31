use super::*;
fn chain() -> Chain {
    Chain::new([
        Variant {
            key: 1,
            error_m: 1.,
            bytes: 10,
        },
        Variant {
            key: 2,
            error_m: 0.2,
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
fn policy() -> Policy {
    Policy::new(2., 1., 0.2).unwrap()
}
fn view(depth: f64) -> View {
    View {
        near_depth_m: depth,
        height_px: 1080,
        vertical_fov_rad: std::f64::consts::FRAC_PI_2,
    }
}
fn controller() -> Controller {
    Controller::new(chain(), Tier::Low, policy())
}
fn request(c: &mut Controller, t: Tier, cap: u64) -> Ticket {
    if let Admission::Request(x) = c.request(t, cap).unwrap() {
        x
    } else {
        panic!("expected request")
    }
}
#[test]
fn projected_quality() {
    let p = policy();
    assert_eq!(
        p.desired(chain(), Tier::Low, view(500.), None),
        Ok(Tier::Low)
    );
    assert_eq!(
        p.desired(chain(), Tier::Low, view(100.), None),
        Ok(Tier::Medium)
    );
    assert_eq!(
        p.desired(chain(), Tier::Low, view(10.), None),
        Ok(Tier::High)
    );
}
#[test]
fn giant_and_prediction() {
    let p = policy();
    let mut big = chain().variants;
    big[0].error_m *= 100.;
    big[1].error_m *= 100.;
    assert_eq!(
        p.desired(Chain::new(big).unwrap(), Tier::Low, view(500.), None),
        Ok(Tier::High)
    );
    assert_eq!(
        p.desired(chain(), Tier::Low, view(500.), Some(view(10.))),
        Ok(Tier::High)
    );
}
#[test]
fn hysteresis() {
    let p = policy();
    assert_eq!(
        p.desired(chain(), Tier::Medium, view(400.), None),
        Ok(Tier::Medium)
    );
    assert_eq!(
        p.desired(chain(), Tier::Medium, view(600.), None),
        Ok(Tier::Low)
    );
}
#[test]
fn invalid() {
    let mut v = chain().variants;
    v[1].key = v[0].key;
    assert!(Chain::new(v).is_err());
    v = chain().variants;
    v[0].error_m = f64::NAN;
    assert!(Chain::new(v).is_err());
    assert!(Policy::new(1., 2., 0.2).is_err());
    assert!(view(f64::NAN).pixels_per_metre().is_err());
    assert_eq!(
        policy().desired(chain(), Tier::Low, view(0.), None),
        Ok(Tier::High)
    );
}
#[test]
fn overlap_budget() {
    let mut c = controller();
    assert_eq!(c.request(Tier::High, 109), Ok(Admission::Budget));
    assert_eq!(c.draw().base, Tier::Low);
    let t = request(&mut c, Tier::High, 110);
    assert_eq!(c.reserved_bytes(), Ok(110));
    assert_eq!(c.request(Tier::Medium, 1000), Ok(Admission::Busy));
    c.failed(t).unwrap();
    assert_eq!(c.reserved_bytes(), Ok(10));
}
#[test]
fn stale() {
    let mut c = controller();
    let t = request(&mut c, Tier::Medium, 1000);
    c.failed(t).unwrap();
    let n = request(&mut c, Tier::Medium, 1000);
    assert_ne!(t, n);
    assert_eq!(c.ready(t, Tier::Medium), Err(Error::Stale));
    assert_eq!(c.draw().next, None);
    c.ready(n, Tier::Medium).unwrap();
}
#[test]
fn stale_demand() {
    let mut c = controller();
    let t = request(&mut c, Tier::High, 1000);
    c.ready(t, Tier::Low).unwrap();
    assert_eq!(c.draw().base, Tier::Low);
    assert_eq!(c.draw().next, None);
    assert_eq!(c.retirement(), Some(t));
    assert_eq!(c.reserved_bytes(), Ok(110));
    c.retired(t).unwrap();
    assert_eq!(c.reserved_bytes(), Ok(10));
}
#[test]
fn actual_time_and_fence() {
    let mut c = controller();
    let t = request(&mut c, Tier::High, 1000);
    for _ in 0..500 {
        c.advance(1. / 60.).unwrap();
        assert_eq!(c.draw().base, Tier::Low);
    }
    c.ready(t, Tier::High).unwrap();
    assert_eq!(c.draw().mix, 0.);
    c.advance(20.).unwrap();
    assert!(c.draw().mix > 0. && c.draw().mix < 1.);
    for _ in 0..60 {
        c.advance(1. / 60.).unwrap();
    }
    assert_eq!(c.active(), Tier::High);
    assert_eq!(c.reserved_bytes(), Ok(110));
    assert_eq!(c.request(Tier::Low, 1000), Ok(Admission::Busy));
    let retirement = c.retirement().unwrap();
    assert_eq!(retirement.tier, Tier::Low);
    assert_eq!(c.retired(t), Err(Error::Stale));
    c.retired(retirement).unwrap();
    assert_eq!(c.reserved_bytes(), Ok(100));
}
#[test]
fn complementary_mask() {
    for i in 0..=100 {
        let mix = f64::from(i) / 100.;
        for x in 0u32..1000 {
            let (a, b) = mask(x.wrapping_mul(2654435761), mix);
            assert_ne!(a, b);
            if i == 0 {
                assert!(a)
            }
            if i == 100 {
                assert!(b)
            }
        }
    }
}
#[test]
fn fluctuating_frame_time() {
    for dt in [1. / 24., 1. / 60., 1. / 144.] {
        let mut c = controller();
        let t = request(&mut c, Tier::High, 1000);
        c.ready(t, Tier::High).unwrap();
        let mut elapsed = 0.;
        let mut last = 0.;
        while c.retirement().is_none() {
            c.advance(dt).unwrap();
            elapsed += dt;
            let d = c.draw();
            if d.next.is_some() {
                assert!(d.mix >= last);
                last = d.mix;
            }
        }
        assert!(elapsed >= 0.2 - 1e-9 && elapsed <= 0.2 + dt + 1e-9);
    }
}
#[test]
fn rapid_reversal_keeps_a_draw() {
    let mut c = controller();
    let t = request(&mut c, Tier::High, 1000);
    c.ready(t, Tier::High).unwrap();
    for frame in 0..1000 {
        let desired = if frame % 2 == 0 {
            Tier::Low
        } else {
            Tier::High
        };
        let a = c.request(desired, 1000).unwrap();
        assert!(matches!(
            a,
            Admission::Busy | Admission::Unchanged | Admission::Request(_)
        ));
        if let Admission::Request(t) = a {
            c.ready(t, desired).unwrap();
        }
        c.advance(1. / 144.).unwrap();
        assert!(c.draw().mix.is_finite());
        if let Some(t) = c.retirement() {
            c.retired(t).unwrap();
        }
    }
}

#[test]
fn atomic_replacement_keeps_old_reservation_until_fence() {
    let mut c = controller();
    let t = request(&mut c, Tier::High, 110);
    assert_eq!(c.draw().base, Tier::Low);
    c.commit_atomic(t).unwrap();
    assert_eq!(c.draw().base, Tier::High);
    assert_eq!(c.reserved_bytes(), Ok(110));
    assert_eq!(c.request(Tier::Low, 110), Ok(Admission::Busy));
    assert_eq!(c.commit_atomic(t), Err(Error::Stale));
    c.retired(c.retirement().unwrap()).unwrap();
    assert_eq!(c.reserved_bytes(), Ok(100));
}
