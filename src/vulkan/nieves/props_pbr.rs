//! Build the static prop textures once. Mesh streaming keeps independent ownership.
use super::{
    materials::{Map, mips},
    scene::AnyError,
};
use plusd_assets::{Model, Part, Texture, Wrap, load_glb};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const SIZE: usize = 2048;
const TILE: usize = 256;
const BORDER: usize = 16;
const LEVELS: usize = 6;
const WIDE_CODE: usize = 64 * 9;
// 0..1152: existing opaque/wide addressing; the next range tags MASK.
const MASK_CODE: usize = 2 * WIDE_CODE;
const HEROES: [&str; 2] = ["EntradaRocaFab.glb", "RockySnowPile.glb"];

#[derive(Debug)]
struct AtlasFull;
impl std::fmt::Display for AtlasFull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Nieves material atlas exceeds 64 cells")
    }
}
impl std::error::Error for AtlasFull {}

fn reserve(used: &mut [bool; 64], wide: bool) -> Result<usize, AtlasFull> {
    let i = (0..64)
        .find(|&i| {
            !used[i]
                && (!wide
                    || (i % 8 < 7 && i / 8 < 7 && !used[i + 1] && !used[i + 8] && !used[i + 9]))
        })
        .ok_or(AtlasFull)?;
    used[i] = true;
    if wide {
        for d in [1, 8, 9] {
            used[i + d] = true;
        }
    }
    Ok(i)
}
pub(super) type Slots = BTreeMap<PathBuf, Vec<u16>>;

pub(super) struct Atlas {
    pub(super) slots: Slots,
    pub(super) maps: [Vec<u8>; 2],
    pub(super) tiles: usize,
    pub(super) wide: usize,
}

pub(super) fn build<'a>(
    paths: impl Iterator<Item = &'a Path>,
    sharp: bool,
) -> Result<Atlas, AnyError> {
    let paths: BTreeSet<_> = paths.collect();
    match pack_atlas(&paths, sharp) {
        Err(e) if sharp && e.is::<AtlasFull>() => pack_atlas(&paths, false),
        result => result,
    }
}

fn pack_atlas(paths: &BTreeSet<&Path>, sharp: bool) -> Result<Atlas, AnyError> {
    let hero = |p: &Path| sharp && HEROES.iter().any(|n| p.ends_with(n));
    let size = (0..LEVELS).map(|m| 4 * (SIZE >> m).pow(2)).sum();
    let mut maps = [vec![0; size], vec![0; size]];
    let mut slots = Slots::new();
    let mut used = [false; 64];
    let mut wide_count = 0;
    let mut solid = BTreeMap::new();
    for path in paths
        .iter()
        .copied()
        .filter(|p| hero(p))
        .chain(paths.iter().copied().filter(|p| !hero(p)))
    {
        let model = load_glb(path)?;
        if model.skin.is_some() {
            return Err(format!("{}: expected static GLB", path.display()).into());
        }
        let mut ids = Vec::with_capacity(model.parts.len());
        for part in &model.parts {
            if part.alpha_mask.is_some() {
                return Err(format!(
                    "{}: native static props do not yet support masked shadows",
                    path.display()
                )
                .into());
            }
            let wrap = part
                .texture
                .or(part.maps[0])
                .or(part.maps[1])
                .map_or([Wrap::Repeat; 2], |i| model.textures[i].wrap);
            let id = |mode| match mode {
                Wrap::Repeat => 0,
                Wrap::Clamp => 1,
                Wrap::Mirror => 2,
            };
            let wide = hero(path) && ids.is_empty() && part.texture.is_some();
            let untextured =
                part.texture.is_none() && part.maps[0].is_none() && part.maps[1].is_none();
            let key = part.surface[..3]
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>();
            let reused = if untextured && sharp {
                solid.get(&key).copied()
            } else {
                None
            };
            let cell = match reused {
                Some(cell) => cell,
                None => {
                    let cell = reserve(&mut used, wide)?;
                    write_tile(
                        &mut maps,
                        cell,
                        if wide { 2 * TILE } else { TILE },
                        &model,
                        part,
                    );
                    if untextured && sharp {
                        solid.insert(key, cell);
                    }
                    wide_count += usize::from(wide);
                    cell
                }
            };
            ids.push(
                (cell + 64 * (id(wrap[0]) + 3 * id(wrap[1])) + if wide { WIDE_CODE } else { 0 })
                    as u16,
            );
        }
        slots.insert(path.to_owned(), ids);
    }
    Ok(Atlas {
        slots,
        maps,
        tiles: used.into_iter().filter(|p| *p).count(),
        wide: wide_count,
    })
}

