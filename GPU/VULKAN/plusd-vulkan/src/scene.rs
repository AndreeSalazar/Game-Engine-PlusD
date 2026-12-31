use ash::vk;
use plusd_cpu_kernels::pack as cpu_pack;
mod rvs_identity;
mod shadow_batches;
mod vector_plan;
pub(crate) use shadow_batches::vector_mode;
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_SHADOW_MESH_ID: AtomicU64 = AtomicU64::new(1);

use crate::{
    Error,
    memory::{Buffer, MemoryInfo},
};

#[derive(Clone)]
pub(crate) enum VisibilityRanges {
    Direct(Vec<(u32, u32)>),
    Resident(std::sync::Arc<[(u32, u32)]>),
}

impl std::ops::Deref for VisibilityRanges {
    type Target = [(u32, u32)];
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Direct(v) => v,
            Self::Resident(v) => v,
        }
    }
}

#[derive(Clone)]
pub(crate) struct VisibilitySelection {
    pub ranges: VisibilityRanges,
    pub tested: usize,
    pub available: usize,
    pub hierarchical: bool,
    pub reused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LvcRole {
    Outgoing(u8),
    Incoming(u8),
}
pub(crate) struct Mesh {
    pub(crate) lvc_role: Option<LvcRole>,
    pub(crate) vertices: Buffer,
    pub(crate) indices: Buffer,
    pub(crate) count: u32,
    pub(crate) index_window: Option<(u32, u32)>,
    pub(crate) visible: bool,
    pub(crate) vertex_count: usize,
    shadow_batches: Vec<shadow_batches::Batch>,
    vector_nodes: Vec<shadow_batches::VectorNode>,
    vector_plan: Option<Box<std::cell::RefCell<vector_plan::Plan>>>,
    pub(crate) vector_gpu: Option<Box<crate::vector_gpu_probe::Resident>>,
    optical_source: Vec<crate::vector_occlusion::SolidBox>,
    pub(crate) shadow_id: u64,
    pub(crate) shadow_reusable: bool,
    pub(crate) shadow_static: bool,
    pub(crate) atlas_only: bool,
    pub(crate) authored_only: bool,
}

// PLUSD_ATLAS_ONLY accepts only solid voxel paint, emission and PBR.
// A single cutout, unknown material or strand keeps the whole draw generic.
fn opaque_voxels(vertices: &[[f32; 10]], ribbons: usize) -> bool {
    ribbons == 0
        && !vertices.is_empty()
        && vertices
            .iter()
            .all(|vertex| matches!(vertex[6], 9.0 | 436.0 | 437.0))
}

#[test]
fn voxel_depth_requires_a_wholly_opaque_mesh() {
    let mut mesh = [9., 436., 437.].map(|material| {
        let mut vertex = [0.; 10];
        vertex[6] = material;
        vertex
    });
    assert!(opaque_voxels(&mesh, 0));
    assert!(!opaque_voxels(&mesh, 1));
    assert!(!opaque_voxels(&[], 0));
    for other in [1., 2., 3., 6., 17., 431., 438., 437.5, f32::NAN] {
        mesh[1][6] = other;
        assert!(!opaque_voxels(&mesh, 0));
    }
}

impl Mesh {
    pub(crate) fn optical_source(&self) -> &[crate::vector_occlusion::SolidBox] {
        if self.visible && self.index_window.is_none() && self.shadow_static {
            &self.optical_source
        } else {
            &[]
        }
    }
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
        Self::new_with_uv_residency(
            device,
            memory,
            vertices,
            material_uv,
            indices,
            ribbons,
            (true, None),
        )
    }

