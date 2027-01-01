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
    human_palette: Option<PaletteScale>,
}

struct PaletteScale {
    weighted_bones: usize,
    min_column: f32,
    max_column: f32,
    min_normalized_volume: f32,
}
impl PaletteScale {
    fn report(&self) -> serde_json::Value {
        serde_json::json!({"guard":"human_v1","weighted_bones":self.weighted_bones,
            "min_column_norm":self.min_column,"max_column_norm":self.max_column,
            "min_normalized_volume":self.min_normalized_volume})
    }
}
/// Human-scale authored rigs: reject gross unit mismatches on the weighted
/// deformation matrices before allocating/interpolating all skinned poses.
/// Unweighted controls and the legacy/ragdoll paths keep their old behavior.
fn validate_human_palette(
    matrices: &[f32],
    skin: &[[(usize, f32); 4]],
    bones: usize,
    frames: usize,
) -> Result<PaletteScale, &'static str> {
    let mut used = [false; 256];
    for weights in skin {
        for &(id, w) in weights {
            if w > 0. {
                used[id] = true;
            }
        }
    }
    let mut stats = PaletteScale {
        weighted_bones: used[..bones].iter().filter(|&&v| v).count(),
        min_column: f32::INFINITY,
        max_column: 0.,
        min_normalized_volume: 1.,
    };
    for (key, palette) in matrices.chunks_exact(12 * bones).enumerate() {
        for (bone, m) in palette
            .as_chunks::<12>()
            .0
            .iter()
            .enumerate()
            .filter(|(id, _)| used[*id])
        {
            let norm: [f32; 3] = std::array::from_fn(|c| m[c].hypot(m[c + 4]).hypot(m[c + 8]));
            if norm.iter().any(|v| !(0.5..=2.0).contains(v)) {
                eprintln!(
                    "VZR1 human palette rejected: clip={} frame={} bone={bone} column_norms={norm:?}",
                    key / frames,
                    key % frames
                );
                return Err("weighted VZR1 bone scale outside 0.5..=2.0; inspect bind/world units");
            }
            let determinant = m[0] * (m[5] * m[10] - m[6] * m[9])
                - m[1] * (m[4] * m[10] - m[6] * m[8])
                + m[2] * (m[4] * m[9] - m[5] * m[8]);
            let volume = determinant.abs() / (norm[0] * norm[1] * norm[2]);
            if !(0.1..=1.001).contains(&volume) {
                eprintln!(
                    "VZR1 human palette rejected: clip={} frame={} bone={bone} normalized_volume={volume}",
                    key / frames,
                    key % frames
                );
                return Err("weighted VZR1 bone axes nearly collinear");
            }
            stats.min_column = stats.min_column.min(norm[0]).min(norm[1]).min(norm[2]);
            stats.max_column = stats.max_column.max(norm[0]).max(norm[1]).max(norm[2]);
            stats.min_normalized_volume = stats.min_normalized_volume.min(volume);
        }
    }
    Ok(stats)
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
        strict_human_palette: bool,
        shell_skin: &[usize],
    ) -> Result<Self, Box<dyn Error>> {
        let path = dir.join(name).canonicalize()?;
        if !path.starts_with(dir) {
            return Err("animación fuera del sector".into());
        }
        let mut data = Vec::new();
        File::open(path)?.take(4_000_001).read_to_end(&mut data)?;
        // Extend only an in-memory copy of the authored VZR1 with one rigid weight per shell vertex.
        if !shell_skin.is_empty() {
            if data.len() < 16 || &data[..4] != b"VZR1" || data.len() > 4_000_000 {
                return Err("shell rig header".into());
            }
            let base = word(&data, 4);
            let bones = word(&data, 8);
            if base > 12000
                || base + shell_skin.len() != vertices.len()
                || vertices.len() > 12000
                || shell_skin.iter().any(|&n| n >= bones)
                || 16 + base * 20 > data.len()
            {
                return Err("shell rig bindings invalid".into());
            }
            let palette = data.split_off(16 + base * 20);
            data[4..8].copy_from_slice(&(vertices.len() as u32).to_le_bytes());
            for &bone in shell_skin {
                for x in [bone as u16, 0, 0, 0, u16::MAX, 0, 0, 0, 0, 0] {
                    data.extend_from_slice(&x.to_le_bytes());
                }
            }
            data.extend(palette);
        }
        Ok(
            Self::with_profile(&data, vertices, profile, max_bytes, strict_human_palette)
                .map_err(|e| format!("VZR1 {name}: {e}"))?,
        )
    }

    #[cfg(test)]
    fn decode(b: &[u8], vertices: &[[f32; 9]]) -> Result<Self, &'static str> {
        Self::with_profile(b, vertices, None, usize::MAX, false)
    }
    fn with_profile(
        b: &[u8],
        vertices: &[[f32; 9]],
        profile: Option<&super::fall::Profile>,
        max_bytes: usize,
        strict_human_palette: bool,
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
        if profile.is_some_and(|p| !p.valid(bones)) {
            return Err("perfil ragdoll invalido");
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
        let human_palette = if strict_human_palette {
            Some(validate_human_palette(&matrices, &skin, bones, frames)?)
        } else {
            None
        };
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
                if strict_human_palette
                    && !profile.valid_pose(&keys[keys.len() - profile.anchors.len()..])
                {
                    return Err("ragdoll: link o segmento degenerado en pose");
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
            human_palette,
        })
    }
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of_val(self.skin.as_slice()) + std::mem::size_of_val(self.keys.as_slice())
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"format":"VZR1","bones":self.bones,"frames_per_clip":self.frames,"clips":4,"cpu_bytes":self.bytes(),"weighted_palette":self.human_palette.as_ref().map(PaletteScale::report)})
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
        // The physical fall keeps the exact pose used to bind its anchors.
        // A hit during a lunge must return to that lunge, not a neutral walk.
        let remaining = e.physics.as_ref().map_or(e.recoil, |f| f.live_recoil);
        let overlay = if e.physics.is_none() && e.health == 0 {
            Some((self.sample(3, e.fall / 0.78), ease(e.fall / 0.16)))
        } else if remaining > 0. && e.recoil_duration > 0. {
            let elapsed = e.recoil_duration - remaining;
            let weight = ease(elapsed / 0.045) * ease(remaining / 0.12);
            Some((self.sample(2, elapsed / e.recoil_duration), weight))
        } else {
            None
        };
        Blend {
            walk,
            action: self.sample(1, e.attack / 0.94),
            mix: ease(e.blend),
            overlay,
        }
    }
}
fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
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
    overlay: Option<(Sample<'a>, f32)>,
}
impl Blend<'_> {
    pub(super) fn vertex(&self, i: usize) -> Pose {
        if let Some((clip, weight)) = &self.overlay
            && *weight >= 1.
        {
            return clip.get(i);
        }
        let base = if self.mix <= 0. {
            self.walk.get(i)
        } else if self.mix >= 1. {
            self.action.get(i)
        } else {
            lerp(self.walk.get(i), self.action.get(i), self.mix)
        };
        if let Some((clip, weight)) = &self.overlay {
            lerp(base, clip.get(i), *weight)
        } else {
            base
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
        assert!(Rig::with_profile(&b, &v, None, 0, false).is_err());
        let rig = Rig::decode(&b, &v).unwrap();
        assert!(Rig::with_profile(&b, &v, None, rig.bytes() - 1, false).is_err());
        assert!(Rig::with_profile(&b, &v, None, rig.bytes(), false).is_ok());
        let guarded = Rig::with_profile(&b, &v, None, rig.bytes(), true).unwrap();
        assert_eq!(guarded.human_palette.as_ref().unwrap().weighted_bones, 2);
        let mut collapsed = b.clone();
        for matrix in collapsed[36..].chunks_exact_mut(48) {
            for diagonal in [0, 5, 10] {
                matrix[diagonal * 4..diagonal * 4 + 4].copy_from_slice(&0.218_f32.to_le_bytes());
            }
        }
        // The malformed export was numerically finite and old decoding accepted it.
        assert!(Rig::decode(&collapsed, &v).is_ok());
        assert!(Rig::with_profile(&collapsed, &v, None, rig.bytes(), true).is_err());
        let mut unused = b.clone();
        unused[24..28].copy_from_slice(&65535_u32.to_le_bytes()); // only bone 0 has nonzero weight
        for matrix in unused[36..].chunks_exact_mut(96) {
            for diagonal in [0, 5, 10] {
                matrix[48 + diagonal * 4..48 + diagonal * 4 + 4]
                    .copy_from_slice(&0.218_f32.to_le_bytes());
            }
        }
        assert!(Rig::with_profile(&unused, &v, None, rig.bytes(), true).is_ok());
        let profile: super::super::fall::Profile = serde_json::from_value(serde_json::json!({
            "anchors":[[0,[0.,1.,0.],0.1],[1,[0.,1.5,0.],0.1]],"links":[[0,1]],"segments":[[0,1],[0,1]],"impulse_scale":0.5
        })).unwrap();
        let profile2: super::super::fall::Profile = serde_json::from_value(serde_json::json!({
            "anchors":[[0,[0.,1.,0.],0.1],[1,[0.,1.5,0.],0.1]],"links":[[0,1]],"segments":[[0,1],[0,1]],"impulse_scale":1.5
        })).unwrap();
        let bad: super::super::fall::Profile = serde_json::from_value(serde_json::json!({
            "anchors":[[0,[0.,1.,0.],0.1],[0,[0.,1.,0.],0.1]],"links":[[0,1]],"segments":[[0,1],[0,1]]
        })).unwrap();
        assert!(Rig::with_profile(&b, &v, Some(&bad), usize::MAX, true).is_err());
        assert!(Rig::with_profile(&collapsed, &v, Some(&profile), usize::MAX, true).is_err());
        let rig_a = Rig::with_profile(&b, &v, Some(&profile), usize::MAX, true).unwrap();
        let rig_b = Rig::with_profile(&b, &v, Some(&profile2), usize::MAX, true).unwrap();
        let mut game = super::super::Game::default();
        game.spawn(&[[0., 0., 1.]]);
        let mut lunging = game.enemies[0].clone();
        lunging.blend = 1.;
        lunging.attack = 0.44;
        let reach = rig.pose(&lunging).vertex(0);
        lunging.recoil = lunging.recoil_duration;
        assert_eq!(rig.pose(&lunging).vertex(0), reach);
        lunging.recoil -= 0.06;
        assert_ne!(rig.pose(&lunging).vertex(0), reach);
        lunging.recoil = 0.00001;
        assert!((rig.pose(&lunging).vertex(0)[0] - reach[0]).abs() < 1e-5);
        let e = &game.enemies[0];
        let mut a = profile
            .start(e, &rig_a.pose(e), 1, [-2., 0.], true)
            .unwrap();
        let mut bfall = profile2
            .start(e, &rig_b.pose(e), 1, [-2., 0.], true)
            .unwrap();
        assert_eq!(a.body.points(), bfall.body.points());
        for _ in 0..10 {
            a.body.step(&[]);
            bfall.body.step(&[]);
        }
        assert!(bfall.body.points()[0][0] > a.body.points()[0][0] + 0.05);
        for _ in 0..90 {
            for body in [&mut a, &mut bfall] {
                body.body.step(&[[1., -2., 2., 2.]]);
                assert!(
                    body.body
                        .points()
                        .iter()
                        .all(|p| p.iter().all(|v| v.is_finite()) && p[1] >= 0.1 && p[0] <= 0.901)
                );
            }
        }
        let palette = a.palette(&profile, e);
        assert!(
            super::super::fall::deform(&palette, &rig_a.skin[0], rig_a.pose(e).vertex(0))
                .iter()
                .all(|v| v.is_finite())
        );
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
