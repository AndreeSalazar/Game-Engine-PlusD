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