    pub(crate) fn new_with_uv_residency(
        device: &ash::Device,
        memory: MemoryInfo,
        vertices: &[[f32; 10]],
        material_uv: Option<&[[f32; 3]]>,
        indices: &[u32],
        ribbons: (usize, usize),
        residency: (bool, Option<usize>),
    ) -> Result<Self, Error> {
        let (fresh_residency, layer) = residency;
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
        let mut packed = cpu_pack::pack(vertices, material_uv)
            .map_err(|_| Error::Unsupported("CPU pack UV length"))?;
        if crate::rvs_live::enabled()
            && ribbons.1 == 0
            && vertices.iter().any(|v| v[6] == 438.)
            && let (Some(layer), Some(uv)) = (layer, material_uv)
            && let Some(ids) = rvs_identity::assign(layer, vertices, indices, uv)
        {
            let certified = ids.iter().filter(|&&id| id != 0).count();
            eprintln!(
                "RVS_ID layer={layer} certified_vertices={certified}/{}",
                vertices.len()
            );
            for (v, id) in packed.iter_mut().zip(ids) {
                v[10] = (id & 65535) as f32;
                v[11] = (id >> 16) as f32;
            }
        }
        if ribbons.1 != 0 {
            crate::ribbons::prepare(&mut packed, ribbons.0, ribbons.1);
        }
        // The immutable ranges serve both camera and light-space draws.
        let shadow_batches =
            shadow_batches::build(vertices, indices, shadow_batches::configured_size()?);
        let shadow_static = ribbons.1 == 0
            && vertices.iter().all(|v| {
                matches!(
                    v[6],
                    0.0 | 1.0 | 2.0 | 7.0 | 8.0 | 9.0 | 11.0 | 436.0 | 437.0 | 438.0 | 439.0
                )
            });
        let vector_nodes =
            shadow_batches::adaptive_hierarchy(&shadow_batches, shadow_static, fresh_residency);
        let shadow_id = NEXT_SHADOW_MESH_ID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .map_err(|_| Error::Unsupported("shadow mesh identity exhausted"))?;
        let vector_plan = if matches!(shadow_batches::vector_mode(), 4..=12) {
            vector_plan::Header::new(shadow_id, count, shadow_batches.len(), vector_nodes.len())
                .map(|header| Box::new(std::cell::RefCell::new(vector_plan::Plan::new(header))))
        } else {
            None
        };
        let vector_gpu = if matches!(shadow_batches::vector_mode(), 5..=12)
            && shadow_static
            && opaque_voxels(vertices, ribbons.1)
        {
            match (
                vector_plan::Header::new(
                    shadow_id,
                    count,
                    shadow_batches.len(),
                    vector_nodes.len(),
                ),
                shadow_batches::gpu_atlas(&shadow_batches, count),
            ) {
                (Some(header), Some(atlas)) => match crate::vector_gpu_probe::Resident::create(
                    device,
                    memory,
                    &header.words(),
                    &atlas,
                    if shadow_batches::vector_mode() == 10 {
                        crate::vector_occlusion::certified_blockers(vertices, indices)
                    } else {
                        Vec::new()
                    },
                ) {
                    Ok(gpu) => {
                        if std::env::var_os("PLUSD_VECTOR_STATS").is_some() {
                            eprintln!(
                                "PlusD LV-GPU: resident mesh {shadow_id} {} groups {count} indices",
                                atlas.len()
                            );
                        }
                        Some(Box::new(gpu))
                    }
                    Err(error) => {
                        eprintln!("PlusD LV-GPU: fallback {error}");
                        None
                    }
                },
                _ => None,
            }
        } else {
            None
        };
        // Cross-mesh v0.6.1: only whole, fresh, small static opaque sources.
        // Small sources never use GPU visibility and are rendered directly.
        let optical_source = if matches!(shadow_batches::vector_mode(), 11 | 12)
            && fresh_residency
            && shadow_static
            && opaque_voxels(vertices, ribbons.1)
            && vector_gpu.is_none()
            && count <= 144
            && count % 36 == 0
        {
            crate::vector_occlusion::certified_blockers(vertices, indices)
        } else {
            Vec::new()
        };
        Ok(Self {
            optical_source,
            atlas_only: opaque_voxels(vertices, ribbons.1),
            lvc_role: None,
            authored_only: !vertices.is_empty() && vertices.iter().all(|v| v[6] == 438.),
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
            vector_nodes,
            vector_plan,
            vector_gpu,
            shadow_id,
            // Unknown/time-dependent deformations must always draw. Actor poses
            // are checked separately with their exact positive authored clock.
            shadow_static,
            shadow_reusable: ribbons.1 == 0
                && vertices.iter().all(|v| {
                    matches!(
                        v[6],
                        0.0 | 1.0
                            | 2.0
                            | 3.0
                            | 4.0
                            | 5.0
                            | 6.0
                            | 7.0
                            | 8.0
                            | 9.0
                            | 11.0
                            | 436.0
                            | 437.0
                            | 438.0
                            | 439.0
                    )
                }),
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
