//! Static triangle BVH for shader-only ray tracing. No Vulkan RT extensions.
//! Dedicated scene SSBO, independent of actor pose. Preorder escape links
//! avoid a per-pixel stack; opaque static geometry only for now.
use crate::Error;

mod lod;
mod partition;

pub(super) const MAGIC: u32 = 0x5254_5357;
const HEADER: usize = 9;
const NODE: usize = 10;
const TRI: usize = 20;
const MAX_TRIANGLES: usize = 65_536;
const LEAF: usize = 4;

#[derive(Clone, Copy)]
struct Triangle {
    xyz: [[f32; 3]; 3],
    uv: [[f32; 2]; 3],
    slot: f32,
    tint: [f32; 3],
}
impl Triangle {
    fn center(&self, axis: usize) -> f32 {
        self.xyz.iter().map(|p| p[axis]).sum::<f32>() / 3.0
    }
    fn write(self, out: &mut Vec<u32>) {
        out.extend(self.xyz.into_iter().flatten().map(f32::to_bits));
        out.extend(self.uv.into_iter().flatten().map(f32::to_bits));
        out.push(self.slot.to_bits());
        out.extend(self.tint.map(f32::to_bits));
        out.push(0);
    }
}

fn node(tris: &mut [Triangle], first: usize, nodes: &mut Vec<[u32; NODE]>, sah_depth: u8) {
    let index = nodes.len();
    nodes.push([0; NODE]);
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for t in tris.iter() {
        for p in t.xyz {
            for i in 0..3 {
                low[i] = low[i].min(p[i]);
                high[i] = high[i].max(p[i]);
            }
        }
    }
    let count = if tris.len() <= LEAF {
        tris.len()
    } else {
        let mid = partition::split(tris, low, high, sah_depth > 0);
        let (left, right) = tris.split_at_mut(mid);
        let remaining = sah_depth.saturating_sub(1);
        node(left, first, nodes, remaining);
        node(right, first + mid, nodes, remaining);
        0
    };
    nodes[index] = [
        (low[0] - 0.0001).to_bits(),
        (low[1] - 0.0001).to_bits(),
        (low[2] - 0.0001).to_bits(),
        (high[0] + 0.0001).to_bits(),
        (high[1] + 0.0001).to_bits(),
        (high[2] + 0.0001).to_bits(),
        nodes.len() as u32,
        first as u32,
        count as u32,
        0,
    ];
}

/// The static viewer passes the actual indexed draw mesh. The diagnostic ground
/// is not part of the BVH; only opaque atlas props are admitted.
pub(super) fn build(
    vertices: &[[f32; 10]],
    indices: &[u32],
    uv: &[[f32; 3]],
) -> Result<Vec<u32>, Error> {
    if uv.len() != vertices.len()
        || !indices.len().is_multiple_of(3)
        || indices.len() / 3 > MAX_TRIANGLES + 2
    {
        return Err(Error::Unsupported("presupuesto de BVH estático"));
    }
    let mut tris = Vec::new();
    for ids in indices.as_chunks::<3>().0 {
        let mut v = [[0.0; 10]; 3];
        let mut tex = [[0.0; 3]; 3];
        for i in 0..3 {
            let id = ids[i] as usize;
            v[i] = *vertices.get(id).ok_or(Error::Unsupported("índice BVH"))?;
            tex[i] = uv[id];
        }
        if v.iter().all(|p| p[6] == 9.0) {
            continue;
        }
        if v.iter()
            .any(|p| p[6] != 17.0 || p.iter().any(|x| !x.is_finite() || x.abs() > 1e5))
            || tex.iter().any(|p| {
                p.iter().any(|x| !x.is_finite() || x.abs() > 1e5)
                    || p[2] != tex[0][2]
                    || !(0.0..1152.0).contains(&p[2])
            })
        {
            return Err(Error::Unsupported(
                "BVH requiere props opacos estáticos y UV válidas",
            ));
        }
        tris.push(Triangle {
            xyz: v.map(|p| [p[0], p[1], p[2]]),
            uv: tex.map(|p| [p[0], p[1]]),
            slot: tex[0][2],
            tint: std::array::from_fn(|i| (v[0][7 + i] + v[1][7 + i] + v[2][7 + i]) / 3.0),
        });
    }
    if tris.is_empty() || tris.len() > MAX_TRIANGLES {
        return Err(Error::Unsupported("BVH vacío o demasiado grande"));
    }
    Ok(pack(tris, 0))
}

