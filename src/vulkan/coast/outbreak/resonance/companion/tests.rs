use super::*;
fn setup() -> (Pulse, Game) {
    let mut pulse: Pulse = serde_json::from_str(
        r#"{"mesh":"m","name":"pilot","inhale":"a","blast":"b","range":18.0,"damage":4}"#,
    )
    .unwrap();
    let profile = Profile {
        version: 1,
        capacity: 3,
        grant: 6,
        leash: 8.,
        delay_ticks: [12, 36],
        bite_ticks: 13,
        sizes: [0.64, 1., 3.8],
        giant_metres: 30.,
        ink_impact: true,
        charge_tension: true,
        hunger_threshold: None,
        hunger_style: HungerStyle::Arcs,
        span: 0.85,
        paths: std::array::from_fn(|_| vec![[0.2, 1.26, 0.4, 0.4, 0.]; 50]),
        sounds: Default::default(),
    };
    assert!(profile.valid());
    pulse.companion = Some(profile);
    pulse.state.autonomous.seed = 77;
    let mut g = Game {
        life: 100,
        ammo: 5,
        model_count: 1,
        ..Default::default()
    };
    g.spawn(&[[0., -3., 1.], [1., -5., 1.], [-1., -9., 1.]]);
    g.fallen = std::mem::take(&mut g.enemies);
    pulse.observe(&mut g, 0);
    (pulse, g)
}
fn advance(p: &mut Pulse, g: &mut Game, n: usize) {
    for _ in 0..n {
        p.advance_companion(g, Combat::default());
        if let Some(q) = p.companion_pose() {
            let (mut v, mut i) = (Vec::new(), Vec::new());
            p.companion_effects(&q, &mut super::super::fx::Batch(&mut v, &mut i));
            assert!(v.len() < 2000 && v.iter().flatten().all(|x| x.is_finite()));
            assert!(i.iter().all(|&x| (x as usize) < v.len()));
        }
    }
}
#[test]
fn charge_is_bounded_and_does_not_leak_into_recall() {
    let (mut p, _) = setup();
    let mut clip = vec![[0.; 12]; 50];
    for row in &mut clip[5..35] {
        row[5] = 1.;
    }
    let data = serde_json::json!({"version":1,"scale":1.,"clips":vec![clip;4]});
    let track = super::super::grip::decode(data.to_string().as_bytes()).unwrap();
    p.quartet = true;
    for i in 0..4 {
        p.state.gesture.slot = i;
        for t in 0..=49 {
            p.state.tick = t;
            let strength = p.charge(0.);
            assert!((0.0..=1.0).contains(&strength));
            assert_eq!(strength > 0., (4..22).contains(&t));
            let (mut vertices, mut indices) = (vec![], vec![]);
            track.tethers(
                &p,
                &p.pose(p.pullback(), 0.),
                &mut super::super::fx::Batch(&mut vertices, &mut indices),
            );
            assert_eq!(!vertices.is_empty(), (5..22).contains(&t));
            assert!(vertices.len() < 1280 && vertices.iter().flatten().all(|x| x.is_finite()));
            assert!(indices.iter().all(|x| (*x as usize) < vertices.len()));
        }
    }
    p.state.tick = 15;
    p.companion.as_mut().unwrap().charge_tension = false;
    assert_eq!(p.charge(0.), 0.);
}
#[test]
fn eats_each_contact_once_refills_and_resets() {
    let (mut p, mut g) = setup();
    g.trigger = true;
    g.single = true;
    advance(&mut p, &mut g, 1);
    assert!(p.away() && !g.trigger && !g.single);
    advance(&mut p, &mut g, 23);
    assert_eq!(p.state.autonomous.full, 1);
    assert_eq!(g.ammo, 11);
    advance(&mut p, &mut g, 26);
    assert_eq!(p.state.autonomous.mode, Mode::Belch);
    assert_eq!(g.ammo, Combat::default().magazine);
    advance(&mut p, &mut g, 110);
    assert!(!p.away());
    assert_eq!(p.state.autonomous.count, 0);
    p.reset();
    assert!(p.companion_phase().is_none());
}
#[test]
fn manual_call_interrupts_without_granting_uneaten_food() {
    let (mut p, mut g) = setup();
    advance(&mut p, &mut g, 13);
    p.start();
    advance(&mut p, &mut g, 1);
    assert_eq!(p.state.autonomous.mode, Mode::Return);
    assert!(
        p.companion
            .as_ref()
            .unwrap()
            .sizes
            .contains(&p.state.autonomous.peak)
    );
    assert_eq!(g.ammo, 5);
    assert!(!p.active());
    advance(&mut p, &mut g, 21);
    assert!(!p.away());
}
#[test]
fn distance_schedules_one_measured_return() {
    let (mut p, mut g) = setup();
    advance(&mut p, &mut g, 1);
    p.state.player = [9., 0.];
    advance(&mut p, &mut g, 1);
    let delay = p.state.autonomous.delayed.unwrap();
    assert!((11..=35).contains(&delay));
    advance(&mut p, &mut g, delay as usize + 20);
    let pose = p.companion_pose().unwrap();
    assert!((pose.scale * 0.85 - 30.).abs() < 0.001);
    assert!(p.ink_phase(0.5).is_some());
    p.companion.as_mut().unwrap().ink_impact = false;
    assert!(p.ink_phase(0.).is_none());
    advance(&mut p, &mut g, 32);
    assert!(!p.away());
}
#[test]
fn invalid_track_and_reversed_delay_are_rejected() {
    let (mut p, _) = setup();
    let c = p.companion.as_mut().unwrap();
    c.delay_ticks = [12, 5];
    assert!(!c.valid());
    c.delay_ticks = [1, 1];
    c.paths[3].clear();
    assert!(!c.valid());
}

