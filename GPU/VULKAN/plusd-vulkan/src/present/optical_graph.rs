//! Connect world-layer mutation authority to LV's ranked optical sources.
use super::Terrain;
use crate::vector_occlusion::{SolidBox, largest};

impl Terrain {
    pub(super) fn refresh_optical_ground(&mut self) {
        if let Some(graph) = &mut self.optical_graph {
            graph.update(None, self.mesh.optical_source());
        }
    }

    pub(super) fn refresh_optical_layer(&mut self, id: usize) {
        if let Some(graph) = &mut self.optical_graph {
            let source = if self.eyes.as_ref().is_some_and(|(eye, _)| *eye == id) {
                &[][..]
            } else {
                self.layers
                    .get(&id)
                    .map_or(&[][..], |mesh| mesh.optical_source())
            };
            graph.update(Some(id), source);
        }
    }

    /// Previous scan route remains diagnostic oracle and mode 11 baseline.
    pub(super) fn optical_scan(&self) -> Vec<SolidBox> {
        largest(
            std::iter::once(&self.mesh)
                .chain(
                    self.layers
                        .iter()
                        .filter(|(id, _)| !self.eyes.as_ref().is_some_and(|(eye, _)| eye == *id))
                        .map(|(_, mesh)| mesh),
                )
                .flat_map(|mesh| mesh.optical_source().iter().copied()),
        )
    }
}
