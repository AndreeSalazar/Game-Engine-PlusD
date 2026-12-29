//! Fracture transforms and transient bursts.
use super::Present;

impl<W> Present<W> {
    /// World-layer translations for fracture material IDs 40..103.
    /// The last component indicates whether that piece is visible.
    /// Per body: rest-space pivot XY followed by sin/cos of roll.
    /// Per piece: rest pivot + validity, followed by a unit XYZW quaternion.
    pub fn set_fracture_rigid(
        &mut self,
        poses: &[[[f32; 4]; 2]; crate::pipeline::FRACTURE_PIECES],
    ) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_rigid = Some(*poses);
        }
    }

    pub fn set_fracture_rolls(&mut self, rolls: &[[f32; 4]; crate::pipeline::FRACTURE_PIECES]) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_rolls = Some(*rolls);
        }
    }

    pub fn set_step_snow_burst(&mut self, value: Option<super::super::FractureBurst>) {
        if let Some(t) = self.terrain.as_mut() {
            t.step_snow_burst = value.filter(|b| {
                b.origin.iter().all(|v| v.is_finite())
                    && b.ground.is_finite()
                    && b.snow_cover
                        .is_none_or(|cover| cover.iter().all(|v| (0.0..=1.0).contains(v)))
                    && b.ground <= b.origin[1]
                    && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                    && (0.0..=1.0).contains(&b.boot_hardness)
                    && (0.0..0.48).contains(&b.seconds)
                    && (0.01..=0.45).contains(&b.strength)
            });
        }
    }

    pub fn set_rubble_snow_burst(&mut self, value: Option<super::super::FractureBurst>) {
        if let Some(t) = self.terrain.as_mut() {
            t.rubble_snow_burst = value.filter(|b| {
                b.origin.iter().all(|v| v.is_finite())
                    && b.ground.is_finite()
                    && b.ground <= b.origin[1]
                    && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                    && b.snow_cover
                        .is_none_or(|cover| cover.iter().all(|v| (0.0..=1.0).contains(v)))
                    && (0.0..1.1).contains(&b.seconds)
                    && (0.01..=0.45).contains(&b.strength)
            });
        }
    }

    pub fn set_fracture_poses(&mut self, current: &[[f32; 4]; crate::pipeline::FRACTURE_PIECES]) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_poses = Some(*current);
        }
    }

    pub fn set_fracture_burst(&mut self, value: Option<super::super::FractureBurst>) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_burst = value.filter(|b| {
                b.origin.iter().all(|v| v.is_finite())
                    && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                    && b.ground.is_finite()
                    && b.ground <= b.origin[1]
                    && (0.0..2.5).contains(&b.seconds)
                    && (0.01..=1.0).contains(&b.strength)
            });
        }
    }
}