/// Pack an already decoded static model so the viewer never reopens the input.
pub(super) fn single(model: &Model) -> Result<([Vec<u8>; 2], Vec<u16>), AnyError> {
    if model.parts.is_empty() || model.parts.len() > 64 {
        return Err("El visor GLB admite de 1 a 64 partes".into());
    }
    let size = (0..LEVELS).map(|m| 4 * (SIZE >> m).pow(2)).sum();
    let mut maps = [vec![0; size], vec![0; size]];
    let mut slots = Vec::with_capacity(model.parts.len());
    for (cell, part) in model.parts.iter().enumerate() {
        let wrap = part
            .texture
            .or(part.maps[0])
            .or(part.maps[1])
            .map_or([Wrap::Repeat; 2], |i| model.textures[i].wrap);
        let address = |mode| match mode {
            Wrap::Repeat => 0,
            Wrap::Clamp => 1,
            Wrap::Mirror => 2,
        };
        write_tile(&mut maps, cell, TILE, model, part);
        let mask = if part.alpha_mask.is_some() {
            MASK_CODE
        } else {
            0
        };
        slots.push((cell + 64 * (address(wrap[0]) + 3 * address(wrap[1])) + mask) as u16);
    }
    Ok((maps, slots))
}

fn write_tile(out: &mut [Vec<u8>; 2], index: usize, span: usize, model: &Model, part: &Part) {
    let tex = |index: Option<usize>| index.map(|i| &model.textures[i]);
    let mut color = Vec::with_capacity(span * span * 4);
    let mut surface = Vec::with_capacity(span * span * 4);
    let byte = |v: f32| (255.0 * v.clamp(0.0, 1.0)).round() as u8;
    for y in 0..span {
        for x in 0..span {
            let uv = [x, y].map(|p| (p as f32 - BORDER as f32 + 0.5) / (span - 2 * BORDER) as f32);
            let mut base = sample(tex(part.texture), uv, [255; 4]);
            if let Some((factor, cutoff)) = part.alpha_mask {
                base[3] = mask_alpha(base[3], factor, cutoff);
            }
            let normal = sample(tex(part.maps[0]), uv, [128, 128, 255, 255]);
            let packed = sample(tex(part.maps[1]), uv, [255; 4]);
            let slope = |v: u8| byte((f32::from(v) / 255.0 - 0.5) * part.surface[2] + 0.5);
            color.extend(base);
            surface.extend([
                slope(normal[0]),
                slope(normal[1]),
                byte(f32::from(packed[1]) / 255.0 * part.surface[1]),
                byte(f32::from(packed[2]) / 255.0 * part.surface[0]),
            ]);
        }
    }
    for (atlas, source) in out.iter_mut().zip([
        mips(color, span, Map::Color),
        mips(surface, span, Map::Surface),
    ]) {
        blit(atlas, &source, index, span);
    }
}

