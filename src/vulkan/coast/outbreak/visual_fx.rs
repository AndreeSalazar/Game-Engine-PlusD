//! Independent visual layer: a moving socket must not rebuild the entire crowd.
use super::{CROWD, Game, Present, Window, resonance::Pulse};
use std::error::Error;

const SLOT: usize = CROWD + 2; // front owns CROWD+1; sector slots remain below CROWD.

#[derive(Default)]
pub(super) struct VisualFxLayer {
    pub(super) dirty: bool,
    visible: bool,
    vertices: Vec<[f32; 10]>,
    indices: Vec<u32>,
    rest: Vec<[f32; 3]>,
}
impl VisualFxLayer {
    pub(super) fn upload(
        &mut self,
        pulse: &Pulse,
        game: &Game,
        present: &mut Present<Window>,
    ) -> Result<(), Box<dyn Error>> {
        if !self.dirty && !game.dirty {
            return Ok(());
        }
        self.vertices.clear();
        self.indices.clear();
        self.rest.clear();
        pulse.draw(game, &mut self.vertices, &mut self.indices, &mut self.rest);
        if self.indices.is_empty() {
            if self.visible {
                present.release_world_layer(SLOT)?;
                self.visible = false;
            }
        } else {
            if pulse.organic_enabled() {
                self.rest.resize(self.vertices.len(), [-1., -1., 0.]);
                present.load_world_layer_with_uv(
                    SLOT,
                    &self.vertices,
                    &self.indices,
                    Some(&self.rest),
                )?;
            } else {
                present.load_world_layer(SLOT, &self.vertices, &self.indices)?;
            }
            self.visible = true;
        }
        self.dirty = false;
        Ok(())
    }
}
