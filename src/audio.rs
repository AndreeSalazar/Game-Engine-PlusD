use std::{
    error::Error,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use plusd_audio::{Clip, MAX_WAV_BYTES, Output};

const FEED_CLIP: usize = 0;
const FIRST_STEP_CLIP: usize = 1;
const STEP_GAIN: f32 = 0.32;

pub struct SceneAudio {
    output: Output,
    step_variants: usize,
    next_step: usize,
    steps_queued: u64,
    steps_skipped: u64,
}

impl SceneAudio {
    pub fn open(
        feed_sound: Option<&Path>,
        step_sounds: Option<&[PathBuf]>,
        gain: f32,
    ) -> Result<Option<Self>, Box<dyn Error>> {
        let mut budget = MAX_WAV_BYTES;
        let feed = match feed_sound {
            Some(path) => {
                let clip = read_clip(path, &mut budget)?;
                eprintln!(
                    "Game PlusD feeding sound: {} ({} frames at {} Hz)",
                    path.display(),
                    clip.frame_count(),
                    clip.sample_rate()
                );
                clip
            }
            None => Clip::from_wav(include_bytes!("../assets/demo/eat.wav"))?,
        };
        let mut clips = vec![feed];
        match step_sounds {
            Some(paths) => {
                for path in paths {
                    clips.push(read_clip(path, &mut budget)?);
                }
            }
            None => clips.push(Clip::from_wav(include_bytes!("../assets/demo/step.wav"))?),
        }
        let step_variants = clips.len() - FIRST_STEP_CLIP;
        match Output::open(clips, gain) {
            Ok(output) => {
                eprintln!("Game PlusD audio: {}", output.summary());
                eprintln!("Game PlusD step sounds: {step_variants} variants");
                Ok(Some(Self {
                    output,
                    step_variants,
                    next_step: 0,
                    steps_queued: 0,
                    steps_skipped: 0,
                }))
            }
            Err(error) => {
                eprintln!("Game PlusD audio unavailable: {error}");
                Ok(None)
            }
        }
    }

    pub fn feed(&mut self) {
        match self.output.play(FEED_CLIP, 1.0) {
            Ok(()) => eprintln!("Game PlusD audio event: Fed"),
            Err(error) => eprintln!("Game PlusD audio event skipped: {error}"),
        }
    }

    pub fn footstep(&mut self) {
        if self.step_variants == 0 {
            return;
        }
        match self
            .output
            .play(FIRST_STEP_CLIP + self.next_step, STEP_GAIN)
        {
            Ok(()) => {
                self.next_step = (self.next_step + 1) % self.step_variants;
                self.steps_queued += 1;
            }
            Err(_) => self.steps_skipped += 1,
        }
    }

    pub fn report(&self) {
        eprintln!(
            "Game PlusD footsteps: {} queued, {} skipped",
            self.steps_queued, self.steps_skipped
        );
        eprintln!("Game PlusD audio stats: {:?}", self.output.stats());
    }
}

fn read_clip(path: &Path, budget: &mut usize) -> Result<Clip, Box<dyn Error>> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(*budget as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.len() > *budget {
        return Err(format!(
            "{}: audio bank exceeds the 32 MiB WAV budget",
            path.display()
        )
        .into());
    }
    *budget -= bytes.len();
    Clip::from_wav(&bytes).map_err(|error| format!("{}: {error}", path.display()).into())
}
