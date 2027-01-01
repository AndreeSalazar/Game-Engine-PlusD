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
/// Time admission for OPTIONAL GPU staging. The caller supplies consecutive
/// presented-frame intervals, not simulated dt nor a bottleneck diagnosis.
pub struct OptionalCadence {
    deadline_us: u32,
    last_us: Option<u32>,
    upload_us: u32,
    safe: u8,
    open: bool,
}
impl OptionalCadence {
    pub fn new(hz: u16) -> Option<Self> {
        (30..=240).contains(&hz).then(|| Self {
            deadline_us: 1_000_000u32.div_ceil(u32::from(hz)),
            last_us: None,
            upload_us: 1500,
            safe: 0,
            open: false,
        })
    }
    pub fn observe(&mut self, interval_us: Option<u32>) {
        self.last_us = interval_us.filter(|&v| v > 0);
        let Some(t) = self.last_us else {
            self.safe = 0;
            self.open = false;
            return;
        };
        let scaled = u64::from(t) * 100;
        let deadline = u64::from(self.deadline_us);
        if scaled >= deadline * 90 {
            self.open = false;
            self.safe = 0;
        } else if scaled <= deadline * 75 {
            self.safe = self.safe.saturating_add(1).min(4);
            self.open |= self.safe == 4;
        } else {
            self.safe = 0;
        }
    }
    pub fn allows(&self) -> bool {
        self.open
            && self.last_us.is_some_and(|t| {
                (u64::from(t) + u64::from(self.upload_us)) * 100 <= u64::from(self.deadline_us) * 90
            })
    }
    pub fn record_upload(&mut self, elapsed_us: Option<u32>) {
        // Retain observed worst cost for this session; no optimistic retry
        // after an invalid measurement. Mandatory activation is unaffected.
        self.upload_us = self.upload_us.max(elapsed_us.unwrap_or(u32::MAX));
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
    fn cadence_needs_margin_and_closes_on_missing_or_late_frame() {
        assert!(OptionalCadence::new(0).is_none());
        let mut g = OptionalCadence::new(60).unwrap();
        for _ in 0..3 {
            g.observe(Some(10000));
            assert!(!g.allows());
        }
        g.observe(Some(10000));
        assert!(g.allows());
        g.observe(Some(15100));
        assert!(!g.allows());
        for _ in 0..4 {
            g.observe(Some(10000));
        }
        assert!(g.allows());
        g.observe(None);
        assert!(!g.allows());
        for _ in 0..4 {
            g.observe(Some(12000));
        }
        assert!(g.allows());
        g.record_upload(Some(4000));
        assert!(!g.allows());
        for _ in 0..4 {
            g.observe(Some(10000));
        }
        assert!(g.allows());
        g.record_upload(None);
        assert!(!g.allows());
    }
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
