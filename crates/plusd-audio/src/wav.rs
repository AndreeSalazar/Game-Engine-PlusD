use alloc::vec::Vec;

pub const MAX_WAV_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone)]
pub struct Clip {
    pub(crate) sample_rate: u32,
    pub(crate) frames: Vec<[f32; 2]>,
}

impl Clip {
    /// Creates an owned, finite stereo PCM clip (each channel in [-1,1]).
    pub fn from_stereo_pcm(sample_rate: u32, frames: Vec<[f32; 2]>) -> Result<Self, &'static str> {
        if sample_rate == 0
            || frames.is_empty()
            || frames.len() > MAX_WAV_BYTES / core::mem::size_of::<[f32; 2]>()
            || frames.iter().flatten().any(|s| !(-1.0..=1.0).contains(s))
        {
            return Err("invalid stereo PCM clip");
        }
        Ok(Self {
            sample_rate,
            frames,
        })
    }

    pub fn from_wav(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() < 12
            || bytes.len() > MAX_WAV_BYTES
            || !bytes.starts_with(b"RIFF")
            || &bytes[8..12] != b"WAVE"
        {
            return Err("expected RIFF/WAVE audio within the 32 MiB limit");
        }
        let end = (read_u32(bytes, 4) as usize)
            .checked_add(8)
            .ok_or("invalid WAV size")?;
        let mut chunks = bytes.get(12..end).ok_or("truncated WAV container")?;
        let (mut format, mut pcm) = (None, None);
        while !chunks.is_empty() {
            let header = chunks.get(..8).ok_or("truncated WAV chunk header")?;
            let size = read_u32(header, 4) as usize;
            let end = 8usize.checked_add(size).ok_or("invalid WAV chunk size")?;
            let payload = chunks.get(8..end).ok_or("truncated WAV chunk")?;
            match &header[..4] {
                b"fmt " if format.is_none() => format = Some(payload),
                b"data" if pcm.is_none() => pcm = Some(payload),
                b"fmt " | b"data" => return Err("duplicate WAV format or data chunk"),
                _ => {}
            }
            chunks = chunks
                .get(end..)
                .and_then(|rest| rest.get((size % 2)..))
                .ok_or("missing WAV chunk padding")?;
        }

        let format = format
            .filter(|format| format.len() >= 16)
            .ok_or("missing WAV format")?;
        let channels = read_u16(format, 2);
        let rate = read_u32(format, 4);
        let frame_size = channels.saturating_mul(2);
        if read_u16(format, 0) != 1
            || read_u16(format, 14) != 16
            || !matches!(channels, 1 | 2)
            || rate == 0
            || read_u16(format, 12) != frame_size
            || rate.checked_mul(u32::from(frame_size)) != Some(read_u32(format, 8))
        {
            return Err("expected PCM16 mono or stereo WAV");
        }
        let pcm = pcm.ok_or("missing WAV data")?;
        let frame_size = usize::from(frame_size);
        if pcm.is_empty() || !pcm.len().is_multiple_of(frame_size) {
            return Err("WAV has no complete PCM frames");
        }
        let frames = pcm
            .chunks_exact(frame_size)
            .map(|frame| {
                let left = f32::from(read_u16(frame, 0) as i16) / 32_768.0;
                let right = if channels == 2 {
                    f32::from(read_u16(frame, 2) as i16) / 32_768.0
                } else {
                    left
                };
                [left, right]
            })
            .collect();
        Ok(Self {
            sample_rate: rate,
            frames,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_handles_padding_mono_and_truncation() {
        let mut wav = b"RIFF\0\0\0\0WAVEJUNK\x01\0\0\0a\0fmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\0\x77\x01\0\x02\0\x10\0data\x04\0\0\0\0\x80\0\x40".to_vec();
        let size = (wav.len() as u32 - 8).to_le_bytes();
        wav[4..8].copy_from_slice(&size);
        let clip = Clip::from_wav(&wav).unwrap();
        assert_eq!(clip.sample_rate(), 48_000);
        assert_eq!(clip.frame_count(), 2);
        assert_eq!(clip.frames, [[-1.0; 2], [0.5; 2]]);
        assert!(Clip::from_wav(&wav[..wav.len() - 1]).is_err());
        wav[32] = 2;
        assert!(Clip::from_wav(&wav).is_err());
    }
}
