//! Post-process perceptual contracts. GPU owns actual samples and images.
//! AO weights match the experimental shader; Bloom halo levels describe a
//! CPU reference for the optional Vulkan pyramid, not a renderer themselves.
pub const AO_TAPS: usize = 12;
pub const AO_MEDIUM: [f32; 2] = [2.5, 5.0];
pub const AO_HIGH: [f32; 2] = [6.0, 12.0];

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// A band at <=1 pixel has exactly zero fade. Critical surfaces otherwise
/// retain twelve taps. Invalid input uses the full reference.
pub fn ao_weights(projected_px: f32, critical: bool) -> [f32; AO_TAPS] {
    if !projected_px.is_finite() || projected_px < 0.0 {
        return [1.0; AO_TAPS];
    }
    if projected_px <= 1.0 {
        return [0.0; AO_TAPS];
    }
    if critical || projected_px >= AO_HIGH[1] {
        return [1.0; AO_TAPS];
    }
    let medium = smooth(AO_MEDIUM[0], AO_MEDIUM[1], projected_px);
    let high = smooth(AO_HIGH[0], AO_HIGH[1], projected_px);
    core::array::from_fn(|i| {
        let coarse = if i % 4 == 0 {
            4.0 - 2.0 * medium
        } else if i % 2 == 0 {
            2.0 * medium
        } else {
            0.0
        };
        coarse * (1.0 - high) + high
    })
}
/// The source extraction stays full resolution even for a distant emitter.
/// Only the halo after extraction may select weighted pyramid levels.
/// Invalid or protected input requests the reference.
pub fn bloom_halo_weights(radius_px: f32, protected: bool) -> [f32; 3] {
    if protected || !radius_px.is_finite() || radius_px < 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let half = smooth(8.0, 12.0, radius_px);
    let quarter = smooth(24.0, 48.0, radius_px);
    [1.0 - half, half * (1.0 - quarter), half * quarter]
}
/// The wide ring has eight reference slots and four nested coarse slots.
/// The combined sampling weight always sums to eight.
pub fn bloom_wide_weights(blend: f32) -> ([f32; 8], [f32; 8]) {
    let b = if blend.is_finite() {
        blend.clamp(0., 1.)
    } else {
        0.
    };
    (
        [1. - b; 8],
        core::array::from_fn(|i| if i % 2 == 0 { 2. * b } else { 0. }),
    )
}
/// A zero numerator still contributes its original denominator weight.
pub fn bloom_zero_numerator(luminance: f32, practical_only: bool, special: bool) -> bool {
    !special
        && luminance.is_finite()
        && luminance >= 0.0
        && luminance <= if practical_only { 0.75 } else { 0.85 }
}

