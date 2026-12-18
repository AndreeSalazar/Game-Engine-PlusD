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
pub(super) type Slots = BTreeMap<PathBuf, Vec<u16>>;

pub(super) struct Atlas {
    pub(super) slots: Slots,
    pub(super) maps: [Vec<u8>; 2],
    pub(super) tiles: usize,
}

pub(super) fn build<'a>(paths: impl Iterator<Item = &'a Path>) -> Result<Atlas, AnyError> {
    let paths: BTreeSet<_> = paths.collect();
    let size = (0..LEVELS).map(|m| 4 * (SIZE >> m).pow(2)).sum();
    let mut maps = [vec![0; size], vec![0; size]];
    let mut slots = Slots::new();
    let mut tiles = 0;
    for path in paths {
        let model = load_glb(path)?;
        if model.skin.is_some() {
            return Err(format!("{}: expected static GLB", path.display()).into());
        }
        let mut ids = Vec::with_capacity(model.parts.len());
        for part in &model.parts {
            if tiles == 64 {
                return Err("Nieves material atlas exceeds 64 slots".into());
            }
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
            write_tile(&mut maps, tiles, &model, part);
            ids.push((tiles + 64 * (id(wrap[0]) + 3 * id(wrap[1]))) as u16);
            tiles += 1;
        }
        slots.insert(path.to_owned(), ids);
    }
    Ok(Atlas { slots, maps, tiles })
}

fn write_tile(out: &mut [Vec<u8>; 2], index: usize, model: &Model, part: &Part) {
    let tex = |index: Option<usize>| index.map(|i| &model.textures[i]);
    let mut color = Vec::with_capacity(TILE * TILE * 4);
    let mut surface = Vec::with_capacity(TILE * TILE * 4);
    let byte = |v: f32| (255.0 * v.clamp(0.0, 1.0)).round() as u8;
    for y in 0..TILE {
        for x in 0..TILE {
            let uv = [x, y].map(|p| (p as f32 - BORDER as f32 + 0.5) / (TILE - 2 * BORDER) as f32);
            let base = sample(tex(part.texture), uv, [255; 4]);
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
        mips(color, TILE, Map::Color),
        mips(surface, TILE, Map::Surface),
    ]) {
        blit(atlas, &source, index);
    }
}

fn blit(atlas: &mut [u8], source: &[u8], tile: usize) {
    let [mut out, mut from] = [0, 0];
    for mip in 0..LEVELS {
        let size = SIZE >> mip;
        let width = TILE >> mip;
        let [x, y] = [tile % 8 * width, tile / 8 * width];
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
    fn tile_mips_do_not_touch_adjacent_slots() {
        let size = (0..LEVELS).map(|i| 4 * (SIZE >> i).pow(2)).sum::<usize>();
        let mut atlas = vec![0; size];
        let chain = mips(vec![127; TILE * TILE * 4], TILE, Map::Surface);
        blit(&mut atlas, &chain, 63);
        assert_eq!(
            atlas.iter().filter(|&&x| x == 127).count(),
            (0..LEVELS).map(|i| 4 * (TILE >> i).pow(2)).sum::<usize>()
        );
        assert_eq!(atlas[0], 0);
    }
}
