use super::{EYES, Game, Phase, Result, SIZE};
use image::{Rgba, RgbaImage};
use std::path::Path;

type Ink = [u8; 4];
const DARK: Ink = [6, 13, 34, 255];
const RED: Ink = [255, 63, 39, 255];
const WHITE: Ink = [255, 244, 211, 255];
const CYAN: Ink = [74, 249, 229, 255];

pub(super) struct Art {
    title: RgbaImage,
    platform: RgbaImage,
}
impl Art {
    pub(super) fn load(dir: &Path) -> Result<Self> {
        let load = |name: &str| -> Result<RgbaImage> {
            let im = image::open(dir.join(name))?;
            if [im.width(), im.height()] != SIZE {
                return Err(format!("Dimensiones inesperadas en {name}").into());
            }
            Ok(im.into_rgba8())
        };
        Ok(Self {
            title: load("UI/title.png")?,
            platform: load("Scenes/platform.png")?,
        })
    }
    pub(super) fn paint(&self, g: &Game) -> RgbaImage {
        if g.phase == Phase::Title {
            let mut im = self.title.clone();
            rect(&mut im, 108, 604, 574, 82, RED);
            text(&mut im, 141, 627, "CLIC PARA INICIAR", 5, WHITE);
            text(&mut im, 110, 726, "01 / ANDEN NOCTURNO", 3, CYAN);
            return im;
        }
        let mut im = self.platform.clone();
        for ([x, y], down) in EYES.into_iter().zip(g.disabled) {
            if down {
                for i in 0..85 {
                    for left in [x - 42 + i, x + 42 - i] {
                        rect(&mut im, left - 8, y - 42 + i, 17, 9, DARK);
                        rect(&mut im, left - 4, y - 42 + i, 9, 5, CYAN);
                    }
                }
            }
        }
        let hits = g.disabled.iter().filter(|v| **v).count();
        rect(&mut im, 42, 40, 390, 69, DARK);
        rect(&mut im, 42, 40, 8, 69, CYAN);
        text(&mut im, 72, 61, &format!("DRONES  {hits} / 5"), 4, WHITE);
        rect(&mut im, 1250, 40, 380, 69, DARK);
        text(&mut im, 1275, 61, "BALAS", 4, WHITE);
        for i in 0..8 {
            rect(
                &mut im,
                1430 + i * 22,
                58,
                15,
                34,
                if i < g.ammo as u32 {
                    RED
                } else {
                    [57, 64, 80, 255]
                },
            );
        }
        rect(&mut im, 372, 793, 928, 99, DARK);
        let (label, ink) = match g.phase {
            Phase::Won => ("ANDEN SEGURO  /  CLIC PARA REPETIR", CYAN),
            Phase::Lost => ("SIN BALAS  /  CLIC PARA REINTENTAR", RED),
            _ => match g.last {
                Some(([x, y], false)) => {
                    rect(
                        &mut im,
                        x.saturating_sub(10),
                        y.saturating_sub(2),
                        21,
                        5,
                        RED,
                    );
                    ("FALLO  /  APUNTA AL OJO", RED)
                }
                _ => ("DISPARA A LOS CINCO OJOS", WHITE),
            },
        };
        text(&mut im, 836 - label.len() as u32 * 12, 829, label, 4, ink);
        im
    }
}
fn rect(im: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, ink: Ink) {
    for row in y..(y + h).min(im.height()) {
        for col in x..(x + w).min(im.width()) {
            im.put_pixel(col, row, Rgba(ink));
        }
    }
}
fn text(im: &mut RgbaImage, x: u32, y: u32, s: &str, k: u32, ink: Ink) {
    for (i, c) in s.chars().enumerate() {
        let rows = match c {
            'A' => [14, 17, 17, 31, 17, 17, 17],
            'B' => [30, 17, 17, 30, 17, 17, 30],
            'C' => [15, 16, 16, 16, 16, 16, 15],
            'D' => [30, 17, 17, 17, 17, 17, 30],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'F' => [31, 16, 16, 30, 16, 16, 16],
            'G' => [15, 16, 16, 23, 17, 17, 15],
            'I' => [14, 4, 4, 4, 4, 4, 14],
            'J' => [7, 2, 2, 2, 2, 18, 12],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'N' => [17, 25, 25, 21, 19, 19, 17],
            'O' => [14, 17, 17, 17, 17, 17, 14],
            'P' => [30, 17, 17, 30, 16, 16, 16],
            'R' => [30, 17, 17, 30, 20, 18, 17],
            'S' => [15, 16, 16, 14, 1, 1, 30],
            'T' => [31, 4, 4, 4, 4, 4, 4],
            'U' => [17, 17, 17, 17, 17, 17, 14],
            '/' => [1, 1, 2, 4, 8, 16, 16],
            '0' => [14, 17, 19, 21, 25, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 2, 4, 8, 31],
            '3' => [30, 1, 1, 14, 1, 1, 30],
            '4' => [2, 6, 10, 18, 31, 2, 2],
            '5' => [31, 16, 16, 30, 1, 1, 30],
            _ => [0; 7],
        };
        for (j, row) in rows.iter().enumerate() {
            for b in 0..5 {
                if row & (16 >> b) != 0 {
                    rect(im, x + (i as u32 * 6 + b) * k, y + j as u32 * k, k, k, ink);
                }
            }
        }
    }
}
#[test]
fn project_frames() {
    let art =
        Art::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/XENOFALL/Assets")).unwrap();
    let mut game = Game::default();
    assert_eq!(art.paint(&game).get_pixel(108, 604).0, RED);
    game.start();
    for p in EYES {
        game.shoot(p);
    }
    let im = art.paint(&game);
    for [x, y] in EYES {
        assert_eq!(im.get_pixel(x, y).0, CYAN);
    }
}
