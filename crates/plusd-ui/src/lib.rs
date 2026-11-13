//! CPU layout for the in-game status HUD.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Morning,
    Afternoon,
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ration {
    Available,
    Carrying,
    Fed,
    Missed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub children: u8,
    pub ration: Ration,
}

pub struct Rect {
    pub bounds: [f32; 4],
    pub color: [f32; 4],
    pub uv: [f32; 4],
}

pub const ATLAS_SIZE: [u32; 2] = [1024, 480];

/// Phase, food and population art baked by the local HUD converter.
pub fn original_layout(out: &mut Vec<Rect>, status: Status, [width, height]: [u32; 2], dpi: f32) {
    out.clear();
    if width < 116 || height < 68 || !dpi.is_finite() || dpi <= 0.0 {
        return;
    }
    let [w, h] = [width as f32, height as f32];
    let scale = dpi.min(w / 320.0).min(h / 260.0);
    let mut add = |x: f32, y: f32, width: f32, height: f32, tile: u32| {
        let left = (tile % 4) as f32 * 256.0;
        let top = (tile / 4) as f32 * 96.0;
        out.push(Rect {
            bounds: [
                x / w * 2.0 - 1.0,
                1.0 - y / h * 2.0,
                width / w * 2.0,
                height / h * 2.0,
            ],
            color: [1.0; 4],
            uv: [
                (left + 0.5) / 1024.0,
                (top + 0.5) / 480.0,
                (left + 255.5) / 1024.0,
                (top + 95.5) / 480.0,
            ],
        });
    };
    let phase = match status.phase {
        Phase::Morning => 0,
        Phase::Afternoon => 1,
        Phase::Night => 2,
    };
    let ration = match status.ration {
        Ration::Available => 3,
        Ration::Carrying => 4,
        Ration::Fed => 5,
        Ration::Missed => 6,
    };
    let children = u32::from(status.children);
    add(
        (w - 184.0 * scale) * 0.5,
        10.0 * scale,
        184.0 * scale,
        62.0 * scale,
        phase,
    );
    let x = 13.0 * scale;
    let y = h * 0.46;
    add(
        x,
        y,
        148.0 * scale,
        62.0 * scale,
        if children == 1 { 7 } else { 8 },
    );
    add(x, y + 62.0 * scale, 142.0 * scale, 66.0 * scale, ration);
    let divisors: &[u32] = if children >= 100 {
        &[100, 10, 1]
    } else if children >= 10 {
        &[10, 1]
    } else {
        &[1]
    };
    for (index, &divisor) in divisors.iter().enumerate() {
        let digit_x =
            x + (46.0 + 10.0 * (index as f32 - (divisors.len() - 1) as f32 * 0.5)) * scale;
        add(
            digit_x - 46.0 * scale,
            y + 2.0 * scale,
            92.0 * scale,
            58.0 * scale,
            9 + children / divisor % 10,
        );
    }
}

pub fn layout(out: &mut Vec<Rect>, status: Status, [width, height]: [u32; 2], dpi: f32) {
    out.clear();
    if width < 116 || height < 68 || !dpi.is_finite() || dpi <= 0.0 {
        return;
    }
    let pixel = (((2.0 * dpi + 0.5) as u32).clamp(1, 8))
        .min(width / 116)
        .min(height / 68) as f32;
    let w = width as f32 / pixel;
    let h = height as f32 / pixel;
    let phase = match status.phase {
        Phase::Morning => b"MORNING".as_slice(),
        Phase::Afternoon => b"AFTERNOON",
        Phase::Night => b"NIGHT",
    };
    let phase_width = phase.len() as f32 * 6.0 + 11.0;
    let mut add = |x, y, width, height, color| {
        out.push(Rect {
            bounds: [
                x / w * 2.0 - 1.0,
                1.0 - y / h * 2.0,
                width / w * 2.0,
                height / h * 2.0,
            ],
            color,
            uv: [0.0, 0.0, 1.0, 1.0],
        });
    };
    let ivory = [0.92, 0.86, 0.68, 1.0];
    let ink = [0.022, 0.037, 0.031, 0.85];
    let gold = [0.82, 0.58, 0.27, 1.0];
    let left = ((w - phase_width) * 0.5) as u32 as f32;
    add(left, 7.0, phase_width, 18.0, ink);
    add(left, 7.0, phase_width, 1.0, gold);
    text(&mut add, left + 6.0, 13.0, phase, ivory);
    add(8.0, 30.0, 100.0, 33.0, ink);
    add(8.0, 30.0, 1.0, 33.0, gold);
    let children = status.children.min(99);
    let count = [b'0' + children / 10, b'0' + children % 10];
    text(
        &mut add,
        14.0,
        36.0,
        &count[usize::from(children < 10)..],
        ivory,
    );
    let population = if children == 1 {
        b"CHILD".as_slice()
    } else {
        b"CHILDREN"
    };
    text(&mut add, 28.0, 36.0, population, ivory);
    let (label, color) = match status.ration {
        Ration::Available => (b"1 TO FIND".as_slice(), gold),
        Ration::Carrying => (b"1 CARRIED".as_slice(), gold),
        Ration::Fed => (b"FED".as_slice(), [0.54, 0.82, 0.44, 1.0]),
        Ration::Missed => (b"MISSED".as_slice(), [0.88, 0.39, 0.25, 1.0]),
    };
    text(&mut add, 14.0, 50.0, b"FOOD", ivory);
    text(&mut add, 47.0, 50.0, label, color);
}

fn text(
    add: &mut impl FnMut(f32, f32, f32, f32, [f32; 4]),
    x: f32,
    y: f32,
    text: &[u8],
    color: [f32; 4],
) {
    for (column, &letter) in text.iter().enumerate() {
        for (row, bits) in glyph(letter).into_iter().enumerate() {
            for i in 0..5 {
                if bits & (16 >> i) != 0 {
                    add(x + (column * 6 + i) as f32, y + row as f32, 1.0, 1.0, color);
                }
            }
        }
    }
}

fn glyph(letter: u8) -> [u8; 7] {
    match letter {
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 15],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 21, 19, 17, 17, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_layout_selects_phase_and_ration_and_keeps_all_digits() {
        let mut rects = Vec::new();
        let status = Status {
            phase: Phase::Night,
            children: 255,
            ration: Ration::Missed,
        };
        original_layout(&mut rects, status, [320, 180], 2.0);
        let tile = |rect: &Rect| (rect.uv[0] * 4.0) as u32 + 4 * (rect.uv[1] * 5.0) as u32;
        assert!(rects.iter().map(tile).eq([2, 8, 6, 11, 14, 14]));
        for rect in &rects {
            let [x, y, w, h] = rect.bounds;
            assert!(x >= -1.0 && x + w <= 1.0 && y <= 1.0 && y - h >= -1.0);
        }
    }

    #[test]
    fn layout_fits_and_updates_when_status_changes() {
        let mut rects = Vec::new();
        let mut status = Status {
            phase: Phase::Morning,
            children: 1,
            ration: Ration::Available,
        };
        layout(&mut rects, status, [320, 180], 2.0);
        let available = rects.len();
        assert!(available > 40);
        assert!(rects.iter().all(|r| {
            let [x, y, w, h] = r.bounds;
            x >= -1.0 && x + w <= 1.0 && y <= 1.0 && y - h >= -1.0
        }));
        status.ration = Ration::Fed;
        layout(&mut rects, status, [320, 180], 2.0);
        assert!(rects.len() < available);
        layout(&mut rects, status, [0, 0], 1.0);
        assert!(rects.is_empty());
    }
}
