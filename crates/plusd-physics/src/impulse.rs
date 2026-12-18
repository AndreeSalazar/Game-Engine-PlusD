//! A discrete change in momentum, independent from damage and rendering.
#[derive(Clone, Copy, Debug)]
pub struct Impulse([f32; 3]);
impl Impulse {
    /// Normalizes direction, with magnitude expressed in newton-seconds.
    pub fn new(direction: [f32; 3], magnitude: f32) -> Option<Self> {
        let norm = direction[0].hypot(direction[1]).hypot(direction[2]);
        if !norm.is_finite() || norm < 1e-5 || !(0.01..=4000.0).contains(&magnitude) {
            return None;
        }
        Some(Self(direction.map(|axis| axis / norm * magnitude)))
    }

    pub fn delta_velocity(self, mass_kg: f32) -> Option<[f32; 3]> {
        if !(0.5..=20000.0).contains(&mass_kg) {
            return None;
        }
        Some(self.0.map(|axis| axis / mass_kg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_push_moves_heavier_props_less() {
        let f = Impulse::new([5.0, 0.0, 0.0], 400.0).unwrap();
        assert_eq!(f.delta_velocity(100.0), Some([4.0, 0.0, 0.0]));
        assert_eq!(f.delta_velocity(400.0), Some([1.0, 0.0, 0.0]));
        assert!(Impulse::new([0.0; 3], 40.0).is_none());
        assert!(f.delta_velocity(0.0).is_none());
    }
}
