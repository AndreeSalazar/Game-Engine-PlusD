use super::*;

fn sector() -> Coast {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero/Assets/Muelle.scene.json");
    Coast::load(&file).unwrap()
}

fn specialist(behavior: Behavior, position: Point) -> Game {
    let mut game = Game {
        life: 100,
        ammo: 30,
        model_count: 1,
        behaviors: vec![behavior],
        ..Game::default()
    };
    game.spawn(&[[position[0], position[1], 1.]]);
    game
}
#[test]
fn specialist_movement_and_reach_use_existing_line_of_sight() {
    let slow = Behavior {
        move_speed: 0.62,
        attack_reach: 1.35,
        ..Behavior::default()
    };
    let fast = Behavior {
        move_speed: 1.28,
        attack_reach: 0.9,
        ..Behavior::default()
    };
    let rules = Combat::default();
    let mut a = specialist(slow, [0., -6.]);
    let mut b = specialist(fast, [0., -6.]);
    for _ in 0..15 {
        a.fight([0., 0.], 0., &[], rules, true);
        b.fight([0., 0.], 0., &[], rules, true);
    }
    let da = a.enemies[0].pos[1] + 6.;
    let db = b.enemies[0].pos[1] + 6.;
    assert!((da - 1.1 * 0.62).abs() < 1e-4 && (db - 1.1 * 1.28).abs() < 1e-4);
    let mut a = specialist(slow, [0., -1.15]);
    let mut b = specialist(fast, [0., -1.15]);
    a.fight([0., 0.], 0., &[], rules, true);
    b.fight([0., 0.], 0., &[], rules, true);
    assert!(a.enemies[0].attack > 0. && b.enemies[0].attack == 0.);
    let mut blocked = specialist(slow, [0., -1.15]);
    let wall = [[-1., -0.65, 1., -0.55]];
    for _ in 0..30 {
        blocked.fight([0., 0.], 0., &wall, rules, true);
    }
    assert_eq!(blocked.life, 100);
    assert_eq!(blocked.enemies[0].attack, 0.);
}
#[test]
fn attack_rate_changes_first_hit_window_not_damage_and_health_is_opt_in() {
    let rules = Combat::default();
    let latency = |rate: f32| {
        let mut g = specialist(
            Behavior {
                attack_rate: rate,
                ..Behavior::default()
            },
            [0., -0.75],
        );
        for tick in 1..30 {
            g.fight([0., 0.], 0., &[], rules, true);
            if g.life < 100 {
                assert_eq!(g.life, 100 - rules.damage);
                return tick;
            }
        }
        panic!("no first hit");
    };
    assert_eq!(latency(0.72), 10);
    assert_eq!(latency(1.), 7);
    assert_eq!(latency(1.22), 6);
    let g = specialist(
        Behavior {
            health: Some(8),
            ..Behavior::default()
        },
        [0., -2.],
    );
    assert_eq!(g.enemies[0].health, 8);
    assert_eq!(
        specialist(Behavior::default(), [0., -2.]).enemies[0].health,
        3
    );
}
#[test]
fn model_identity_survives_fall_and_changes_only_on_spawn() {
    let mut g = Game {
        life: 100,
        ammo: 30,
        model_count: 3,
        behaviors: vec![
            Behavior::default(),
            Behavior {
                move_speed: 0.62,
                health: Some(8),
                ..Behavior::default()
            },
            Behavior {
                move_speed: 1.28,
                ..Behavior::default()
            },
        ],
        wave: 1,
        ..Game::default()
    };
    g.spawn(&[[0., -0.8, 1.], [2., -2., 1.], [-2., -2., 1.]]);
    assert_eq!(
        g.enemies.iter().map(|e| e.model).collect::<Vec<_>>(),
        [1, 2, 0]
    );
    assert_eq!(g.enemies[0].health, 8);
    assert_eq!(g.enemies[0].behavior.move_speed, 0.62);
    assert_eq!(g.enemies[1].behavior.move_speed, 1.28);
    g.enemies[0].health = 1;
    g.single = true;
    g.fight([0., 0.], 0., &[], Combat::default(), true);
    assert_eq!(g.fallen[0].model, 1);
    assert_eq!(g.fallen[0].behavior.move_speed, 0.62);
    assert_eq!(g.enemies[0].behavior.move_speed, 1.28);
    assert_eq!(
        g.enemies.iter().map(|e| e.model).collect::<Vec<_>>(),
        [2, 0]
    );
    g.wave = 2;
    g.spawn(&[[0., -0.8, 1.], [2., -2., 1.], [-2., -2., 1.]]);
    assert!(g.fallen.is_empty());
    assert_eq!(
        g.enemies.iter().map(|e| e.model).collect::<Vec<_>>(),
        [2, 0, 1]
    );
    assert_eq!(CROWD, 258);
}
#[test]
fn rigged_enemies_commit_damage_only_at_reach_and_fall_out_of_play() {
    let mut g = Game {
        life: 100,
        ammo: 30,
        ..Game::default()
    };
    let rules = Combat::default();
    g.spawn(&[[0., -0.8, 1.]]);
    for _ in 0..6 {
        g.fight([0., 0.], 0., &[], rules, true);
    }
    assert_eq!(g.life, 100);
    g.fight([0., 0.], 0., &[], rules, true);
    assert_eq!(g.life, 100 - rules.damage);
    g.enemies[0].health = 1;
    g.single = true;
    g.fight([0., 0.], 0., &[], rules, true);
    assert!(g.enemies.is_empty());
    assert_eq!(g.fallen.len(), 1);
    g.spawn(&[[0., -2., 1.]]);
    assert!(g.fallen.is_empty());
    let phase = g.enemies[0].stride;
    g.fight([0., 0.], 0., &[], rules, true);
    assert_ne!(phase, g.enemies[0].stride);
}

