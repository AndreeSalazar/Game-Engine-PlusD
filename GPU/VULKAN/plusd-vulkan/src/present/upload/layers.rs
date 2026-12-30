//! World layer residency, visibility and selection.
use super::{Error, Mesh, Present};
use ash::vk;

impl<W> Present<W> {
    /// Read driver budget for speculative input geometry. None means no
    /// certified margin; the CPU-only path remains available.
    pub fn loading_geometry_headroom(&self) -> Option<u64> {
        if !self._context.device().memory_budget() {
            return None;
        }
        super::super::budget::geometry_headroom(&self.instance, self.physical)
    }
    pub fn load_world_layer(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        self.load_world_layer_with_uv(id, vertices, indices, None)
    }

    /// Reuse the packed vertex UV channels for a material payload when available.
    pub fn load_world_layer_with_uv(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
        material_uv: Option<&[[f32; 3]]>,
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("capa sin terreno"))?;
        let fresh_residency = !terrain.layers.contains_key(&id);
        let mesh = Mesh::new_with_uv_residency(
            &self.device,
            terrain.memory,
            vertices,
            material_uv,
            indices,
            (0, 0),
            (fresh_residency, Some(id)),
        )?;
        terrain.replace_layer(&self.sync, id, Some(mesh))
    }

    /// Toggle a resident direct layer in the scene and shadow passes, without a GPU wait.
    pub fn set_world_layer_visible(&mut self, id: usize, visible: bool) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("capa sin terreno"))?;
        if terrain.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
            return Err(Error::Unsupported("visibility on an indirect layer"));
        }
        let layer = terrain
            .layers
            .get_mut(&id)
            .ok_or(Error::Unsupported("unknown layer"))?;
        layer.visible = visible;
        terrain.refresh_optical_layer(id);
        Ok(())
    }

    /// Select a triangle-aligned submesh already resident in the layer.
    /// This only changes parameters for future command recording, not GPU memory.
    pub fn set_world_layer_index_window(
        &mut self,
        id: usize,
        first: u32,
        count: u32,
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("layer without terrain"))?;
        if terrain.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
            return Err(Error::Unsupported("index window on an indirect layer"));
        }
        let layer = terrain
            .layers
            .get_mut(&id)
            .ok_or(Error::Unsupported("unknown layer"))?;
        if count == 0
            || !first.is_multiple_of(3)
            || !count.is_multiple_of(3)
            || first.checked_add(count).is_none_or(|end| end > layer.count)
        {
            return Err(Error::Unsupported("invalid index window"));
        }
        layer.index_window = Some((first, count));
        terrain.refresh_optical_layer(id);
        Ok(())
    }

    /// Select an opaque box layer for GPU visibility. Unsupported queues
    /// retain the full draw rather than affecting physics or shadow casters.
    pub fn enable_eye_rule(&mut self, id: usize, bounds: &[[[f32; 4]; 2]]) -> Result<(), Error> {
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("eyes without terrain"))?;
        let visibility = t
            .layers
            .get(&id)
            .ok_or(Error::Unsupported("eyes without layer"))?;
        if bounds.len() > crate::pipeline::FRACTURE_PIECES
            || visibility.index_window.is_some()
            || visibility.count as usize != bounds.len() * 36
            || visibility.vertex_count != bounds.len() * 24
        {
            return Err(Error::Unsupported("eyes requires six quad faces per box"));
        }
        // SAFETY: physical belongs to instance, queue index is the selected graphics family.
        let flags = unsafe {
            self.instance
                .get_physical_device_queue_family_properties(self.physical)
        }[self._context.graphics_queue() as usize]
            .queue_flags;
        if !flags.contains(vk::QueueFlags::COMPUTE) {
            return Ok(());
        }
        let next = super::super::eyes::Eyes::new(&self.device, t.memory, &t.previous_pose, bounds)?;
        self.sync.wait()?;
        let previous = t.eyes.as_ref().map(|(eye, _)| *eye);
        t.eyes = Some((id, next));
        if let Some(old) = previous.filter(|old| *old != id) {
            t.refresh_optical_layer(old);
        }
        t.refresh_optical_layer(id);
        Ok(())
    }

    /// Explicit diagnostic only: the normal draw path never waits or reads face counts.
    pub fn eye_stats(&self) -> Result<Option<super::super::EyeStats>, Error> {
        let Some((_, eyes)) = self.terrain.as_ref().and_then(|t| t.eyes.as_ref()) else {
            return Ok(None);
        };
        self.sync.wait()?;
        eyes.stats_after_fence().map(Some)
    }

    /// Diagnostic only, after final frame; never used to select graphics work.
    pub fn report_vector_gpu(&self) -> Result<(), Error> {
        let Some(t) = &self.terrain else {
            return Ok(());
        };
        self.sync.wait()?;
        if let Some(graph) = &t.optical_graph {
            if graph.selected() != t.optical_scan() {
                return Err(Error::Unsupported("LV-GRAPH source oracle mismatch"));
            }
            graph.report();
        }
        for mesh in std::iter::once(&t.mesh).chain(t.layers.values()) {
            if let Some(gpu) = &mesh.vector_gpu
                && gpu.prepared()
            {
                let camera = gpu
                    .diagnostic_camera()
                    .ok_or(Error::Unsupported("LV-GPU no diagnostic camera"))?;
                let expected = mesh
                    .visible_ranges(&camera, 0)
                    .ok_or(Error::Unsupported("LV-GPU no CPU oracle"))?;
                let minimum = gpu
                    .optical_blockers()
                    .map(|b| mesh.optical_minimum(&camera, &b));
                let (groups, visible, indices, calls) =
                    gpu.diagnostic_idle(&expected.ranges, minimum.as_deref())?;
                eprintln!(
                    "PlusD LV-GPU final: mesh={} groups={groups} visible={visible} gpu_indices={indices}/{} indirect_calls={calls} cpu_ranges={}",
                    mesh.shadow_id,
                    mesh.count,
                    if minimum.is_some() {
                        "certified_subset"
                    } else {
                        "exact"
                    }
                );
            }
        }
        Ok(())
    }

    /// Number of uploaded indices in a resident world layer, without a GPU wait.
    pub fn world_layer_indices(&self, id: usize) -> Option<usize> {
        self.terrain
            .as_ref()?
            .layers
            .get(&id)
            .map(|mesh| mesh.count as usize)
    }

    pub fn release_world_layer(&mut self, id: usize) -> Result<(), Error> {
        if let Some(t) = &mut self.terrain {
            t.replace_layer(&self.sync, id, None)?;
        }
        Ok(())
    }
}
