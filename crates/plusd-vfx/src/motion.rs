//! Fixed-step cosmetic integration against a horizontal floor proxy.
//! No scene, GPU or damage dependencies.
use crate::Vec3;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    pub contacted: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    pub height: f32,
    pub restitution: f32,
    pub friction: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    dt: f32,
    attenuation: f32,
    gravity: f32,
    floor: Floor,
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: Vec3, k: f32) -> Vec3 {
    a.map(|x| x * k)
}
impl Step {
    pub fn new(hz: u16, gravity: f32, drag: f32, floor: Floor) -> Option<Self> {
        if !(15..=240).contains(&hz)
            || !(0.0..=60.).contains(&gravity)
            || !(0.0..=20.).contains(&drag)
            || !floor.height.is_finite()
            || !(0.0..=1.).contains(&floor.restitution)
            || !(0.0..=1.).contains(&floor.friction)
        {
            return None;
        }
        let dt = 1. / f32::from(hz);
        Some(Self {
            dt,
            attenuation: (-drag * dt).exp(),
            gravity,
            floor,
        })
    }
    pub fn advance(self, b: &mut Body, force: Vec3) -> Result<Option<Vec3>, InvalidBody> {
        if !(0.0..=10.).contains(&b.radius)
            || !b
                .position
                .iter()
                .chain(&b.velocity)
                .chain(&force)
                .all(|x| x.is_finite() && x.abs() < 1.0e7)
        {
            return Err(InvalidBody);
        }
        let old = b.position;
        b.velocity = scale(
            add(
                b.velocity,
                scale(add(force, [0., -self.gravity, 0.]), self.dt),
            ),
            self.attenuation,
        );
        b.position = add(b.position, scale(b.velocity, self.dt));
        let floor = self.floor.height + b.radius;
        if b.position[1] < floor {
            let u = ((old[1] - floor) / (old[1] - b.position[1]).max(1e-6)).clamp(0., 1.);
            let mut hit = add(old, scale(sub(b.position, old), u));
            hit[1] = floor;
            b.position[1] = floor;
            if b.velocity[1] < 0. {
                b.velocity[1] = -b.velocity[1] * self.floor.restitution;
                b.velocity[0] *= 1. - self.floor.friction;
                b.velocity[2] *= 1. - self.floor.friction;
                if b.velocity[1] < 0.1 {
                    b.velocity[1] = 0.;
                }
            }
            if !b.contacted {
                b.contacted = true;
                return Ok(Some(hit));
            }
        }
        Ok(None)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidBody;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_step_first_contact_and_no_penetration() {
        let floor = Floor {
            height: 0.006,
            restitution: 0.24,
            friction: 0.48,
        };
        let step = Step::new(120, 9.81, 0.65, floor).unwrap();
        let mut b = Body {
            position: [0., 2., 0.],
            velocity: [0.2, 0., 0.],
            radius: 0.04,
            contacted: false,
        };
        let mut count = 0;
        for _ in 0..480 {
            if let Some(p) = step.advance(&mut b, [0.; 3]).unwrap() {
                count += 1;
                assert!((p[1] - 0.046).abs() < 1e-6)
            }
            assert!(b.position[1] >= 0.046 - 1e-6);
        }
        assert_eq!(count, 1);
    }
    #[test]
    fn invalid_profiles_refused() {
        let f = Floor {
            height: 0.,
            restitution: 0.2,
            friction: 0.3,
        };
        assert!(Step::new(0, 9.81, 0.5, f).is_none());
        assert!(Step::new(120, f32::NAN, 0.5, f).is_none());
        assert!(Step::new(120, 9.81, -1., f).is_none());
    }
}
