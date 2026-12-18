//! Collider retirement does not change piece IDs, render poses or fracture meshes.
use crate::{Bounds, SleepSupport, Structure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetiredRole {
    Fixed,
    Visual,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyRole {
    Attached,
    Active,
    Sleeping,
    Fixed,
    Visual,
}

impl Structure {
    pub fn body_role(&self, id: usize) -> Option<BodyRole> {
        let b = self.bodies.get(id)?;
        Some(match b.retired {
            Some(RetiredRole::Fixed) => BodyRole::Fixed,
            Some(RetiredRole::Visual) => BodyRole::Visual,
            None if self.is_sleeping(id) => BodyRole::Sleeping,
            None if b.piece.dynamic => BodyRole::Active,
            None => BodyRole::Attached,
        })
    }

    /// Retire only terrain-supported sleepers after the whole fixture settles.
    /// The world supplies the gameplay policy; the solver protects sleep dependencies.
    pub fn retire_rubble(&mut self, select: impl Fn(f32, Bounds) -> Option<RetiredRole>) -> usize {
        if self.rigid3.is_none() || self.support.is_some() || self.moving() != 0 {
            return 0;
        }
        let mut count = 0;
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if !b.piece.dynamic || b.retired.is_some() || b.sleep_on != Some(SleepSupport::Terrain)
            {
                continue;
            }
            let Some(role) = self
                .collider_bounds(i)
                .and_then(|bounds| select(b.volume, bounds))
            else {
                continue;
            };
            if role == RetiredRole::Visual
                && self
                    .bodies
                    .iter()
                    .any(|b| b.sleep_on == Some(SleepSupport::Body(i)))
            {
                continue;
            }
            self.bodies[i].retired = Some(role);
            count += 1;
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CookedPiece, Impulse, Material, Profiles};

    #[test]
    fn support_is_retained_and_only_the_visual_piece_loses_contact() {
        let parts = (0..5)
            .map(|i| {
                let x = i as f32 * 2.0;
                CookedPiece {
                    bounds: Bounds {
                        min: [x, 0.0, 0.0],
                        max: [x + 1.0, 1.0, 1.0],
                    },
                    volume: 1.0,
                    anchored: true,
                }
            })
            .collect::<Vec<_>>();
        let mut wall = Structure::from_cooked(
            &parts,
            &[],
            Material::Masonry,
            Profiles::default(),
            [0.0; 3],
        )
        .unwrap()
        .with_rigid3();
        for i in 0..4 {
            wall.bodies[i].piece.dynamic = true;
            wall.bodies[i].anchored = false;
            wall.bodies[i].sleep_on = Some(SleepSupport::Terrain);
        }
        wall.bodies[3].sleep_on = Some(SleepSupport::Body(2));
        assert_eq!(
            wall.retire_rubble(|_, b| {
                let x = b.center()[0];
                if x < 1.0 {
                    Some(RetiredRole::Fixed)
                } else if x < 5.0 {
                    Some(RetiredRole::Visual)
                } else {
                    None
                }
            }),
            2
        );
        assert_eq!(wall.body_role(2), Some(BodyRole::Sleeping));
        assert_eq!(wall.body_role(3), Some(BodyRole::Sleeping));
        let ray = |site: &Structure, id| {
            site.raycast_collider(id, [2.0 * id as f32 + 0.5, 3.0, 0.5], [0.0, -1.0, 0.0], 4.0)
        };
        assert!(ray(&wall, 0).is_some());
        assert!(ray(&wall, 1).is_none());
        assert!(wall.collider_bounds(0).is_some());
        assert!(wall.collider_bounds(1).is_none());
        assert_eq!(wall.moving(), 0);
        assert_eq!(wall.sleeping(), 2);
        let hit = Impulse::new([1.0, 0.0, 0.0], 430.0).unwrap();
        assert!(!wall.push(0, hit));
        assert!(!wall.push(1, hit));
        assert!(wall.push(2, hit));
        wall.step(|_| Some(0.0), &[]);
        assert_eq!(wall.body_role(3), Some(BodyRole::Active));
        assert_eq!(wall.body_role(0), Some(BodyRole::Fixed));
        assert_eq!(wall.body_role(1), Some(BodyRole::Visual));
    }
}