#[test]
fn custom_magazine_reload_and_restart_use_the_project() {
    let mut c = sector();
    let m = c.outbreak.as_mut().unwrap();
    m.configure(
        "Demo",
        Combat {
            magazine: 5,
            max_health: 75,
            reload_seconds: 0.3,
            ..Combat::default()
        },
    );
    m.click();
    m.advance(STEP, [0.0, 12.0], 0.0, &c.obstacles);
    assert_eq!(m.game.ammo, 4);
    m.input(Key::R, true);
    m.advance(0.4, [0.0, 12.0], 0.0, &c.obstacles);
    assert_eq!(m.game.ammo, 5);
    m.game.life = 1;
    m.restart();
    assert_eq!((m.game.ammo, m.game.life), (5, 75));
}

#[test]
fn sector_has_locomotion_cover_and_reload() {
    let mut c = sector();
    assert_eq!(
        c.motion[1] as usize,
        c.props.as_ref().unwrap().vertices.len()
    );
    assert!(!clear([5.0, 10.0], [5.0, 0.0], &c.obstacles, 0.0));
    let m = c.outbreak.as_mut().unwrap();
    let p = [0.0, 12.0];
    m.input(Key::F, true);
    m.advance(0.39, p, 0.0, &c.obstacles);
    assert_eq!(m.game.enemies.len(), 4);
    assert_eq!(m.game.ammo, 27);
    m.input(Key::F, false);
    m.input(Key::R, true);
    m.advance(1.6, p, 0.0, &c.obstacles);
    assert_eq!(m.game.ammo, 30);
    m.pause();
    m.advance(18.0, p, 0.0, &c.obstacles);
    assert_eq!(m.game.life, 100);
    m.input(Key::P, true);
    m.advance(30.0, p, 0.0, &c.obstacles);
    assert_eq!(m.game.life, 0);
    m.restart();
    assert_eq!(m.game.life, 100);
    assert_eq!(m.game.enemies.len(), 5);
}

#[test]
fn optional_pickup_blocks_extraction_until_approached_and_resets() {
    let mut c = sector();
    let m = c.outbreak.as_mut().unwrap();
    m.pickup = Some([0.0, 9.0]);
    m.game.running = true;
    m.game.enemies.clear();
    m.game.wave = m.waves.len() - 1;
    m.advance(STEP, m.exit, 0.0, &c.obstacles);
    assert!(!m.game.won);
    m.advance(STEP, [0.0, 9.0], 0.0, &c.obstacles);
    assert!(m.game.collected);
    m.advance(STEP, m.exit, 0.0, &c.obstacles);
    assert!(m.game.won);
    m.restart();
    assert!(!m.game.collected);
}

#[test]
fn enemies_navigate_to_the_guard_and_exit_unlocks_after_three_waves() {
    let mut c = sector();
    let m = c.outbreak.as_mut().unwrap();
    m.input(Key::F, true);
    let p = [0.0, 12.0];
    for _ in 0..1200 {
        let yaw = m
            .game
            .enemies
            .iter()
            .filter(|e| clear(e.pos, p, &c.obstacles, 0.0))
            .min_by(|a, b| distance(a.pos, p).total_cmp(&distance(b.pos, p)))
            .map_or(0.0, |e| (p[0] - e.pos[0]).atan2(p[1] - e.pos[1]));
        m.advance(STEP, p, yaw, &c.obstacles);
        if m.game.wave == 2 && m.game.enemies.is_empty() {
            break;
        }
    }
    assert_eq!(m.game.wave, 2);
    assert!(m.game.enemies.is_empty());
    assert!(!m.game.won);
    m.advance(STEP, m.exit, 0.0, &c.obstacles);
    assert!(m.game.won);
}

#[test]
fn signal_defers_the_second_wave_and_uses_the_crossing_at_pickup() {
    let mut c = sector();
    let m = c.outbreak.as_mut().unwrap();
    let p = [0., 9.];
    let station = [0., 19.];
    m.waves.truncate(2);
    m.pickup = Some(p);
    m.relay = Some(
        serde_json::from_value(serde_json::json!({
            "stations":[station], "station_radius":1.5, "cover_radius":3.,
            "cues":["a","b","c","d","e","f"]
        }))
        .unwrap(),
    );
    for mode in 0..3 {
        m.restart();
        m.game.running = true;
        m.game.enemies.clear();
        m.advance(5., m.exit, 0., &c.obstacles);
        assert!(m.game.enemies.is_empty() && !m.game.won && !m.game.collected);
        if mode == 0 {
            m.advance(STEP, station, 0., &c.obstacles);
        }
        m.track_world((mode == 1).then_some(p));
        m.advance(STEP, p, 0., &c.obstacles);
        m.track_world(None);
        assert!(m.game.collected);
        m.advance(STEP, m.exit, 0., &c.obstacles);
        if mode == 2 {
            assert_eq!(m.game.wave, 1);
            assert!(!m.game.enemies.is_empty() && !m.game.won);
            m.game.enemies.clear();
            m.advance(STEP, m.exit, 0., &c.obstacles);
        } else {
            assert_eq!(m.game.wave, 0);
        }
        assert!(m.game.won);
    }
}
