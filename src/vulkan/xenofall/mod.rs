//! XENOFALL · prueba de puntería sobre una ilustración fija.
mod art;
use plusd_audio::{Clip, Output};
use plusd_vulkan::{Context, Present};
use plusd_window::{Event, Key, WindowConfig};
use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const SIZE: [u32; 2] = [1672, 941];
const EYES: [[u32; 2]; 5] = [[267, 325], [530, 572], [844, 343], [1146, 572], [1405, 326]];
#[derive(Default, Debug, PartialEq, Eq)]
enum Phase {
    #[default]
    Title,
    Play,
    Won,
    Lost,
}
#[derive(Default)]
struct Game {
    phase: Phase,
    ammo: u8,
    disabled: [bool; 5],
    last: Option<([u32; 2], bool)>,
}
impl Game {
    fn start(&mut self) {
        *self = Self {
            phase: Phase::Play,
            ammo: 8,
            ..Self::default()
        };
    }
    fn shoot(&mut self, p: [u32; 2]) -> bool {
        if self.phase != Phase::Play {
            return false;
        }
        self.ammo -= 1;
        let hit = EYES.iter().enumerate().find(|(i, [x, y])| {
            let dx = (p[0] as f64 - *x as f64) / 72.;
            let dy = (p[1] as f64 - *y as f64) / 48.;
            !self.disabled[*i] && dx * dx + dy * dy <= 1.
        });
        if let Some((i, _)) = hit {
            self.disabled[i] = true;
        }
        self.last = Some((p, hit.is_some()));
        if self.disabled.iter().all(|v| *v) {
            self.phase = Phase::Won;
        } else if self.ammo == 0 {
            self.phase = Phase::Lost;
        }
        hit.is_some()
    }
}
fn map_click([x, y]: [f64; 2], [w, h]: [u32; 2]) -> Option<[u32; 2]> {
    if !(0.0..w as f64).contains(&x) || !(0.0..h as f64).contains(&y) {
        return None;
    }
    Some([
        (x * SIZE[0] as f64 / w as f64) as u32,
        (y * SIZE[1] as f64 / h as f64) as u32,
    ])
}
fn sound() -> Result<Output> {
    let mut clips = Vec::new();
    for (frequency, sweep) in [(430., 1600.), (320., -1500.), (760., 2200.)] {
        let frames = (0..9600)
            .map(|i| {
                let t = i as f32 / 48000.;
                let sample =
                    (std::f32::consts::TAU * t * (frequency + t * sweep)).sin() * (-22. * t).exp();
                [sample; 2]
            })
            .collect();
        clips.push(Clip::from_stereo_pcm(48000, frames)?);
    }
    Output::open(clips, 0.22)
}
pub(super) fn run(root: &Path) -> Result<()> {
    let assets = root.join("Assets");
    let art = art::Art::load(&assets)?;
    let mut audio = sound()
        .map_err(|e| eprintln!("XENOFALL sin audio: {e}"))
        .ok();
    let mut game = Game::default();
    let mut display = None;
    let mut dirty = true;
    let limit = std::env::var("PLUSD_VK_FRAMES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let mut frames = 0u32;
    let replay = limit > 0 && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some();
    plusd_window::run(
        WindowConfig {
            title: "XENOFALL · PlusD Vulkan",
            logical_size: [1280, 720],
        },
        |window, event| {
            let size = window.drawable_size();
            match event {
                Event::Ready => {
                    let mut options = plusd_vulkan::validation_from_env();
                    options.presentation = true;
                    let context = Context::new(options)?;
                    eprintln!("XENOFALL · {}", context.summary());
                    display = Some(Present::new(context, window.clone(), size)?);
                    dirty = true;
                    window.request_redraw();
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    if let Some(d) = &mut display
                        && !size.contains(&0)
                    {
                        d.resize(size)?;
                        dirty = true;
                    }
                }
                Event::PrimaryClick if !replay && !size.contains(&0) => {
                    let cue = if game.phase == Phase::Play {
                        let Some(p) = window.pointer_position().and_then(|p| map_click(p, size))
                        else {
                            return Ok(());
                        };
                        if game.shoot(p) { 2 } else { 1 }
                    } else {
                        game.start();
                        0
                    };
                    if let Some(out) = &mut audio {
                        let _ = out.play(cue, 1.);
                    }
                    window.set_crosshair(game.phase == Phase::Play);
                    dirty = true;
                    window.request_redraw();
                }
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    repeat: false,
                } => {
                    if game.phase == Phase::Title {
                        window.request_exit();
                    } else {
                        game = Game::default();
                        window.set_crosshair(false);
                        dirty = true;
                        window.request_redraw();
                    }
                }
                Event::RedrawRequested if !size.contains(&0) => {
                    let Some(d) = &mut display else {
                        return Ok(());
                    };
                    if dirty {
                        let frame = art.paint(&game);
                        d.set_external_rgba(SIZE, frame.as_raw())?;
                        dirty = false;
                    }
                    window.pre_present_notify();
                    match d.draw([0., 0., 0., 1.]) {
                        Ok(()) => {}
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            d.recreate()?;
                            dirty = true;
                            window.request_redraw();
                            return Ok(());
                        }
                        Err(e) => return Err(e.into()),
                    }
                    if limit > 0 {
                        frames += 1;
                        if replay {
                            match frames {
                                1 => game.start(),
                                2..=6 => {
                                    game.shoot(EYES[frames as usize - 2]);
                                }
                                7 => game.start(),
                                8..=15 => {
                                    game.shoot([0, 0]);
                                }
                                _ => {}
                            }
                            eprintln!("XF01 {frames}: {:?}, {} balas", game.phase, game.ammo);
                            dirty = frames <= 15;
                        }
                        if frames >= limit {
                            println!("XENOFALL: {frames} cuadros");
                            window.request_exit();
                        } else {
                            window.request_redraw();
                        }
                    }
                }
                Event::CloseRequested => display = None,
                _ => {}
            }
            Ok(())
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_bullet_wins() {
        let mut g = Game::default();
        g.start();
        assert!(g.shoot(EYES[0]));
        for _ in 0..3 {
            assert!(!g.shoot(EYES[0]));
        }
        for p in &EYES[1..] {
            assert!(g.shoot(*p));
        }
        assert_eq!(g.ammo, 0);
        assert_eq!(g.phase, Phase::Won);
    }
    #[test]
    fn loss_and_retry() {
        let mut g = Game::default();
        g.start();
        for _ in 0..9 {
            g.shoot([0, 0]);
        }
        assert_eq!(g.phase, Phase::Lost);
        g.start();
        assert_eq!(g.ammo, 8);
        assert_eq!(g.phase, Phase::Play);
        assert_eq!(map_click([640., 360.], [1280, 720]), Some([836, 470]));
        assert_eq!(map_click([0., 0.], [0, 0]), None);
    }
}