// World vertices carry linear tint in place of atlas attributes. Keep the
// viewer packet distinct so a material ID cannot be interpreted as a UV.
pub(super) fn world(
    vertices: &[[f32; 10]],
    indices: &[u32],
    atlas: Option<&[[f32; 3]]>,
) -> Result<Vec<u32>, Error> {
    let lod = std::env::var_os("PLUSD_RT_LOD").is_some_and(|v| v == "1");
    world_packet(vertices, indices, atlas, lod)
}
fn world_packet(
    vertices: &[[f32; 10]],
    indices: &[u32],
    atlas: Option<&[[f32; 3]]>,
    lod: bool,
) -> Result<Vec<u32>, Error> {
    if indices.is_empty() || !indices.len().is_multiple_of(3) || indices.len() / 3 > MAX_TRIANGLES {
        return Err(Error::Unsupported("presupuesto de BVH de mundo"));
    }
    let mut tris = Vec::with_capacity(indices.len() / 3);
    let mut lod_tags = lod.then(|| {
        (
            Vec::with_capacity(indices.len() / 3),
            Vec::with_capacity(indices.len() / 3),
        )
    });
    for ids in indices.as_chunks::<3>().0 {
        let mut v = [[0.; 10]; 3];
        for (dst, &i) in v.iter_mut().zip(ids) {
            *dst = *vertices
                .get(i as usize)
                .ok_or(Error::Unsupported("índice de mundo"))?;
            if !matches!(dst[6], 9.0 | 436.0 | 437.0)
                || dst.iter().any(|x| !x.is_finite() || x.abs() > 1e5)
                || dst[7..].iter().any(|&x| !(0.0..=16.0).contains(&x))
            {
                return Err(Error::Unsupported("atributos de mundo"));
            }
        }
        if v.iter().any(|p| p[6] != v[0][6]) {
            return Err(Error::Unsupported("triángulo con materiales mixtos"));
        }
        if let Some((eligible, tags)) = &mut lod_tags {
            // Preserve the author's PBR atlas tile and wet bit even though
            // worldRay currently shades hits from tint rather than atlas UV.
            let tag = if v[0][6] == 9. {
                Some(0)
            } else if v[0][6] == 437. {
                atlas.and_then(|uv| {
                    let a = uv.get(ids[0] as usize)?[2];
                    if !(0.0..=7.0).contains(&a) || a.fract() != 0. {
                        return None;
                    }
                    ids.iter()
                        .all(|&id| uv.get(id as usize).is_some_and(|v| v[2] == a))
                        .then_some(a.to_bits())
                })
            } else {
                None
            };
            eligible.push(tag.is_some() && v.iter().all(|p| p[7..] == v[0][7..]));
            tags.push(tag.unwrap_or(u32::MAX));
        }
        tris.push(Triangle {
            xyz: v.map(|p| [p[0], p[1], p[2]]),
            uv: [[0.; 2]; 3],
            slot: v[0][6],
            tint: std::array::from_fn(|i| (v[0][7 + i] + v[1][7 + i] + v[2][7 + i]) / 3.),
        });
    }
    Ok(if let Some((eligible, tags)) = lod_tags {
        lod::pack_world_with_lod(tris, &eligible, &tags)
    } else {
        pack(tris, 1)
    })
}

