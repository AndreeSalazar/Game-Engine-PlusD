//! Static voxel layers. Coordinates are integer cell boundaries, Y up.
//! Only occupied chunks are allocated. Neighbours share visibility across seams.
use super::{Layer, surfaces};
use serde::Deserialize;
use std::{collections::BTreeMap, error::Error, fs::File, io::Read, path::Path};

const SIDE: usize = 16;
const AREA: usize = SIDE * SIDE;
const STRIDE: [usize; 3] = [1, SIDE, AREA];
type Cells = [u8; AREA * SIDE];
type Chunks = BTreeMap<[i32; 3], Box<Cells>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Volume {
    version: u8,
    cell: f32,
    palette: Vec<Paint>,
    boxes: Vec<[i32; 7]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paint {
    rgb: [u8; 3],
    #[serde(default)]
    glow: f32,
    #[serde(default)]
    wet: bool,
    // Optional explicit atlas material. Old wet-only volumes retain slot 0.
    #[serde(default)]
    atlas_tile: Option<u8>,
}

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) vertices: Vec<[f32; 10]>,
    pub(super) indices: Vec<u32>,
    pub(super) uv: Option<Vec<[f32; 3]>>,
    faces: usize,
}

pub(super) fn is_volume(layer: &Layer) -> bool {
    layer.file.ends_with(".vxl")
}

pub(super) fn load(path: &Path, high: bool) -> Result<Mesh, Box<dyn Error>> {
    let mut data = Vec::new();
    File::open(path)?.take(4_000_001).read_to_end(&mut data)?;
    if data.len() > 4_000_000 {
        return Err("volumen demasiado grande".into());
    }
    let volume: Volume = serde_json::from_slice(&data)?;
    let chunks = volume.build()?;
    let mesh = volume.mesh(&chunks, high)?;
    if mesh.indices.is_empty() {
        return Err("volumen vacío".into());
    }
    eprintln!(
        "PlusD · voxel · {} bloques 16³ · {} caras visibles · {} rectángulos · {} triángulos",
        chunks.len(),
        mesh.faces,
        mesh.indices.len() / 6,
        mesh.indices.len() / 3
    );
    Ok(mesh)
}

