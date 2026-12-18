//! Local procedural snow Foley. Audio callbacks use the engine's bounded mixer.
use super::{
    refuge_room::DoorCue,
    service::Cue as LinkCue,
    snow_surface::{Foley, Landing, foley},
};
use plusd_audio::{Clip, Mixer, Output};
use std::{fs::OpenOptions, io::Write, path::Path};

const RATE: u32 = 24_000;
const VARIANTS: usize = 3;
const STEP_VARIANTS: usize = VARIANTS * 3;
#[cfg(test)]
const DOOR_VARIANTS: usize = 2;
fn door_clip(cue: DoorCue) -> usize {
    1 + STEP_VARIANTS + usize::from(cue == DoorCue::Latch)
}
const SOLID_FOLEY: usize = 1 + STEP_VARIANTS + 2;
const LINK_FIRST: usize = SOLID_FOLEY + 3;
fn solid_step_pcm(style: usize) -> Vec<[f32; 2]> {
    let mut noise = Noise::new(0x1dfdb121u32.wrapping_add(style as u32 * 713));
    let wood = style != 2;
    (0..RATE / 4)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let (low, high) = noise.bands();
            let body = ((t * if wood { 695.0 } else { 1340.0 }).sin() * 0.28
                + (t * 428.0).sin() * if wood { 0.25 } else { 0.09 })
                * (t * 460.0).min(1.0)
                * (-t * 43.0).exp();
            let heel = (high - low)
                * 0.36
                * (t * 2350.0).min(1.0)
                * (-t * if wood { 93.0 } else { 59.0 }).exp();
            let damp = style == 1;
            let brush = if damp {
                0.14 * high * (t * 140.0).min(1.0) * (-t * 22.0).exp()
            } else {
                0.0
            };
            let y = body + heel * if damp { 0.45 } else { 1.0 } + brush;
            [y, y * 0.96]
        })
        .collect()
}
fn door_pcm(cue: DoorCue) -> Vec<[f32; 2]> {
    let shut = cue == DoorCue::Latch;
    let mut noise = Noise::new(if shut { 0x17ca4235 } else { 0xace59113 });
    (0..RATE / 3)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let (low, high) = noise.bands();
            let (accent, tail) = if shut {
                ((t - 0.014).max(0.0), 30.0)
            } else {
                (t, 52.0)
            };
            let wood = (t * 445.0).sin()
                * 0.28
                * (t * 950.0).min(1.0)
                * (-t * 43.0).exp()
                * (if shut { 1.0 } else { 0.22 });
            let snap = ((accent * 6980.0).sin() * 0.38
                + (accent * 10637.0).sin() * 0.22
                + (high - low) * 0.40)
                * (accent * 1900.0).min(1.0)
                * (-accent * 171.0).exp();
            let scrape = 0.25 * (high - low) * (t * 35.0).min(1.0) * (-t * tail).exp();
            let y = wood + snap * 0.49 + scrape;
            [y * 0.92, y]
        })
        .collect()
}

fn link_clip(cue: LinkCue) -> usize {
    LINK_FIRST
        + match cue {
            LinkCue::Start => 0,
            LinkCue::RadioStatic => 1,
            LinkCue::RadioClear => 2,
            LinkCue::RadioSearching => 3,
        }
}

fn link_pcm(cue: LinkCue) -> Vec<[f32; 2]> {
    let mut noise = Noise::new(0x8cc7f812);
    let tau = std::f32::consts::TAU;
    (0..RATE * 3 / 2)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let (low, high) = noise.bands();
            let tone = |hz: f32| (t * tau * hz).sin();
            let note = |from: f32, len: f32, hz: f32| {
                let age = t - from;
                if age < 0.0 || age >= len {
                    0.0
                } else {
                    (age * tau * hz).sin() * (age * 95.0).min(1.0) * ((len - age) * 38.0).min(1.0)
                }
            };
            let x = match cue {
                LinkCue::Start => {
                    let click = high * 1.05 * (t * 990.0).min(1.0) * (-t * 72.0).exp();
                    let motor = (tone(88.0) + 0.65 * tone(141.0) + 0.33 * tone(331.0))
                        * 0.18
                        * (t * 10.0).min(1.0)
                        * ((1.40 - t) * 5.0).clamp(0.0, 1.0);
                    click + motor + note(1.14, 0.26, 620.0) * 0.31
                }
                LinkCue::RadioStatic => {
                    let edge = (t * 25.0).min(1.0) * ((1.35 - t) * 16.0).clamp(0.0, 1.0);
                    (high - low * 0.55) * (0.65 + 0.22 * tone(14.0)) * edge
                        + note(0.025, 0.075, 275.0) * 0.24
                }
                LinkCue::RadioClear => {
                    note(0.04, 0.17, 530.0) * 0.54
                        + note(0.27, 0.18, 740.0) * 0.51
                        + note(0.57, 0.28, 985.0) * 0.42
                }
                LinkCue::RadioSearching => {
                    note(0.05, 0.09, 410.0) * 0.43 + note(0.25, 0.09, 410.0) * 0.40
                }
            };
            [x.clamp(-0.95, 0.95), (x * 0.94).clamp(-0.95, 0.95)]
        })
        .collect()
}

