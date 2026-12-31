//! Cyclic interval alignment of explicitly named author landmarks.
use crate::AnimationMarker;
use alloc::vec::Vec;

/// A full ordered cycle, with at least two distinct named moments. The
/// landmarks can start anywhere in the cycle, but their cyclic order matters.
#[derive(Clone, Debug, PartialEq)]
pub struct CycleLandmarks {
    markers: Vec<AnimationMarker>,
}
fn positive(v: f32) -> f32 {
    if v < 0. {
        v + 1.
    } else if v >= 1. {
        v - 1.
    } else {
        v
    }
}
impl CycleLandmarks {
    pub fn new(mut markers: Vec<AnimationMarker>) -> Result<Self, &'static str> {
        if !(2..=16).contains(&markers.len())
            || markers.iter().any(|m| !(0. ..1.).contains(&m.phase))
        {
            return Err("invalid cycle landmarks");
        }
        markers.sort_unstable_by(|a, b| a.phase.total_cmp(&b.phase));
        for (i, m) in markers.iter().enumerate() {
            let next = markers[(i + 1) % markers.len()];
            if positive(next.phase - m.phase) < 0.0001 || markers[..i].iter().any(|p| p.id == m.id)
            {
                return Err("duplicate or indistinguishable cycle landmark");
            }
        }
        Ok(Self { markers })
    }
    pub fn markers(&self) -> &[AnimationMarker] {
        &self.markers
    }
    fn offset_to(&self, target: &Self) -> Option<usize> {
        let n = self.markers.len();
        if target.markers.len() != n {
            return None;
        }
        let offset = target
            .markers
            .iter()
            .position(|m| m.id == self.markers[0].id)?;
        (0..n)
            .all(|i| self.markers[i].id == target.markers[(offset + i) % n].id)
            .then_some(offset)
    }
    /// Only map correspondingly ordered landmarks, including wraparound.
    /// Different gait topology (e.g. overlap vs flight) intentionally abstains.
    pub fn map_to(&self, target: &Self, phase: f32) -> Option<f32> {
        if !(0. ..=1.).contains(&phase) {
            return None;
        }
        let offset = self.offset_to(target)?;
        let n = self.markers.len();
        let phase = positive(phase);
        if let Some(i) = self.markers.iter().position(|m| m.phase == phase) {
            return Some(target.markers[(i + offset) % n].phase);
        }
        let at = self.markers.partition_point(|m| m.phase <= phase);
        let i = (at + n - 1) % n;
        let j = (i + 1) % n;
        let a = self.markers[i].phase;
        let b = self.markers[j].phase;
        let c = target.markers[(i + offset) % n].phase;
        let d = target.markers[(j + offset) % n].phase;
        Some(positive(
            c + positive(phase - a) / positive(b - a) * positive(d - c),
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignmentMethod {
    Landmarks,
    PairedMarkers,
    Normalized,
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    fn track(p: [f32; 4], ids: [u32; 4]) -> CycleLandmarks {
        CycleLandmarks::new(
            p.into_iter()
                .zip(ids)
                .map(|(phase, id)| AnimationMarker { phase, id })
                .collect(),
        )
        .unwrap()
    }
    #[test]
    fn aligns_all_four_and_intervals_across_wrap() {
        let a = track([0.1, 0.3, 0.55, 0.8], [1, 2, 3, 4]);
        let b = track([0.02, 0.28, 0.49, 0.9], [4, 1, 2, 3]);
        for m in a.markers() {
            assert_eq!(
                a.map_to(&b, m.phase),
                Some(b.markers().iter().find(|x| x.id == m.id).unwrap().phase)
            );
        }
        assert!((a.map_to(&b, 0.2).unwrap() - 0.385).abs() < 1e-6);
        assert_eq!(a.map_to(&b, 0.), a.map_to(&b, 1.));
        for i in 0..1000 {
            let p = i as f32 / 1000.;
            let back = b.map_to(&a, a.map_to(&b, p).unwrap()).unwrap();
            let err = (back - p).abs();
            assert!(err.min(1. - err) < 2e-6);
        }
    }
    #[test]
    fn topology_mismatch_and_bad_data_abstain() {
        let a = track([0.1, 0.3, 0.55, 0.8], [1, 2, 3, 4]);
        let b = track([0.1, 0.3, 0.55, 0.8], [1, 3, 2, 4]);
        assert_eq!(a.map_to(&b, 0.2), None);
        assert_eq!(a.map_to(&a, f32::NAN), None);
        for bad in [
            vec![
                AnimationMarker { phase: 0.1, id: 1 },
                AnimationMarker { phase: 0.2, id: 1 },
            ],
            vec![
                AnimationMarker { phase: 0.1, id: 1 },
                AnimationMarker { phase: 0.1, id: 2 },
            ],
            vec![
                AnimationMarker { phase: 0., id: 1 },
                AnimationMarker {
                    phase: 0.99999,
                    id: 2,
                },
            ],
        ] {
            assert!(CycleLandmarks::new(bad).is_err());
        }
    }
}
