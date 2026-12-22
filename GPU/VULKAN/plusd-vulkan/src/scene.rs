use ash::vk;
mod shadow_batches;

use crate::{
    Error,
    memory::{Buffer, MemoryInfo},
};

pub(crate) struct Mesh {
    pub(crate) vertices: Buffer,
    pub(crate) indices: Buffer,
    pub(crate) count: u32,
    pub(crate) index_window: Option<(u32, u32)>,
    pub(crate) visible: bool,
    pub(crate) vertex_count: usize,
    shadow_batches: Vec<shadow_batches::Batch>,
}

impl Mesh {
    pub(crate) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        vertices: &[[f32; 10]],
        indices: &[u32],
        ribbons: (usize, usize),
    ) -> Result<Self, Error> {
        Self::new_with_uv(device, memory, vertices, None, indices, ribbons)
    }

    pub(crate) fn new_with_uv(
        device: &ash::Device,
        memory: MemoryInfo,
        vertices: &[[f32; 10]],
        material_uv: Option<&[[f32; 3]]>,
        indices: &[u32],
        ribbons: (usize, usize),
    ) -> Result<Self, Error> {
        let count = u32::try_from(indices.len())
            .map_err(|_| Error::Unsupported("el tamaño de la malla"))?;
        if count == 0
            || !count.is_multiple_of(3)
            || indices.iter().any(|&i| i as usize >= vertices.len())
            || vertices.iter().flatten().any(|v| !v.is_finite())
            || material_uv.is_some_and(|uv| {
                uv.len() != vertices.len() || uv.iter().flatten().any(|v| !v.is_finite())
            })
        {
            return Err(Error::Unsupported("una malla Vulkan vacía o inválida"));
        }
        let mut packed: Vec<[f32; 17]> = vertices
            .iter()
            .enumerate()
            .map(|(index, vertex)| {
                let mut result = [0.0; 17];
                result[..10].copy_from_slice(vertex);
                let uv = material_uv.map_or([-1.0, -1.0, 0.0], |uv| uv[index]);
                result[14..17].copy_from_slice(&uv);
                result
            })
            .collect();
        if ribbons.1 != 0 {
            crate::ribbons::prepare(&mut packed, ribbons.0, ribbons.1);
        }
        // The immutable ranges serve both camera and light-space draws.
        let shadow_batches =
            shadow_batches::build(vertices, indices, shadow_batches::configured_size()?);
        Ok(Self {
            vertices: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(&packed),
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?,
            indices: Buffer::upload(
                device,
                memory,
                bytemuck::cast_slice(indices),
                vk::BufferUsageFlags::INDEX_BUFFER,
            )?,
            count,
            index_window: None,
            visible: true,
            vertex_count: vertices.len(),
            shadow_batches,
        })
    }
}

/// Vista de cámara en coordenadas locales con proyección perspectiva.
#[derive(Clone, Copy)]
pub struct TerrainView {
    pub basis: [[f32; 3]; 4],
    pub focal: f32,
    pub near: f32,
    pub far: f32,
}

impl TerrainView {
    pub(crate) fn pack(self, extent: vk::Extent2D) -> Result<[[f32; 4]; 4], Error> {
        let [eye, right, up, forward] = self.basis;
        if !self.basis.iter().flatten().all(|v| v.is_finite())
            || ![self.focal, self.near, self.far]
                .iter()
                .all(|v| v.is_finite())
            || self.focal <= 0.0
            || self.near <= 0.0
            || self.far <= self.near
        {
            return Err(Error::Unsupported("una cámara Vulkan inválida"));
        }
        let extend = |[x, y, z]: [f32; 3], w| [x, y, z, w];
        Ok([
            extend(eye, extent.width as f32 / extent.height as f32),
            extend(right, self.focal),
            extend(up, self.near),
            extend(forward, self.far),
        ])
    }
}