// Recenter signed alpha distance around 128 in the linear alpha channel.
// Filtering that distance approximates the filtered glTF threshold without
// allocating another atlas. Preserve the exact side of the threshold at texels.
fn mask_alpha(alpha: u8, factor: f32, cutoff: f32) -> u8 {
    let distance = f32::from(alpha) / 255.0 * factor - cutoff;
    let encoded = distance * 127.0;
    (128.0
        + if encoded < 0.0 {
            encoded.floor()
        } else {
            encoded.ceil()
        })
    .clamp(0.0, 255.0) as u8
}

fn blit(atlas: &mut [u8], source: &[u8], tile: usize, span: usize) {
    let [mut out, mut from] = [0, 0];
    for mip in 0..LEVELS {
        let size = SIZE >> mip;
        let width = span >> mip;
        let cell = TILE >> mip;
        let [x, y] = [tile % 8 * cell, tile / 8 * cell];
        let stride = width * 4;
        for row in 0..width {
            let dst = out + ((y + row) * size + x) * 4;
            let src = from + row * stride;
            atlas[dst..dst + stride].copy_from_slice(&source[src..src + stride]);
        }
        out += size * size * 4;
        from += width * width * 4;
    }
}

fn sample(texture: Option<&Texture>, uv: [f32; 2], fallback: [u8; 4]) -> [u8; 4] {
    let Some(t) = texture else {
        return fallback;
    };
    let [w, h] = t.size;
    let address = |v: f32, wrap: Wrap| match wrap {
        Wrap::Clamp => v.clamp(0.0, 1.0),
        Wrap::Repeat => v.rem_euclid(1.0),
        Wrap::Mirror => 1.0 - (v.rem_euclid(2.0) - 1.0).abs(),
    };
    let x = ((address(uv[0], t.wrap[0]) * w as f32) as u32).min(w - 1);
    let y = ((address(uv[1], t.wrap[1]) * h as f32) as u32).min(h - 1);
    let i = ((y * w + x) * 4) as usize;
    t.rgba8[i..i + 4].try_into().expect("RGBA8 texel")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alpha_mask_preserves_threshold_equality_and_factor() {
        assert!(mask_alpha(0, 1.0, 0.5) < 128);
        assert!(mask_alpha(255, 1.0, 0.5) >= 128);
        assert_eq!(mask_alpha(255, 0.5, 0.5), 128);
        assert!(mask_alpha(255, 0.5, 0.5001) < 128);
        assert_eq!(mask_alpha(0, 0.0, 0.0), 128);
        assert!(mask_alpha(255, 1.0, 1.0001) < 128);
    }

    #[test]
    fn wide_regions_reserve_four_cells_and_mips_stay_inside() {
        let mut used = [false; 64];
        assert_eq!(reserve(&mut used, true).unwrap(), 0);
        assert_eq!(reserve(&mut used, true).unwrap(), 2);
        assert_eq!(reserve(&mut used, false).unwrap(), 4);
        let size = (0..LEVELS).map(|i| 4 * (SIZE >> i).pow(2)).sum();
        let mut atlas = vec![0; size];
        let w = 2 * TILE;
        let chain = mips(vec![99; w * w * 4], w, Map::Surface);
        blit(&mut atlas, &chain, 2, w);
        assert_eq!(
            atlas.iter().filter(|&&p| p == 99).count(),
            (0..LEVELS).map(|i| 4 * (w >> i).pow(2)).sum::<usize>()
        );
        assert_eq!(atlas[4 * TILE * 4], 0);
    }
    #[test]
    fn tile_mips_do_not_touch_adjacent_slots() {
        let size = (0..LEVELS).map(|i| 4 * (SIZE >> i).pow(2)).sum::<usize>();
        let mut atlas = vec![0; size];
        let chain = mips(vec![127; TILE * TILE * 4], TILE, Map::Surface);
        blit(&mut atlas, &chain, 63, TILE);
        assert_eq!(
            atlas.iter().filter(|&&x| x == 127).count(),
            (0..LEVELS).map(|i| 4 * (TILE >> i).pow(2)).sum::<usize>()
        );
        assert_eq!(atlas[0], 0);
    }
}
