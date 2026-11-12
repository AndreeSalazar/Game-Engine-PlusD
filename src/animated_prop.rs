use std::{error::Error, time::Instant};

use crate::model_asset::{self, Upload};
use plusd_animation::{Animator, Interpolation, Keys, Matrix, Playback, Track};
use plusd_assets::{Model, Values};

pub struct AnimatedProp {
    animator: Animator,
    idle: usize,
    celebrate: usize,
    fed: bool,
    last_tick: Option<Instant>,
}

impl AnimatedProp {
    pub fn new(model: Model) -> Result<(Self, Upload), Box<dyn Error>> {
        let (nodes, clips, upload) = model_asset::split(model);
        let find = |name| {
            clips
                .iter()
                .position(|clip| clip.name == name)
                .ok_or_else(|| format!("model is missing the {name} clip"))
        };
        let idle = find("Idle")?;
        let celebrate = find("Celebrate")?;
        let tracks = clips
            .into_iter()
            .map(|clip| {
                clip.channels
                    .into_iter()
                    .map(|channel| Track {
                        node: channel.node,
                        times: channel.times,
                        keys: match channel.values {
                            Values::Translation(keys) => Keys::Translation(keys),
                            Values::Rotation(keys) => Keys::Rotation(keys),
                        },
                        interpolation: if channel.step {
                            Interpolation::Step
                        } else {
                            Interpolation::Linear
                        },
                    })
                    .collect()
            })
            .collect();
        let mut animator = Animator::new(nodes, tracks)?;
        animator.play(idle, Playback::Loop)?;
        Ok((
            Self {
                animator,
                idle,
                celebrate,
                fed: false,
                last_tick: None,
            },
            upload,
        ))
    }

    pub fn advance(&mut self, fed: bool) -> Result<&[Matrix], &'static str> {
        let now = Instant::now();
        let delta = self
            .last_tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.1));
        if self.fed != fed {
            let (clip, playback) = if fed {
                (self.celebrate, Playback::Once)
            } else {
                (self.idle, Playback::Loop)
            };
            self.animator.play(clip, playback)?;
            self.fed = fed;
            eprintln!(
                "Game PlusD animation: {}",
                if fed { "Celebrate" } else { "Idle" }
            );
        } else if self.animator.advance(delta) {
            self.animator.play(self.idle, Playback::Loop)?;
            eprintln!("Game PlusD animation: Idle");
        }
        Ok(self.animator.pose())
    }

    pub fn pause(&mut self) {
        self.last_tick = None;
    }
}
