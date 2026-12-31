//! CPU global-coordinate contract; rendering origin rebasing remains a separate
//! integration. Never cast huge global positions straight to local float32.
#[derive(Debug, Clone, Copy)]
pub struct WorldOrigin {
    pub metres: [f64; 3],
}
impl WorldOrigin {
    pub fn around(eye: [f64; 3], cell: f64) -> Option<Self> {
        if !cell.is_finite() || cell <= 0. || eye.iter().any(|x| !x.is_finite()) {
            return None;
        }
        let metres = eye.map(|x| (x / cell).floor() * cell);
        metres
            .iter()
            .all(|v| v.is_finite())
            .then_some(Self { metres })
    }
    pub fn relative(self, world: [f64; 3], limit: f64) -> Option<[f32; 3]> {
        if !limit.is_finite() || limit <= 0. || limit > 1_048_576. {
            return None;
        }
        let d: [f64; 3] = std::array::from_fn(|i| world[i] - self.metres[i]);
        if d.iter().any(|x| !x.is_finite() || x.abs() > limit) {
            return None;
        }
        Some(d.map(|x| x as f32))
    }
}
#[test]
fn rebase_preserves_centimetres_at_million_metres() {
    let eye = [4_000_000., 180_000., -4_000_000.];
    let origin = WorldOrigin::around(eye, 4096.).unwrap();
    let a = origin.relative(eye, 8192.).unwrap();
    let b = origin
        .relative([eye[0] + 0.01, eye[1] + 0.01, eye[2] + 0.01], 8192.)
        .unwrap();
    for i in 0..3 {
        assert!(((b[i] - a[i]) as f64 - 0.01).abs() < 0.0003);
    }
    assert_eq!(eye[0] as f32, (eye[0] + 0.01) as f32);
    assert!(origin.relative([0.; 3], 8192.).is_none());
}