impl Volume {
    fn build(&self) -> Result<Chunks, &'static str> {
        if self.version != 1
            || !(0.005..=4.).contains(&self.cell)
            || !(1..=255).contains(&self.palette.len())
            || !(1..=65536).contains(&self.boxes.len())
            || self.palette.iter().any(|p| {
                !(0.0..=16.).contains(&p.glow)
                    || p.atlas_tile.is_some_and(|tile| tile > 3)
                    || ((p.wet || p.atlas_tile.is_some()) && p.glow > 0.)
            })
        {
            return Err("parámetros de volumen inválidos");
        }
        let mut grid = Chunks::new();
        let mut budget = 16_777_216_u64;
        for &[x, y, z, a, b, c, color] in &self.boxes {
            if !(0..=self.palette.len() as i32).contains(&color)
                || x >= a
                || y >= b
                || z >= c
                || [x, y, z, a, b, c]
                    .iter()
                    .any(|v| !(-32768..=32768).contains(v))
            {
                return Err("caja voxel inválida");
            }
            let work = (a - x) as u64 * (b - y) as u64 * (c - z) as u64;
            budget = budget
                .checked_sub(work)
                .ok_or("límite de celdas excedido")?;
            for cz in (z >> 4)..=((c - 1) >> 4) {
                for cy in (y >> 4)..=((b - 1) >> 4) {
                    for cx in (x >> 4)..=((a - 1) >> 4) {
                        let key = [cx, cy, cz];
                        if color == 0 && !grid.contains_key(&key) {
                            continue;
                        }
                        if grid.len() >= 4096 && !grid.contains_key(&key) {
                            return Err("demasiados bloques");
                        }
                        let part = grid.entry(key).or_insert_with(|| Box::new([0; 4096]));
                        let span = |lo: i32, hi: i32, k: i32| {
                            (lo - 16 * k).max(0) as usize..(hi - 16 * k).min(16) as usize
                        };
                        let columns = span(x, a, cx);
                        for r in span(z, c, cz) {
                            for s in span(y, b, cy) {
                                let row = r * AREA + s * SIDE;
                                part[row + columns.start..row + columns.end].fill(color as u8);
                            }
                        }
                    }
                }
            }
        }
        grid.retain(|_, p| p.iter().any(|v| *v != 0));
        Ok(grid)
    }

    fn mesh(&self, grid: &Chunks, high: bool) -> Result<Mesh, &'static str> {
        let mut out = Mesh {
            uv: high.then(Vec::new),
            ..Mesh::default()
        };
        for (&chunk, part) in grid {
            for axis in 0..3 {
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                for positive in [false, true] {
                    let mut next = chunk;
                    next[axis] += if positive { 1 } else { -1 };
                    let edge = grid.get(&next);
                    for plane in 0..SIDE {
                        let other = if positive {
                            plane + 1
                        } else {
                            plane.wrapping_sub(1)
                        };
                        let adjacent = if other < SIDE { Some(part) } else { edge };
                        let mut mask = [0u8; AREA];
                        for j in 0..SIDE {
                            for i in 0..SIDE {
                                let idx = i * STRIDE[u] + j * STRIDE[v];
                                let id = part[idx + plane * STRIDE[axis]];
                                if id != 0
                                    && adjacent
                                        .is_none_or(|p| p[idx + (other % SIDE) * STRIDE[axis]] == 0)
                                {
                                    mask[i + j * SIDE] = id;
                                }
                            }
                        }
                        for index in 0..AREA {
                            let id = mask[index];
                            if id == 0 {
                                continue;
                            }
                            if out.vertices.len() >= 1_000_000 {
                                return Err("demasiadas caras voxel");
                            }
                            let (width, height) = consume(&mut mask, index, id);
                            let paint = &self.palette[id as usize - 1];
                            let material = if paint.glow > 0. {
                                surfaces::EMISSIVE
                            } else if high && (paint.wet || paint.atlas_tile.is_some()) {
                                surfaces::PBR
                            } else {
                                9
                            };
                            let [r, g, b] = paint.rgb.map(|c| {
                                (f32::from(c) / 255.).powf(2.2)
                                    * if paint.glow > 0. { paint.glow } else { 1. }
                            });
                            let mut normal = [0.; 3];
                            normal[axis] = if positive { 1. } else { -1. };
                            let base = out.vertices.len() as u32;
                            for (a, beta) in [(0, 0), (width, 0), (width, height), (0, height)] {
                                let mut p = chunk.map(|n| n * SIDE as i32);
                                p[axis] += (plane + usize::from(positive)) as i32;
                                p[u] += (index % SIDE + a) as i32;
                                p[v] += (index / SIDE + beta) as i32;
                                let p = p.map(|n| n as f32 * self.cell);
                                out.vertices.push([
                                    p[0],
                                    p[1],
                                    p[2],
                                    normal[0],
                                    normal[1],
                                    normal[2],
                                    f32::from(material),
                                    r,
                                    g,
                                    b,
                                ]);
                                if let Some(uv) = &mut out.uv {
                                    let [a, b] = match axis {
                                        0 => [p[2], p[1]],
                                        1 => [p[0], -p[2]],
                                        _ => [p[0], p[1]],
                                    };
                                    let code = if material == surfaces::PBR {
                                        paint.atlas_tile.unwrap_or(0)
                                            + if paint.wet { 4 } else { 0 }
                                    } else {
                                        4 // legacy unused UV channel
                                    };
                                    uv.push([a / 5., b / 5., f32::from(code)]);
                                }
                            }
                            let order = if positive {
                                [0, 1, 2, 0, 2, 3]
                            } else {
                                [0, 2, 1, 0, 3, 2]
                            };
                            out.indices.extend(order.map(|i| i + base));
                            out.faces += width * height;
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}

fn consume(mask: &mut [u8; AREA], at: usize, id: u8) -> (usize, usize) {
    let mut w = 1;
    while at % SIDE + w < SIDE && mask[at + w] == id {
        w += 1
    }
    let mut h = 0;
    while at / SIDE + h < SIDE {
        let start = at + h * SIDE;
        let row = &mut mask[start..start + w];
        if row.iter().any(|&c| c != id) {
            break;
        }
        row.fill(0);
        h += 1;
    }
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn make(boxes: Vec<[i32; 7]>) -> Volume {
        Volume {
            version: 1,
            cell: 0.1,
            palette: vec![
                Paint {
                    rgb: [12, 23, 34],
                    glow: 0.,
                    wet: true,
                    atlas_tile: None,
                },
                Paint {
                    rgb: [255, 90, 0],
                    glow: 3.,
                    wet: false,
                    atlas_tile: None,
                },
            ],
            boxes,
        }
    }
    #[test]
    fn cube_winding_and_greedy_faces() {
        let v = make(vec![[0, 0, 0, 16, 16, 16, 1]]);
        let m = v.mesh(&v.build().unwrap(), true).unwrap();
        assert_eq!((m.faces, m.indices.len()), (1536, 36));
        assert_eq!(m.uv.unwrap().len(), 24);
        for tri in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| m.vertices[i as usize]);
            assert_eq!(a[6], 437.);
            let dot: f32 = (0..3)
                .map(|i| {
                    let j = (i + 1) % 3;
                    let k = (i + 2) % 3;
                    a[i + 3] * ((b[j] - a[j]) * (c[k] - a[k]) - (b[k] - a[k]) * (c[j] - a[j]))
                })
                .sum();
            assert!(dot > 0.);
        }
    }
    #[test]
    fn adjacent_chunks_hide_both_sides_even_when_colors_differ() {
        for x in [-17, -1, 0, 15] {
            let v = make(vec![[x, 0, 0, x + 2, 1, 1, 1], [x, 0, 0, x + 1, 1, 1, 2]]);
            let m = v.mesh(&v.build().unwrap(), false).unwrap();
            assert_eq!((m.faces, m.indices.len()), (10, 60));
            assert!(m.uv.is_none());
            for material in [436., 9.] {
                assert_eq!(m.vertices.iter().filter(|p| p[6] == material).count(), 20)
            }
        }
    }
    #[test]
    fn explicit_atlas_tile_keeps_wet_flag_independent() {
        for (wet, tile, expected) in [
            (true, None, 4u8),
            (false, Some(1), 1),
            (true, Some(2), 6),
            (false, Some(3), 3),
        ] {
            let mut v = make(vec![[0, 0, 0, 1, 1, 1, 1]]);
            v.palette[0].wet = wet;
            v.palette[0].atlas_tile = tile;
            let grid = v.build().unwrap();
            let high = v.mesh(&grid, true).unwrap();
            assert!(high.vertices.iter().all(|p| p[6] == 437.));
            assert!(
                high.uv
                    .unwrap()
                    .iter()
                    .all(|uv| uv[2] == f32::from(expected))
            );
            let standard = v.mesh(&grid, false).unwrap();
            assert!(standard.vertices.iter().all(|p| p[6] == 9.));
            assert!(standard.uv.is_none());
        }
        let old = serde_json::from_str::<Paint>(r#"{"rgb":[1,2,3],"wet":true}"#).unwrap();
        assert!(old.wet && old.atlas_tile.is_none() && old.glow == 0.);
    }
    #[test]
    fn atlas_tile_rejects_invalid_slot_or_emission() {
        let mut v = make(vec![[0, 0, 0, 1, 1, 1, 1]]);
        v.palette[0].atlas_tile = Some(4);
        assert!(v.build().is_err());
        v.palette[0].atlas_tile = Some(0);
        v.palette[0].wet = false;
        v.palette[0].glow = 1.;
        assert!(v.build().is_err());
    }
    #[test]
    fn carving_and_limits() {
        let v = make(vec![[-1, -1, -1, 2, 2, 2, 1], [0, 0, 0, 1, 1, 1, 0]]);
        assert_eq!(v.mesh(&v.build().unwrap(), false).unwrap().faces, 60);
        for b in [
            [0; 7],
            [1, 0, 0, 2, 1, 1, 3],
            [i32::MIN, 0, 0, 1, 1, 1, 1],
            [-32768, -32768, -32768, 32768, 32768, 32768, 1],
        ] {
            assert!(make(vec![b]).build().is_err())
        }
    }
}
