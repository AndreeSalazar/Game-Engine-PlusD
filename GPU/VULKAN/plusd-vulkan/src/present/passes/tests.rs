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
