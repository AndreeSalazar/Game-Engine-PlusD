//! Gravity/load quantities for games. World gravity and a fictional body-local
//! field are independent, mass stays constant. No structural-engineering model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldGravity(f32);
impl Default for WorldGravity {
    fn default() -> Self {
        Self(9.81)
    }
}
impl WorldGravity {
    pub fn new(m_s2: f32) -> Option<Self> {
        (0.25..=30.).contains(&m_s2).then_some(Self(m_s2))
    }
    pub fn acceleration(self) -> f32 {
        self.0
    }
    /// A bounded, body-local counter-field. Never changes global gravity or mass.
    pub fn personal(self, scale: f32) -> Option<f32> {
        (0.15..=1.).contains(&scale).then_some(self.0 * scale)
    }
    /// Idealized free-fall energy, no aerodynamic drag. Pressure is static; energy
    /// per area is distinct and must not be treated as impact pressure.
    pub fn load(self, mass_kg: f32, contact_area_m2: f32, height_m: f32) -> Option<Load> {
        if !(0.001..=1.0e9).contains(&mass_kg)
            || !(0.001..=1.0e6).contains(&contact_area_m2)
            || !(0.0..=1.0e5).contains(&height_m)
        {
            return None;
        }
        let weight_n = mass_kg * self.0;
        let energy_j = weight_n * height_m;
        Some(Load {
            weight_n,
            static_pressure_kpa: weight_n / contact_area_m2 / 1000.,
            drop_energy_j: energy_j,
            energy_per_area_j_m2: energy_j / contact_area_m2,
            ideal_speed_m_s: (2. * self.0 * height_m).sqrt(),
        })
    }
    /// For equal initial upward speed and same start/end elevation, constant local
    /// gravity gives an idealized airtime and apex. Not a gameplay controller.
    pub fn jump(self, scale: f32, initial_up_m_s: f32) -> Option<Jump> {
        let g = self.personal(scale)?;
        if !(0.0..=12.).contains(&initial_up_m_s) {
            return None;
        }
        Some(Jump {
            effective_g: g,
            apex_m: initial_up_m_s * initial_up_m_s / (2. * g),
            airtime_s: 2. * initial_up_m_s / g,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Load {
    pub weight_n: f32,
    pub static_pressure_kpa: f32,
    pub drop_energy_j: f32,
    pub energy_per_area_j_m2: f32,
    pub ideal_speed_m_s: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Jump {
    pub effective_g: f32,
    pub apex_m: f32,
    pub airtime_s: f32,
}
/// Artist-authored, dimensionally labelled fictional ground response; static
/// load only, quasi-static monotonic saturation, not FEM nor validated materials.
#[derive(Clone, Copy, Debug)]
pub struct GroundProfile {
    pub capacity_kpa_game: f32,
    pub depth_limit_m: f32,
    pub crack_ratio: f32,
    pub max_cracks: u8,
    pub elastic_m: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct GroundResponse {
    pub elastic_m: f32,
    pub permanent_m: f32,
    pub marks: u8,
}
impl GroundProfile {
    pub fn response(self, load: Load) -> Option<GroundResponse> {
        if !(0.01..=1.0e6).contains(&self.capacity_kpa_game)
            || !(0.0..=10.).contains(&self.depth_limit_m)
            || !(0.1..=100.).contains(&self.crack_ratio)
            || self.max_cracks > 32
            || !(0.0..=1.).contains(&self.elastic_m)
            || !load.static_pressure_kpa.is_finite()
            || load.static_pressure_kpa < 0.
        {
            return None;
        }
        let ratio = load.static_pressure_kpa / self.capacity_kpa_game;
        let excess = (ratio - 1.).max(0.);
        let marks = ((ratio - self.crack_ratio).max(0.) * 1.8 + 0.001)
            .floor()
            .min(self.max_cracks as f32) as u8;
        Some(GroundResponse {
            elastic_m: self.elastic_m * ratio.min(1.),
            permanent_m: self.depth_limit_m * (1. - (-excess * 0.52).exp()),
            marks,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn height_changes_energy_not_weight() {
        let g = WorldGravity::default();
        let a = g.load(10., 1., 0.25).unwrap();
        let b = g.load(10., 1., 3.).unwrap();
        assert_eq!(a.weight_n, b.weight_n);
        assert_eq!(a.static_pressure_kpa, b.static_pressure_kpa);
        assert!((b.drop_energy_j / a.drop_energy_j - 12.).abs() < 0.0001);
        assert!(
            (g.load(10., 2., 3.).unwrap().static_pressure_kpa / b.static_pressure_kpa - 0.5).abs()
                < 0.0001
        );
    }
    #[test]
    fn personal_field_does_not_alter_world() {
        let g = WorldGravity::default();
        let a = g.jump(1., 3.6).unwrap();
        let b = g.jump(0.28, 3.6).unwrap();
        assert!(b.apex_m > a.apex_m && b.airtime_s > a.airtime_s);
        assert_eq!(g, WorldGravity::default());
        assert!(g.personal(0.).is_none());
        assert!(WorldGravity::new(f32::NAN).is_none());
    }
    #[test]
    fn artist_ground_matches_monotonic_reference() {
        let g = WorldGravity::default();
        let p = GroundProfile {
            capacity_kpa_game: 18.,
            depth_limit_m: 0.58,
            crack_ratio: 3.2,
            max_cracks: 3,
            elastic_m: 0.012,
        };
        let a = p.response(g.load(80., 1., 0.).unwrap()).unwrap();
        let b = p.response(g.load(8000., 1., 0.).unwrap()).unwrap();
        let c = p.response(g.load(100000., 1., 0.).unwrap()).unwrap();
        assert_eq!(a.permanent_m, 0.);
        assert!(b.permanent_m > a.permanent_m && c.permanent_m > b.permanent_m);
        assert!((b.permanent_m - 0.4789).abs() < 0.0002);
        assert_eq!((a.marks, b.marks, c.marks), (0, 2, 3));
        assert!(g.load(10., 0., 3.).is_none());
    }
}
