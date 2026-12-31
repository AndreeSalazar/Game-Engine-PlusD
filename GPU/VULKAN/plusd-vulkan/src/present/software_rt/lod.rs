//! Exact rectangular proxy pilot for static CINE and world rays.
//! No simplification of raster geometry or emissive triangles.
use super::{HEADER, NODE, TRI, Triangle, pack};
use std::collections::{BTreeMap, VecDeque};

fn coord(x: f32) -> f32 {
    if x == 0. { 0. } else { x }
}

fn signed_area(xyz: [[f32; 3]; 3], u: usize, v: usize) -> f64 {
    let a = xyz[0].map(f64::from);
    let b = xyz[1].map(f64::from);
    let c = xyz[2].map(f64::from);
    (b[u] - a[u]) * (c[v] - a[v]) - (c[u] - a[u]) * (b[v] - a[v])
}

fn plane(t: &Triangle) -> Option<(usize, u32)> {
    let axis = (0..3).find(|&a| t.xyz.iter().all(|p| p[a] == t.xyz[0][a]))?;
    Some((axis, coord(t.xyz[0][axis]).to_bits()))
}

fn same_material(a: &Triangle, b: &Triangle) -> bool {
    matches!(a.slot, 9. | 437. | 438.)
        && a.slot == b.slot
        && a.tint.map(f32::to_bits) == b.tint.map(f32::to_bits)
        && a.uv.map(|v| v.map(f32::to_bits)) == b.uv.map(|v| v.map(f32::to_bits))
}

fn coordinate_list(tris: &[Triangle], ids: &[usize], axis: usize) -> Vec<f32> {
    let mut coords: Vec<f32> = ids
        .iter()
        .flat_map(|&i| tris[i].xyz.map(|p| coord(p[axis])))
        .collect();
    coords.sort_by(f32::total_cmp);
    coords.dedup();
    coords
}

// Exact grid proof: only one common plane/material/winding and every cell
// contains precisely two complementary corner triangles. No epsilon welding.
fn rectangle(
    tris: &[Triangle],
    eligible: &[bool],
    axis: usize,
    bits: u32,
    ids: &[usize],
    tags: Option<&[u32]>,
) -> Option<[Triangle; 2]> {
    if ids.len() <= 2 || !ids.len().is_multiple_of(2) {
        return None;
    }
    let first = tris[ids[0]];
    let u = (axis + 1) % 3;
    let v = (axis + 2) % 3;
    let positive = signed_area(first.xyz, u, v) > 0.;
    if !ids.iter().all(|&i| {
        let area = signed_area(tris[i].xyz, u, v);
        eligible[i]
            && same_material(&first, &tris[i])
            && tags.is_none_or(|t| t[i] == t[ids[0]])
            && area.abs() >= 1e-6
            && (area > 0.) == positive
    }) {
        return None;
    }
    let xs = coordinate_list(tris, ids, u);
    let ys = coordinate_list(tris, ids, v);
    let width = xs.len().checked_sub(1)?;
    let height = ys.len().checked_sub(1)?;
    if width == 0 || height == 0 || width.checked_mul(height)? != ids.len() / 2 {
        return None;
    }
    let mut cells = vec![[0u8; 2]; width * height];
    for &i in ids {
        let p = tris[i].xyz;
        let mut x = [0usize; 3];
        let mut y = [0usize; 3];
        for k in 0..3 {
            x[k] = xs.binary_search_by(|a| a.total_cmp(&coord(p[k][u]))).ok()?;
            y[k] = ys.binary_search_by(|a| a.total_cmp(&coord(p[k][v]))).ok()?;
        }
        let x0 = *x.iter().min()?;
        let y0 = *y.iter().min()?;
        if *x.iter().max()? != x0 + 1 || *y.iter().max()? != y0 + 1 {
            return None; // T-junction, non-cell diagonal, gap
        }
        let mut mask = 0u8;
        for k in 0..3 {
            mask |= 1 << ((x[k] - x0) + 2 * (y[k] - y0));
        }
        if mask.count_ones() != 3 {
            return None;
        }
        let cell = cells.get_mut(y0 * width + x0)?;
        if cell[0] == 0 {
            cell[0] = mask;
        } else if cell[1] == 0 {
            cell[1] = mask;
        } else {
            return None;
        }
    }
    if cells
        .iter()
        .any(|&[a, b]| a | b != 0b1111 || !matches!(a & b, 0b1001 | 0b0110))
    {
        return None; // missing/duplicated triangle or incompatible diagonal
    }
    let corner = |x, y| {
        let mut p = [0.; 3];
        p[axis] = f32::from_bits(bits);
        p[u] = xs[x];
        p[v] = ys[y];
        p
    };
    let a = corner(0, 0);
    let b = corner(width, 0);
    let c = corner(width, height);
    let d = corner(0, height);
    let mut pair = [
        Triangle {
            xyz: [a, b, c],
            ..first
        },
        Triangle {
            xyz: [a, c, d],
            ..first
        },
    ];
    if !positive {
        for tri in &mut pair {
            tri.xyz.swap(1, 2);
        }
    }
    Some(pair)
}

