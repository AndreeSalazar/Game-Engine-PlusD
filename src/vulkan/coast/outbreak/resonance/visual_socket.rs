//! Visual attachment from the actual displayed skin palette. No simulation input.
use super::{Pulse, V};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    joint: usize,
    mount: [[f32; 4]; 3],
    hands: [usize; 2],
    palms: [V; 2],
}
impl Recipe {
    pub(super) fn valid_for_joints(&self, joints: usize) -> bool {
        self.valid() && self.joint < joints && self.hands.iter().all(|&i| i < joints)
    }
    pub(super) fn valid(&self) -> bool {
        self.joint < 512
            && self.hands.iter().all(|&i| i < 512)
            && self
                .mount
                .iter()
                .flatten()
                .chain(self.palms.iter().flatten())
                .all(|v| v.abs() <= 8.)
            && (0..3).all(|i| {
                let len = self.mount.iter().map(|r| r[i] * r[i]).sum::<f32>();
                (0.0625..=4.).contains(&len)
            })
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Snapshot {
    rows: [[f32; 4]; 3],
    hands: [V; 2],
}
fn point(row: &[f32; 12], p: V, w: f32) -> V {
    std::array::from_fn(|i| {
        row[i * 4] * p[0] + row[i * 4 + 1] * p[1] + row[i * 4 + 2] * p[2] + row[i * 4 + 3] * w
    })
}
fn rotate(v: V, yaw: f32) -> V {
    let (s, c) = yaw.sin_cos();
    [c * v[0] + s * v[2], v[1], c * v[2] - s * v[0]]
}
fn world(v: V, origin: V, yaw: f32, w: f32) -> V {
    let v = rotate(v, yaw);
    std::array::from_fn(|i| v[i] + origin[i] * w)
}
impl Snapshot {
    fn from_palette(r: &Recipe, rows: &[[f32; 12]], origin: V, yaw: f32) -> Option<Self> {
        let row = rows.get(r.joint)?;
        let columns: [V; 4] = std::array::from_fn(|j| {
            let w = if j == 3 { 1. } else { 0. };
            let v = std::array::from_fn(|i| r.mount[i][j]);
            world(point(row, v, w), origin, yaw, w)
        });
        let out: [[f32; 4]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| columns[j][i]));
        let mut hands = [[0.; 3]; 2];
        for (i, v) in hands.iter_mut().enumerate() {
            *v = world(
                point(rows.get(r.hands[i])?, r.palms[i], 1.),
                origin,
                yaw,
                1.,
            );
        }
        out.iter()
            .flatten()
            .chain(hands.iter().flatten())
            .all(|x| x.is_finite())
            .then_some(Self { rows: out, hands })
    }
    fn transform(self, p: V, w: f32) -> V {
        std::array::from_fn(|i| {
            self.rows[i][0] * p[0]
                + self.rows[i][1] * p[1]
                + self.rows[i][2] * p[2]
                + self.rows[i][3] * w
        })
    }
}
impl Pulse {
    pub(in super::super) fn separates_visuals(&self) -> bool {
        self.presentation
            .as_ref()
            .is_some_and(|p| p.visual_socket.is_some())
    }
    pub(in super::super) fn update_visual_socket(
        &mut self,
        rows: &[[f32; 12]],
        origin: V,
        yaw: f32,
        ammo: u8,
    ) -> bool {
        let next = self
            .presentation
            .as_ref()
            .and_then(|p| p.visual_socket.as_ref())
            .and_then(|r| Snapshot::from_palette(r, rows, origin, yaw));
        let changed = self.visual_socket != next;
        self.visual_socket = next;
        // A detached prop can still be moving while the support pose is held.
        // Only refresh this independent layer, never the resident crowd.
        (self.continuous_grip() && (self.active() || self.companion_phase(0.).is_some()))
            || changed
                && (self.active()
                    || (self.companion_phase(0.).is_some() && self.visual_weight(0.) > 0.)
                    || self.hungry(ammo))
    }
    pub(super) fn visual_weight(&self, alpha: f32) -> f32 {
        if self.visual_socket.is_none() {
            return 0.;
        }
        if self.active() {
            return self.grip.as_ref().map_or(0., |g| 1. - g.free(self, alpha));
        }
        self.companion_attachment_weight(alpha)
    }
    pub(super) fn visual_point(&self, authored: V, original: V, w: f32, weight: f32) -> V {
        let Some(s) = self.visual_socket else {
            return original;
        };
        if weight <= 0. {
            return original;
        }
        let next = s.transform(authored, w);
        std::array::from_fn(|i| original[i] + (next[i] - original[i]) * weight)
    }
    pub(super) fn visual_palm(&self, i: usize, original: V) -> V {
        self.visual_socket
            .and_then(|s| s.hands.get(i).copied())
            .unwrap_or(original)
    }
}
#[cfg(test)]
#[test]
fn socket_uses_final_skin_rows_and_world_orientation() {
    let r = Recipe {
        joint: 0,
        mount: [[1., 0., 0., 0.2], [0., 1., 0., 0.], [0., 0., 1., 0.]],
        hands: [0, 0],
        palms: [[0.; 3]; 2],
    };
    let rows = [[1., 0., 0., 0.3, 0., 1., 0., 0.5, 0., 0., 1., -0.1]];
    let s = Snapshot::from_palette(&r, &rows, [4., 0., 5.], core::f32::consts::FRAC_PI_2).unwrap();
    let p = s.transform([0.; 3], 1.);
    assert!((p[0] - 3.9).abs() < 1e-5 && (p[1] - 0.5).abs() < 1e-5 && (p[2] - 4.5).abs() < 1e-5);
    let n = s.transform([1., 0., 0.], 0.);
    assert!(n[0].abs() < 1e-5 && (n[2] + 1.).abs() < 1e-5);
}
