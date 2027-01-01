//! Post-process perceptual contracts. GPU owns actual samples and images.
//! AO weights match the experimental shader; Bloom halo levels describe a
//! future energy-preserving pyramid, not an implemented renderer.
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
    let half = smooth(8.0, 16.0, radius_px);
    let quarter = smooth(24.0, 48.0, radius_px);
    [1.0 - half, half * (1.0 - quarter), half * quarter]
}
/// A zero numerator still contributes its original denominator weight.
pub fn bloom_zero_numerator(luminance: f32, practical_only: bool, special: bool) -> bool {
    !special
        && luminance.is_finite()
        && luminance >= 0.0
        && luminance <= if practical_only { 0.75 } else { 0.85 }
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