fn reduce(tris: &[Triangle], eligible: &[bool]) -> Option<(Vec<Triangle>, usize)> {
    reduce_tagged(tris, eligible, None)
}
fn reduce_tagged(
    tris: &[Triangle],
    eligible: &[bool],
    tags: Option<&[u32]>,
) -> Option<(Vec<Triangle>, usize)> {
    if tris.len() != eligible.len() || tags.is_some_and(|t| t.len() != tris.len()) {
        return None;
    }
    let mut planes = BTreeMap::<(usize, u32), Vec<usize>>::new();
    for (i, t) in tris.iter().enumerate() {
        // A degenerate primitive may identify more than one plane. Do not
        // speculate which group it belongs to; retain the entire original mesh.
        if (0..3).all(|a| signed_area(t.xyz, (a + 1) % 3, (a + 2) % 3) == 0.) {
            return None;
        }
        if let Some(key) = plane(t) {
            planes.entry(key).or_default().push(i);
        }
    }
    let mut remove = vec![false; tris.len()];
    let mut replacements = BTreeMap::new();
    for ((axis, bits), ids) in planes {
        if let Some(pair) = rectangle(tris, eligible, axis, bits, &ids, tags) {
            for &i in &ids {
                remove[i] = true;
            }
            replacements.insert(ids[0], pair);
        }
    }
    let grids = replacements.len();
    if grids == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(tris.len());
    for (i, &t) in tris.iter().enumerate() {
        if let Some(pair) = replacements.remove(&i) {
            out.extend(pair);
        } else if !remove[i] {
            out.push(t);
        }
    }
    Some((out, grids))
}

fn emitters(packet: &[u32]) -> impl Iterator<Item = (usize, [u32; TRI])> + '_ {
    let base = HEADER + packet[3] as usize * NODE;
    packet[base..base + packet[4] as usize * TRI]
        .as_chunks::<TRI>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, words)| f32::from_bits(words[15]) == 436.)
        .map(|(i, words)| (i, *words))
}

// Preserve CDF numerical order from the original packed scene, even if the
// candidate BVH changes indices, leaf ordering or repeated emitter identity.
fn emitter_order(original: &[u32], candidate: &[u32]) -> Option<Vec<usize>> {
    let mut ids = BTreeMap::<[u32; TRI], VecDeque<usize>>::new();
    for (i, words) in emitters(candidate) {
        ids.entry(words).or_default().push_back(i);
    }
    let mut order = Vec::new();
    for (_, words) in emitters(original) {
        order.push(ids.get_mut(&words)?.pop_front()?);
    }
    ids.values().all(VecDeque::is_empty).then_some(order)
}

/// World-ray packet does not carry emitter CDF. A certified proxy needs only
/// one CPU BVH pack; tags protect authored atlas slots and wet bits.
pub(super) fn pack_world_with_lod(
    tris: Vec<Triangle>,
    eligible: &[bool],
    tags: &[u32],
) -> Vec<u32> {
    let input = tris.len();
    let Some((simplified, grids)) = reduce_tagged(&tris, eligible, Some(tags)) else {
        return pack(tris, 1);
    };
    let output = simplified.len();
    eprintln!(
        "RT_LOD_WORLD input={input} output={output} grids={grids} saved={}",
        input - output
    );
    pack(simplified, 1)
}

