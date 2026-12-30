use super::*;
fn pulse() -> Pulse {
    serde_json::from_str(r#"{"mesh":"model","inhale":"charge","blast":"blast","range":16.0,"damage":4,"name":"Test"}"#).unwrap()
}
#[test]
fn cover_cone_range_and_recovery() {
    let mut p = pulse();
    let mut g = Game {
        life: 100,
        model_count: 1,
        ..Default::default()
    };
    g.spawn(&[
        [0., -2., 1.],
        [0., -7., 1.],
        [0., 3., 1.],
        [5., -7., 1.5],
        [0., -17., 1.],
    ]);
    let walls = [[-1., -5., 1., -4.]];
    p.start();
    for _ in 1..IMPACT {
        p.tick(&mut g, [0.; 2], 0., &walls, 3.);
    }
    assert_eq!(g.enemies.len(), 5);
    p.tick(&mut g, [0.; 2], 0., &walls, 3.);
    assert_eq!(g.fallen.len(), 1);
    assert_eq!(g.fallen[0].encounter_id, 0);
    assert_eq!(g.enemies[2].health, 13);
    p.start();
    assert_eq!(p.state.tick, IMPACT + 1);
    for _ in IMPACT + 1..READY {
        p.tick(&mut g, [0.; 2], 0., &walls, 3.);
    }
    assert_eq!(p.state.tick, 0);
    assert_eq!(p.pullback(), 0.);
    p.reset();
    assert!(p.state.deaths.is_empty());
}
#[test]
fn truncated_and_oversized_geometry_fail() {
    assert!(bank::decode(b"PLSPUL01").is_err());
    assert!(bank::decode(b"PLSPUL01\\xff\\xff\\xff\\xff\\x03\\0\\0\\0").is_err());
}