fn clip_index(surface: Foley, step: usize) -> usize {
    1 + VARIANTS
        * match surface {
            Foley::Powder => 0,
            Foley::Packed => 1,
            Foley::Crust => 2,
        }
        + step % VARIANTS
}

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

fn clips(with_service: bool) -> Result<Vec<Clip>, &'static str> {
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
        let packed = (VARIANTS..VARIANTS * 2).contains(&variant);
        let crust = variant >= VARIANTS * 2;
        let mut grit = Noise::new(0x61be_ef24 ^ (variant as u32).wrapping_mul(0xa65d_ac91));
        let duration = if crust {
            0.155
        } else if packed {
            0.24
        } else {
            0.33
        };
        let seed = variant as f32 * 0.031;
        let frames = (0..(RATE as f32 * duration) as usize)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let (low, high) = grit.bands();
                if crust {
                    let mut chip = 0.0;
                    for (delay, amp) in [
                        (0.002, 0.38),
                        (0.011 + seed * 0.066, 0.26),
                        (0.03 + seed * 0.08, 0.21),
                    ] {
                        let age = t - delay;
                        if age >= 0.0 {
                            let snapped =
                                (age * (2540.0 + seed * 1800.0)).sin() * 0.44 + grit.next() * 0.56;
                            chip += amp * (age * 1700.0).min(1.0) * (-age * 220.0).exp() * snapped;
                        }
                    }
                    let tail = (high - low) * 0.19 * (t * 200.0).min(1.0) * (-t * 44.0).exp();
                    return [chip + tail, chip + tail];
                }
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
    for cue in [DoorCue::Unlatch, DoorCue::Latch] {
        out.push(Clip::from_stereo_pcm(RATE, door_pcm(cue))?);
    }
    for style in 0..3 {
        out.push(Clip::from_stereo_pcm(RATE, solid_step_pcm(style))?);
    }
    if with_service {
        for cue in [
            LinkCue::Start,
            LinkCue::RadioStatic,
            LinkCue::RadioClear,
            LinkCue::RadioSearching,
        ] {
            out.push(Clip::from_stereo_pcm(RATE, link_pcm(cue))?);
        }
    }
    Ok(out)
}

pub(super) fn foley_weights(h: f32) -> [f32; 3] {
    let t = ((h - 0.23) / 0.46).clamp(0.0, 1.0);
    let u = ((h - 0.67) / 0.27).clamp(0.0, 1.0);
    [(1.0 - t).sqrt(), (t * (1.0 - u)).sqrt(), (t * u).sqrt()]
}

fn landing_mix(step: Landing, index: usize) -> impl Iterator<Item = (usize, f32)> {
    let gain = (0.40 + 0.24 * step.pressure + 0.85 * step.sink).clamp(0.45, 0.76);
    [Foley::Powder, Foley::Packed, Foley::Crust]
        .into_iter()
        .zip(foley_weights(step.hardness))
        .filter(|&(_, w)| w > 0.07)
        .map(move |(material, w)| (clip_index(material, index), w * gain))
}

pub(super) struct Sound {
    wind: Output,
    step: usize,
}
impl Sound {
    pub(super) fn open(with_service: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let mut output = Output::open(clips(with_service)?, 0.58)?;
        output.play_looped(0, 0.47)?;
        Ok(Self {
            wind: output,
            step: 0,
        })
    }

    pub(super) fn wind_level(&self, gain: f32) {
        self.wind_profile(gain, 1.0);
    }

    pub(super) fn wind_profile(&self, gain: f32, tone: f32) {
        self.wind.set_loop_level(gain);
        self.wind.set_loop_tone(tone);
    }