/// One static authored ray group with explicit PBR fields and emitter CDF.
pub(super) fn world_authored(
    vertices: &[[f32; 10]],
    indices: &[u32],
    pbr: &[[f32; 3]],
    samples: u32,
) -> Result<Vec<u32>, Error> {
    if vertices.len() != pbr.len()
        || indices.is_empty()
        || !indices.len().is_multiple_of(3)
        || indices.len() / 3 > MAX_TRIANGLES
        || !matches!(
            samples,
            0 | 1 | 2 | 4 | 8 | 17 | 18 | 20 | 24 | 33 | 34 | 36 | 40 | 49 | 50 | 52 | 56
        )
    {
        return Err(Error::Unsupported("presupuesto grupo CINE"));
    }
    let mut tris = Vec::with_capacity(indices.len() / 3);
    let mut lod_eligible = std::env::var_os("PLUSD_RT_LOD")
        .filter(|v| v == "1")
        .map(|_| Vec::with_capacity(indices.len() / 3));
    for ids in indices.as_chunks::<3>().0 {
        let mut v = [[0.; 10]; 3];
        let mut m = [[0.; 3]; 3];
        for ((dst, mat), &id) in v.iter_mut().zip(m.iter_mut()).zip(ids) {
            *dst = *vertices
                .get(id as usize)
                .ok_or(Error::Unsupported("indice CINE"))?;
            *mat = *pbr.get(id as usize).ok_or(Error::Unsupported("PBR CINE"))?;
            if !matches!(dst[6], 438.0 | 436.0 | 9.0)
                || dst.iter().any(|x| !x.is_finite() || x.abs() > 1e5)
                || dst[7..].iter().any(|x| !(0.0..=16.0).contains(x))
                || mat.iter().any(|x| !(0.0..=1.0).contains(x))
            {
                return Err(Error::Unsupported("atributos de grupo CINE"));
            }
        }
        if v.iter().any(|x| x[6] != v[0][6]) || (v[0][6] == 438.0 && m.iter().any(|x| *x != m[0])) {
            return Err(Error::Unsupported("material mixto CINE"));
        }
        if let Some(flags) = &mut lod_eligible {
            // Triangle packets average vertex tint; only exact uniform source
            // tint can certify the replacement before those inputs are lost.
            flags.push(v[0][6] == 438. && v.iter().all(|p| p[7..] == v[0][7..]));
        }
        tris.push(Triangle {
            xyz: v.map(|x| [x[0], x[1], x[2]]),
            uv: [[m[0][0], m[0][1]], [m[0][2], 0.], [0.; 2]],
            slot: v[0][6],
            tint: std::array::from_fn(|i| (v[0][7 + i] + v[1][7 + i] + v[2][7 + i]) / 3.),
        });
    }
    let (mut packet, order) = if let Some(flags) = lod_eligible {
        lod::pack_with_lod(tris, &flags)
    } else {
        (pack(tris, 2), None)
    };
    let base = HEADER + packet[3] as usize * NODE;
    let mut entries = Vec::new();
    let mut total = 0.0f64;
    let count = order.as_ref().map_or(packet[4] as usize, Vec::len);
    for step in 0..count {
        let i = order.as_ref().map_or(step, |ids| ids[step]);
        let at = base + i * TRI;
        if f32::from_bits(packet[at + 15]) != 436.0 {
            continue;
        }
        let a = std::array::from_fn::<_, 3, _>(|j| f64::from(f32::from_bits(packet[at + j])));
        let u = std::array::from_fn::<_, 3, _>(|j| {
            f64::from(f32::from_bits(packet[at + 3 + j])) - a[j]
        });
        let v = std::array::from_fn::<_, 3, _>(|j| {
            f64::from(f32::from_bits(packet[at + 6 + j])) - a[j]
        });
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let area = 0.5 * cross.iter().map(|x| x * x).sum::<f64>().sqrt();
        let lum = [0.2126, 0.7152, 0.0722]
            .iter()
            .enumerate()
            .map(|(j, w)| w * f64::from(f32::from_bits(packet[at + 16 + j])))
            .sum::<f64>();
        let weight = area * lum;
        if weight > 0.0 {
            total += weight;
            entries.push((i as u32, total));
        }
    }
    if total <= 0.0 || !total.is_finite() {
        return Err(Error::Unsupported("sin emisores CINE"));
    }
    packet[6] = entries.len() as u32;
    packet[7] = packet.len() as u32;
    packet[8] = samples;
    for (i, cdf) in entries {
        packet.extend([i, ((cdf / total) as f32).to_bits()]);
    }
    Ok(packet)
}

