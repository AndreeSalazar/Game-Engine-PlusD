//! Spatial output oracle: the four low-resolution guides are *not*
//! native-resolution geometry. A full native frame is a separate reference.
use crate::Color;
#[derive(Clone, Copy)]
pub struct Guide {
    pub depth: f32,
    pub normal: [f32; 3],
}
fn compatible(a: Guide, b: Guide) -> bool {
    if !a.depth.is_finite()
        || !b.depth.is_finite()
        || !a
            .normal
            .iter()
            .chain(b.normal.iter())
            .all(|v| v.is_finite())
    {
        return false;
    }
    if a.depth <= 0. || b.depth <= 0. {
        return a.depth <= 0. && b.depth <= 0.;
    }
    let norm = |g: Guide| g.normal.iter().map(|v| v * v).sum::<f32>();
    (0.98..=1.02).contains(&norm(a))
        && (0.98..=1.02).contains(&norm(b))
        && (a.depth - b.depth).abs() <= 0.025_f32.max(0.01 * a.depth.min(b.depth))
        && a.normal
            .iter()
            .zip(b.normal)
            .map(|(x, y)| x * y)
            .sum::<f32>()
            >= 0.97
}
/// Order top-left/top-right/bottom-left/bottom-right. Explicit nearest
/// anchor supplies the low-res fallback; it is not a reconstructed native pixel.
pub fn reconstruct(guides: [Guide; 4], colors: [Color; 4], f: [f32; 2]) -> Option<Color> {
    if f.iter().any(|x| !(0.0..=1.0).contains(x))
        || colors.iter().flatten().any(|v| !(0.0..=1.0).contains(v))
    {
        return None;
    }
    let nearest = usize::from(f[0] >= 0.5) + 2 * usize::from(f[1] >= 0.5);
    let [fx, fy] = f;
    let weights = [
        (1. - fx) * (1. - fy),
        fx * (1. - fy),
        (1. - fx) * fy,
        fx * fy,
    ];
    let mut sum = [0.; 3];
    let mut total = 0.;
    for i in 0..4 {
        let w = weights[i];
        if w == 0. || (i != nearest && !compatible(guides[nearest], guides[i])) {
            continue;
        }
        for (dst, c) in sum.iter_mut().zip(colors[i]) {
            *dst += w * c;
        }
        total += w;
    }
    Some(if total > 0. {
        sum.map(|v| v / total)
    } else {
        colors[nearest]
    })
}
/// Native paired-capture evidence. Quality bars are chosen per artistic
/// workload, not inferred from pixels saved or frames rendered.
#[derive(Clone, Copy)]
pub struct NativeReference {
    pub generation: u64,
    pub matched_workload: bool,
    pub fallback_pixel_exact: bool,
    pub motion_checked: bool,
    pub protected_regions_checked: bool,
    pub global_ssim: f32,
    pub protected_mae: f32,
}
pub fn reference_qualifies(
    e: NativeReference,
    generation: u64,
    min_ssim: f32,
    max_protected_mae: f32,
) -> bool {
    generation != 0
        && e.generation == generation
        && e.matched_workload
        && e.fallback_pixel_exact
        && e.motion_checked
        && e.protected_regions_checked
        && (0.0..=1.0).contains(&min_ssim)
        && (min_ssim..=1.0).contains(&e.global_ssim)
        && max_protected_mae.is_finite()
        && max_protected_mae >= 0.
        && (0.0..=max_protected_mae).contains(&e.protected_mae)
}
#[cfg(test)]
mod tests {
    use super::*;
    const G: Guide = Guide {
        depth: 8.,
        normal: [0., 0., 1.],
    };
    #[test]
    fn constant_and_native_anchor_are_exact() {
        assert_eq!(
            reconstruct([G; 4], [[0.5, 0.25, 0.75]; 4], [0.3, 0.7]),
            Some([0.5, 0.25, 0.75])
        );
        assert_eq!(
            reconstruct(
                [G; 4],
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.; 3]],
                [0., 0.]
            ),
            Some([1., 0., 0.])
        );
    }
    #[test]
    fn guide_rejects_cross_depth_normal_sky() {
        let mut g = [G; 4];
        g[1] = Guide { depth: 12., ..G };
        g[2] = Guide {
            normal: [1., 0., 0.],
            ..G
        };
        g[3] = Guide { depth: 0., ..G };
        assert_eq!(
            reconstruct(
                g,
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.; 3]],
                [0.4, 0.4]
            ),
            Some([1., 0., 0.])
        );
        assert_eq!(
            reconstruct(
                g,
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.; 3]],
                [0.8, 0.8]
            ),
            Some([0.; 3])
        );
    }
    #[test]
    fn reference_requires_current_motion_quality_and_fallback() {
        let e = NativeReference {
            generation: 2,
            matched_workload: true,
            fallback_pixel_exact: true,
            motion_checked: true,
            protected_regions_checked: true,
            global_ssim: 0.97,
            protected_mae: 0.6,
        };
        assert!(reference_qualifies(e, 2, 0.95, 1.));
        assert!(!reference_qualifies(e, 3, 0.95, 1.));
        assert!(!reference_qualifies(
            NativeReference {
                motion_checked: false,
                ..e
            },
            2,
            0.95,
            1.
        ));
        assert!(!reference_qualifies(
            NativeReference {
                fallback_pixel_exact: false,
                ..e
            },
            2,
            0.95,
            1.
        ));
        assert!(!reference_qualifies(
            NativeReference {
                protected_regions_checked: false,
                ..e
            },
            2,
            0.95,
            1.
        ));
        assert!(!reference_qualifies(e, 2, 0.98, 1.));
    }
}