    pub(super) fn door(&mut self, cue: DoorCue, distance: f32) {
        let gain = (0.80 / (1.0 + distance * distance * 0.24)).clamp(0.035, 0.80);
        let _ = self.wind.play(door_clip(cue), gain);
    }

    pub(super) fn service(&mut self, cue: LinkCue) {
        let _ = self.wind.play(link_clip(cue), 0.58);
    }

    pub(super) fn foot(&mut self, hardness: f32) {
        let _ = self.wind.play(clip_index(foley(hardness), self.step), 0.69);
        self.step += 1;
    }

    pub(super) fn foot_landing(&mut self, step: Landing) {
        for (clip, gain) in landing_mix(step, self.step) {
            let _ = self.wind.play(clip, gain);
        }
        self.step += 1;
    }

    pub(super) fn foot_solid(
        &mut self,
        floor: super::wet_trail::Floor,
        moisture: f32,
        pressure: f32,
    ) {
        use super::wet_trail::Floor;
        let gain = (0.47 + 0.19 * pressure).clamp(0.45, 0.72);
        if floor == Floor::Stone {
            let _ = self.wind.play(SOLID_FOLEY + 2, gain);
        } else if floor == Floor::Wood {
            let wet = (moisture * 2.9).clamp(0.0, 1.0);
            let _ = self.wind.play(SOLID_FOLEY, gain * (1.0 - wet).sqrt());
            if wet > 0.02 {
                let _ = self.wind.play(SOLID_FOLEY + 1, gain * wet.sqrt());
            }
        }
        self.step = self.step.wrapping_add(1);
    }

    pub(super) fn stats(&self) -> plusd_audio::OutputStats {
        self.wind.stats()
    }
}

pub(super) fn export_service(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut mixer = Mixer::new(clips(true)?, RATE, 0.58)?;
    let mut audio_pcm = Vec::new();
    for cue in [LinkCue::RadioStatic, LinkCue::Start, LinkCue::RadioClear] {
        mixer.play(link_clip(cue), 0.58)?;
        for _ in 0..RATE * 2 {
            for sample in mixer.next_frame() {
                audio_pcm.extend_from_slice(&((sample * 32767.0).round() as i16).to_le_bytes());
            }
        }
    }
    if mixer.completed_voices() != 3 {
        return Err("service audio omitted a cue".into());
    }
    save_pcm(path, &audio_pcm, 3, "nieves_service_foley")
}

/// Headless proof uses the same clips, mixer, and gain as live footsteps.
pub(super) fn export_comparison(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut mixer = Mixer::new(clips(false)?, RATE, 0.58)?;
    let mut pcm = Vec::new();
    let interval = RATE * 57 / 100;
    for surface in [Foley::Powder, Foley::Crust] {
        for n in 0..VARIANTS {
            mixer.play(clip_index(surface, n), 0.69)?;
            for _ in 0..interval {
                for v in mixer.next_frame() {
                    pcm.extend_from_slice(&((v * 32_767.0).round() as i16).to_le_bytes());
                }
            }
        }
        pcm.resize(pcm.len() + (RATE as usize * 4 * 40 / 100), 0);
    }
    if mixer.completed_voices() != 6 {
        return Err("snow Foley export omitted a voice".into());
    }
    save_pcm(path, &pcm, 6, "nieves_snow_foley")
}

