//! Presentation-only collision guard. Bounded capsule/probe tests and rigid
//! subtree adjustments on the final displayed matrices, including baked layers.
//! It never writes navigation, a rigid body, actor root position or game state.
use crate::{Director, Matrix};
use alloc::{vec, vec::Vec};
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct BodyCapsule {
    pub joints: [usize; 2],
    pub offsets: [[f32; 3]; 2],
    pub radius: f32,
}
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct LimbCollision {
    pub chain: [usize; 3],
    pub radius: f32,
    pub max_push: f32,
}
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct VisualBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}
/// Explicit forearm/calf pair. Restrict the sampled interval so an intended
/// hand grip or foot contact is not treated as an unwanted intersection.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct LimbPair {
    pub limbs: [usize; 2],
    pub min_t: f32,
    pub max_t: f32,
    pub clearance: f32,
}
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct CollisionRecipe {
    pub body: Vec<BodyCapsule>,
    pub limbs: Vec<LimbCollision>,
    #[cfg_attr(feature = "recipe", serde(default))]
    pub boxes: Vec<VisualBox>,
    #[cfg_attr(feature = "recipe", serde(default))]
    pub pairs: Vec<LimbPair>,
    pub iterations: u32,
    pub slop: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct CollisionFrame {
    pub origin: [f32; 3],
    pub yaw: f32,
}
impl CollisionFrame {
    fn world(self, p: Vec3) -> Vec3 {
        Vec3::from_array(self.origin) + Quat::from_rotation_y(self.yaw) * p
    }
    fn model_vector(self, v: Vec3) -> Vec3 {
        Quat::from_rotation_y(-self.yaw) * v
    }
    fn valid(self) -> bool {
        Vec3::from_array(self.origin).is_finite() && self.yaw.is_finite()
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Penetration {
    pub count: u32,
    pub total: f32,
    pub max: f32,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CollisionReport {
    pub before: Penetration,
    pub after: Penetration,
    pub accepted: u32,
    pub rejected: u32,
}
#[derive(Clone, Copy)]
struct BoundBody {
    joints: [usize; 2],
    local: [Vec3; 2],
    radius: f32,
}
struct Limb {
    spec: LimbCollision,
    mask: Vec<u8>,
}
#[derive(Clone, Copy)]
struct Hit {
    depth: f32,
    normal: Vec3,
    t: f32,
}
pub struct PoseCollision {
    body: Vec<BoundBody>,
    limbs: Vec<Limb>,
    boxes: Vec<VisualBox>,
    pairs: Vec<LimbPair>,
    iterations: u32,
    slop: f32,
    backup: Vec<Matrix>,
    changed: Vec<bool>,
}
fn pos(p: &Matrix) -> Vec3 {
    Vec3::new(p[3][0], p[3][1], p[3][2])
}
fn local_to_model(p: &Matrix, v: Vec3) -> Vec3 {
    Mat4::from_cols_array_2d(p).transform_point3(v)
}
fn closest(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let v = b - a;
    let n = v.length_squared();
    if n < 1e-10 {
        a
    } else {
        a + v * ((p - a).dot(v) / n).clamp(0., 1.)
    }
}
fn capsule_hit(p: Vec3, a: Vec3, b: Vec3, r: f32) -> Option<(f32, Vec3)> {
    let q = closest(p, a, b);
    let v = p - q;
    let n = v.length();
    if n >= r {
        return None;
    }
    Some((r - n, v.try_normalize().unwrap_or(Vec3::X)))
}
fn box_hit(p: Vec3, b: VisualBox, r: f32) -> Option<(f32, Vec3)> {
    let lo = Vec3::from_array(b.min);
    let hi = Vec3::from_array(b.max);
    let q = p.clamp(lo, hi);
    let delta = p - q;
    let len = delta.length();
    if len > 1e-6 {
        return (len < r).then(|| (r - len, delta / len));
    }
    let mut depth = f32::INFINITY;
    let mut normal = Vec3::X;
    for i in 0..3 {
        let a = p[i] - lo[i];
        let b = hi[i] - p[i];
        if a < depth {
            depth = a;
            normal = Vec3::ZERO;
            normal[i] = -1.;
        }
        if b < depth {
            depth = b;
            normal = Vec3::ZERO;
            normal[i] = 1.;
        }
    }
    Some((r + depth.max(0.), normal))
}
fn valid_pose(p: &Matrix) -> bool {
    p.iter().flatten().all(|x| x.is_finite())
        && p[0][3].abs() < 1e-5
        && p[1][3].abs() < 1e-5
        && p[2][3].abs() < 1e-5
        && (p[3][3] - 1.).abs() < 1e-5
}
fn is_descendant(d: &Director, root: usize, mut i: usize) -> bool {
    for _ in 0..d.pose().len() {
        if i == root {
            return true;
        }
        let Some(Some(p)) = d.joint_parent(i) else {
            return false;
        };
        i = p;
    }
    false
}
impl PoseCollision {
    pub fn new(d: &Director, r: CollisionRecipe) -> Result<Self, &'static str> {
        let n = d.pose().len();
        if n == 0
            || n > 512
            || r.body.len() > 32
            || r.limbs.len() > 8
            || r.boxes.len() > 128
            || !(1..=4).contains(&r.iterations)
            || !(0. ..=0.03).contains(&r.slop)
        {
            return Err("collision budget or slop");
        }
        let bind = d.bind_pose()?;
        let mut body = Vec::with_capacity(r.body.len());
        for b in r.body {
            if !(0.005..=1.).contains(&b.radius) || b.joints.iter().any(|j| *j >= n) {
                return Err("invalid body capsule");
            }
            let mut local = [Vec3::ZERO; 2];
            for (i, o) in local.iter_mut().enumerate() {
                let m = Mat4::from_cols_array_2d(&bind[b.joints[i]]);
                let offset = Vec3::from_array(b.offsets[i]);
                if !offset.is_finite() || offset.length() > 2. || m.determinant().abs() < 1e-9 {
                    return Err("invalid capsule bind");
                }
                *o = m
                    .inverse()
                    .transform_point3(pos(&bind[b.joints[i]]) + offset);
                if !o.is_finite() {
                    return Err("invalid capsule offset");
                }
            }
            body.push(BoundBody {
                joints: b.joints,
                local,
                radius: b.radius,
            });
        }
        let mut limbs = Vec::new();
        for l in r.limbs {
            let [a, b, c] = l.chain;
            if a >= n
                || d.joint_parent(b) != Some(Some(a))
                || d.joint_parent(c) != Some(Some(b))
                || !(0.005..=0.3).contains(&l.radius)
                || !(0.001..=0.25).contains(&l.max_push)
            {
                return Err("invalid collision limb");
            }
            let mut mask = vec![0; n];
            for (i, out) in mask.iter_mut().enumerate() {
                if is_descendant(d, a, i) {
                    *out = 1;
                }
                if is_descendant(d, b, i) {
                    *out = 2;
                }
                if is_descendant(d, c, i) {
                    *out = 3;
                }
            }
            if limbs
                .iter()
                .any(|old: &Limb| old.mask.iter().zip(&mask).any(|(&x, &y)| x > 0 && y > 0))
            {
                return Err("overlapping correction limbs");
            }
            if body.iter().any(|b| b.joints.iter().any(|&j| mask[j] > 0)) {
                return Err("body capsule belongs to corrected limb");
            }
            limbs.push(Limb { spec: l, mask });
        }
        if r.pairs.len() > 16 {
            return Err("limb pair limit");
        }
        for (i, p) in r.pairs.iter().enumerate() {
            if p.limbs[0] >= limbs.len()
                || p.limbs[1] >= limbs.len()
                || p.limbs[0] >= p.limbs[1]
                || !(0. ..=0.9).contains(&p.min_t)
                || !(p.min_t..=1.).contains(&p.max_t)
                || !(0.005..=0.3).contains(&p.clearance)
                || r.pairs[..i].iter().any(|q| q.limbs == p.limbs)
            {
                return Err("invalid limb pair");
            }
        }
        for b in &r.boxes {
            if !b.min.iter().chain(&b.max).all(|v| v.is_finite())
                || (0..3).any(|i| b.max[i] <= b.min[i])
            {
                return Err("invalid visual box");
            }
        }
        Ok(Self {
            body,
            limbs,
            boxes: r.boxes,
            pairs: r.pairs,
            iterations: r.iterations,
            slop: r.slop,
            backup: vec![[[0.; 4]; 4]; n],
            changed: vec![false; n],
        })
    }
    pub fn changed(&self) -> &[bool] {
        &self.changed
    }
    fn query(
        &self,
        pose: &[Matrix],
        frame: Option<CollisionFrame>,
        only: Option<usize>,
    ) -> (Penetration, Option<(usize, Hit)>) {
        let mut report = Penetration::default();
        let mut worst: Option<(usize, Hit)> = None;
        let mut record = |i, depth: f32, normal: Vec3, t: f32| {
            let depth = (depth - self.slop).max(0.);
            if depth <= 0. {
                return;
            }
            report.count += 1;
            report.total += depth;
            report.max = report.max.max(depth);
            if worst.is_none_or(|(_, h)| depth > h.depth) {
                worst = Some((i, Hit { depth, normal, t }));
            }
        };
        for (i, l) in self.limbs.iter().enumerate() {
            if only.is_some_and(|j| i != j) {
                continue;
            }
            let b = pos(&pose[l.spec.chain[1]]);
            let c = pos(&pose[l.spec.chain[2]]);
            for t in [0.5, 0.75, 1.] {
                let p = b.lerp(c, t);
                for body in &self.body {
                    let a = local_to_model(&pose[body.joints[0]], body.local[0]);
                    let q = local_to_model(&pose[body.joints[1]], body.local[1]);
                    if let Some((d, n)) = capsule_hit(p, a, q, l.spec.radius + body.radius) {
                        record(i, d, n, t);
                    }
                }
                for pair in &self.pairs {
                    if !(pair.min_t..=pair.max_t).contains(&t) {
                        continue;
                    }
                    let [a, b] = pair.limbs;
                    let other = if a == i {
                        b
                    } else if b == i {
                        a
                    } else {
                        continue;
                    };
                    // Global metric counts the ordered pair once; per-limb search
                    // can still propose either limb as the correction candidate.
                    if only.is_none() && i != a {
                        continue;
                    }
                    let q = &self.limbs[other].spec.chain;
                    let elbow = pos(&pose[q[1]]);
                    let wrist = pos(&pose[q[2]]);
                    if let Some((d, n)) = capsule_hit(
                        p,
                        elbow.lerp(wrist, pair.min_t),
                        elbow.lerp(wrist, pair.max_t),
                        pair.clearance,
                    ) {
                        record(i, d, n, t);
                    }
                }
                if let Some(f) = frame {
                    let w = f.world(p);
                    for &b in &self.boxes {
                        if let Some((depth, n)) = box_hit(w, b, l.spec.radius) {
                            record(i, depth, f.model_vector(n), t);
                        }
                    }
                }
            }
        }
        (report, worst)
    }
    pub fn measure(
        &self,
        pose: &[Matrix],
        frame: Option<CollisionFrame>,
    ) -> Result<Penetration, &'static str> {
        if pose.len() != self.changed.len()
            || !pose.iter().all(valid_pose)
            || frame.is_some_and(|f| !f.valid())
        {
            return Err("invalid collision pose");
        }
        Ok(self.query(pose, frame, None).0)
    }
    pub fn correct(
        &mut self,
        pose: &mut [Matrix],
        frame: Option<CollisionFrame>,
    ) -> Result<CollisionReport, &'static str> {
        let before = self.measure(pose, frame)?;
        let mut report = CollisionReport {
            before,
            after: before,
            ..CollisionReport::default()
        };
        self.changed.fill(false);
        if before.count == 0 {
            return Ok(report);
        }
        let mut moved = [0f32; 8];
        for _ in 0..self.iterations {
            let mut progressed = false;
            for (i, moved_by_limb) in moved.iter_mut().enumerate().take(self.limbs.len()) {
                let (_, hit) = self.query(pose, frame, Some(i));
                let Some((_, hit)) = hit else { continue };
                let limit = (self.limbs[i].spec.max_push - *moved_by_limb).max(0.);
                if limit < 1e-4 {
                    continue;
                }
                let push = (hit.depth / hit.t.max(0.5) + 0.002).min(limit);
                if push <= 0. {
                    continue;
                }
                let prior = self.query(pose, frame, None).0;
                self.backup.copy_from_slice(pose);
                let mut success = false;
                for scale in [1., 0.5] {
                    pose.copy_from_slice(&self.backup);
                    if adjust(pose, &self.limbs[i], hit.normal * push * scale).is_err() {
                        continue;
                    }
                    let now = self.query(pose, frame, None).0;
                    if now.total + 1e-6 < prior.total
                        && now.max <= prior.max + 0.001
                        && pose.iter().all(valid_pose)
                    {
                        for (j, &v) in self.limbs[i].mask.iter().enumerate() {
                            if v > 0 && pose[j] != self.backup[j] {
                                self.changed[j] = true;
                            }
                        }
                        *moved_by_limb += push * scale;
                        report.accepted += 1;
                        progressed = true;
                        success = true;
                        break;
                    }
                }
                if !success {
                    pose.copy_from_slice(&self.backup);
                    report.rejected += 1;
                }
            }
            if !progressed {
                break;
            }
        }
        report.after = self.query(pose, frame, None).0;
        Ok(report)
    }
}
fn rotate(m: &mut Matrix, q: Quat, pivot: Vec3) {
    let x = Mat4::from_rotation_translation(q, pivot - q * pivot) * Mat4::from_cols_array_2d(m);
    *m = x.to_cols_array_2d();
}
fn adjust(pose: &mut [Matrix], limb: &Limb, push: Vec3) -> Result<(), &'static str> {
    let [a, b, c] = limb.spec.chain;
    let root = pos(&pose[a]);
    let elbow = pos(&pose[b]);
    let wrist = pos(&pose[c]);
    let upper = elbow - root;
    let lower = wrist - elbow;
    let l1 = upper.length();
    let l2 = lower.length();
    if l1 < 1e-5 || l2 < 1e-5 {
        return Err("degenerate limb");
    }
    let target = wrist + push;
    let aim = target - root;
    let axis = aim.try_normalize().unwrap_or(upper / l1);
    let epsilon = (l1.min(l2) * 0.0001).max(1e-6);
    let len = aim
        .length()
        .clamp((l1 - l2).abs() + epsilon, l1 + l2 - epsilon);
    let project = |v: Vec3| v - axis * v.dot(axis);
    let pole = project(elbow - root + push * 1.4)
        .try_normalize()
        .or_else(|| project(elbow - root).try_normalize())
        .or_else(|| axis.cross(Vec3::X).try_normalize())
        .or_else(|| axis.cross(Vec3::Y).try_normalize())
        .ok_or("invalid collision pole")?;
    let x = (len * len + l1 * l1 - l2 * l2) / (2. * len);
    let y = libm::sqrtf((l1 * l1 - x * x).max(0.));
    let knee = root + axis * x + pole * y;
    let end = root + axis * len;
    let q1 = Quat::from_rotation_arc(upper / l1, (knee - root).normalize());
    let q2 = Quat::from_rotation_arc((q1 * lower).normalize(), (end - knee).normalize());
    let q3 = (q2 * q1).conjugate();
    if !q1.is_finite() || !q2.is_finite() || !q3.is_finite() {
        return Err("invalid correction rotation");
    }
    for (m, &k) in pose.iter_mut().zip(&limb.mask) {
        if k > 0 {
            rotate(m, q1, root);
        }
        if k >= 2 {
            rotate(m, q2, knee);
        }
        if k == 3 {
            rotate(m, q3, end);
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};
    fn rig() -> Director {
        let make = |parent, translation| Node {
            parent,
            rest: Transform {
                translation,
                rotation: [0., 0., 0., 1.],
                scale: 1.,
            },
        };
        let nodes = vec![
            make(None, [0., 0., 0.]),
            make(Some(0), [0., 1., 0.]),
            make(Some(0), [0.45, 1., 0.]),
            make(Some(2), [-0.22, 0., 0.]),
            make(Some(3), [-0.13, 0., 0.]),
            make(Some(4), [0.01, 0., 0.]),
        ];
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![[0.; 3]; 2]),
            interpolation: Interpolation::Linear,
        };
        Director::new(Animator::new(nodes, vec![vec![track]]).unwrap())
    }
    #[test]
    fn correction_is_bounded_preserves_root_and_lengths() {
        let d = rig();
        let mut s = PoseCollision::new(
            &d,
            CollisionRecipe {
                body: vec![BodyCapsule {
                    joints: [1, 1],
                    offsets: [[0.; 3]; 2],
                    radius: 0.12,
                }],
                limbs: vec![LimbCollision {
                    chain: [2, 3, 4],
                    radius: 0.045,
                    max_push: 0.12,
                }],
                boxes: vec![],
                pairs: vec![],
                iterations: 4,
                slop: 0.001,
            },
        )
        .unwrap();
        let mut p = d.pose().to_vec();
        let root = p[0];
        let body = p[1];
        let before = s.measure(&p, None).unwrap();
        let result = s.correct(&mut p, None).unwrap();
        assert!(before.total > 0.);
        assert!(result.after.total < before.total, "{result:?}");
        assert_eq!(p[0], root);
        assert_eq!(p[1], body);
        assert!((pos(&p[2]).distance(pos(&p[3])) - 0.22).abs() < 1e-4);
        assert!((pos(&p[3]).distance(pos(&p[4])) - 0.13).abs() < 1e-4);
        assert!(!s.changed()[0] && !s.changed()[1]);
    }
    #[test]
    fn world_box_and_clean_identity() {
        let d = rig();
        let mut s = PoseCollision::new(
            &d,
            CollisionRecipe {
                body: vec![],
                limbs: vec![LimbCollision {
                    chain: [2, 3, 4],
                    radius: 0.04,
                    max_push: 0.12,
                }],
                boxes: vec![VisualBox {
                    min: [0.05, 0.9, -0.1],
                    max: [0.16, 1.1, 0.1],
                }],
                pairs: vec![],
                iterations: 3,
                slop: 0.001,
            },
        )
        .unwrap();
        let mut p = d.pose().to_vec();
        let old = p.clone();
        assert_eq!(s.correct(&mut p, None).unwrap().before.count, 0);
        assert_eq!(p, old);
        let f = CollisionFrame {
            origin: [0.; 3],
            yaw: 0.,
        };
        let report = s.correct(&mut p, Some(f)).unwrap();
        assert!(report.before.count > 0);
        assert!(report.after.total <= report.before.total);
        assert_eq!(p[0], old[0]);
    }
}
