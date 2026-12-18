//! Compact static winter contact grid; one cell lookup, no all-prop scan per pixel.
use super::Error;
use crate::pipeline::{FOOT_WORD, WINTER_WORD};

const GRID: usize = 16;
const CELL_M: f32 = 10.0;
const CONTACTS: usize = 128;
pub(super) const FOOT_COUNT: usize = 16;

#[derive(Clone, Copy)]
pub struct WinterContact {
    pub center: [f32; 3],
    pub radii: [f32; 2],
    pub height_fade: f32,
    pub strength: f32,
    pub drift: f32,
}

pub struct WinterLook<'a> {
    pub origins: [[f32; 2]; 2],
    pub contacts: [&'a [WinterContact]; 2],
}

pub(super) fn pack(data: &mut [f32], look: WinterLook<'_>) -> Result<(), Error> {
    let (centers, rest) = data[WINTER_WORD..FOOT_WORD].split_at_mut(4);
    let (contacts, cells) = rest.split_at_mut(CONTACTS * 8);
    let mut id = 0usize;
    for (sector, (center, entries)) in look.origins.into_iter().zip(look.contacts).enumerate() {
        if !center.into_iter().all(f32::is_finite) {
            return Err(Error::Unsupported("invalid winter grid origin"));
        }
        let min = center.map(|n| n - GRID as f32 * CELL_M * 0.5);
        centers[sector * 2..sector * 2 + 2].copy_from_slice(&min);
        let cell = |a: usize, v: f32| ((v - min[a]) / CELL_M).floor() as isize;
        for c in entries {
            if id >= CONTACTS
                || c.center.iter().any(|n| !n.is_finite())
                || c.radii.iter().any(|r| !(0.05..=8.0).contains(r))
                || !(0.05..=4.0).contains(&c.height_fade)
                || !(0.0..=1.0).contains(&c.strength)
                || !(0.0..=1.0).contains(&c.drift)
            {
                return Err(Error::Unsupported("invalid winter contact"));
            }
            contacts[id * 8..id * 8 + 8].copy_from_slice(&[
                c.center[0],
                c.center[1],
                c.center[2],
                c.strength,
                1.0 / c.radii[0],
                1.0 / c.radii[1],
                1.0 / c.height_fade,
                c.drift,
            ]);
            id += 1;
            let bound = |a, center, radius| {
                cell(a, center - radius).max(0)..=cell(a, center + radius).min(GRID as isize - 1)
            };
            for z in bound(1, c.center[2], c.radii[1] * 1.32) {
                for x in bound(0, c.center[0], c.radii[0] * 1.32) {
                    let base = (sector * GRID * GRID + z as usize * GRID + x as usize) * 2;
                    let mut inserted = false;
                    for bin in &mut cells[base..base + 2] {
                        let packed = bin.to_bits();
                        if let Some(lane) = (0..4).find(|lane| (packed >> (lane * 8)) & 255 == 0) {
                            *bin = f32::from_bits(packed | ((id as u32) << (lane * 8)));
                            inserted = true;
                            break;
                        }
                    }
                    if !inserted {
                        return Err(Error::Unsupported(
                            "winter contact cell exceeds eight stamps",
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stamp_crossing_cell_edges_is_inserted_into_each_cell() {
        let stamp = WinterContact {
            center: [0.0, 0.0, 0.0],
            radii: [1.0; 2],
            height_fade: 0.2,
            strength: 0.4,
            drift: 0.3,
        };
        let mut buffer = [0.; FOOT_WORD];
        pack(
            &mut buffer,
            WinterLook {
                origins: [[0.0; 2], [1024.0, 0.0]],
                contacts: [&[stamp], &[]],
            },
        )
        .unwrap();
        let cells = &buffer[WINTER_WORD + 4 + CONTACTS * 8..];
        assert_eq!(cells.iter().filter(|v| v.to_bits() == 1).count(), 4);
        assert_eq!(cells[(8 * 16 + 8) * 2].to_bits(), 1);
        assert_eq!(cells[(7 * 16 + 7) * 2].to_bits(), 1);
    }
}
