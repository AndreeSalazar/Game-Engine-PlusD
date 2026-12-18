//! Convert the versioned 512² PNG channels into the four Vulkan material slots.
use plusd_assets::Texture;

const SIDE: usize = 512;

#[derive(Clone, Copy)]
pub(super) enum Map {
    Color,
    Surface,
}

pub(super) fn cook(
    snow: &Texture,
    snow_normal: &Texture,
    snow_surface: &Texture,
    rock: &Texture,
    rock_normal: &Texture,
) -> Result<[Vec<u8>; 4], &'static str> {
    if [snow, snow_normal, snow_surface, rock, rock_normal]
        .iter()
        .any(|m| m.size != [SIDE as u32; 2] || m.rgba8.len() != SIDE * SIDE * 4)
    {
        return Err("Nieves Vulkan material sources must be 512x512 RGBA");
    }
    let snow_packed = snow_normal
        .rgba8
        .as_chunks::<4>()
        .0
        .iter()
        .zip(snow_surface.rgba8.as_chunks::<4>().0)
        .flat_map(|(n, s)| [n[0], n[1], s[0], s[1]])
        .collect();
    let rock_packed = rock_normal
        .rgba8
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|n| [n[0], n[1], 255, 211])
        .collect();
    Ok([
        mips(snow.rgba8.clone(), SIDE, Map::Color),
        mips(snow_packed, SIDE, Map::Surface),
        mips(rock.rgba8.clone(), SIDE, Map::Color),
        mips(rock_packed, SIDE, Map::Surface),
    ])
}

pub(super) fn mips(mut level: Vec<u8>, mut width: usize, map: Map) -> Vec<u8> {
    let to_linear: [f32; 256] = std::array::from_fn(|x| {
        let x = x as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    });
    let mut chain = Vec::with_capacity(level.len() * 4 / 3);
    loop {
        chain.extend_from_slice(&level);
        if width == 1 {
            return chain;
        }
        let mut next = Vec::with_capacity(level.len() / 4);
        let stride = width * 4;
        for y in (0..width).step_by(2) {
            for x in (0..width).step_by(2) {
                let a = y * stride + x * 4;
                let taps = [a, a + 4, a + stride, a + stride + 4];
                for channel in 0..4 {
                    let value = if matches!(map, Map::Color) && channel < 3 {
                        let mean = taps
                            .iter()
                            .map(|&i| to_linear[usize::from(level[i + channel])])
                            .sum::<f32>()
                            * 0.25;
                        let encoded = if mean <= 0.0031308 {
                            mean * 12.92
                        } else {
                            1.055 * mean.powf(1.0 / 2.4) - 0.055
                        };
                        (encoded * 255.0).round() as u8
                    } else {
                        let sum = taps
                            .iter()
                            .map(|&i| u16::from(level[i + channel]))
                            .sum::<u16>();
                        ((sum + 2) / 4) as u8
                    };
                    next.push(value);
                }
            }
        }
        level = next;
        width /= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plusd_assets::{Filter, Wrap};

    fn constant(value: [u8; 4]) -> Texture {
        Texture {
            size: [512; 2],
            rgba8: value.repeat(SIDE * SIDE),
            wrap: [Wrap::Repeat; 2],
            min: Filter::Linear,
            mag: Filter::Linear,
        }
    }

    #[test]
    fn packs_linear_channels_and_complete_mip_chains() {
        let maps = cook(
            &constant([210, 220, 230, 255]),
            &constant([127, 135, 254, 255]),
            &constant([193, 207, 0, 255]),
            &constant([90, 95, 101, 255]),
            &constant([130, 129, 240, 255]),
        )
        .unwrap();
        let bytes = (0..10)
            .map(|i| 4 * (SIDE >> i) * (SIDE >> i))
            .sum::<usize>();
        assert!(maps.iter().all(|m| m.len() == bytes));
        assert_eq!(maps[1].last_chunk::<4>(), Some(&[127, 135, 193, 207]));
        assert_eq!(maps[3].last_chunk::<4>(), Some(&[130, 129, 255, 211]));
    }

    #[test]
    fn averages_color_in_linear_light_without_gamma_on_masks() {
        let small = vec![
            0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255,
        ];
        let color = mips(small.clone(), 2, Map::Color);
        let surface = mips(small, 2, Map::Surface);
        assert_eq!(color.last_chunk::<4>(), Some(&[188, 188, 188, 255]));
        assert_eq!(surface.last_chunk::<4>(), Some(&[128, 128, 128, 255]));
    }
}
