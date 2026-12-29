//! Four shared skeletal clips. Skin each key once per load so eight enemies
//! can interpolate independently without rebuilding bone palettes per tick.
use super::Enemy;
use std::{error::Error, fs::File, io::Read, path::Path};

type Pose = [f32; 6];
pub(super) struct Rig {
    pub(super) skin: Vec<[(usize, f32); 4]>,
    bones: usize,
    frames: usize,
    count: usize,
    keys: Vec<Pose>,
}

fn word(b: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(b[offset..offset + 4].try_into().unwrap()) as usize
}

impl Rig {
    pub(super) fn read(
        dir: &Path,
        name: &str,
        vertices: &[[f32; 9]],
        profile: Option<&super::fall::Profile>,
        max_bytes: usize,
    ) -> Result<Self, Box<dyn Error>> {
        let path = dir.join(name).canonicalize()?;
        if !path.starts_with(dir) {
            return Err("animación fuera del sector".into());
        }
        let mut data = Vec::new();
        File::open(path)?.take(4_000_001).read_to_end(&mut data)?;
        Ok(Self::with_profile(&data, vertices, profile, max_bytes)?)
    }

    #[cfg(test)]
    fn decode(b: &[u8], vertices: &[[f32; 9]]) -> Result<Self, &'static str> {
        Self::with_profile(b, vertices, None, usize::MAX)
    }
    fn with_profile(
        b: &[u8],
        vertices: &[[f32; 9]],
        profile: Option<&super::fall::Profile>,
        max_bytes: usize,
    ) -> Result<Self, &'static str> {
        if b.len() < 16 || b.len() > 4_000_000 || &b[..4] != b"VZR1" {
            return Err("cabecera VZR1 inválida");
        }
        let (count, bones, frames) = (word(b, 4), word(b, 8), word(b, 12));
        if count != vertices.len()
            || !(1..=12000).contains(&count)
            || !(1..=256).contains(&bones)
            || !(2..=64).contains(&frames)
            || frames * count * 4 > 2_000_000
            || b.len() != 16 + 20 * count + 4 * frames * bones * 48
        {
            return Err("tamaño de animación inválido");
        }
        let pose_count = count + profile.map_or(0, |p| p.anchors.len());
        let resident = count * std::mem::size_of::<[(usize, f32); 4]>()
            + pose_count * 4 * frames * std::mem::size_of::<Pose>();
        if resident > max_bytes {
            return Err("presupuesto residente de rig excedido");
        }
        let mut skin = Vec::with_capacity(count);
        for row in b[16..16 + count * 20].as_chunks::<20>().0 {
            let read = |i: usize| u16::from_le_bytes([row[i * 2], row[i * 2 + 1]]) as usize;
            if (0..4).any(|i| read(i) >= bones) || (4..8).map(read).sum::<usize>() != 65535 {
                return Err("huesos o pesos inválidos");
            }
            skin.push(std::array::from_fn::<_, 4, _>(|i| {
                (read(i), read(4 + i) as f32 / 65535.)
            }));
        }
        let matrices: Vec<f32> = b[16 + count * 20..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| f32::from_le_bytes(bytes))
            .collect();
        if matrices.iter().any(|v| !v.is_finite() || v.abs() > 16.) {
            return Err("matriz de pose inválida");
        }
        if profile.is_some_and(|p| !p.valid(bones)) {
            return Err("perfil ragdoll inválido");
        }
        let count = count + profile.map_or(0, |p| p.anchors.len());
        let mut keys = Vec::with_capacity(count * 4 * frames);
        for palette in matrices.chunks_exact(12 * bones) {
            for (v, weights) in vertices.iter().zip(&skin) {
                let mut p = [0.; 6];
                for &(id, w) in weights {
                    if w == 0. {
                        continue;
                    }
                    for k in 0..3 {
                        let m = &palette[id * 12 + 4 * k..];
                        p[k] += w * (m[0] * v[0] + m[1] * v[1] + m[2] * v[2] + m[3]);
                        p[k + 3] += w * (m[0] * v[3] + m[1] * v[4] + m[2] * v[5]);
                    }
                }
                if p.iter().any(|v| !v.is_finite() || v.abs() > 16.) {
                    return Err("pose fuera de rango");
                }
                keys.push(p);
            }
            if let Some(profile) = profile {
                for &(id, [x, y, z], _) in &profile.anchors {
                    let mut point = [0.; 6];
                    for (k, v) in point[..3].iter_mut().enumerate() {
                        let m = &palette[id * 12 + 4 * k..];
                        *v = m[0] * x + m[1] * y + m[2] * z + m[3];
                        if !v.is_finite() || v.abs() > 16. {
                            return Err("articulación fuera de rango");
                        }
                    }
                    keys.push(point);
                }
            }
        }
        eprintln!(
            "PlusD · horda · {bones} huesos · 4 × {frames} poses · {} bytes CPU",
            keys.len() * 24
        );
        Ok(Self {
            skin,
            bones,
            frames,
            count,
            keys,
        })
    }
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of_val(self.skin.as_slice()) + std::mem::size_of_val(self.keys.as_slice())
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"format":"VZR1","bones":self.bones,"frames_per_clip":self.frames,"clips":4,"cpu_bytes":self.bytes()})
    }
    fn sample(&self, clip: usize, t: f32) -> Sample<'_> {
        let f = t.clamp(0., 1.) * (self.frames - 1) as f32;
        let i = (f as usize).min(self.frames - 2);
        let start = (clip * self.frames + i) * self.count;
        Sample {
            a: &self.keys[start..start + self.count],
            b: &self.keys[start + self.count..start + 2 * self.count],
            t: f - i as f32,
        }
    }
    pub(super) fn pose(&self, e: &Enemy) -> Blend<'_> {
        let walk = self.sample(0, e.stride);
        let (clip, t, mix) = if e.physics.is_some() {
            (1, e.attack / 0.94, e.blend)
        } else if e.health == 0 {
            (3, e.fall / 0.78, (e.fall / 0.16).min(1.))
        } else if e.recoil > 0. {
            (2, 1. - e.recoil / 0.27, (e.recoil / 0.12).min(1.))
        } else {
            (1, e.attack / 0.94, e.blend)
        };
        Blend {
            walk,
            action: self.sample(clip, t),
            mix,
        }
    }
}
struct Sample<'a> {
    a: &'a [Pose],
    b: &'a [Pose],
    t: f32,
}
fn lerp(a: Pose, b: Pose, t: f32) -> Pose {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}
impl Sample<'_> {
    fn get(&self, i: usize) -> Pose {
        lerp(self.a[i], self.b[i], self.t)
    }
}
pub(super) struct Blend<'a> {
    walk: Sample<'a>,
    action: Sample<'a>,
    mix: f32,
}
impl Blend<'_> {
    pub(super) fn vertex(&self, i: usize) -> Pose {
        if self.mix <= 0. {
            self.walk.get(i)
        } else if self.mix >= 1. {
            self.action.get(i)
        } else {
            lerp(self.walk.get(i), self.action.get(i), self.mix)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skin_and_interpolate_two_bones_and_reject_malformed_input() {
        let v = [[0., 0., 0., 0., 1., 0., 1., 1., 1.]];
        let mut b = b"VZR1".to_vec();
        for n in [1u32, 2, 2, 1 << 16, 0, 32768 + (32767 << 16), 0, 3] {
            b.extend(n.to_le_bytes());
        }
        for f in 0..8 {
            for id in 0..2 {
                for x in [1., 0., 0., (id * f) as f32, 0., 1., 0., 0., 0., 0., 1., 0.] {
                    b.extend(x.to_le_bytes());
                }
            }
        }
        assert!(Rig::with_profile(&b, &v, None, 0).is_err());
        let rig = Rig::decode(&b, &v).unwrap();
        assert!(Rig::with_profile(&b, &v, None, rig.bytes() - 1).is_err());
        assert!(Rig::with_profile(&b, &v, None, rig.bytes()).is_ok());
        let p = rig.sample(0, 0.5).get(0);
        assert!((p[0] - 0.25).abs() < 0.001);
        assert_eq!(p[4], 1.);
        assert!(rig.sample(3, 1.).get(0)[0] > 3.49);
        for end in [0, 15, 16, b.len() - 1] {
            assert!(Rig::decode(&b[..end], &v).is_err());
        }
        for (offset, byte) in [(16, 2), (24, 1), (4, 0), (12, 65)] {
            let mut bad = b.clone();
            bad[offset] = byte;
            assert!(Rig::decode(&bad, &v).is_err());
        }
        b[36..40].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(Rig::decode(&b, &v).is_err());
    }
}