pub(super) fn pack_with_lod(
    tris: Vec<Triangle>,
    eligible: &[bool],
) -> (Vec<u32>, Option<Vec<usize>>) {
    let input = tris.len();
    let Some((simplified, grids)) = reduce(&tris, eligible) else {
        return (pack(tris, 2), None);
    };
    let output = simplified.len();
    // Opt-in proof costs one extra CPU BVH pack, never another GPU allocation.
    let original = pack(tris, 2);
    let candidate = pack(simplified, 2);
    let Some(order) = emitter_order(&original, &candidate) else {
        return (original, None);
    };
    eprintln!(
        "RT_LOD_EXACT input={input} output={output} grids={grids} saved={}",
        input - output
    );
    (candidate, Some(order))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle(xyz: [[f32; 3]; 3]) -> Triangle {
        Triangle {
            xyz,
            uv: [[0.2, 0.3], [0.04, 0.], [0.; 2]],
            slot: 438.,
            tint: [0.4, 0.5, 0.6],
        }
    }

    fn grid() -> Vec<Triangle> {
        let mut out = Vec::new();
        for x in 0..3 {
            for z in 0..2 {
                let x = x as f32 - 1.;
                let z = z as f32 - 1.;
                let a = [x, 0., z];
                let b = [x + 1., 0., z];
                let c = [x + 1., 0., z + 1.];
                let d = [x, 0., z + 1.];
                out.extend([triangle([a, b, c]), triangle([a, c, d])]);
            }
        }
        out
    }

    #[test]
    fn world_grid_protects_atlas_seams_materials_and_emission() {
        let mut g = grid();
        for t in &mut g {
            t.slot = 437.;
            t.uv = [[0.; 2]; 3];
        }
        let tags = [4u32; 12];
        let p = pack_world_with_lod(g.clone(), &[true; 12], &tags);
        assert_eq!((p[5], p[4], p[6]), (1, 2, 0));
        let mut seam = tags;
        seam[0] = 5;
        assert_eq!(pack_world_with_lod(g.clone(), &[true; 12], &seam)[4], 12);
        g[0].slot = 9.;
        assert_eq!(pack_world_with_lod(g.clone(), &[true; 12], &tags)[4], 12);
        g[0].slot = 436.;
        assert_eq!(pack_world_with_lod(g, &[true; 12], &tags)[4], 12);
    }

    #[test]
    fn complete_grid_preserves_bounds_tint_pbr_winding() {
        let g = grid();
        let (r, count) = reduce(&g, &[true; 12]).unwrap();
        assert_eq!((r.len(), count), (2, 1));
        assert_eq!(r[0].xyz, [[-1., 0., -1.], [2., 0., 1.], [-1., 0., 1.]]);
        assert_eq!(r[1].xyz, [[-1., 0., -1.], [2., 0., -1.], [2., 0., 1.]]);
        assert!(r.iter().all(|t| same_material(t, &g[0])));
        assert_eq!(
            r.iter().map(|t| signed_area(t.xyz, 2, 0)).sum::<f64>(),
            g.iter().map(|t| signed_area(t.xyz, 2, 0)).sum::<f64>()
        );
    }

    #[test]
    fn rejects_holes_duplicates_seams_winding_and_ambiguous_input() {
        let g = grid();
        for missing in [0, 2, 10] {
            let mut a = g.clone();
            a.drain(missing..missing + 2);
            assert!(reduce(&a, &vec![true; a.len()]).is_none());
        }
        let mut a = g.clone();
        a[3] = a[2];
        assert!(reduce(&a, &[true; 12]).is_none());
        let mut a = g.clone();
        a[3].tint[1] = 0.1;
        assert!(reduce(&a, &[true; 12]).is_none());
        let mut a = g.clone();
        a[3].uv[0][0] = 0.1;
        assert!(reduce(&a, &[true; 12]).is_none());
        let mut a = g.clone();
        a[3].slot = 436.;
        assert!(reduce(&a, &[true; 12]).is_none());
        let mut a = g.clone();
        a[3].xyz.swap(1, 2);
        assert!(reduce(&a, &[true; 12]).is_none());
        let mut a = g.clone();
        a[3].xyz[1] = a[3].xyz[0];
        assert!(reduce(&a, &[true; 12]).is_none());
        let mut flags = [true; 12];
        flags[3] = false;
        assert!(reduce(&g, &flags).is_none());
    }

    #[test]
    fn both_diagonals_axes_and_negative_winding_preserve_geometry() {
        let mut g = grid();
        // Flip the diagonal of one quad but keep the winding.
        let [a, b, c] = g[0].xyz;
        let d = g[1].xyz[2];
        g[0].xyz = [a, b, d];
        g[1].xyz = [b, c, d];
        assert!(reduce(&g, &[true; 12]).is_some());
        for t in &mut g {
            // Move the grid to the x=4 plane and reverse winding.
            for p in &mut t.xyz {
                *p = [4., p[0], p[2]];
            }
            t.xyz.swap(1, 2);
        }
        let (r, _) = reduce(&g, &[true; 12]).unwrap();
        assert!(r.iter().all(|t| t.xyz.iter().all(|p| p[0] == 4.)));
        assert_eq!(
            r.iter().map(|t| signed_area(t.xyz, 1, 2)).sum::<f64>(),
            g.iter().map(|t| signed_area(t.xyz, 1, 2)).sum::<f64>()
        );
    }

    #[test]
    fn emitter_packet_identity_order_is_preserved() {
        let mut g = grid();
        for (x, color) in [(0., [1., 2., 3.]), (3., [4., 0., 1.]), (3., [4., 0., 1.])] {
            let mut t = triangle([[x, 1., 0.], [x + 1., 1., 0.], [x, 1., 1.]]);
            t.slot = 436.;
            t.tint = color;
            g.push(t);
        }
        let original = pack(g.clone(), 2);
        let (candidate, order) = pack_with_lod(g, &[true; 15]);
        assert_eq!(candidate[4], 5);
        let expected: Vec<_> = emitters(&original).map(|(_, w)| w).collect();
        let base = HEADER + candidate[3] as usize * NODE;
        let got: Vec<[u32; TRI]> = order
            .unwrap()
            .iter()
            .map(|&i| {
                candidate[base + i * TRI..base + (i + 1) * TRI]
                    .try_into()
                    .unwrap()
            })
            .collect();
        assert_eq!(got, expected);
    }
}
