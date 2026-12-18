//! Local procedural snow Foley. Audio callbacks use the engine's bounded mixer.
use plusd_audio::{Clip, Output};

const RATE: u32 = 24_000;
const STEP_VARIANTS: usize = 6;

struct Noise {
    state: u32,
    slow: f32,
    fast: f32,
}
impl Noise {
    fn new(state: u32) -> Self {
        Self {
            state,
            slow: 0.0,
            fast: 0.0,
        }
    }
    fn next(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        ((self.state >> 8) as f32 / 8_388_608.0) - 1.0
    }
    fn bands(&mut self) -> (f32, f32) {
        let noise = self.next();
        self.slow += 0.012 * (noise - self.slow);
        self.fast += 0.19 * (noise - self.fast);
        (self.slow, self.fast)
    }
}

fn clips() -> Result<Vec<Clip>, &'static str> {
    let wind_clip = |seed: u32| {
        let mut noise = Noise::new(seed);
        (0..RATE * 9)
            .map(|i| {
                let t = i as f32 / (RATE * 9) as f32;
                let angle = t * std::f32::consts::TAU;
                let (low, high) = noise.bands();
                let gain = (0.70 + 0.23 * angle.sin() + 0.07 * (3.0 * angle + 1.5).sin())
                    * ((t * 14.0).min(1.0))
                    * (((1.0 - t) * 14.0).min(1.0));
                (low * 0.8 + high * 0.04) * gain
            })
            .collect::<Vec<_>>()
    };
    // Different stereo wind channels, faded at the loop seam and offset in time.
    let left = wind_clip(0x571a_4eef);
    let right = wind_clip(0x39fa_f217);
    let offset = left.len() / 2;
    let wind = (0..left.len())
        .map(|i| {
            let j = (i + offset) % left.len();
            [
                left[i] * 0.68 + right[j] * 0.30,
                left[j] * 0.28 + right[i] * 0.66,
            ]
        })
        .collect();
    let mut out = vec![Clip::from_stereo_pcm(RATE, wind)?];
    for variant in 0..STEP_VARIANTS {
        let packed = variant >= STEP_VARIANTS / 2;
        let mut grit = Noise::new(0x61be_ef24 ^ (variant as u32).wrapping_mul(0xa65d_ac91));
        let duration = if packed { 0.24 } else { 0.33 };
        let seed = variant as f32 * 0.031;
        let frames = (0..(RATE as f32 * duration) as usize)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let (low, high) = grit.bands();
                let crackle = grit.next() * ((t * (388.0 + seed * 90.0)).sin().max(0.0)).powi(4);
                let envelope =
                    (t * 145.0).min(1.0) * (-t * (if packed { 25.0 } else { 15.0 })).exp();
                let crunch = (low * 0.56 + high * 0.52 + crackle * 0.16) * envelope;
                let settle =
                    (1.0 - ((t - 0.085 - seed * 0.25) * 15.5).abs()).max(0.0) * high * 0.095;
                [crunch + settle, crunch + settle]
            })
            .collect();
        out.push(Clip::from_stereo_pcm(RATE, frames)?);
    }
    Ok(out)
}

pub(super) struct Sound {
    wind: Output,
    step: usize,
}
impl Sound {
    pub(super) fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let mut output = Output::open(clips()?, 0.58)?;
        output.play_looped(0, 0.47)?;
        Ok(Self {
            wind: output,
            step: 0,
        })
    }

    pub(super) fn foot(&mut self, packed: f32) {
        let material = usize::from(packed > 0.55) * (STEP_VARIANTS / 2);
        let _ = self
            .wind
            .play(1 + material + self.step % (STEP_VARIANTS / 2), 0.69);
        self.step += 1;
    }

    pub(super) fn stats(&self) -> plusd_audio::OutputStats {
        self.wind.stats()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wind_and_six_foley_variants_are_bounded_pcm() {
        let clips = clips().unwrap();
        assert_eq!(clips.len(), 1 + STEP_VARIANTS);
        assert_eq!(clips[0].frame_count(), (RATE * 9) as usize);
        assert!(clips[1].frame_count() > clips[4].frame_count());
    }
}
