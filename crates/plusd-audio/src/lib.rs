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
    loop_level: f32,
    loop_target: f32,
    loop_tone: f32,
    tone_target: f32,
    loop_low: [f32; 2],
    completed: u64,
}

#[derive(Clone, Copy)]
struct Voice {
    clip: usize,
    phase: u64,
    gain: f32,
    looped: bool,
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
            loop_level: 1.0,
            loop_target: 1.0,
            loop_tone: 1.0,
            tone_target: 1.0,
            loop_low: [0.0; 2],
            completed: 0,
        })
    }

    pub fn play(&mut self, clip: usize, gain: f32) -> Result<(), &'static str> {
        self.start(clip, gain, false)
    }

    pub fn play_looped(&mut self, clip: usize, gain: f32) -> Result<(), &'static str> {
        self.start(clip, gain, true)
    }

    fn start(&mut self, clip: usize, gain: f32, looped: bool) -> Result<(), &'static str> {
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
            looped,
        });
        Ok(())
    }

    /// Target amplitude for loops only; the mixer smooths changes without touching one-shots.
    pub fn set_loop_level(&mut self, level: f32) {
        if level.is_finite() {
            self.loop_target = level.clamp(0.0, 2.0);
        }
    }

    /// Blend the live loop with a muffled version; one-shots are unaffected.
    pub fn set_loop_tone(&mut self, tone: f32) {
        if tone.is_finite() {
            self.tone_target = tone.clamp(0.0, 1.0);
        }
    }

    /// Produces one stereo frame at the output sample rate.
    pub fn next_frame(&mut self) -> [f32; 2] {
        let mut result = [0.0; 2];
        let mut loop_sum = [0.0; 2];
        let rate = u64::from(self.output_rate);
        self.loop_level +=
            (self.loop_target - self.loop_level) * (18.0 / self.output_rate as f32).min(1.0);
        self.loop_tone +=
            (self.tone_target - self.loop_tone) * (16.0 / self.output_rate as f32).min(1.0);
        for slot in &mut self.voices {
            let Some(voice) = slot else {
                continue;
            };
            let clip = &self.clips[voice.clip];
            let index = (voice.phase / rate) as usize;
            let a = clip.frames[index];
            let b = clip
                .frames
                .get(index + 1)
                .copied()
                .unwrap_or_else(|| if voice.looped { clip.frames[0] } else { a });
            let fraction = (voice.phase % rate) as f32 / self.output_rate as f32;
            let bus = if voice.looped {
                &mut loop_sum
            } else {
                &mut result
            };
            for (channel, sample) in bus.iter_mut().enumerate() {
                *sample += (a[channel] + (b[channel] - a[channel]) * fraction) * voice.gain;
            }
            voice.phase += u64::from(clip.sample_rate);
            let end = clip.frames.len() as u64 * rate;
            if voice.phase >= end {
                if voice.looped {
                    voice.phase %= end;
                } else {
                    *slot = None;
                    self.completed += 1;
                }
            }
        }
        let alpha = (2600.0 / self.output_rate as f32).min(1.0); // approx. 400 Hz one-pole
        for (i, v) in result.iter_mut().enumerate() {
            self.loop_low[i] += (loop_sum[i] - self.loop_low[i]) * alpha;
            *v += self.loop_level
                * (self.loop_low[i] + (loop_sum[i] - self.loop_low[i]) * self.loop_tone);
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
    fn loop_gain_smooths_without_resetting_phase_or_weakening_one_shots() {
        let wind = Clip::from_stereo_pcm(24000, vec![[0.25, 0.0], [0.35, 0.0]]).unwrap();
        let step = Clip::from_stereo_pcm(24000, vec![[0.0, 0.4]; 3]).unwrap();
        let mut mixer = Mixer::new(vec![wind, step], 24000, 1.0).unwrap();
        mixer.play_looped(0, 1.0).unwrap();
        assert_eq!(mixer.next_frame(), [0.25, 0.0]);
        mixer.set_loop_level(0.2);
        mixer.play(1, 1.0).unwrap();
        let next = mixer.next_frame();
        assert!((next[0] - 0.35).abs() < 0.001);
        assert_eq!(next[1], 0.4);
        for _ in 0..12000 {
            mixer.next_frame();
        }
        assert!((mixer.next_frame()[0] - 0.05).abs() < 0.001);
        assert_eq!(mixer.completed_voices(), 1);
    }

    #[test]
    fn muffled_loop_removes_high_frequency_without_muting_a_one_shot() {
        let wind = Clip::from_stereo_pcm(24000, vec![[0.5, 0.0], [-0.5, 0.0]]).unwrap();
        let click = Clip::from_stereo_pcm(24000, vec![[0.0, 0.4]; 2]).unwrap();
        let mut mixer = Mixer::new(vec![wind, click], 24000, 1.0).unwrap();
        mixer.play_looped(0, 1.0).unwrap();
        mixer.set_loop_tone(0.0);
        for _ in 0..24000 {
            mixer.next_frame();
        }
        mixer.play(1, 1.0).unwrap();
        let [left, right] = mixer.next_frame();
        assert!(left.abs() < 0.05);
        assert_eq!(right, 0.4);
    }
    #[test]
    fn looping_interpolates_across_the_seam_without_completing() {
        let clip = Clip::from_stereo_pcm(2, vec![[0.0; 2], [1.0; 2]]).unwrap();
        let mut mixer = Mixer::new(vec![clip], 4, 1.0).unwrap();
        mixer.play_looped(0, 1.0).unwrap();
        let frames: Vec<_> = (0..6).map(|_| mixer.next_frame()[0]).collect();
        assert_eq!(frames, [0.0, 0.5, 1.0, 0.5, 0.0, 0.5]);
        assert_eq!(mixer.completed_voices(), 0);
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
