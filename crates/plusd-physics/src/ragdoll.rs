//! Short-lived articulated bodies for a flat floor. Metres, Y up, equal masses.
//! Fixed 60 Hz Verlet integration and distance constraints, no scene dependencies.
type V = [f32; 3];
const DT: f32 = 1. / 60.;
#[derive(Clone)]
pub struct Body {
    points: Vec<V>,
    previous: Vec<V>,
    radii: Vec<f32>,
    links: Vec<(usize, usize, f32)>,
}

fn length([x, y, z]: V) -> f32 {
    (x * x + y * y + z * z).sqrt()
}

impl Body {
    /// Triples of centre, velocity and radius. Invalid links and unbounded input are rejected.
    pub fn new(nodes: &[(V, V, f32)], edges: &[[usize; 2]]) -> Option<Self> {
        if !(2..=64).contains(&nodes.len()) || !(1..=256).contains(&edges.len()) {
            return None;
        }
        let mut body = Self {
            points: vec![],
            previous: vec![],
            radii: vec![],
            links: vec![],
        };
        for &(p, v, r) in nodes {
            if !p.iter().all(|x| x.abs() <= 10000.)
                || !v.iter().all(|x| x.abs() <= 50.)
                || !(0.001..=4.).contains(&r)
            {
                return None;
            }
            body.points.push(p);
            body.previous
                .push(core::array::from_fn(|k| p[k] - v[k] * DT));
            body.radii.push(r);
        }
        for &[a, b] in edges {
            let pa = body.points.get(a)?;
            let pb = body.points.get(b)?;
            let rest = length(core::array::from_fn(|i| pa[i] - pb[i]));
            if !(0.001..=16.).contains(&rest) {
                return None;
            }
            body.links.push((a, b, rest));
        }
        Some(body)
    }
    pub fn points(&self) -> &[V] {
        &self.points
    }
    /// One substep. Obstacles are solid vertical columns [min X, min Z, max X, max Z].
    pub fn step(&mut self, walls: &[[f32; 4]]) {
        self.step_with_gravity(walls, crate::gravity::WorldGravity::default())
    }
    pub fn step_with_gravity(&mut self, walls: &[[f32; 4]], gravity: crate::gravity::WorldGravity) {
        for ((p, last), r) in self
            .points
            .iter_mut()
            .zip(&mut self.previous)
            .zip(&self.radii)
        {
            let before = *p;
            let drag = if p[1] <= r + 0.001 { 0.68 } else { 0.992 };
            for k in 0..3 {
                p[k] += (p[k] - last[k]) * drag
            }
            p[1] -= gravity.acceleration() * DT * DT;
            *last = before;
        }
        for _ in 0..6 {
            for &(a, b, rest) in &self.links {
                let delta = core::array::from_fn(|i| self.points[b][i] - self.points[a][i]);
                let weight = 0.5 * (1. - rest / length(delta).max(1e-6));
                for (i, d) in delta.into_iter().enumerate() {
                    self.points[a][i] += weight * d;
                    self.points[b][i] -= weight * d;
                }
            }
            for (p, &r) in self.points.iter_mut().zip(&self.radii) {
                p[1] = p[1].max(r);
                for &[x, z, xx, zz] in walls {
                    let gaps = [p[0] - x + r, xx - p[0] + r, p[2] - z + r, zz - p[2] + r];
                    if gaps.iter().all(|v| *v > 0.) {
                        let mut nearest = 0;
                        for i in 1..4 {
                            if gaps[i] < gaps[nearest] {
                                nearest = i
                            }
                        }
                        p[nearest & 2] = [x - r, xx + r, z - r, zz + r][nearest];
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn falls_conserving_links_and_stops_at_wall() {
        let nodes = [
            ([0., 1., 0.], [2., 0., 0.], 0.1),
            ([0., 1.5, 0.], [4., 0., 0.], 0.1),
        ];
        assert!(Body::new(&nodes, &[[1, 2]]).is_none());
        assert!(Body::new(&nodes, &[[0, 0]]).is_none());
        let mut b = Body::new(&nodes, &[[0, 1]]).unwrap();
        for _ in 0..90 {
            b.step(&[[1., -2., 2., 2.]]);
            for p in b.points() {
                assert!(p[1] >= 0.1 && p[0] <= 0.901)
            }
        }
        let pts = b.points();
        assert!(pts.iter().all(|p| p[1] < 0.13));
        assert!((length(core::array::from_fn(|i| pts[0][i] - pts[1][i])) - 0.5).abs() < 0.01);
    }
}
