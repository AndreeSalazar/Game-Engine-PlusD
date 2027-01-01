use super::super::{IMPACT, fx::Batch};
use super::*;
fn encounter(wave: &[V]) -> (Pulse, Game) {
    let mut p:Pulse=serde_json::from_str(r#"{"mesh":"m","name":"test","inhale":"a","blast":"b","range":18.0,"damage":4,"presentation":{"action":true,"gain_per_event":250,"aura_peak":2.0,"labels":["a","b","c","d","e","f"]}}"#).unwrap();
    let mut g = Game {
        life: 100,
        model_count: 1,
        ..Default::default()
    };
    g.spawn(wave);
    p.quartet = true;
    (p, g)
}
#[test]
fn quartet_tag_must_follow_idle() {
    let (mut p, _) = encounter(&[]);
    for w in [&[][..], &[0x50414332], &[u32::MAX; 20]] {
        p.bind_motion(w).unwrap();
        assert!(!p.quartet);
    }
    let mut w = vec![0; 9 + 5 + 24 + 2 + 24];
    w[1] = 1;
    w[2] = 1;
    w[3] = 2;
    w[38] = 2;
    w.push(0x50414331);
    p.bind_motion(&w).unwrap();
    assert!(!p.quartet);
    *w.last_mut().unwrap() = 0x50414332;
    p.bind_motion(&w).unwrap();
    assert!(p.quartet);
}
#[test]
fn cover_rechecked_and_gesture_latched() {
    let (mut p, mut g) = encounter(&[[0., -7., 1.], [0., -13., 2.]]);
    p.start();
    p.tick(&mut g, [0.; 2], 0., &[[-2., -11., 2., -10.]], 3.);
    assert_eq!(p.state.gesture.slot, 0);
    for _ in 2..=IMPACT {
        p.tick(&mut g, [0.; 2], 0., &[[-2., -5., 2., -4.]], 3.);
    }
    assert_eq!(p.state.gesture.slot, 0);
    assert!(g.fallen.is_empty());
    assert_eq!(p.state.gesture.count, 0);
    p.select(&g, &[]);
    assert_eq!(p.state.gesture.slot, 3);
}
#[test]
fn repeat_changes_gesture_and_full_reserve_prefers_sky() {
    let (mut p, g) = encounter(&[[0., -7., 0.72]]);
    p.select(&g, &[]);
    assert_eq!(p.state.gesture.slot, 0);
    p.select(&g, &[]);
    assert_eq!(p.state.gesture.slot, 2);
    p.state.meter.event(1000);
    p.start();
    p.select(&g, &[]);
    assert_eq!(p.state.gesture.slot, 3);
}
#[test]
fn pose_ranges_and_wave_budget_hold_through_recovery() {
    let mut heights = Vec::new();
    for (slot, wave) in [
        vec![[0., -8., 0.65]],
        vec![[-3., -6., 1.], [3., -6., 1.]],
        vec![[0., -3., 1.]],
        vec![[0., -9., 2.]],
    ]
    .iter()
    .enumerate()
    {
        let (mut p, g) = encounter(wave);
        p.select(&g, &[]);
        assert_eq!(p.state.gesture.slot, slot);
        for _ in 0..9 {
            p.state.gesture.contact(&g.enemies[0]);
        }
        assert_eq!(p.state.gesture.count, 8);
        for t in 1..=RETURN {
            p.state.tick = t;
            let phase = ((1. + p.phase(0.)) - 1.) * 4.;
            assert_eq!(phase.floor() as usize, slot);
            let pose = p.pose(p.pullback(0.), 0., 0.);
            if t == 20 {
                heights.push(pose.center[1]);
            }
            assert!(p.framing(0.5).iter().all(|x| x.is_finite()));
            let (mut v, mut i) = (Vec::new(), Vec::new());
            p.wave(&pose, &mut Batch(&mut v, &mut i), 0.);
            assert!(v.len() <= 4096 && i.len() <= 12288);
            assert!(v.iter().flatten().all(|x| x.is_finite()));
            assert!(i.iter().all(|&j| (j as usize) < v.len()));
        }
        assert_eq!(p.framing(0.), [0.; 3]);
        assert_eq!(p.center(), [0.48, 1.26, -0.38]);
    }
    assert!(heights[3] > 5. && heights[0] < 2.);
}