pub(super) fn export_landings(
    path: &Path,
    landings: &[Landing],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut mixer = Mixer::new(clips(false)?, RATE, 0.58)?;
    let mut pcm = Vec::new();
    let mut voices = 0;
    for (i, &step) in landings.iter().enumerate() {
        for (clip, gain) in landing_mix(step, i) {
            mixer.play(clip, gain)?;
            voices += 1;
        }
        for _ in 0..RATE * 52 / 100 {
            for v in mixer.next_frame() {
                pcm.extend_from_slice(&((v * 32767.0).round() as i16).to_le_bytes());
            }
        }
        if i == 2 {
            pcm.resize(pcm.len() + RATE as usize * 4 / 2, 0);
        }
    }
    if mixer.completed_voices() != voices || voices == 0 {
        return Err("snow landing WAV omitted voices".into());
    }
    save_pcm(path, &pcm, voices, "nieves_snow_landing_wav")
}
/// Same room state, filter and mechanical sounds as the live path.
pub(super) fn export_door(
    path: &Path,
    scene: &super::Scene,
) -> Result<(), Box<dyn std::error::Error>> {
    use super::refuge_room::{Room, Use};
    let mut room = Room::new(scene).map_err(|e| e.to_string())?;
    let mut cam = room.door_camera(scene).map_err(|e| e.to_string())?;
    let eye = cam.view().0;
    let original = room.draft(eye);
    let mut mixer = Mixer::new(clips(false)?, RATE, 0.58)?;
    mixer.set_loop_level(original.gain * 1.60);
    mixer.set_loop_tone(original.tone);
    mixer.play_looped(0, 0.69)?;
    let mut pcm = Vec::new();
    let mut cues = Vec::new();
    let mut open_gain = 0.0_f32;
    for i in 0..375 {
        if i == 60 || i == 222 {
            room.aim_door(&mut cam);
            if room.interact(&cam) != Some(Use::Door) {
                return Err("door reference interaction missed".into());
            }
        }
        room.tick(1.0 / 60.0, cam.position());
        let draft = room.draft(eye);
        open_gain = open_gain.max(draft.gain);
        mixer.set_loop_level(draft.gain * 1.60);
        mixer.set_loop_tone(draft.tone);
        if let Some(cue) = room.take_cue() {
            cues.push(cue);
            mixer.play(door_clip(cue), 0.56)?;
        }
        for _ in 0..RATE / 60 {
            for v in mixer.next_frame() {
                pcm.extend_from_slice(&((v * 32767.0).round() as i16).to_le_bytes());
            }
        }
    }
    let sealed = room.draft(eye);
    if cues != [DoorCue::Unlatch, DoorCue::Latch]
        || mixer.completed_voices() != 2
        || sealed.opening != 0.0
        || open_gain < sealed.gain * 3.0
    {
        return Err("door audio comparison did not open and reseal from the same position".into());
    }
    println!(
        "{}",
        serde_json::json!({"type":"nieves_refuge_door_audio","same_listener":true,
        "closed_wind":sealed.gain,"open_wind":open_gain,"closed_tone":sealed.tone,"cues":2})
    );
    save_pcm(path, &pcm, 2, "nieves_refuge_door_wav")
}
fn save_pcm(
    path: &Path,
    pcm: &[u8],
    voices: u64,
    kind: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let n = pcm.len() as u32;
    let mut header = Vec::new();
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&(n + 36).to_le_bytes());
    header.extend_from_slice(b"WAVEfmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&2u16.to_le_bytes());
    header.extend_from_slice(&RATE.to_le_bytes());
    header.extend_from_slice(&(RATE * 4).to_le_bytes());
    header.extend_from_slice(&4u16.to_le_bytes());
    header.extend_from_slice(&16u16.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&n.to_le_bytes());
    header.extend_from_slice(pcm);
    let clip = Clip::from_wav(&header)?;
    if clip.frame_count() != n as usize / 4 {
        return Err("snow Foley export omitted a voice".into());
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&header)?;
    file.flush()?;
    println!(
        "{}",
        serde_json::json!({"type":kind,"rate":RATE,"frames":clip.frame_count(),"voices":voices})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foley_mix_keeps_energy_and_crossfades_materials() {
        for i in 0..=100 {
            let w = foley_weights(i as f32 / 100.0);
            assert!((w.into_iter().map(|k| k * k).sum::<f32>() - 1.0).abs() < 1e-5);
        }
        assert_eq!(foley_weights(0.12), [1.0, 0.0, 0.0]);
        assert_eq!(foley_weights(0.98), [0.0, 0.0, 1.0]);
    }
    #[test]
    fn wind_and_nine_foley_variants_are_bounded_pcm() {
        let clips = clips(true).unwrap();
        assert_eq!(clips.len(), 1 + STEP_VARIANTS + DOOR_VARIANTS + 3 + 4);
        assert_eq!(clips[0].frame_count(), (RATE * 9) as usize);
        assert!(clips[1].frame_count() > clips[4].frame_count());
        assert!(clips[4].frame_count() > clips[7].frame_count());
        let attack = |surface| {
            let mut mixer = Mixer::new(super::clips(false).unwrap(), RATE, 1.0).unwrap();
            mixer.play(clip_index(surface, 0), 1.0).unwrap();
            let mut last = 0.0;
            let mut energy = 0.0;
            let mut derivative = 0.0;
            for _ in 0..RATE * 55 / 1000 {
                let x = mixer.next_frame()[0];
                energy += x * x;
                derivative += (x - last) * (x - last);
                last = x;
            }
            derivative / energy
        };
        assert!(attack(Foley::Crust) > attack(Foley::Powder) * 1.4);
    }
}
