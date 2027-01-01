use super::*;

#[test]
fn project_controller_survives_reset_and_changes_the_view() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let (mut project, scene) =
        Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
    project.controller = Some(Controller {
        height: 1.55,
        distance: 3.2,
        shoulder: -0.35,
        pitch: 0.0,
        vertical_fov_deg: 90.0,
        walk_speed: 3.0,
        ..Controller::default()
    });
    let mut s = Session::from_scene(scene, Some(project));
    s.pitch = 0.9;
    s.xz = [5.0, 9.0];
    s.reset_camera();
    let v = s.advance(0.0);
    assert_eq!(s.xz, [0.0, 12.0]);
    assert_eq!(s.pitch, 0.0);
    assert!((v.focal - 1.0).abs() < 0.001);
    assert!((v.basis[0][0] + 0.35).abs() < 0.001);
    assert!((v.basis[0][2] - 15.2).abs() < 0.001);
    s.click();
    s.held[3] = true;
    for _ in 0..10 {
        s.advance(0.05);
    }
    assert!((10.6..10.9).contains(&s.xz[1]));
}

#[test]
fn coastal_walk_reaches_the_pier_and_stops_at_the_drop() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("projects/Costa PlusD/Assets/Paseo.scene.json");
    let coast = coast::Coast::load(&file).unwrap();
    assert!(coast.occupied([-17.0, -50.0], 0.18)); // Mirador
    let mut v = Session::new(0);
    v.xz = [coast.actor_position[0], coast.actor_position[2]];
    v.yaw = std::f32::consts::PI;
    v.coast = Some(coast);
    v.key(Key::W, true);
    for _ in 0..1800 {
        v.tick = Some(Instant::now() - std::time::Duration::from_secs_f32(1.0 / 60.0));
        v.view();
    }
    assert!((-10.0..-9.63).contains(&v.xz[1]), "pier end at {:?}", v.xz);
    assert!((v.coast.as_ref().unwrap().walk_height(v.xz) - 11.01).abs() < 0.001);
    assert_eq!(v.walk_weight, 0.0);
}

#[test]
fn fixed_eye_camera_moves_actor_independently_and_returns_to_follow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let (project, scene) =
        Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
    let mut s = Session::from_scene(scene, Some(project));
    let initial = s.advance(0.0).basis[0];
    assert!(s.toggle_free_camera());
    s.click();
    let position = s.xz;
    s.held[1] = true;
    for _ in 0..8 {
        let v = s.advance(0.05);
        assert_eq!(v.basis[0], initial);
    }
    assert_ne!(s.xz, position);
    assert!(s.actor_delta[3].abs() > 0.1);
    s.held[1] = false;
    assert!(!s.toggle_free_camera());
    assert_ne!(s.advance(0.05).basis[0], initial);
    s.reset_camera();
    assert!(s.free_eye.is_none());
}

#[test]
fn expressive_presentation_keeps_root_controls_and_camera_exact() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let load = || {
        let (project, scene) =
            Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
        Session::from_scene(scene, Some(project))
    };
    let mut a = load();
    let mut b = load();
    a.pose_style = false;
    b.pose_style = true;
    a.click();
    b.click();
    let mut changed = 0;
    for i in 0..240 {
        let mut keys = [false; 8];
        if i < 60 {
            keys[3] = true;
        }
        if (60..120).contains(&i) {
            keys[1] = true;
            keys[4] = true;
        }
        if (180..210).contains(&i) {
            keys[2] = true;
        }
        a.held = keys;
        b.held = keys;
        let va = a.advance(1. / 120.);
        let vb = b.advance(1. / 120.);
        let base = a.presentation_body(false, 0.);
        let upper = b.presentation_body(false, if (120..180).contains(&i) { 0.9 } else { 0. });
        assert_eq!(a.xz, b.xz);
        assert_eq!(a.actor_delta, b.actor_delta);
        assert_eq!(a.velocity, b.velocity);
        assert_eq!(a.walk_time, b.walk_time);
        assert_eq!(a.idle_time, b.idle_time);
        assert_eq!(va.basis, vb.basis);
        assert_eq!(va.focal, vb.focal);
        if base != upper {
            changed += 1;
        }
    }
    assert!(changed > 60);
    b.reset_camera();
    let pose = b.presentation_body(false, 0.);
    assert_eq!(pose, BodyClock::default());
}

#[test]
fn close_shoulder_camera_interpolates_and_preserves_navigation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let (mut project, scene) =
        Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
    project.controller = Some(Controller {
        focus_camera: Some(crate::project::FocusCamera {
            distance: 1.55,
            shoulder: 0.86,
            vertical_fov_deg: 48.0,
        }),
        ..Controller::default()
    });
    let mut s = Session::from_scene(scene, Some(project));
    let before = s.advance(0.0);
    let pos = s.xz;
    s.focus_camera = true;
    let first = s.advance(0.016);
    assert!(first.focal > before.focal);
    assert!(s.focus_mix > 0.0 && s.focus_mix < 1.0);
    for _ in 0..50 {
        s.advance(0.016);
    }
    let after = s.advance(0.016);
    assert!(after.focal > first.focal);
    assert_eq!(s.xz, pos);
    assert!(s.toggle_free_camera());
    let eye = s.free_eye.unwrap();
    assert_eq!(s.advance(0.016).basis[0], eye);
    assert!(!s.toggle_free_camera());
    s.focus_camera = false;
    for _ in 0..60 {
        s.advance(0.016);
    }
    assert!((s.advance(0.016).focal - before.focal).abs() < 0.001);
}
