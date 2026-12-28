use std::{error::Error, time::Instant};

use crate::model_asset::{self, Upload};
use plusd_animation::{Animator, Interpolation, Keys, Matrix, Playback, Skin, Track};
use plusd_assets::{Model, Values};

pub struct AnimatedProp {
    animator: Animator,
    skin: Option<Skin>,
    idle: usize,
    celebrate: usize,
    sleep: Option<usize>,
    headpats: Option<usize>,
    fed: bool,
    sleeping: bool,
    last_tick: Option<Instant>,
}

pub struct Pose<'a> {
    pub nodes: &'a [Matrix],
    pub vertices: Option<&'a [[f32; 6]]>,
}

const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

impl AnimatedProp {
    pub fn new(mut model: Model) -> Result<(Self, Upload), Box<dyn Error>> {
        let skin = if let Some(skin) = model.skin.take() {
            let deformer = Skin::new(
                model.vertices.clone(),
                skin.influences,
                skin.joints,
                skin.inverse_bind,
            )?;
            // Skinning produces model-space geometry, so the draw uses a single identity instance.
            for part in &mut model.parts {
                part.node = 0;
            }
            Some(deformer)
        } else {
            None
        };
        let (nodes, clips, upload) = model_asset::split(model);
        let find = |name| {
            clips
                .iter()
                .position(|clip| clip.name == name)
                .ok_or_else(|| format!("model is missing the {name} clip"))
        };
        let idle = find("Idle")?;
        let celebrate = find("Celebrate")?;
        let sleep = clips.iter().position(|clip| clip.name == "Sleep");
        let headpats = clips.iter().position(|clip| clip.name == "Headpats");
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
                            Values::Scale(keys) => Keys::Scale(keys),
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
                skin,
                idle,
                celebrate,
                sleep,
                headpats,
                fed: false,
                sleeping: false,
                last_tick: None,
            },
            upload,
        ))
    }

    pub fn headpats(&mut self) -> Result<(), &'static str> {
        if let Some(clip) = self.headpats {
            self.animator.play(clip, Playback::Once)?;
            self.pause();
            eprintln!("Game PlusD animation: Headpats");
        }
        Ok(())
    }

    pub fn reset(&mut self) -> Result<(), &'static str> {
        self.fed = false;
        self.sleeping = false;
        self.pause();
        self.animator.play(self.idle, Playback::Loop)
    }

    pub fn advance(&mut self, fed: bool, sleeping: bool) -> Result<Pose<'_>, &'static str> {
        let now = Instant::now();
        let delta = self
            .last_tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.1));
        if self.fed != fed || self.sleeping != sleeping {
            let (clip, playback, name) = if sleeping {
                self.sleep
                    .map_or((self.idle, Playback::Loop, "Idle"), |clip| {
                        (clip, Playback::Loop, "Sleep")
                    })
            } else if fed {
                (self.celebrate, Playback::Once, "Celebrate")
            } else {
                (self.idle, Playback::Loop, "Idle")
            };
            self.animator.play(clip, playback)?;
            self.fed = fed;
            self.sleeping = sleeping;
            eprintln!("Game PlusD animation: {name}");
        } else if self.animator.advance(delta) {
            self.animator.play(self.idle, Playback::Loop)?;
            eprintln!("Game PlusD animation: Idle");
        }
        let pose = self.animator.pose();
        match &mut self.skin {
            Some(skin) => Ok(Pose {
                nodes: core::slice::from_ref(&IDENTITY),
                vertices: Some(skin.deform(pose)?),
            }),
            None => Ok(Pose {
                nodes: pose,
                vertices: None,
            }),
        }
    }

    pub fn pause(&mut self) {
        self.last_tick = None;
    }
}
