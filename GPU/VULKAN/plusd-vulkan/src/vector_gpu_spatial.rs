//! Builds a small spatial parent atlas once, preserving original draw identities.
const LEAF: usize = 16;
const MAGIC: u32 = u32::from_le_bytes(*b"LVC1");

#[derive(Clone, Copy)]
struct Bound {
    lo: [f32; 3],
    hi: [f32; 3],
}

impl Bound {
    fn read(words: &[u32; 12]) -> Option<Self> {
        let lo = std::array::from_fn(|a| f32::from_bits(words[a]));
        let hi = std::array::from_fn(|a| f32::from_bits(words[4 + a]));
        ((0..3).all(|a| lo[a].is_finite() && hi[a].is_finite() && lo[a] <= hi[a]) && words[10] == 1)
            .then_some(Self { lo, hi })
    }
    fn center(self, a: usize) -> f64 {
        (f64::from(self.lo[a]) + f64::from(self.hi[a])) * 0.5
    }
    fn combine(self, other: Self) -> Self {
        Self {
            lo: std::array::from_fn(|a| self.lo[a].min(other.lo[a])),
            hi: std::array::from_fn(|a| self.hi[a].max(other.hi[a])),
        }
    }
}
fn split(ids: &mut [u32], bounds: &[Bound], begin: usize, parents: &mut Vec<[u32; 12]>) {
    if ids.len() <= LEAF {
        let b = ids
            .iter()
            .map(|&i| bounds[i as usize])
            .reduce(Bound::combine)
            .expect("nonempty");
        let mut p = [0; 12];
        for a in 0..3 {
            p[a] = b.lo[a].to_bits();
            p[4 + a] = b.hi[a].to_bits();
        }
        p[8] = begin as u32;
        p[9] = ids.len() as u32;
        p[10] = 1;
        parents.push(p);
        return;
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for &i in ids.iter() {
        for a in 0..3 {
            let c = bounds[i as usize].center(a);
            lo[a] = lo[a].min(c);
            hi[a] = hi[a].max(c);
        }
    }
    let axis = (0..3)
        .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
        .expect("3 axes");
    ids.sort_unstable_by(|&a, &b| {
        bounds[a as usize]
            .center(axis)
            .total_cmp(&bounds[b as usize].center(axis))
            .then(a.cmp(&b))
    });
    let mid = ids.len() / 2;
    let (left, right) = ids.split_at_mut(mid);
    split(left, bounds, begin, parents);
    split(right, bounds, begin + mid, parents);
}

pub(crate) fn build(groups: &[[u32; 12]], generation: u64) -> Option<Vec<u32>> {
    if !(128..=4096).contains(&groups.len()) || generation == 0 {
        return None;
    }
    let bounds: Vec<_> = groups.iter().map(Bound::read).collect::<Option<_>>()?;
    let mut ids: Vec<u32> = (0..groups.len() as u32).collect();
    let mut parents = Vec::new();
    split(&mut ids, &bounds, 0, &mut parents);
    let mut words = vec![
        MAGIC,
        1,
        (8 + parents.len() * 12 + ids.len()) as u32,
        generation as u32,
        (generation >> 32) as u32,
        groups.len() as u32,
        parents.len() as u32,
        LEAF as u32,
    ];
    for p in parents {
        words.extend(p);
    }
    words.extend(ids);
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spatial_partition_preserves_ids_and_contains_children() {
        let groups: Vec<_> = (0..128)
            .map(|i| {
                let x: f32 = if i % 2 == 0 { 0.0 } else { 20.0 };
                let mut g = [0; 12];
                g[0] = x.to_bits();
                g[4] = (x + 1.0).to_bits();
                g[5] = 1f32.to_bits();
                g[6] = 1f32.to_bits();
                g[8] = 3 * i;
                g[9] = 3;
                g[10] = 1;
                g
            })
            .collect();
        let p = build(&groups, 11).unwrap();
        assert_eq!(p, build(&groups, 11).unwrap());
        let count = p[6] as usize;
        let ids = &p[8 + 12 * count..];
        let mut all = ids.to_vec();
        all.sort_unstable();
        assert_eq!(all, (0..128).collect::<Vec<_>>());
        for a in 0..count {
            let parent = &p[8 + 12 * a..20 + 12 * a];
            let begin = parent[8] as usize;
            let len = parent[9] as usize;
            let parity = ids[begin] % 2;
            assert!(ids[begin..begin + len].iter().all(|id| id % 2 == parity));
            for &id in &ids[begin..begin + len] {
                for axis in 0..3 {
                    assert!(
                        f32::from_bits(parent[axis]) <= f32::from_bits(groups[id as usize][axis])
                    );
                    assert!(
                        f32::from_bits(parent[4 + axis])
                            >= f32::from_bits(groups[id as usize][4 + axis])
                    );
                }
            }
        }
        let mut invalid = groups;
        invalid[0][10] = 0;
        assert!(build(&invalid, 11).is_none());
    }
}