/// Weighted source numerator and denominator; aggregate both before dividing.
/// Count is the full-resolution footprint, including zero-contribution texels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BloomAccum {
    pub numerator: [f64; 3],
    pub denominator: f64,
    pub count: u32,
}
impl BloomAccum {
    pub fn source(rgb: [f64; 3], exposure: f64, valid: bool) -> Option<Self> {
        if !exposure.is_finite() || exposure < 0. || rgb.iter().any(|v| !v.is_finite()) {
            return None;
        }
        if !valid {
            return Some(Self {
                count: 1,
                ..Self::default()
            });
        }
        let light = rgb.map(|v| (v * exposure).max(0.));
        let y = 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2];
        if !y.is_finite() {
            return None;
        }
        let weight = 1. / (1. + y);
        let scale = (y - 0.85).max(0.) / y.max(0.001) * weight;
        Some(Self {
            numerator: light.map(|v| v * scale),
            denominator: weight,
            count: 1,
        })
    }
    pub fn merge(self, other: Self) -> Option<Self> {
        Some(Self {
            numerator: core::array::from_fn(|i| self.numerator[i] + other.numerator[i]),
            denominator: self.denominator + other.denominator,
            count: self.count.checked_add(other.count)?,
        })
    }
    pub fn average(self) -> Option<[f64; 4]> {
        if self.count == 0 {
            return None;
        }
        let n = f64::from(self.count);
        Some([
            self.numerator[0] / n,
            self.numerator[1] / n,
            self.numerator[2] / n,
            self.denominator / n,
        ])
    }
}
/// Exact area accounting for odd-sized 2x2 levels; no duplicate border pixels.
pub fn reduce_bloom(
    src: &[BloomAccum],
    width: usize,
    height: usize,
) -> Option<(Vec<BloomAccum>, usize, usize)> {
    if src.len() != width.checked_mul(height)? || width == 0 || height == 0 {
        return None;
    }
    let (dw, dh) = (width.div_ceil(2), height.div_ceil(2));
    let mut out = Vec::with_capacity(dw.checked_mul(dh)?);
    for y in 0..dh {
        for x in 0..dw {
            let mut tile = BloomAccum::default();
            for sy in y * 2..(y * 2 + 2).min(height) {
                for sx in x * 2..(x * 2 + 2).min(width) {
                    tile = tile.merge(src[sy * width + sx])?;
                }
            }
            out.push(tile);
        }
    }
    Some((out, dw, dh))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn count(w: [f32; AO_TAPS]) -> usize {
        w.iter().filter(|&&v| v > 0.0).count()
    }
    #[test]
    fn ao_nested_counts_and_protected_materials() {
        assert_eq!(count(ao_weights(1., false)), 0);
        assert_eq!(count(ao_weights(2., false)), 3);
        assert_eq!(count(ao_weights(5.5, false)), 6);
        assert_eq!(count(ao_weights(12., false)), 12);
        assert_eq!(ao_weights(2., true), [1.; AO_TAPS]);
        assert_eq!(ao_weights(f32::NAN, false), [1.; AO_TAPS]);
    }
    #[test]
    fn ao_weight_preserves_total_and_transitions_continuously() {
        for i in 101..=2000 {
            let x = i as f32 / 100.0;
            let a = ao_weights(x, false);
            assert!((a.iter().sum::<f32>() - 12.).abs() < 0.00001);
            let b = ao_weights(x + 0.001, false);
            assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01));
        }
    }
    #[test]
    fn bloom_wide_weight_is_conserved() {
        for i in 0..=100 {
            let (a, b) = bloom_wide_weights(i as f32 / 100.);
            assert!((a.iter().chain(&b).sum::<f32>() - 8.).abs() < 0.00001);
        }
        let (a, b) = bloom_wide_weights(1.);
        assert_eq!(a, [0.; 8]);
        assert_eq!(b, [2., 0., 2., 0., 2., 0., 2., 0.]);
    }
    #[test]
    fn bloom_pyramid_keeps_impulse_and_odd_edges() {
        let dark = BloomAccum::source([0.; 3], 1., true).unwrap();
        let bright = BloomAccum::source([8.; 3], 1., true).unwrap();
        let mut full = vec![dark; 15];
        full[14] = bright;
        let (half, w, h) = reduce_bloom(&full, 5, 3).unwrap();
        assert_eq!((w, h), (3, 2));
        let (quarter, w, h) = reduce_bloom(&half, w, h).unwrap();
        assert_eq!((w, h), (2, 1));
        let total = quarter[0].merge(quarter[1]).unwrap();
        assert_eq!(total.count, 15);
        assert_eq!(total.numerator, bright.numerator);
        assert!((total.denominator - (14.0 + bright.denominator)).abs() < 1e-12);
        assert!(quarter[1].average().unwrap()[0] > 0.);
        assert!(reduce_bloom(&full, 4, 3).is_none());
    }
    #[test]
    fn bloom_halo_blends_but_never_discards_a_bright_source() {
        for i in 0..=1000 {
            let w = bloom_halo_weights(i as f32 / 10., false);
            assert!((w.iter().sum::<f32>() - 1.).abs() < 0.00001);
            assert!(w.iter().all(|v| *v >= 0.));
        }
        assert_eq!(bloom_halo_weights(80., true), [1., 0., 0.]);
        assert_eq!(bloom_halo_weights(80., false), [0., 0., 1.]);
        assert!(bloom_zero_numerator(0.5, false, false));
        assert!(!bloom_zero_numerator(0.9, false, false));
        assert!(!bloom_zero_numerator(0.1, false, true));
        assert!(!bloom_zero_numerator(f32::NAN, false, false));
    }
}
