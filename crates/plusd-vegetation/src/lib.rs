//! Reproducible world-space vegetation placement and screen-space detail.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

pub const MAX_PLANTS: u32 = 32_768;

#[derive(Clone, Copy)]
pub struct Patch {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub grid: [u16; 2],
    pub scale: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub origin: [f32; 3],
    pub yaw: f32,
    pub scale: f32,
}

impl Patch {
    pub fn is_valid(self) -> bool {
        let [width, depth] = self.grid.map(u32::from);
        width > 0
            && depth > 0
            && width * depth <= MAX_PLANTS
            && self
                .min
                .into_iter()
                .zip(self.max)
                .all(|(min, max)| min < max && (max - min).is_finite())
            && self.scale[0] > 0.0
            && self.scale[0] <= self.scale[1]
            && self.scale[1].is_finite()
    }

    /// Samples one jittered candidate per cell. The caller accepts the surface and returns height.
    pub fn place(
        self,
        seed: u32,
        surface: impl Fn(f32, f32) -> Option<f32>,
    ) -> Result<Vec<Plant>, &'static str> {
        if !self.is_valid() {
            return Err("invalid vegetation patch");
        }
        let [width, depth] = self.grid.map(u32::from);
        let step: [f32; 2] =
            core::array::from_fn(|i| (self.max[i] - self.min[i]) / f32::from(self.grid[i]));
        let mut plants = Vec::with_capacity((width * depth) as usize);
        for z in 0..depth {
            for x in 0..width {
                let state = seed ^ (z * width + x).wrapping_mul(0x9e37_79b9);
                let px = self.min[0] + (x as f32 + 0.1 + 0.8 * unit(state)) * step[0];
                let pz = self.min[1] + (z as f32 + 0.1 + 0.8 * unit(state ^ 0xa9a0_a031)) * step[1];
                if let Some(y) = surface(px, pz).filter(|y| y.is_finite()) {
                    plants.push(Plant {
                        origin: [px, y, pz],
                        yaw: unit(state ^ 0x85eb_ca6b) * core::f32::consts::TAU,
                        scale: self.scale[0]
                            + (self.scale[1] - self.scale[0]) * unit(state ^ 0x7feb_352d),
                    });
                }
            }
        }
        Ok(plants)
    }
}

/// Fraction of impostor coverage over a band from 85% to 115% of the threshold.
pub fn impostor_weight(pixels: f32, threshold: f32) -> f32 {
    if threshold <= 0.0 {
        return 0.0;
    }
    let t = ((1.15 - pixels / threshold) / 0.30).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(mut state: u32) -> f32 {
    state = (state ^ (state >> 16)).wrapping_mul(0x7feb_352d);
    state = (state ^ (state >> 15)).wrapping_mul(0x846c_a68b);
    ((state ^ (state >> 16)) >> 8) as f32 / 16_777_215.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeatable_placement_respects_surface_and_grid_budget() {
        let patch = Patch {
            min: [-10.0, -10.0],
            max: [10.0, 10.0],
            grid: [10, 10],
            scale: [0.5, 2.0],
        };
        let surface = |x: f32, _| (x > 0.0).then_some(x);
        let plants = patch.place(8941, surface).unwrap();
        assert_eq!(plants.len(), 50);
        assert_eq!(plants, patch.place(8941, surface).unwrap());
        assert_ne!(plants, patch.place(8942, surface).unwrap());
        assert!(
            plants
                .iter()
                .all(|plant| plant.origin[0] == plant.origin[1])
        );
        assert!(
            (Patch {
                grid: [200, 200],
                ..patch
            })
            .place(0, surface)
            .is_err()
        );
    }

    #[test]
    fn impostor_blends_only_in_the_transition_band() {
        assert_eq!(impostor_weight(60.0, 90.0), 1.0);
        assert!((impostor_weight(90.0, 90.0) - 0.5).abs() < 0.0001);
        assert_eq!(impostor_weight(120.0, 90.0), 0.0);
        assert_eq!(impostor_weight(60.0, 0.0), 0.0);
    }
}
