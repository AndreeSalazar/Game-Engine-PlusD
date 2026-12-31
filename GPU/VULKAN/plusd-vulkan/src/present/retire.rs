//! With one submission in flight, previous buffers are safe to drop after
//! draw_frame's next successful fence wait. Keep the CPU building other
//! dynamic layers until then. Never defer descriptor or pipeline teardown.
use super::{Mesh, Present, Sync, Terrain};
use crate::Error;
use ash::vk::Handle;

const MAX_MESHES: usize = 16;
const MAX_BYTES: usize = 24 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Retired {
    meshes: Vec<Mesh>,
    bytes: usize,
}

fn payload(vertices: usize, indices: u32) -> usize {
    vertices
        .saturating_mul(size_of::<[f32; 17]>())
        .saturating_add((indices as usize).saturating_mul(size_of::<u32>()))
}

fn can_defer(count: usize, bytes: usize, add: usize, linked: bool) -> bool {
    !linked && count < MAX_MESHES && bytes.saturating_add(add) <= MAX_BYTES
}

fn mesh_key(m: &Mesh) -> (u64, u64, u64, usize) {
    (
        m.shadow_id,
        m.vertices.raw.as_raw(),
        m.indices.raw.as_raw(),
        payload(m.vertex_count, m.count),
    )
}
impl Retired {
    fn clear(&mut self, sync: &Sync, reason: &str) {
        if sync.tracing() {
            for mesh in &self.meshes {
                sync.trace_retire("release", mesh_key(mesh), reason);
            }
        }

        self.meshes.clear();
        self.bytes = 0;
    }
}

impl Terrain {
    pub(super) fn replace_layer(
        &mut self,
        sync: &Sync,
        id: usize,
        next: Option<Mesh>,
    ) -> Result<(), Error> {
        let linked = self.world_light.as_ref().is_some_and(|l| l.id == id)
            || self.eyes.as_ref().is_some_and(|(layer, _)| *layer == id);
        let bytes = self
            .layers
            .get(&id)
            .map_or(0, |m| payload(m.vertex_count, m.count));
        let defer = can_defer(self.retired.meshes.len(), self.retired.bytes, bytes, linked);
        if !defer {
            // A failed wait leaves the current layer and its attachments intact.
            sync.wait()?;
            self.retired.clear(sync, "forced_wait");
            self.forget_light(id);
            if self.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
                self.eyes = None;
            }
        }
        let old = match next {
            Some(mesh) => self.layers.insert(id, mesh),
            None => self.layers.remove(&id),
        };
        self.refresh_optical_layer(id);
        if let Some(mesh) = old {
            if defer {
                if sync.tracing() {
                    sync.trace_retire("defer", mesh_key(&mesh), "replace_layer");
                }
                self.retired.meshes.push(mesh);
                self.retired.bytes += bytes;
            } else if sync.tracing() {
                sync.trace_retire(
                    "immediate",
                    mesh_key(&mesh),
                    if linked { "linked" } else { "limit" },
                );
            }
        }
        Ok(())
    }
}

impl<W> Present<W> {
    pub fn world_layer_mesh_token(&self, id: usize) -> Option<u64> {
        self.terrain.as_ref()?.layers.get(&id).map(|m| m.shadow_id)
    }
    /// Observe actual ownership; no extra fence wait. Deferred meshes remain until successful wait.
    pub fn world_mesh_released(&self, token: u64) -> bool {
        self.terrain.as_ref().is_some_and(|t| {
            !t.layers.values().any(|m| m.shadow_id == token)
                && !t.retired.meshes.iter().any(|m| m.shadow_id == token)
        })
    }

    pub(super) fn collect_retired(&mut self, reason: &str) {
        if let Some(t) = &mut self.terrain {
            t.retired.clear(&self.sync, reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_and_limits_force_wait() {
        assert!(!can_defer(0, 0, 0, true));
        assert!(!can_defer(MAX_MESHES, 0, 1, false));
        assert!(can_defer(MAX_MESHES - 1, MAX_BYTES - 1, 1, false));
        assert!(!can_defer(0, MAX_BYTES, 1, false));
        assert_eq!(payload(3, 3), 216);
        assert!(!can_defer(0, 1, payload(usize::MAX, u32::MAX), false));
    }
}
