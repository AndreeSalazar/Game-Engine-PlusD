//! Resident animated geometry windows.
use super::Present;
use crate::Error;
impl<W> Present<W> {
    /// Select an authored animated sample without re-uploading mesh data. Dynamic
    /// casters do not invalidate the static split; exact reuse tracks the window.
    pub fn set_world_layer_animated_window(
        &mut self,
        id: usize,
        first: u32,
        count: u32,
    ) -> Result<(), Error> {
        self.set_world_layer_index_window(id, first, count)?;
        if let Some(layer) = self.terrain.as_mut().and_then(|t| t.layers.get_mut(&id)) {
            layer.shadow_static = false;
        }
        Ok(())
    }
}
