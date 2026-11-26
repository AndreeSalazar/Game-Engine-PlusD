/// Analytic fog parameters for world-space raster views.
#[derive(Clone, Copy, Debug)]
pub struct Atmosphere([[f32; 4]; 2]);

impl Atmosphere {
    /// All distances and heights are in meters. Colors are linear RGB.
    pub fn new(
        color: [f32; 3],
        distance: [f32; 2],
        opacity: f32,
        base_height: f32,
        height_falloff: f32,
    ) -> Result<Self, &'static str> {
        if !color
            .into_iter()
            .all(|channel| (0.0..=1.0).contains(&channel))
        {
            return Err("atmosphere color must be linear RGB within 0..1");
        }
        let [start, end] = distance;
        if !start.is_finite() || !end.is_finite() || start < 0.0 || end - start < 1.0 {
            return Err("atmosphere distance requires finite values and at least a 1 m span");
        }
        if !(0.0..=1.0).contains(&opacity)
            || !base_height.is_finite()
            || !(0.0..=1.0).contains(&height_falloff)
        {
            return Err("invalid atmosphere opacity, base height or height falloff");
        }
        Ok(Self([
            [color[0], color[1], color[2], height_falloff],
            [start, end, opacity, base_height],
        ]))
    }

    pub(crate) fn uniforms(self) -> [[f32; 4]; 2] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::Atmosphere;

    #[test]
    fn rejects_profiles_that_cannot_be_used_by_the_shader() {
        let profile =
            |distance, falloff| Atmosphere::new([0.25, 0.5, 0.75], distance, 0.8, 10.0, falloff);
        assert!(profile([12.0, 12.25], 0.1).is_err());
        assert!(profile([30.0, 12.0], 0.1).is_err());
        assert!(profile([0.0, f32::INFINITY], 0.1).is_err());
        assert!(profile([0.0, 100.0], f32::NAN).is_err());
        assert_eq!(
            profile([30.0, 180.0], 0.1).unwrap().uniforms(),
            [[0.25, 0.5, 0.75, 0.1], [30.0, 180.0, 0.8, 10.0]]
        );
    }
}
