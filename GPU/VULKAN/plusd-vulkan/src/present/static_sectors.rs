//! Bounded static-sector swaps for the native viewer. Keep pipelines and targets alive.
use super::{Mesh, Present};
use crate::Error;

impl<W> Present<W> {
    /// Replace the terrain mesh without remaking pipelines, shadow maps or the swapchain.
    pub fn replace_static_terrain(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("static sector without terrain"))?;
        let mesh = Mesh::new(&self.device, terrain.memory, vertices, indices, (0, 0))?;
        self.sync.wait()?;
        terrain.mesh = mesh;
        terrain.refresh_optical_ground();
        terrain.frame.previous.set(None);
        Ok(())
    }

    /// Park a terrain mesh without changing the currently visible sector.
    pub fn prepare_static_ground(
        &mut self,
        index: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("static sector without terrain"))?;
        let slot = terrain
            .static_ground
            .get_mut(index)
            .ok_or(Error::Unsupported("static ground index"))?;
        if slot.is_some() || terrain.active_static_ground == Some(index) {
            return Err(Error::Unsupported("static ground already prepared"));
        }
        *slot = Some(Mesh::new(
            &self.device,
            terrain.memory,
            vertices,
            indices,
            (0, 0),
        )?);
        Ok(())
    }

    /// Select one cached ground mesh; the previous sector remains resident.
    pub fn select_static_ground(&mut self, index: usize) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("static sector without terrain"))?;
        if terrain.active_static_ground == Some(index) {
            return Ok(());
        }
        if index >= terrain.static_ground.len() || terrain.static_ground[index].is_none() {
            return Err(Error::Unsupported("static ground not prepared"));
        }
        self.sync.wait()?;
        let next = terrain.static_ground[index].take().expect("checked slot");
        let previous = std::mem::replace(&mut terrain.mesh, next);
        terrain.refresh_optical_ground();
        if let Some(old) = terrain.active_static_ground.replace(index) {
            terrain.static_ground[old] = Some(previous);
        }
        terrain.frame.previous.set(None);
        Ok(())
    }

    /// Mark the initial terrain as one of the cached sectors without copying it.
    pub fn remember_initial_static_ground(&mut self, index: usize) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("static sector without terrain"))?;
        if index >= terrain.static_ground.len()
            || terrain.active_static_ground.is_some()
            || terrain.static_ground.iter().any(Option::is_some)
        {
            return Err(Error::Unsupported(
                "initial static ground has already been defined",
            ));
        }
        terrain.active_static_ground = Some(index);
        Ok(())
    }

    /// Prepare one of the two prop sets while leaving the active sector visible.
    pub fn prepare_static_props(
        &mut self,
        index: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
        material_uv: Option<&[[f32; 3]]>,
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("static props without terrain"))?;
        let slot = terrain
            .static_props
            .get_mut(index)
            .ok_or(Error::Unsupported("static sector index"))?;
        if slot.is_some() || terrain.active_static_props == Some(index) {
            return Err(Error::Unsupported("static sector props already prepared"));
        }
        *slot = Some(Mesh::new_with_uv(
            &self.device,
            terrain.memory,
            vertices,
            material_uv,
            indices,
            (0, 0),
        )?);
        Ok(())
    }

    /// Activate a prepared prop set; the previous set stays resident but is not drawn.
    pub fn select_static_props(&mut self, index: usize) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("static props without terrain"))?;
        if terrain.active_static_props == Some(index) {
            return Ok(());
        }
        if index >= terrain.static_props.len() || terrain.static_props[index].is_none() {
            return Err(Error::Unsupported("static props not prepared"));
        }
        const SLOT: usize = usize::MAX;
        self.sync.wait()?;
        if let Some(previous) = terrain.active_static_props {
            terrain.static_props[previous] = terrain.layers.remove(&SLOT);
        }
        let active = terrain.static_props[index].take().expect("checked slot");
        terrain.layers.insert(SLOT, active);
        terrain.refresh_optical_layer(SLOT);
        terrain.active_static_props = Some(index);
        terrain.frame.previous.set(None);
        Ok(())
    }
}
