use super::*;

#[test]
fn rejects_camera_teleport_turn_and_lens_cut() {
    let original = [
        [0.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 1.8],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let mut moved = original;
    moved[0][0] = 0.1;
    assert!(continuous_view(&moved, &original));
    moved[0][0] = 20.0;
    assert!(!continuous_view(&moved, &original));
    moved = original;
    moved[3] = [1.0, 0.0, 0.0, 0.0];
    assert!(!continuous_view(&moved, &original));
    moved = original;
    moved[1][3] = 3.0;
    assert!(!continuous_view(&moved, &original));
}

#[test]
fn validation_clock_uses_frame_identity_and_preserves_other_routes() {
    let seconds =
        |frame| render_seconds(Some(frame), false, 123.0, || panic!("wall clock accessed"));
    assert_eq!(seconds(0), 0.0);
    assert_eq!(seconds(60), 1.0);
    assert_eq!(seconds(107).to_bits(), (107.0_f32 / 60.0).to_bits());
    assert_eq!(seconds(42).to_bits(), seconds(42).to_bits());
    assert!((0..107).all(|i| seconds(i) < seconds(i + 1)));
    assert_eq!(
        render_seconds(None, true, 3.0, || panic!("wall clock accessed")),
        3.0
    );
    assert_eq!(render_seconds(None, false, 3.0, || 2.5), 2.5);
}
