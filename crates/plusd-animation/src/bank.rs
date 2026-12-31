//! Bounded decoder of authored local TRS pose banks. PLSDIR01 is independent of GPU APIs.
use crate::{Animator, Director, Interpolation, Keys, Node, Track, Transform};
use alloc::{string::String, vec, vec::Vec};

pub struct DirectorBank {
    pub names: Vec<String>,
    pub fps: u32,
    pub director: Director,
}
impl DirectorBank {
    pub fn clip_index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|x| x == name)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > 128 * 1024 * 1024 {
            return Err("director bank exceeds size limit");
        }
        let mut r = Reader(bytes);
        if r.take(8)? != b"PLSDIR01" {
            return Err("invalid director bank signature");
        }
        let n = r.u32()? as usize;
        let fps = r.u32()?;
        let clips = r.u32()? as usize;
        if !(1..=512).contains(&n) || !(1..=120).contains(&fps) || !(1..=128).contains(&clips) {
            return Err("invalid director bank dimensions");
        }
        let mut nodes = Vec::with_capacity(n);
        for _ in 0..n {
            let raw = r.u32()?;
            let parent = if raw == u32::MAX {
                None
            } else {
                Some(raw as usize)
            };
            let translation = r.floats()?;
            let rotation = r.floats()?;
            let scale: [f32; 3] = r.floats()?;
            if scale.iter().any(|v| !(0.001..=1000.0).contains(v))
                || (scale[0] - scale[1]).abs() > 0.0001
                || (scale[0] - scale[2]).abs() > 0.0001
            {
                return Err("invalid or nonuniform rest scale");
            }
            nodes.push(Node {
                parent,
                rest: Transform {
                    translation,
                    rotation,
                    scale: scale[0],
                },
            });
        }
        let mut names = Vec::with_capacity(clips);
        let mut all_tracks = Vec::with_capacity(clips);
        for _ in 0..clips {
            let name_len = r.u32()? as usize;
            let frames = r.u32()? as usize;
            if !(1..=256).contains(&name_len) || !(2..=4096).contains(&frames) {
                return Err("invalid director clip dimensions");
            }
            let name = core::str::from_utf8(r.take(name_len)?)
                .map_err(|_| "invalid director clip name")?;
            if name.chars().any(char::is_control) || names.iter().any(|x| x == name) {
                return Err("duplicate or invalid director clip name");
            }
            // Reject truncated bodies before allocating track arrays.
            let payload = frames
                .checked_mul(n)
                .and_then(|v| v.checked_mul(40))
                .ok_or("director clip overflow")?;
            if r.0.len() < payload {
                return Err("truncated director bank");
            }
            let mut translations = vec![Vec::with_capacity(frames); n];
            let mut rotations = vec![Vec::with_capacity(frames); n];
            let mut scales = vec![Vec::with_capacity(frames); n];
            for _ in 0..frames {
                for node in 0..n {
                    translations[node].push(r.floats::<3>()?);
                    rotations[node].push(r.floats::<4>()?);
                    scales[node].push(r.floats::<3>()?);
                }
            }
            let times: Vec<_> = (0..frames).map(|i| i as f32 / fps as f32).collect();
            let mut tracks = Vec::with_capacity(n * 3);
            for (node, ((translation, rotation), scale)) in translations
                .into_iter()
                .zip(rotations)
                .zip(scales)
                .enumerate()
            {
                for keys in [
                    Keys::Translation(translation),
                    Keys::Rotation(rotation),
                    Keys::Scale(scale),
                ] {
                    tracks.push(Track {
                        node,
                        times: times.clone(),
                        keys,
                        interpolation: Interpolation::Step,
                    });
                }
            }
            names.push(String::from(name));
            all_tracks.push(tracks);
        }
        if !r.0.is_empty() {
            return Err("trailing director bank bytes");
        }
        Ok(Self {
            names,
            fps,
            director: Director::new(Animator::new(nodes, all_tracks)?),
        })
    }
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], &'static str> {
        let (head, tail) = self
            .0
            .split_at_checked(n)
            .ok_or("truncated director bank")?;
        self.0 = tail;
        Ok(head)
    }
    fn u32(&mut self) -> Result<u32, &'static str> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| "truncated director bank")?,
        ))
    }
    fn floats<const N: usize>(&mut self) -> Result<[f32; N], &'static str> {
        let mut values = [0.; N];
        for v in &mut values {
            *v = f32::from_bits(self.u32()?);
            if !v.is_finite() {
                return Err("nonfinite director transform");
            }
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PhasePolicy, Playback};
    fn bank() -> Vec<u8> {
        let mut v = b"PLSDIR01".to_vec();
        for x in [1u32, 24, 1, u32::MAX] {
            v.extend(x.to_le_bytes());
        }
        for f in [0f32, 0., 0., 0., 0., 0., 1., 1., 1., 1.] {
            v.extend(f.to_le_bytes());
        }
        for x in [4u32, 2] {
            v.extend(x.to_le_bytes());
        }
        v.extend(b"walk");
        for x in [0f32, 1.] {
            for f in [x, 0., 0., 0., 0., 0., 1., 1., 1., 1.] {
                v.extend(f.to_le_bytes());
            }
        }
        v
    }
    #[test]
    fn decodes_and_samples_authored_steps() {
        let mut b = DirectorBank::decode(&bank()).unwrap();
        assert_eq!(b.clip_index("walk"), Some(0));
        assert_eq!(b.fps, 24);
        b.director
            .play_base(0, Playback::Once, 1., 0., PhasePolicy::Restart)
            .unwrap();
        b.director.advance(0.02).unwrap();
        assert_eq!(b.director.pose()[0][3][0], 0.);
        b.director.advance(0.05).unwrap();
        assert_eq!(b.director.pose()[0][3][0], 1.);
    }
    #[test]
    fn rejects_every_truncated_prefix_and_trailing_data() {
        let mut bytes = bank();
        for i in 0..bytes.len() {
            assert!(DirectorBank::decode(&bytes[..i]).is_err());
        }
        bytes.push(0);
        assert!(DirectorBank::decode(&bytes).is_err());
    }
    #[test]
    fn rejects_nonfinite_and_invalid_header() {
        let mut bytes = bank();
        bytes[24..28].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(DirectorBank::decode(&bytes).is_err());
        let mut bytes = bank();
        bytes[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(DirectorBank::decode(&bytes).is_err());
    }
}
