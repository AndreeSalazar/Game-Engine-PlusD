//! Optional paired actor/prop choreography. Positions are side, up, forward in metres.
use super::{Pulse, RETURN, V, fx::Batch, gesture::Pose};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Track {
    version: u8,
    scale: f32,
    clips: [Vec<[f32; 12]>; 4],
}
pub(super) fn decode(bytes: &[u8]) -> Result<Track, &'static str> {
    let track: Track = serde_json::from_slice(bytes).map_err(|_| "invalid grip track")?;
    if track.version != 1
        || !(0.25..=2.).contains(&track.scale)
        || track.clips.iter().any(|clip| {
            clip.len() != usize::from(RETURN) + 1
                || clip[0][5] != 0.
                || clip[RETURN as usize][5] != 0.
                || clip.iter().any(|f| {
                    !f.iter().all(|x| (-4.0..=4.).contains(x)) || !(0.0..=1.).contains(&f[5])
                })
        })
    {
        return Err("invalid grip data");
    }
    Ok(track)
}
fn world(p: &Pulse, x: f32, y: f32, z: f32) -> V {
    let (s, c) = p.state.yaw.sin_cos();
    [
        p.state.player[0] + c * x - s * z,
        y,
        p.state.player[1] - s * x - c * z,
    ]
}
impl Track {
    fn sample(&self, p: &Pulse, alpha: f32) -> [f32; 12] {
        let tick = if p.active() { p.state.tick } else { 0 };
        let clip = &self.clips[p.state.gesture.slot];
        let a = clip[usize::from(tick)];
        let b = clip[usize::from((tick + 1).min(RETURN))];
        if alpha == 0. {
            return a;
        }
        std::array::from_fn(|j| {
            let d = b[j] - a[j];
            let d = if j == 3 { d.sin().atan2(d.cos()) } else { d };
            a[j] + d * alpha
        })
    }
    pub(super) fn free(&self, p: &Pulse, alpha: f32) -> f32 {
        self.sample(p, alpha)[5]
    }
    pub(super) fn anchor(&self, p: &Pulse, alpha: f32) -> (V, f32) {
        let [x, y, z, ..] = self.sample(p, alpha);
        (world(p, x, y, z), self.scale)
    }
    pub(super) fn attach(&self, p: &Pulse, pose: &mut Pose, alpha: f32) {
        let [x, y, z, heading, pitch, f, ..] = self.sample(p, alpha);
        if f == 1. {
            return;
        }
        let mix = |a: f32, b: f32| a + (b - a) * f;
        let grip = world(p, x, y, z);
        pose.center = std::array::from_fn(|i| mix(grip[i], pose.center[i]));
        let start = p.state.yaw + heading;
        let delta = pose.heading - start;
        pose.heading = start + delta.sin().atan2(delta.cos()) * f;
        pose.pitch = mix(pitch, pose.pitch);
        pose.scale = mix(self.scale, pose.scale);
        pose.jaw = mix(0.05, pose.jaw);
    }
    pub(super) fn tethers(&self, p: &Pulse, pose: &Pose, b: &mut Batch<'_>, alpha: f32) {
        let row = self.sample(p, alpha);
        let f = row[5];
        let t = f32::from(p.state.tick) + alpha;
        let pull = p.tension(t) * f;
        if pull > 0. {
            // Asymmetric arcs from the actual finger anchors to the living chamber.
            let core = p.placement(pose, alpha).point([0.39, 0., 0.]);
            let (s, c) = p.state.yaw.sin_cos();
            for (i, v) in row[6..].as_chunks::<3>().0.iter().enumerate() {
                let hand = p.visual_palm(i, world(p, v[0], v[1], v[2]));
                let sign = if i == 0 { 1. } else { -1. };
                let red = [4.1, 0.015, 0.041];
                let strand = |j: usize| {
                    let u = j as f32 / 22.;
                    let bow = 4. * u * (1. - u);
                    let d = sign * bow * (0.43 + 0.18 * (t * 0.61 - u * 8.).sin());
                    let mut q: V = std::array::from_fn(|k| hand[k] + u * (core[k] - hand[k]));
                    q[0] += c * d;
                    q[2] -= s * d;
                    q[1] += bow * (0.41 * sign + 0.085 * (u * 11. + t * 0.73).sin());
                    q
                };
                b.spark(hand, [0.; 3], 0.067 * pull, red);
                // Wind the glove shadow backwards. Its tip trails the wrist.
                let smoke = |j: usize| {
                    let u = j as f32 / 18.;
                    let drift = 0.16 * (u * 8. - t * 0.69 + sign).sin();
                    let lateral = sign * (0.85 * u + drift * u);
                    let back = u * (0.36 + 0.49 * u);
                    [
                        hand[0] + c * lateral + s * back,
                        hand[1] + u * (0.77 + drift + 0.24 * (u * 9. - t * 0.38).cos()),
                        hand[2] - s * lateral + c * back,
                    ]
                };
                for j in 0..18 {
                    let w = 1. - j as f32 / 18.;
                    let a = smoke(j);
                    let end = smoke(j + 1);
                    b.filament(a, end, pull * w * 0.061, [0.001, 0.001, 0.004]);
                    if j % 3 == 0 {
                        let q = [a[0], a[1] + 0.09 * w, a[2]];
                        b.spark(q, [0.018 * sign, 0.056 * w, 0.], 0.011 * pull, red);
                    }
                }
                for j in 0..14 {
                    let f = j as f32;
                    let u = (f * 0.62 + t * 0.087).fract();
                    let dx = sign * (0.16 + 0.29 * (f * 8.1).sin().abs() + u * 0.21);
                    let z = 0.34 * (f * 3.7).cos();
                    let pos = world(p, dx, 0.06 + u * 1.21, z);
                    b.spark(
                        pos,
                        [0.014 * sign, 0.064 * pull, 0.],
                        0.024 * pull * (1. - u),
                        [0.005, 0.003, 0.01],
                    );
                }
                for j in 0..22 {
                    let surge = (j as f32 / 22. - t * 0.19).rem_euclid(1.);
                    b.filament(
                        strand(j),
                        strand(j + 1),
                        pull * (0.009 + 0.02 * surge.powi(5)),
                        if surge > 0.92 { [5., 1.52, 0.15] } else { red },
                    );
                }
            }
            let hot = super::smooth((t - 11.) / 7.);
            let radius = pose.scale * pull * (0.019 + 0.081 * hot);
            b.spark(core, [0.; 3], radius, [6., 2.1, 0.12]);
            for j in 0..27 {
                let u = (j as f32 * 0.618 - t * 0.112).rem_euclid(1.);
                let a = j as f32 * 2.4 + u * 2.9;
                let r = radius + u * u * (0.76 + 0.12 * (j % 6) as f32);
                let dir = [a.cos(), a.sin(), (a * 1.8).sin()];
                let q = std::array::from_fn(|k| core[k] + dir[k] * r);
                let end = std::array::from_fn(|k| q[k] + dir[k] * (0.06 + 0.28 * u));
                b.filament(q, end, 0.016 * pull * (1. - u), [5., 0.54, 0.062]);
            }
        }
        if f <= 0. || f >= 1. {
            return;
        }
        let fallback = std::array::from_fn(|i| {
            let x = 6 + i * 3;
            world(p, row[x], row[x + 1], row[x + 2])
        });
        p.grip_lines(&p.placement(pose, alpha), fallback, f, b);
    }
}
impl Pulse {
    /// During a cast the two hands oppose each other. During flight the
    /// right glove leads alone and the support hand takes the final load.
    pub(super) fn grip_lines(
        &self,
        mount: &super::visual_socket::Placement,
        fallback: [V; 2],
        f: f32,
        b: &mut Batch<'_>,
    ) {
        for (id, hand) in fallback.into_iter().enumerate() {
            let palm = self.visual_palm(id, hand);
            let dx = if id == 0 { -0.088 } else { 0.207 };
            let end = mount.point([dx, 0., -0.082]);
            let reach = if self.active() || id == 0 {
                f
            } else {
                (f * 3.).min(1.)
            };
            let weight = 4. * reach * (1. - reach);
            if weight <= 0. {
                continue;
            }
            let span = (end[1] - palm[1]).abs().min(6.);
            let curve = |j: usize| {
                let t = j as f32 / 10.;
                let a = 4. * t * (1. - t) * weight;
                let mut q: V = std::array::from_fn(|i| palm[i] + (end[i] - palm[i]) * t);
                q[1] += a * (0.046 + span * 0.055 + 0.018 * (t * 9. + f * 5.).sin());
                q
            };
            let tint = if id == 0 {
                [3.7, 0.026, 0.074]
            } else {
                [0.06, 1.8, 2.7]
            };
            for j in 0..10 {
                b.filament(
                    curve(j),
                    curve(j + 1),
                    weight * (0.006 + span * 0.002),
                    tint,
                );
            }
            b.spark(palm, [0.; 3], weight * 0.023, tint);
            if !self.active() && id == 0 {
                let head = (10. * f).clamp(0., 9.) as usize;
                b.filament(
                    curve(head),
                    curve(head + 1),
                    weight * (0.019 + span * 0.004),
                    [5.6, 1.45, 0.38],
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> serde_json::Value {
        serde_json::json!({"version":1,"scale":1.0,"clips":vec![vec![[0f32;12];50];4]})
    }
    #[test]
    fn reject_missing_or_nonclosing_samples() {
        let mut json = data();
        assert!(decode(json.to_string().as_bytes()).is_ok());
        json["clips"][2][49][5] = 1.into();
        assert!(decode(json.to_string().as_bytes()).is_err());
        json["clips"][2].as_array_mut().unwrap().clear();
        assert!(decode(json.to_string().as_bytes()).is_err());
        json["clips"][2] = data()["clips"][2].clone();
        json["clips"][0][3][6] = 10.into();
        assert!(decode(json.to_string().as_bytes()).is_err());
    }
    #[test]
    fn carried_mesh_is_not_drawn_twice_and_release_returns_to_grip() {
        use super::super::Game;
        let mut p: Pulse = serde_json::from_str(
            r#"{"mesh":"m","name":"test","inhale":"a","blast":"b","range":18.0,"damage":4}"#,
        )
        .unwrap();
        let mut json = data();
        json["clips"][0][5] =
            serde_json::json!([0.2, 1.25, 0.4, 0.8, 0.1, 0., 0., 0., 0., 0., 0., 0.]);
        p.grip = Some(decode(json.to_string().as_bytes()).unwrap());
        p.state.player = [5., 1.];
        p.state.yaw = std::f32::consts::FRAC_PI_2;
        p.parts.push(super::super::bank::Part {
            v: vec![[0.; 10]; 3],
            i: vec![0, 1, 2],
        });
        let mut g = Game {
            life: 100,
            model_count: 1,
            ..Default::default()
        };
        g.spawn(&[[0., -5., 1.]]);
        for tick in [0, 5, 50, 103] {
            p.state.tick = tick;
            let (mut v, mut i) = (Vec::new(), Vec::new());
            p.draw(&g, &mut v, &mut i, &mut Vec::new());
            if tick == 5 {
                assert_eq!(v.len(), 3);
                for (a, b) in p.center().iter().zip([4.6, 1.25, 0.8]) {
                    assert!((a - b).abs() < 1e-5);
                }
            } else {
                assert!(v.is_empty());
            }
        }
    }
}
