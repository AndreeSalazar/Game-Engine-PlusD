//! Conservative world-space candidate lists; never cull a positive-score emitter.
//! CPU-only pilot: the resident Vulkan UBO remains eight lights.
use super::{ScenePointLight, Vec3, cross};
use std::collections::BTreeMap;

const CELL_METRES: f32 = 8.;
const MAX_INSERT_PER_LIGHT: usize = 4096;
const MAX_INDEX_REFS: usize = 131_072;
const MAX_PACKET_CELLS: usize = 4096;
const MAX_PACKET_REFS: usize = 65_536;
type Cell = [i32; 3];

pub(super) struct Grid {
    cells: BTreeMap<Cell, Vec<u32>>,
    global: Vec<u32>,
    count: usize,
    refs: usize,
    origin: Cell,
}

fn cell(p: Vec3) -> Cell {
    p.map(|v| (v / CELL_METRES).floor() as i32)
}
fn bounds(light: &ScenePointLight) -> (Cell, Cell) {
    // Rectangle enclosing the emitter + radius. This covers point, disk and ellipse.
    // 12.5 cm pad covers bounded f32 cancellation at the largest admitted position.
    let extent: Vec3 = core::array::from_fn(|i| {
        light.radius
            + 0.125
            + light.area.as_ref().map_or(0., |a| {
                let up = cross(a.direction, a.right);
                0.5 * (a.size[0] * a.right[i].abs() + a.size[1] * up[i].abs())
            })
    });
    (
        cell(core::array::from_fn(|i| light.position[i] - extent[i])),
        cell(core::array::from_fn(|i| light.position[i] + extent[i])),
    )
}
impl Grid {
    pub(super) fn build(lights: &[ScenePointLight], origin: Vec3) -> Self {
        let mut g = Self {
            cells: BTreeMap::new(),
            global: Vec::new(),
            count: lights.len(),
            refs: 0,
            origin: cell(origin),
        };
        for (id, light) in lights.iter().enumerate() {
            let id = id as u32;
            let (lo, hi) = bounds(light);
            let n = (0..3)
                .map(|i| (hi[i] - lo[i] + 1) as usize)
                .product::<usize>();
            if n > MAX_INSERT_PER_LIGHT || g.refs + n > MAX_INDEX_REFS {
                g.global.push(id); // no false negatives, bounded by source pool
                continue;
            }
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        g.cells.entry([x, y, z]).or_default().push(id);
                    }
                }
            }
            g.refs += n;
        }
        g
    }
    fn ids(&self, p: Cell) -> impl Iterator<Item = u32> + '_ {
        self.global
            .iter()
            .chain(self.cells.get(&p).into_iter().flatten())
            .copied()
    }
    pub(super) fn candidates(&self, samples: impl Iterator<Item = Vec3>) -> Vec<bool> {
        let mut flags = vec![false; self.count];
        for p in samples {
            if p.iter().any(|v| !v.is_finite()) {
                flags.fill(true);
                break;
            }
            for id in self.ids(cell(p)) {
                flags[id as usize] = true;
            }
        }
        flags
    }
    /// Dense window layout proposed for a future storage buffer. No partial packet on overflow.
    /// Cells in x-fast, then y, then z order. Each header is [offset,count] in u32 index units.
    fn packet(&self, lo: Cell, dims: [u32; 3]) -> Option<(Vec<[u32; 2]>, Vec<u32>)> {
        let cells = dims
            .into_iter()
            .try_fold(1usize, |n, d| n.checked_mul(d as usize))?;
        if cells == 0 || cells > MAX_PACKET_CELLS {
            return None;
        }
        for i in 0..3 {
            lo[i].checked_add(i32::try_from(dims[i]).ok()? - 1)?;
        }
        let mut headers = Vec::with_capacity(cells);
        let mut ids = Vec::new();
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let mut list: Vec<_> = self
                        .ids([lo[0] + x as i32, lo[1] + y as i32, lo[2] + z as i32])
                        .collect();
                    list.sort_unstable();
                    if ids.len() + list.len() > MAX_PACKET_REFS {
                        return None;
                    }
                    headers.push([ids.len() as u32, list.len() as u32]);
                    ids.extend(list);
                }
            }
        }
        Some((headers, ids))
    }
    /// Exact 256-bit mask per cell, fixed 8x4x8 upload window; each ID once.
    pub(super) fn gpu_window(&self) -> Option<(Cell, Vec<[u32; 8]>)> {
        let dims = [8, 4, 8];
        let lo = core::array::from_fn(|i| self.origin[i].saturating_sub((dims[i] / 2) as i32));
        let (headers, ids) = self.packet(lo, dims)?;
        let masks = headers
            .iter()
            .map(|&[offset, count]| {
                let mut mask = [0; 8];
                for &id in &ids[offset as usize..(offset + count) as usize] {
                    mask[id as usize / 32] |= 1u32 << (id % 32);
                }
                mask
            })
            .collect();
        Some((lo, masks))
    }
    pub(super) fn report(&self) -> serde_json::Value {
        let dims = [8, 4, 8];
        let lo = core::array::from_fn(|i| self.origin[i].saturating_sub((dims[i] / 2) as i32));
        let packet=self.packet(lo,dims).map(|(h,ids)|serde_json::json!({
            "status":"cpu_only","origin_cell":lo,"dimensions":dims,"headers":h.len(),"index_count":ids.len(),
            "cells_over_eight":h.iter().filter(|v|v[1]>8).count(),"max_lights_per_cell":h.iter().map(|v|v[1]).max().unwrap_or(0),
            "bytes":h.len()*8+ids.len()*4
        })).unwrap_or_else(||serde_json::json!({"status":"budget_overflow_no_packet"}));
        serde_json::json!({"cell_metres":CELL_METRES,"source_count":self.count,"stored_cells":self.cells.len(),"stored_indices":self.refs,
            "global_fallback_sources":self.global.len(),"window":packet,"resident_renderer_limit":8,"gpu_clustered":false})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coast::local_lights::{AreaKind, AreaShape};
    fn light(position: Vec3, radius: f32) -> ScenePointLight {
        ScenePointLight {
            position,
            radius,
            color: [1.; 3],
            lumens: 100.,
            shadow: None,
            area: None,
        }
    }
    #[test]
    fn conservative_point_area_and_negative_boundaries() {
        let mut lights: Vec<_> = (0..20)
            .map(|i| light([i as f32 * 3. - 30., 4., -8.], 6.))
            .collect();
        let mut area = light([-8., 5., -8.], 3.);
        area.area = Some(AreaShape {
            shape: AreaKind::Rectangle,
            direction: [0., -1., 0.],
            right: [0.70710677, 0., 0.70710677],
            size: [30., 4.],
        });
        lights.push(area);
        let g = Grid::build(&lights, [0.; 3]);
        for x in -48..48 {
            for z in -40..40 {
                for y in [0., 3., 8.] {
                    let p = [x as f32 * 0.75, y, z as f32 * 0.75];
                    let flags = g.candidates([p].into_iter());
                    assert!(
                        lights
                            .iter()
                            .enumerate()
                            .all(|(i, l)| l.score(p) == 0. || flags[i])
                    );
                }
            }
        }
        assert!(g.candidates([[-8., 3., -8.]].into_iter())[20]);
        assert!(
            g.candidates([[f32::NAN, 0., 0.]].into_iter())
                .iter()
                .all(|&v| v)
        );
        assert!(!g.candidates([[1000.; 3]].into_iter()).iter().any(|&v| v));
    }
    #[test]
    fn dense_packet_preserves_all_ids_over_eight_and_rejects_overflow() {
        let lights = vec![light([1., 1., 1.], 4.); 20];
        let g = Grid::build(&lights, [0.; 3]);
        let (h, ids) = g.packet([0, 0, 0], [2, 1, 1]).unwrap();
        assert_eq!(h, vec![[0, 20], [20, 0]]);
        assert_eq!(ids, (0..20).collect::<Vec<_>>());
        let (lo, masks) = g.gpu_window().unwrap();
        assert_eq!(lo, [-4, -2, -4]);
        let middle = (4 * 4 + 2) * 8 + 4;
        assert_eq!(masks[middle][0], (1u32 << 20) - 1);
        assert_eq!(
            masks[middle].iter().map(|x| x.count_ones()).sum::<u32>(),
            20
        );
        assert!(g.packet([0; 3], [0, 1, 1]).is_none());
        assert!(g.packet([0; 3], [64, 64, 64]).is_none());
        let g = Grid::build(&vec![light([0.; 3], 64.); 256], [0.; 3]);
        assert_eq!(g.global.len(), 256);
        assert!(g.packet([0; 3], [8, 8, 8]).is_none());
        assert!(g.candidates([[0.; 3]].into_iter()).iter().all(|&v| v));
    }
}
