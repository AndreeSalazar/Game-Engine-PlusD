//! Policy for hidden geometry uploads; payload estimate only, not heap allocation.
use std::collections::BTreeMap;
pub struct GpuStage {
    bytes: usize,
    slots: usize,
    max_asset: usize,
    used: usize,
    peak: usize,
    entries: BTreeMap<usize, usize>,
}
impl GpuStage {
    pub fn new(bytes: usize, slots: usize, max_asset: usize) -> Self {
        Self {
            bytes,
            slots,
            max_asset,
            used: 0,
            peak: 0,
            entries: BTreeMap::new(),
        }
    }
    pub fn contains(&self, id: usize) -> bool {
        self.entries.contains_key(&id)
    }
    pub fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.entries.keys().copied()
    }
    pub fn can_reserve(&self, id: usize, n: usize) -> bool {
        n > 0
            && n <= self.max_asset
            && !self.contains(id)
            && self.entries.len() < self.slots
            && self.used.checked_add(n).is_some_and(|v| v <= self.bytes)
    }
    pub fn reserve(&mut self, id: usize, n: usize) -> bool {
        if !self.can_reserve(id, n) {
            return false;
        }
        self.entries.insert(id, n);
        self.used += n;
        self.peak = self.peak.max(self.used);
        true
    }
    pub fn release(&mut self, id: usize) -> Option<usize> {
        let n = self.entries.remove(&id)?;
        self.used -= n;
        Some(n)
    }
    /// Default policy remains two hidden meshes / 16 MiB. A cohort of at
    /// least five predicted crossings may use the explicit larger ceiling.
    pub fn cohort_fits(
        &self,
        id: usize,
        n: usize,
        urgent_count: usize,
        burst_enabled: bool,
    ) -> bool {
        if !self.can_reserve(id, n) {
            return false;
        }
        if burst_enabled && urgent_count >= 5 {
            return true;
        }
        self.entries.len() < 2
            && self
                .used
                .checked_add(n)
                .is_some_and(|v| v <= 16 * 1024 * 1024)
    }
    pub fn peak(&self) -> usize {
        self.peak
    }
}
/// Vulkan packed vertex payload (17 floats) and 32-bit indices.
pub fn packed_geometry_bytes(vertices: usize, indices: usize) -> Option<usize> {
    vertices
        .checked_mul(68)?
        .checked_add(indices.checked_mul(4)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_single_release() {
        let mut b = GpuStage::new(16, 2, 8);
        assert!(b.reserve(1, 8));
        assert!(!b.reserve(1, 8));
        assert!(b.reserve(2, 8));
        assert!(!b.reserve(3, 1));
        assert_eq!(b.release(1), Some(8));
        assert_eq!(b.release(1), None);
        assert!(!b.reserve(3, 9));
        assert!(b.reserve(3, 7));
        assert_eq!(b.peak(), 16);
    }
    #[test]
    fn checked_payload() {
        assert_eq!(packed_geometry_bytes(3, 3), Some(216));
        assert_eq!(packed_geometry_bytes(usize::MAX, 3), None);
    }
}

/// Leave conservative room for alignment/control allocations beyond packed data.
/// Optional cap only shrinks the measured allowance (e.g. pressure QA).
pub fn guarded_payload(headroom: Option<u64>, cap: usize) -> usize {
    let real = headroom.unwrap_or(0).saturating_sub(1024 * 1024) / 2;
    usize::try_from(real).unwrap_or(usize::MAX).min(cap)
}
#[test]
fn no_budget_no_speculative_upload() {
    assert_eq!(guarded_payload(None, usize::MAX), 0);
    assert_eq!(guarded_payload(Some(1024 * 1024), usize::MAX), 0);
    assert_eq!(
        guarded_payload(Some(9 * 1024 * 1024), 8 * 1024 * 1024),
        4 * 1024 * 1024
    );
    assert_eq!(guarded_payload(Some(9 * 1024 * 1024), 0), 0);
}

#[test]
fn cohort_only_expands_for_explicit_deadline_pressure() {
    let mut b = GpuStage::new(64 * 1024 * 1024, 24, 8 * 1024 * 1024);
    let n = 3 * 1024 * 1024;
    assert!(b.reserve(0, n));
    assert!(b.reserve(1, n));
    assert!(!b.cohort_fits(2, n, 4, true));
    assert!(!b.cohort_fits(2, n, 19, false));
    assert!(b.cohort_fits(2, n, 19, true));
    for id in 2..21 {
        assert!(b.cohort_fits(id, n, 24, true));
        assert!(b.reserve(id, n));
    }
    assert!(!b.cohort_fits(21, n, 24, true));
    assert_eq!(b.peak(), 63 * 1024 * 1024);
}

/// Densest group within one tenth of the forecast corridor (about 200 ms
/// for Coast's two-second prediction). Strictly prefer a real deadline
/// cohort over merely having many different sectors in the corridor.
pub fn max_deadline_cohort(ranks: impl IntoIterator<Item = super::Rank>) -> usize {
    let mut deadlines = ranks
        .into_iter()
        .filter_map(|r| r.deadline_fraction())
        .collect::<Vec<_>>();
    deadlines.sort_by(f32::total_cmp);
    let mut left = 0;
    let mut max = 0;
    for right in 0..deadlines.len() {
        while deadlines[right] - deadlines[left] > 0.1 {
            left += 1;
        }
        max = max.max(right - left + 1);
    }
    max
}
#[test]
fn identifies_simultaneous_not_spaced_deadlines() {
    let route = super::Corridor {
        current: [0., 0.],
        forecast: [20., 0.],
    };
    let same = (0..19).filter_map(|id| super::rank(id, [70., 0., 71., 1.], route, 64., 128.));
    assert_eq!(max_deadline_cohort(same), 19);
    let spaced = (0..6).filter_map(|id| {
        let x = 65. + 3. * id as f32;
        super::rank(id, [x, 0., x + 1., 1.], route, 64., 128.)
    });
    assert_eq!(max_deadline_cohort(spaced), 1);
}
