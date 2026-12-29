//! Immutable, frame-local CPU caster ranges. No GPU calls or mutable caches.
use super::{Mesh, Pipeline};
use crate::scene::VisibilitySelection;
use std::{cell::Cell, collections::BTreeMap};

type Camera = [[f32; 4]; 4];
const MAX_MESHES: usize = 2048;
const MAX_RANGES: usize = 65_536;
fn key(camera: &Camera) -> [[u32; 4]; 4] {
    camera.map(|row| row.map(f32::to_bits))
}
struct Entry {
    count: u32,
    window: Option<(u32, u32)>,
    selected: Option<VisibilitySelection>,
}
pub(crate) struct PreparedRanges {
    camera: [[u32; 4]; 4],
    entries: BTreeMap<u64, Entry>,
    verify: bool,
    checked: Cell<u64>,
}
impl PreparedRanges {
    pub(super) fn get(&self, camera: &Camera, mesh: &Mesh) -> Option<&Option<VisibilitySelection>> {
        if self.camera != key(camera) {
            return None;
        }
        let e = self.entries.get(&mesh.shadow_id)?;
        if e.count != mesh.count || e.window != mesh.index_window {
            return None;
        }
        if self.verify {
            let oracle = mesh.visible_ranges(camera, 0);
            assert!(
                same(&e.selected, &oracle),
                "CPU_SHADOW_PREP QA range mismatch"
            );
            self.checked.set(self.checked.get() + 1);
        }
        Some(&e.selected)
    }
}
fn same(a: &Option<VisibilitySelection>, b: &Option<VisibilitySelection>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.ranges[..] == b.ranges[..]
                && a.tested == b.tested
                && a.available == b.available
                && a.hierarchical == b.hierarchical
                && a.reused == b.reused
        }
        _ => false,
    }
}
impl Drop for PreparedRanges {
    fn drop(&mut self) {
        if self.verify && self.checked.get() != 0 {
            eprintln!(
                "PlusD CPU_SHADOW_PREP QA checked={} entries={}",
                self.checked.get(),
                self.entries.len()
            );
        }
    }
}
impl Pipeline {
    pub(crate) fn prepare_shadow_ranges(
        &self,
        root: &Mesh,
        layers: &BTreeMap<usize, Mesh>,
        camera: &Camera,
    ) -> Option<PreparedRanges> {
        if !self.cull_ranges || self.vector_lantern != 0 || self.visibility_trace.is_some() {
            return None;
        }
        if layers.len() >= MAX_MESHES || camera.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let mut entries = BTreeMap::new();
        let mut count = 0usize;
        // vector=0: visible_ranges only reads immutable bounds; no RefCell vector plan.
        for mesh in std::iter::once(root).chain(layers.values().filter(|m| m.visible)) {
            let selected = mesh.visible_ranges(camera, 0);
            count = count.saturating_add(selected.as_ref().map_or(0, |s| s.ranges.len()));
            if count > MAX_RANGES {
                return None;
            }
            if entries
                .insert(
                    mesh.shadow_id,
                    Entry {
                        count: mesh.count,
                        window: mesh.index_window,
                        selected,
                    },
                )
                .is_some()
            {
                return None;
            }
        }
        Some(PreparedRanges {
            camera: key(camera),
            entries,
            verify: std::env::var_os("PLUSD_CPU_SHADOW_PREP_QA").is_some(),
            checked: Cell::new(0),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_key_preserves_exact_bits() {
        let mut a = [[0.0; 4]; 4];
        let k = key(&a);
        a[0][0] = -0.0;
        assert_ne!(key(&a), k);
        a[0][0] = 1.0;
        assert_ne!(key(&a), k);
    }
}