#[test]
fn hunger_is_an_opt_in_yellow_presentation_only() {
    let (mut p, g) = setup();
    let state = g.ammo;
    assert!(!p.hungry(0));
    p.companion.as_mut().unwrap().hunger_threshold = Some(6);
    for ammo in 0..=30 {
        assert_eq!(p.hungry(ammo), ammo <= 6);
        assert_eq!(p.hud_cue(ammo).contains("HAMBRE"), ammo <= 6);
        let (mut v, mut i) = (vec![], vec![]);
        p.hunger_marker(ammo, &mut super::super::fx::Batch(&mut v, &mut i));
        if ammo <= 6 {
            assert_eq!(v.len(), 128);
            assert_eq!(i.len(), 384);
            assert!(v.iter().all(|x| x[7] > x[8] && x[8] > x[9]));
        } else {
            assert!(v.is_empty() && i.is_empty());
        }
    }
    p.state.autonomous.mode = Mode::Eat;
    assert!(!p.hungry(0));
    assert!(p.hud_cue(0).contains("Devorando"));
    assert_eq!(g.ammo, state);
}

#[test]
fn organic_style_moves_only_visual_channels() {
    let (mut p, g) = setup();
    let c = p.companion.as_mut().unwrap();
    c.hunger_threshold = Some(6);
    c.hunger_style = HungerStyle::Organic;
    let sample = |p: &Pulse| {
        let (mut v, mut i) = (vec![], vec![]);
        p.hunger_marker(6, &mut super::super::fx::Batch(&mut v, &mut i));
        assert_eq!((v.len(), i.len()), (128, 384));
        assert!(v.iter().flatten().all(|n| n.is_finite()));
        v
    };
    p.state.autonomous.age = 0;
    let a = sample(&p);
    p.state.autonomous.age = 12;
    assert_ne!(sample(&p), a);
    p.state.autonomous.age = 48;
    assert_eq!(sample(&p), a);
    assert_eq!(p.feeding_tint(), 0.);
    p.state.autonomous.mode = Mode::Eat;
    for age in 0..=13 {
        p.state.autonomous.age = age;
        assert!((0.20..=0.85).contains(&p.feeding_tint()));
    }
    p.state.autonomous.mode = Mode::Return;
    assert_eq!(p.feeding_tint(), 0.);
    p.companion.as_mut().unwrap().hunger_style = HungerStyle::Arcs;
    p.state.autonomous.mode = Mode::Eat;
    assert_eq!(p.feeding_tint(), 0.);
    assert_eq!(g.ammo, 5);
}
