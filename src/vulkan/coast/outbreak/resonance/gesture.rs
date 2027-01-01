//! One visual decision per cast. The impact query still uses live positions and cover.
use super::{Enemy, Game, Point, Pulse, RETURN, V, Wall, clear, distance, smooth};
#[cfg(test)]
mod tests;
mod wave;
#[derive(Default)]
pub(super) struct Gesture {
    pub(super) slot: usize,
    casts: u32,
    size: f32,
    pub(super) bias: f32,
    pub(super) origin: Point,
    pub(super) heading: f32,
    pub(super) contacts: [V; 8],
    pub(super) count: usize,
}
pub(super) fn in_cone(p: Point, s: f32, c: f32, q: Point, range: f32, walls: &[Wall]) -> bool {
    let d = distance(p, q);
    d <= range && (p[0] - q[0]) * s + (p[1] - q[1]) * c >= d * 0.68 && clear(p, q, walls, 0.)
}
impl Gesture {
    pub(super) fn contact(&mut self, e: &Enemy) {
        if let Some(slot) = self.contacts.get_mut(self.count) {
            *slot = [e.pos[0], e.size, e.pos[1]];
            self.count += 1;
        }
    }
}
pub(super) struct Pose {
    pub center: V,
    pub heading: f32,
    pub pitch: f32,
    pub scale: f32,
    pub jaw: f32,
}
// The GPU validates all dimensions and transforms. Look only at the exact tail
// after skin weights, walk and idle, never at an arbitrary word inside a pose.
fn motion_kind(w: &[u32]) -> Option<u32> {
    let joints = *w.get(2)? as usize;
    let stride = joints.checked_mul(12)?;
    let walk = (*w.get(3)? as usize).checked_mul(stride)?;
    let idle = 9usize
        .checked_add((*w.get(1)? as usize).checked_mul(5)?)?
        .checked_add(walk)?;
    let tail = idle
        .checked_add(2)?
        .checked_add((*w.get(idle)? as usize).checked_mul(stride)?)?;
    w.get(tail).copied()
}
impl Pulse {
    pub(in super::super) fn bind_motion(&mut self, w: &[u32]) -> Result<(), &'static str> {
        let kind = motion_kind(w);
        if self
            .presentation
            .as_ref()
            .and_then(|p| p.visual_socket.as_ref())
            .is_some_and(|r| !r.valid_for_joints(w.get(2).copied().unwrap_or(0) as usize))
        {
            return Err("invalid visual socket joint");
        }
        if matches!(kind, Some(0x50414333 | 0x50414334)) != self.companion.is_some() {
            return Err("companion requires paired PAC3 or PAC4 actions");
        }
        self.quartet = self.presentation.as_ref().is_some_and(|p| p.action)
            && matches!(kind, Some(0x50414332..=0x50414334));
        if self.grip.is_some() && !self.quartet {
            return Err("grip track requires four masked actions");
        }
        Ok(())
    }
    pub(super) fn phase(&self, alpha: f32) -> f32 {
        let u = (f32::from(self.state.tick) + alpha).min(f32::from(RETURN)) / f32::from(RETURN);
        if self.quartet {
            (self.state.gesture.slot as f32 + u.min(0.9999))
                / if self.companion.is_some() { 8. } else { 4. }
        } else {
            u
        }
    }
    pub(super) fn select(&mut self, g: &Game, walls: &[Wall]) {
        let p = self.state.player;
        let (s, c) = self.state.yaw.sin_cos();
        let (mut size, mut bias, mut left, mut right, mut nearest) =
            (0f32, 0f32, 1f32, -1f32, self.range);
        let mut n = 0;
        for e in &g.enemies {
            if !in_cone(p, s, c, e.pos, self.range, walls) {
                continue;
            }
            let d = distance(p, e.pos);
            let angle = ((e.pos[0] - p[0]) * c - (e.pos[1] - p[1]) * s) / d.max(0.1);
            nearest = nearest.min(d);
            left = left.min(angle);
            right = right.max(angle);
            bias += angle;
            size = size.max(e.size);
            n += 1;
        }
        let prev = &self.state.gesture;
        let high = size >= 1.4 || self.state.meter.release_full();
        let mut slot = if high {
            3
        } else if nearest < 4. || n >= 4 {
            2
        } else if right - left > 0.26 || bias.abs() > 0.38 {
            1
        } else {
            0
        };
        if prev.casts > 0 && prev.slot == slot && !high {
            slot = if slot == 0 {
                if n > 1 { 1 } else { 2 }
            } else {
                0
            };
        }
        let casts = prev.casts.wrapping_add(1);
        self.state.gesture = Gesture {
            slot,
            casts,
            size: if n == 0 { 0.9 } else { size },
            bias: (bias / n.max(1) as f32).clamp(-0.65, 0.65),
            ..Default::default()
        };
        eprintln!(
            "PlusD gesture={} visible={} scale={:.2} cast={}",
            slot + 1,
            n,
            size,
            casts
        );
    }
    pub(in super::super) fn framing(&self, alpha: f32) -> V {
        if let Some(frame) = self.companion_frame(alpha) {
            return frame;
        }
        if !self.quartet {
            let k = self.pullback(0.);
            return [2.45 * k, 0.52 * k, 0.];
        }
        if !self.active() {
            return [0.; 3];
        }
        let t = f32::from(self.state.tick) + alpha.clamp(0., 1.);
        let k = smooth((t - 1.) / 15.) * (1. - smooth((t - 29.) / 20.));
        let q = &self.state.gesture;
        let sweep = smooth((t - 9.) / 16.);
        let kick = smooth((t - 19.) / 2.) * (1. - smooth((t - 21.) / 6.));
        let [back, lift, pan] = match q.slot {
            0 => [1.42, 0.26, -0.16],
            1 => [2.38, 0.64, 0.88 - 1.15 * sweep],
            2 => [2.62, 0.87, 0.46],
            _ => [
                4.28 + 0.62 * q.size,
                1.66 + 0.26 * q.size,
                if q.casts.is_multiple_of(2) {
                    -1.15
                } else {
                    0.48
                },
            ],
        };
        let brace = self.tension(t);
        let k = k * (1. - if q.slot == 3 { 0.28 } else { 0.56 } * brace);
        [
            k * (back + 0.32 * kick),
            k * lift - 0.15 * brace,
            k * (pan + q.bias * 0.6),
        ]
    }
    pub(super) fn pose(&self, k: f32, beat: f32, alpha: f32) -> Pose {
        let q = &self.state.gesture;
        let t = f32::from(self.state.tick) + alpha;
        let u = smooth((t - 9.) / 14.);
        let snap = smooth((t - 17.) / 3.) * (1. - smooth((t - 20.) / 6.));
        let recoil = smooth((t - 19.) / 2.) * (1. - smooth((t - 21.) / 7.));
        let turn = if q.casts.is_multiple_of(2) { -1. } else { 1. };
        let (mut side, mut up, mut forward, mut size, mut angle, mut pitch) = (
            1.66,
            2.64,
            2.55,
            4.70,
            -2.80 + 2.05 * smooth((t - 18.) / 6.),
            0.,
        );
        let mut jaw = 1.12 + 0.14 * (t * 0.72).sin();
        if self.quartet {
            (side, up, forward, size, angle, pitch) = match q.slot {
                0 => (
                    1.56,
                    1.48 + 0.29 * q.size + 0.6 * (1. - u),
                    1.82,
                    2.6 + 0.65 * q.size,
                    -1.32 + 1.78 * u,
                    0.42 - 0.63 * u,
                ),
                1 => (
                    2.92 - 4.98 * u,
                    3.06 + 0.32 * (t * 0.19).sin(),
                    2.42,
                    4.08,
                    1.04 - 1.78 * u,
                    0.14 - 0.31 * u,
                ),
                2 => (
                    2.05,
                    3.35,
                    2.98,
                    4.50 + q.size * 0.28,
                    1.68 - 1.13 * u,
                    0.31 - 0.63 * u,
                ),
                _ => (
                    turn * (0.6 + 1.95 * u),
                    4.38 + 0.87 * q.size,
                    3.08,
                    5.62 + q.size * 0.84,
                    turn * (1.8 - 1.07 * u),
                    0.93 - 1.42 * u,
                ),
            };
            side += q.bias * 1.25;
            angle -= q.bias * 0.91;
            forward -= recoil * 0.61;
            up += recoil * 0.24;
            size *= 1. + 0.11 * snap - 0.08 * recoil;
            jaw = 0.72 + 0.55 * snap + 0.09 * (t * 0.8).sin() - 0.35 * recoil;
        }
        let (s, c) = self.state.yaw.sin_cos();
        let side = 0.48 + (side - 0.48) * k;
        let ahead = 0.38 + (forward - 0.38) * k;
        let [x, z] = self.state.player;
        let mut pose = Pose {
            center: [
                x + c * side - s * ahead,
                1.26 + (up - 1.26) * k,
                z - s * side - c * ahead,
            ],
            heading: self.state.yaw - 0.48 + (angle + 0.48) * k,
            pitch: pitch * k,
            scale: (1.06 + k * (size - 1.06 + beat * 0.23))
                * (1. + k * 0.25 * (self.aura_scale() - 1.)),
            jaw: 0.05 + beat * 0.105 + k * jaw,
        };
        if let Some(track) = &self.grip {
            track.attach(self, &mut pose, alpha);
            let effort = self.tension(t) * track.free(self, alpha);
            pose.pitch += effort * (0.043 * (2.27 * t).sin() - 0.06);
            pose.jaw += effort * (0.12 * (2.68 * t).sin() - 0.25);
            pose.center[1] += effort * (0.051 * (2.04 * t).cos() - 0.21);
        }
        pose
    }
}
