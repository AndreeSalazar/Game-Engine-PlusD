//! Host composition oracle: collision stays with plusd-physics; the visual
//! director receives authored interior occupancy from the post-contact body.
use plusd_lvc::rt_baked::{BakeKey, Input, Membership, Policy, Revision, Route, State, Surface};
use plusd_physics::{Bounds, collision::sweep_axis};
fn volume(min: [f32; 3], max: [f32; 3]) -> Bounds {
    Bounds { min, max }
}
fn interior() -> Bounds {
    volume([0.2, 0., 0.2], [9.8, 6., 9.8])
}
fn walls() -> [Bounds; 2] {
    [
        volume([0., 0., 0.], [0.2, 6., 4.]),
        volume([0., 0., 6.], [0.2, 6., 10.]),
    ]
}
fn body(x: f32, z: f32) -> Bounds {
    Bounds::from_center([x, 1., z], [0.3, 0.9, 0.3])
}
fn move_body(b: Bounds, dx: f32) -> Bounds {
    let shift = sweep_axis(b, 0, dx, walls());
    b.translated([shift, 0., 0.])
}
fn membership(b: Bounds) -> Membership {
    if interior().overlaps(b) {
        Membership::Inside
    } else {
        Membership::Outside
    }
}
fn request(b: Bounds, ready: bool) -> Input {
    let revision = Revision {
        sector: 77,
        generation: 12,
    };
    let expected = BakeKey {
        revision,
        lighting_basis: 5,
        recipe: 1,
    };
    let player = b.center().map(f64::from);
    Input {
        expected,
        baked: Some(expected),
        dynamic: ready.then_some(revision),
        surface: Surface::StaticOpaque,
        membership: membership(b),
        interacting: false,
        bounds: [[0., 0., 0.], [10., 6., 10.]],
        player,
        camera: player,
        forecast: Some([player[0] + 3., player[1], player[2]]),
        cut: false,
        dt: 1. / 60.,
    }
}
#[test]
fn wall_contact_is_not_inside_and_doorway_is_inside() {
    let p = Policy::new(5., 20., 32., 0.5).unwrap();
    let mut s = State::default();
    let start = body(-4., 2.);
    let blocked = move_body(start, 8.);
    assert!(blocked.max[0] <= 0.001);
    assert_eq!(membership(blocked), Membership::Outside);
    let result = s.update(p, request(blocked, true));
    assert_eq!(result.route, Route::Dynamic); // near, not inside
    let entered = move_body(body(-4., 5.), 8.);
    assert!(entered.min[0] > 0.2);
    assert_eq!(membership(entered), Membership::Inside);
    assert_eq!(s.update(p, request(entered, true)).route, Route::Dynamic);
    assert_eq!(
        s.update(p, request(entered, false)).route,
        Route::RasterFallback
    );
    // Graphics policy changes never mutate body or colliders.
    assert_eq!(move_body(start, 8.), blocked);
    assert_eq!(move_body(body(-4., 5.), 8.), entered);
}
#[test]
fn walking_through_door_with_streaming_delay_and_exit() {
    let p = Policy::new(5., 20., 32., 0.5).unwrap();
    let mut s = State::default();
    let mut b = body(-45., 5.);
    let mut counts = [0; 4];
    let mut prefetched = false;
    let mut was_inside = false;
    let mut left = false;
    for frame in 0..3000 {
        let step = if frame < 1400 { 0.038 } else { -0.038 };
        b = move_body(b, step);
        let mut i = request(b, prefetched && frame > 360);
        i.forecast = Some([
            i.player[0] + if step > 0. { 4. } else { -4. },
            i.player[1],
            i.player[2],
        ]);
        let d = s.update(p, i);
        if d.request_dynamic {
            prefetched = true;
        }
        let idx = match d.route {
            Route::Baked => 0,
            Route::Hybrid => 1,
            Route::Dynamic => 2,
            Route::RasterFallback => 3,
        };
        counts[idx] += 1;
        if i.membership == Membership::Inside {
            was_inside = true;
            assert_eq!(
                d.route,
                if i.dynamic.is_some() {
                    Route::Dynamic
                } else {
                    Route::RasterFallback
                }
            );
            assert_eq!(d.dynamic_weight, 1.);
            assert!(!d.may_retire_dynamic);
        } else if was_inside {
            left = true;
        }
        if d.may_retire_dynamic {
            assert_eq!(d.route, Route::Baked);
            assert_eq!(d.dynamic_weight, 0.);
            assert!(!d.request_dynamic);
        }
    }
    assert!(was_inside && left && prefetched);
    assert!(counts[..3].iter().all(|&n| n > 0));
    println!(
        "walk 3000 ticks: baked={} hybrid={} dynamic={} fallback={} final_x={}",
        counts[0],
        counts[1],
        counts[2],
        counts[3],
        b.center()[0]
    );
}
#[test]
fn camera_in_room_does_not_move_player_or_fake_membership() {
    let b = body(-60., 5.);
    let mut i = request(b, true);
    i.camera = [5., 2., 5.];
    assert_eq!(i.membership, Membership::Outside);
    assert_eq!(
        State::default()
            .update(Policy::new(5., 20., 32., 0.5).unwrap(), i)
            .route,
        Route::Dynamic
    );
    assert_eq!(membership(b), Membership::Outside);
}
