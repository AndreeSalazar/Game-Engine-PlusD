//! RVS receiver identity for audited static authored layers.
//! Stable for a scene layer ID and unchanged vertex/index ordering.
//! Connected non-planar or mixed-material components are excluded.
const LOCAL_BITS: u32 = 20;
const LOCAL_MASK: u32 = (1 << LOCAL_BITS) - 1;
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        let r = parent[i];
        parent[i] = parent[r];
        i = parent[i];
    }
    i
}
pub(super) fn assign(
    layer: usize,
    vertices: &[[f32; 10]],
    indices: &[u32],
    uv: &[[f32; 3]],
) -> Option<Vec<u32>> {
    if layer >= 2047
        || vertices.is_empty()
        || vertices.len() > LOCAL_MASK as usize
        || uv.len() != vertices.len()
        || !indices.len().is_multiple_of(3)
        || indices.iter().any(|i| *i as usize >= vertices.len())
    {
        return None;
    }
    let mut parent: Vec<usize> = (0..vertices.len()).collect();
    let mut used = vec![false; vertices.len()];
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| i as usize);
        used[a] = true;
        used[b] = true;
        used[c] = true;
        for (i, j) in [(a, b), (a, c)] {
            let x = root(&mut parent, i);
            let y = root(&mut parent, j);
            if x != y {
                parent[x.max(y)] = x.min(y);
            }
        }
    }
    let mut valid = vec![true; vertices.len()];
    for i in 0..vertices.len() {
        if !used[i] {
            continue;
        }
        let r = root(&mut parent, i);
        let a = vertices[r];
        let v = vertices[i];
        let normal = [a[3], a[4], a[5]];
        let norm = normal.iter().map(|x| x * x).sum::<f32>();
        let plane = (0..3).map(|k| (v[k] - a[k]) * normal[k]).sum::<f32>();
        if v[6] != 438.
            || a[6] != 438.
            || v[3..6] != a[3..6]
            || !(0.98..=1.02).contains(&norm)
            || !plane.is_finite()
            || plane.abs() > 0.001
            || uv[i] != uv[r]
            || uv[i].iter().any(|x| !(0.0..=1.0).contains(x))
            || v[7..10].iter().any(|x| !(0.0..=1.0).contains(x))
        {
            valid[r] = false;
        }
    }
    let namespace = ((layer as u32) + 1) << LOCAL_BITS;
    Some(
        (0..vertices.len())
            .map(|i| {
                let r = root(&mut parent, i);
                if used[i] && valid[r] {
                    namespace | (r as u32 + 1)
                } else {
                    0
                }
            })
            .collect(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn vertex(x: f32, y: f32, z: f32) -> [f32; 10] {
        [x, y, z, 0., 0., 1., 438., 0.5, 0.4, 0.3]
    }
    #[test]
    fn stable_layer_namespace_and_planar_component() {
        let v = [
            vertex(0., 0., 0.),
            vertex(1., 0., 0.),
            vertex(1., 1., 0.),
            vertex(0., 1., 0.),
        ];
        let u = [[0.5, 0., 0.04]; 4];
        let i = [0, 1, 2, 0, 2, 3];
        let a = assign(0, &v, &i, &u).unwrap();
        assert_eq!(a, vec![0x00100001; 4]);
        assert_eq!(a, assign(0, &v, &i, &u).unwrap());
        assert_eq!(assign(1, &v, &i, &u).unwrap(), vec![0x00200001; 4]);
        assert!(assign(2047, &v, &i, &u).is_none());
        let mut bad = v;
        bad[3][2] = 1.;
        assert_eq!(assign(0, &bad, &i, &u).unwrap(), vec![0; 4]);
        let mut mixed = u;
        mixed[2][0] = 0.7;
        assert_eq!(assign(0, &v, &i, &mixed).unwrap(), vec![0; 4]);
    }
    #[test]
    fn disconnected_faces_do_not_alias() {
        let v = [
            vertex(0., 0., 0.),
            vertex(1., 0., 0.),
            vertex(0., 1., 0.),
            vertex(2., 0., 0.),
            vertex(3., 0., 0.),
            vertex(2., 1., 0.),
        ];
        let u = [[0.5, 0., 0.04]; 6];
        let ids = assign(0, &v, &[0, 1, 2, 3, 4, 5], &u).unwrap();
        assert_eq!(
            ids,
            [0x100001, 0x100001, 0x100001, 0x100004, 0x100004, 0x100004]
        );
    }
}
