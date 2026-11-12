//! PCM clips and a bounded stereo mixer independent of the output device.
#![no_std]

extern crate alloc;
#[cfg(feature = "device")]
extern crate std;

mod wav;
pub use wav::{Clip, MAX_WAV_BYTES};

#[cfg(feature = "device")]
mod device;
#[cfg(feature = "device")]
pub use device::{Output, OutputStats};

use alloc::vec::Vec;

const MAX_VOICES: usize = 16;

pub struct Mixer {
    clips: Vec<Clip>,
    voices: [Option<Voice>; MAX_VOICES],
    output_rate: u32,
    master_gain: f32,
    completed: u64,
}

#[derive(Clone, Copy)]
struct Voice {
    clip: usize,
    phase: u64,
    gain: f32,
}

impl Mixer {
    pub fn new(clips: Vec<Clip>, output_rate: u32, master_gain: f32) -> Result<Self, &'static str> {
        if output_rate == 0 || !valid_gain(master_gain) {
            return Err("invalid audio output rate or master gain");
        }
        Ok(Self {
            clips,
            voices: [None; MAX_VOICES],
            output_rate,
            master_gain,
            completed: 0,
        })
    }

    pub fn play(&mut self, clip: usize, gain: f32) -> Result<(), &'static str> {
        validate_play(clip, self.clips.len(), gain)?;
        let slot = self
            .voices
            .iter_mut()
            .find(|voice| voice.is_none())
            .ok_or("audio voice limit reached")?;
        *slot = Some(Voice {
            clip,
            phase: 0,
            gain,
        });
        Ok(())
    }

    /// Produces one stereo frame at the output sample rate.
    pub fn next_frame(&mut self) -> [f32; 2] {
        let mut result = [0.0; 2];
        let rate = u64::from(self.output_rate);
        for slot in &mut self.voices {
            let Some(voice) = slot else {
                continue;
            };
            let clip = &self.clips[voice.clip];
            let index = (voice.phase / rate) as usize;
            let a = clip.frames[index];
            let b = clip.frames.get(index + 1).copied().unwrap_or(a);
            let fraction = (voice.phase % rate) as f32 / self.output_rate as f32;
            for (channel, sample) in result.iter_mut().enumerate() {
                *sample += (a[channel] + (b[channel] - a[channel]) * fraction) * voice.gain;
            }
            voice.phase += u64::from(clip.sample_rate);
            if voice.phase / rate >= clip.frames.len() as u64 {
                *slot = None;
                self.completed += 1;
            }
        }
        result.map(|sample| (sample * self.master_gain).clamp(-1.0, 1.0))
    }

    pub fn completed_voices(&self) -> u64 {
        self.completed
    }
}

fn valid_gain(gain: f32) -> bool {
    (0.0..=1.0).contains(&gain)
}

fn validate_play(clip: usize, count: usize, gain: f32) -> Result<(), &'static str> {
    if clip >= count || !valid_gain(gain) {
        return Err("invalid clip index or voice gain");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn resamples_and_finishes_a_voice() {
        let clip = Clip {
            sample_rate: 2,
            frames: vec![[0.0, 0.0], [1.0, -1.0]],
        };
        let mut mixer = Mixer::new(vec![clip], 4, 1.0).unwrap();
        mixer.play(0, 0.5).unwrap();
        assert_eq!(mixer.next_frame(), [0.0, 0.0]);
        assert_eq!(mixer.next_frame(), [0.25, -0.25]);
        assert_eq!(mixer.next_frame(), [0.5, -0.5]);
        assert_eq!(mixer.next_frame(), [0.5, -0.5]);
        assert_eq!(mixer.next_frame(), [0.0, 0.0]);
        assert_eq!(mixer.completed_voices(), 1);
    }

    #[test]
    fn mixes_clamps_and_reuses_bounded_voices() {
        let clip = Clip {
            sample_rate: 4,
            frames: vec![[0.75, -0.75]],
        };
        let mut mixer = Mixer::new(vec![clip], 4, 0.5).unwrap();
        assert!(mixer.play(1, 1.0).is_err());
        assert!(mixer.play(0, f32::NAN).is_err());
        for _ in 0..MAX_VOICES {
            mixer.play(0, 1.0).unwrap();
        }
        assert!(mixer.play(0, 1.0).is_err());
        assert_eq!(mixer.next_frame(), [1.0, -1.0]);
        assert_eq!(mixer.completed_voices(), MAX_VOICES as u64);
        mixer.play(0, 1.0).unwrap();
        assert_eq!(mixer.next_frame(), [0.375, -0.375]);
    }
}
