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
    fn sample(&self, p: &Pulse) -> &[f32; 12] {
        let tick = if p.active() { p.state.tick } else { 0 };
        &self.clips[p.state.gesture.slot][usize::from(tick)]
    }
    pub(super) fn free(&self, p: &Pulse) -> f32 {
        self.sample(p)[5]
    }
    pub(super) fn attach(&self, p: &Pulse, pose: &mut Pose) {
        let &[x, y, z, heading, pitch, f, ..] = self.sample(p);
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
    pub(super) fn tethers(&self, p: &Pulse, pose: &Pose, b: &mut Batch<'_>) {
        let row = self.sample(p);
        let f = row[5];
        if f <= 0. || f >= 1. {
            return;
        }
        let weight = 4. * f * (1. - f);
        let (s, c) = pose.heading.sin_cos();
        let (sp, cp) = pose.pitch.sin_cos();
        for (id, xyz) in row[6..].as_chunks::<3>().0.iter().enumerate() {
            let palm = world(p, xyz[0], xyz[1], xyz[2]);
            let dx = if id == 0 { -0.088 } else { 0.207 };
            let forward = (cp * dx + sp * 0.082) * pose.scale;
            let end = [
                pose.center[0] - s * forward,
                pose.center[1] + (sp * dx - cp * 0.082) * pose.scale,
                pose.center[2] - c * forward,
            ];
            let curve = |j: usize| {
                let t = j as f32 / 10.;
                let a = 4. * t * (1. - t) * weight;
                let mut q: V = std::array::from_fn(|i| palm[i] + (end[i] - palm[i]) * t);
                q[1] += a * (0.046 + 0.018 * (t * 9. + f * 5.).sin());
                q
            };
            let tint = if id == 0 {
                [3.7, 0.026, 0.074]
            } else {
                [0.06, 1.8, 2.7]
            };
            for j in 0..10 {
                b.filament(curve(j), curve(j + 1), weight * 0.006, tint);
            }
            b.spark(palm, [0.; 3], weight * 0.023, tint);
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
