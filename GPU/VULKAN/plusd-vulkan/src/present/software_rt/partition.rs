//! Binned surface-area heuristic for wet-world rays. Large voxel faces can
//! straddle many small props. Median splits by primitive count alone then
//! leave overlapping sibling boxes and force traversal of both subtrees.
use super::Triangle;

const BINS: usize = 12;

#[derive(Clone, Copy)]
struct Bounds {
    lo: [f32; 3],
    hi: [f32; 3],
    count: usize,
}

impl Bounds {
    const EMPTY: Self = Self {
        lo: [f32::INFINITY; 3],
        hi: [f32::NEG_INFINITY; 3],
        count: 0,
    };

    fn include(&mut self, lo: [f32; 3], hi: [f32; 3], count: usize) {
        for i in 0..3 {
            self.lo[i] = self.lo[i].min(lo[i]);
            self.hi[i] = self.hi[i].max(hi[i]);
        }
        self.count += count;
    }

    fn cost(self) -> f32 {
        let [x, y, z]: [f32; 3] = std::array::from_fn(|i| self.hi[i] - self.lo[i]);
        (x * y + x * z + y * z) * self.count as f32
    }
}

fn bucket(center: f32, min: f32, scale: f32) -> usize {
    (((center - min) * scale) as usize).min(BINS - 1)
}

fn spatial_split(tris: &mut [Triangle]) -> Option<usize> {
    let mut centers = Bounds::EMPTY;
    for t in tris.iter() {
        let c = std::array::from_fn(|i| t.center(i));
        centers.include(c, c, 1);
    }
    let mut best = None;
    let mut cost = f32::INFINITY;
    for axis in 0..3 {
        let min = centers.lo[axis];
        let span = centers.hi[axis] - min;
        if span <= 1e-6 {
            continue;
        }
        let scale = BINS as f32 / span;
        let mut bins = [Bounds::EMPTY; BINS];
        for t in tris.iter() {
            let bin = &mut bins[bucket(t.center(axis), min, scale)];
            for v in t.xyz {
                bin.include(v, v, 0);
            }
            bin.count += 1;
        }
        let mut suffix = bins;
        for i in (1..BINS - 1).rev() {
            let next = suffix[i + 1];
            suffix[i].include(next.lo, next.hi, next.count);
        }
        let mut left = Bounds::EMPTY;
        for (i, b) in bins[..BINS - 1].iter().enumerate() {
            left.include(b.lo, b.hi, b.count);
            let right = suffix[i + 1];
            if left.count == 0 || right.count == 0 {
                continue;
            }
            let candidate = left.cost() + right.cost();
            if candidate < cost {
                best = Some((axis, min, scale, i));
                cost = candidate;
            }
        }
    }
    let (axis, min, scale, cut) = best?;
    let mut mid = 0;
    for i in 0..tris.len() {
        if bucket(tris[i].center(axis), min, scale) <= cut {
            tris.swap(i, mid);
            mid += 1;
        }
    }
    (mid > 0 && mid < tris.len()).then_some(mid)
}

pub(super) fn split(tris: &mut [Triangle], low: [f32; 3], high: [f32; 3], sah: bool) -> usize {
    if sah && let Some(mid) = spatial_split(tris) {
        return mid;
    }
    let span: [f32; 3] = std::array::from_fn(|i| high[i] - low[i]);
    let axis = (0..3).max_by(|&a, &b| span[a].total_cmp(&span[b])).unwrap();
    let mid = tris.len() / 2;
    tris.select_nth_unstable_by(mid, |a, b| a.center(axis).total_cmp(&b.center(axis)));
    mid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle(x: f32) -> Triangle {
        Triangle {
            xyz: [[x, 0., 0.], [x + 1., 0., 0.], [x, 0., 1.]],
            uv: [[0.; 2]; 3],
            slot: 437.,
            tint: [0.; 3],
        }
    }

    #[test]
    fn isolate_outlier_without_cutting_dense_group() {
        let mut mesh = [triangle(0.); 32];
        mesh[2] = triangle(70.);
        let mid = split(&mut mesh, [0.; 3], [71., 0., 1.], true);
        assert_eq!(mid, 31);
        assert!(mesh[..mid].iter().all(|t| t.center(0) < 1.));
        assert!(mesh[mid].center(0) > 70.);
    }

    #[test]
    fn median_for_coincident_centers_or_exhausted_depth() {
        let mut mesh = [triangle(-5.); 17];
        assert_eq!(split(&mut mesh, [-5.; 3], [5.; 3], true), 8);
        mesh[4] = triangle(4.);
        assert_eq!(split(&mut mesh, [-5.; 3], [5.; 3], false), 8);
    }
}