fn pack(mut tris: Vec<Triangle>, kind: u32) -> Vec<u32> {
    let mut nodes = Vec::new();
    // Only the world uses surface-area splits. Keep viewer packet order stable.
    // Fall back to median after 24 splits to bound recursion on skewed meshes.
    node(&mut tris, 0, &mut nodes, if kind != 0 { 24 } else { 0 });
    let mut packet = vec![
        0,
        0,
        MAGIC,
        nodes.len() as u32,
        tris.len() as u32,
        kind,
        0,
        0,
        0,
    ];
    packet.reserve(nodes.len() * NODE + tris.len() * TRI);
    packet.extend(nodes.into_iter().flatten());
    for tri in tris {
        tri.write(&mut packet);
    }
    debug_assert_eq!(
        packet.len(),
        HEADER + packet[3] as usize * NODE + packet[4] as usize * TRI
    );
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_lod_requires_uniform_atlas_and_tint() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut uv = Vec::new();
        for x in 0..2 {
            let x = x as f32;
            let base = vertices.len() as u32;
            for p in [[x, 0., 0.], [x + 1., 0., 0.], [x + 1., 0., 1.], [x, 0., 1.]] {
                vertices.push([p[0], p[1], p[2], 0., 1., 0., 437., 0.5, 0.5, 0.5]);
                uv.push([0., 0., 4.]);
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        assert_eq!(
            world_packet(&vertices, &indices, Some(&uv), true).unwrap()[4],
            2
        );
        assert_eq!(world_packet(&vertices, &indices, None, true).unwrap()[4], 4);
        uv[4..].iter_mut().for_each(|v| v[2] = 5.);
        assert_eq!(
            world_packet(&vertices, &indices, Some(&uv), true).unwrap()[4],
            4
        );
        uv[4..].iter_mut().for_each(|v| v[2] = 4.);
        vertices[4][7] = 0.25;
        assert_eq!(
            world_packet(&vertices, &indices, Some(&uv), true).unwrap()[4],
            4
        );
    }
    #[test]
    fn world_packet_preserves_emission_and_rejects_bad_layers() {
        let mut v = [[0., 0., 0., 0., 1., 0., 436., 3., 0., 1.]; 3];
        v[1][0] = 1.;
        v[2][2] = 1.;
        let ids = [0, 1, 2];
        let p = world_packet(&v, &ids, None, false).unwrap();
        assert_eq!(p[5], 1);
        assert_eq!(f32::from_bits(p[HEADER + NODE + 15]), 436.);
        assert_eq!(f32::from_bits(p[HEADER + NODE + 16]), 3.);
        for bad in [&[][..], &[0, 1], &[0, 1, 3]] {
            assert!(world_packet(&v, bad, None, false).is_err());
        }
        assert!(world_packet(&v, &vec![0; 3 * (MAX_TRIANGLES + 1)], None, false).is_err());
        for x in [f32::NAN, 17., 9.] {
            v[0][6] = x;
            assert!(world_packet(&v, &ids, None, false).is_err());
        }
        v[0][6] = 436.;
        assert_eq!(world_packet(&v, &ids, None, false).unwrap(), p);
    }

    #[test]
    fn authored_cine_packet_preserves_pbr_and_emitter_distribution() {
        let v = [
            [0., 0., 0., 0., 1., 0., 438., 0.4, 0.5, 0.6],
            [1., 0., 0., 0., 1., 0., 438., 0.4, 0.5, 0.6],
            [0., 0., 1., 0., 1., 0., 438., 0.4, 0.5, 0.6],
            [0., 1., 0., 0., -1., 0., 436., 1., 2., 4.],
            [1., 1., 0., 0., -1., 0., 436., 1., 2., 4.],
            [0., 1., 1., 0., -1., 0., 436., 1., 2., 4.],
        ];
        let m = [[0.2, 0.3, 0.04]; 6];
        let packet = world_authored(&v, &[0, 1, 2, 3, 4, 5], &m, 2).unwrap();
        assert_eq!(packet[5], 2);
        assert_eq!(packet[6], 1);
        assert_eq!(packet[8], 2);
        let base = HEADER + packet[3] as usize * NODE;
        let offset = packet[7] as usize;
        let light = base + packet[offset] as usize * TRI;
        assert_eq!(f32::from_bits(packet[light + 15]), 436.);
        assert_eq!(f32::from_bits(packet[offset + 1]), 1.);
        let authored = (0..2)
            .map(|i| base + i * TRI)
            .find(|&at| f32::from_bits(packet[at + 15]) == 438.)
            .unwrap();
        assert_eq!(f32::from_bits(packet[authored + 9]), 0.2);
        assert_eq!(f32::from_bits(packet[authored + 10]), 0.3);
        assert_eq!(f32::from_bits(packet[authored + 11]), 0.04);
        assert!(world_authored(&v, &[0, 1, 2], &m, 1).is_err());
        assert!(world_authored(&v, &[0, 1, 2, 3, 4, 5], &m, 3).is_err());
        for mode in [24, 40, 56] {
            let q = world_authored(&v, &[0, 1, 2, 3, 4, 5], &m, mode).unwrap();
            assert_eq!(q[8] & 15, 8);
            assert_eq!(q[8] >> 4, mode >> 4);
            assert_eq!(q[7], packet[7]);
        }
        for mode in [16, 32, 48, u32::MAX] {
            assert!(world_authored(&v, &[0, 1, 2, 3, 4, 5], &m, mode).is_err());
        }
    }

    #[test]
    fn world_splits_preserve_every_face_and_escape_link() {
        let mut vertices = Vec::new();
        for id in 0..513 {
            let x = if id == 0 { 9000. } else { (id % 17) as f32 };
            let y = (id / 17) as f32;
            for (dx, dy) in [(0., 0.), (1., 0.), (0., 1.)] {
                vertices.push([
                    x + dx,
                    y + dy,
                    0.,
                    0.,
                    0.,
                    1.,
                    437.,
                    id as f32 / 64.,
                    0.,
                    0.,
                ]);
            }
        }
        let indices: Vec<_> = (0..vertices.len() as u32).collect();
        let packet = world_packet(&vertices, &indices, None, false).unwrap();
        assert_eq!(
            world_packet(&vertices, &indices, None, false).unwrap(),
            packet
        );
        let n = packet[3] as usize;
        let base = HEADER + n * NODE;
        let mut seen = [false; 513];
        for (i, row) in packet[HEADER..base].chunks_exact(NODE).enumerate() {
            let escape = row[6] as usize;
            let first = row[7] as usize;
            let count = row[8] as usize;
            assert!(escape > i && escape <= n && count <= LEAF);
            if count == 0 {
                let right = packet[HEADER + (i + 1) * NODE + 6] as usize;
                assert!(right > i + 1 && right < escape);
                assert_eq!(packet[HEADER + right * NODE + 6] as usize, escape);
                for child in [i + 1, right] {
                    for axis in 0..3 {
                        let at = HEADER + child * NODE + axis;
                        assert!(f32::from_bits(row[axis]) <= f32::from_bits(packet[at]));
                        assert!(f32::from_bits(row[axis + 3]) >= f32::from_bits(packet[at + 3]));
                    }
                }
                continue;
            }
            assert_eq!(escape, i + 1);
            for k in first..first + count {
                let id = (f32::from_bits(packet[base + k * TRI + 16]) * 64.) as usize;
                assert!(!seen[id]);
                seen[id] = true;
            }
        }
        assert!(seen.into_iter().all(|flag| flag));
    }

    #[test]
    fn preorder_escape_and_leaf_ranges_cover_all_triangles() {
        let mut vertices = Vec::new();
        let mut uvs = Vec::new();
        for k in 0..17 {
            let x = k as f32 * 2.0;
            for (dx, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                vertices.push([x + dx, y, 0.0, 0.0, 0.0, 1.0, 17.0, 1.0, 0.0, 0.0]);
                uvs.push([dx, y, 0.0]);
            }
        }
        let indices: Vec<u32> = (0..vertices.len() as u32).collect();
        let p = build(&vertices, &indices, &uvs).unwrap();
        assert_eq!(&p[..3], &[0, 0, MAGIC]);
        assert_eq!(p[4], 17);
        let n = p[3] as usize;
        let base = HEADER + n * NODE;
        assert_eq!(p.len(), base + 17 * TRI);
        let mut coverage = [0; 17];
        for (i, row) in p[HEADER..base].chunks_exact(NODE).enumerate() {
            let escape = row[6] as usize;
            assert!(escape > i && escape <= n);
            let start = row[7] as usize;
            let count = row[8] as usize;
            if count != 0 {
                assert!(count <= LEAF);
                assert_eq!(escape, i + 1);
                for k in start..start + count {
                    coverage[k] += 1;
                    let tri = &p[base + k * TRI..base + (k + 1) * TRI];
                    for xyz in tri[..9].chunks_exact(3) {
                        for j in 0..3 {
                            let x = f32::from_bits(xyz[j]);
                            assert!(x >= f32::from_bits(row[j]) && x <= f32::from_bits(row[3 + j]));
                        }
                    }
                }
            }
        }
        assert_eq!(coverage, [1; 17]);
        assert_eq!(p[HEADER + 6], n as u32);
        assert!(build(&vertices, &[u32::MAX, 1, 2], &uvs).is_err());
        uvs[0][2] = 1152.0;
        assert!(build(&vertices, &indices, &uvs).is_err());
    }
}
