use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};

use super::compute::{self, ComputeWork, StorageTarget};
use super::{
    DEPTH_FORMAT, ExternalCompute, ExternalDraw, ExternalGeometry, ExternalUpdate, PipelineState,
    RetainedDraw, make_pipeline,
};
use crate::{TextureData, material};
use wgpu::util::DeviceExt;

const MAX_RESOURCES_PER_KIND: usize = 64;
const MAX_DRAWS: usize = 64;

#[derive(Clone)]
struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

enum GpuUpdate {
    Mesh(u32, GpuMesh),
    Texture(u32, wgpu::BindGroup),
    Storage(u32, wgpu::BindGroup, StorageTarget),
    DropMesh(u32),
    DropTexture(u32),
}

pub(crate) struct IndexedResources {
    meshes: BTreeMap<u32, GpuMesh>,
    textures: BTreeMap<u32, wgpu::BindGroup>,
    storage: BTreeMap<u32, StorageTarget>,
    compute_pipeline: Option<wgpu::ComputePipeline>,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipeline: wgpu::RenderPipeline,
    pipelines: BTreeMap<PipelineState, wgpu::RenderPipeline>,
    depth_target: Option<([u32; 2], wgpu::TextureView)>,
    format: wgpu::TextureFormat,
    screen: Option<wgpu::Buffer>,
    offset: wgpu::Buffer,
}

impl IndexedResources {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HOST PORT texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HOST PORT indexed layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = make_pipeline(device, format, Some(&pipeline_layout), None);
        let offset = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HOST PORT per-draw constants"),
            size: size_of::<[[f32; 6]; MAX_DRAWS]>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            meshes: BTreeMap::new(),
            textures: BTreeMap::new(),
            storage: BTreeMap::new(),
            compute_pipeline: None,
            layout,
            pipeline_layout,
            pipeline,
            pipelines: BTreeMap::new(),
            depth_target: None,
            format,
            offset,
            screen: None,
        }
    }

    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        draw: &ExternalDraw<'_>,
    ) -> Result<Option<IndexedPass>, &'static str> {
        if self.format != format {
            self.pipeline = make_pipeline(device, format, Some(&self.pipeline_layout), None);
            self.pipelines.clear();
            self.format = format;
        }
        let mut constants = [[0.0f32, 0.0, 1.0, 1.0, 1.0, 1.0]; MAX_DRAWS];
        let mut compute_work = None;
        let (draws, use_depth) = match draw {
            ExternalDraw::Indexed(mesh) => {
                let mesh_gpu = GpuMesh::upload(device, mesh.vertices, mesh.indices)?;
                let texture = self.upload_texture(device, queue, &mesh.texture)?;
                (
                    alloc::vec![BoundDraw {
                        geometry: BoundGeometry::Indexed(mesh_gpu),
                        pipeline: self.pipeline.clone(),
                        texture
                    }],
                    false,
                )
            }
            ExternalDraw::Retained {
                changes,
                compute,
                depth,
                draws,
            } => {
                if draws.len() > MAX_DRAWS {
                    return Err("too many HOST PORT draws");
                }
                if draws.iter().any(|draw| draw.pipeline.color_mask > 15) {
                    return Err("invalid HOST PORT color mask");
                }
                self.apply(device, queue, changes, *compute, draws)?;
                if let Some(fill) = compute {
                    let target = self
                        .storage
                        .get(&fill.texture)
                        .ok_or("HOST PORT compute target is not writable")?;
                    let pipeline = self
                        .compute_pipeline
                        .get_or_insert_with(|| compute::pipeline(device));
                    compute_work = Some(ComputeWork::prepare(device, pipeline, target, *fill));
                }
                let bound: Vec<_> = draws
                    .iter()
                    .zip(&mut constants)
                    .map(|(draw, constants)| {
                        let [x, y] = draw.offset;
                        let [r, g, b, a] = draw.tint;
                        *constants = [x, y, r, g, b, a];
                        let geometry = match draw.geometry {
                            ExternalGeometry::Indexed(id) => BoundGeometry::Indexed(
                                self.meshes
                                    .get(&id)
                                    .ok_or("unknown HOST PORT mesh")?
                                    .clone(),
                            ),
                            ExternalGeometry::Screen => BoundGeometry::Screen(
                                self.screen
                                    .get_or_insert_with(|| screen_triangle(device))
                                    .clone(),
                            ),
                        };
                        let texture = self
                            .textures
                            .get(&draw.texture)
                            .ok_or("unknown HOST PORT texture")?;
                        let pipeline = if *depth {
                            if self.pipelines.len() >= 64
                                && !self.pipelines.contains_key(&draw.pipeline)
                            {
                                self.pipelines.clear();
                            }
                            self.pipelines
                                .entry(draw.pipeline)
                                .or_insert_with(|| {
                                    make_pipeline(
                                        device,
                                        format,
                                        Some(&self.pipeline_layout),
                                        Some(draw.pipeline),
                                    )
                                })
                                .clone()
                        } else {
                            self.pipeline.clone()
                        };
                        Ok(BoundDraw {
                            geometry,
                            pipeline,
                            texture: texture.clone(),
                        })
                    })
                    .collect::<Result<_, &'static str>>()?;
                (bound, *depth)
            }
            _ => return Err("HOST PORT indexed draw expected"),
        };
        if draws.is_empty() && compute_work.is_none() {
            return Ok(None);
        }
        if !draws.is_empty() {
            queue.write_buffer(
                &self.offset,
                0,
                bytemuck::cast_slice(&constants[..draws.len()]),
            );
        }
        let depth = if use_depth && !draws.is_empty() {
            if self
                .depth_target
                .as_ref()
                .is_none_or(|(current, _)| *current != size)
            {
                self.depth_target = Some((size, create_depth_target(device, size)));
            }
            self.depth_target.as_ref().map(|(_, view)| view.clone())
        } else {
            None
        };
        Ok(Some(IndexedPass {
            compute: compute_work,
            draws,
            offset: self.offset.clone(),
            depth,
        }))
    }

    fn apply(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        changes: &[ExternalUpdate<'_>],
        compute: Option<ExternalCompute>,
        draws: &[RetainedDraw],
    ) -> Result<(), &'static str> {
        if draws
            .iter()
            .any(|draw| !draw.offset.iter().all(|value| (-2.0..=2.0).contains(value)))
        {
            return Err("invalid HOST PORT offset");
        }
        if draws
            .iter()
            .any(|draw| !draw.tint.iter().all(|value| (0.0..=1.0).contains(value)))
        {
            return Err("invalid HOST PORT tint");
        }
        if compute.is_some_and(|fill| {
            !fill
                .even
                .iter()
                .chain(&fill.odd)
                .all(|value| (0.0..=1.0).contains(value))
        }) {
            return Err("invalid HOST PORT compute colors");
        }
        if changes.is_empty() {
            return Ok(());
        }
        let mut meshes: BTreeSet<_> = self.meshes.keys().copied().collect();
        let mut textures: BTreeSet<_> = self.textures.keys().copied().collect();
        let mut writable: BTreeSet<_> = self.storage.keys().copied().collect();
        for change in changes {
            match change {
                ExternalUpdate::UploadMesh { id, .. } => reserve_id(&mut meshes, *id)?,
                ExternalUpdate::UploadTexture { id, .. } => reserve_id(&mut textures, *id)?,
                ExternalUpdate::DropMesh(id) if meshes.remove(id) => (),
                ExternalUpdate::CreateStorageTexture { id, .. } => {
                    reserve_id(&mut textures, *id)?;
                    writable.insert(*id);
                }
                ExternalUpdate::DropTexture(id) if textures.remove(id) => {
                    writable.remove(id);
                }
                _ => return Err("cannot drop an unknown HOST PORT resource"),
            }
        }
        if compute.is_some_and(|fill| !writable.contains(&fill.texture)) {
            return Err("HOST PORT compute target is not writable");
        }
        if draws.iter().any(|draw| {
            !textures.contains(&draw.texture)
                || match draw.geometry {
                    ExternalGeometry::Indexed(id) => !meshes.contains(&id),
                    ExternalGeometry::Screen => false,
                }
        }) {
            return Err("unknown HOST PORT mesh or texture");
        }
        let uploads: Vec<_> = changes
            .iter()
            .map(|change| {
                Ok(match change {
                    ExternalUpdate::UploadMesh {
                        id,
                        vertices,
                        indices,
                    } => GpuUpdate::Mesh(*id, GpuMesh::upload(device, vertices, indices)?),
                    ExternalUpdate::UploadTexture { id, texture } => {
                        GpuUpdate::Texture(*id, self.upload_texture(device, queue, texture)?)
                    }
                    ExternalUpdate::CreateStorageTexture { id, size } => {
                        let storage = StorageTarget::new(device, *size)?;
                        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
                        let sampled = self.sampled_texture(device, &storage.view, &sampler);
                        GpuUpdate::Storage(*id, sampled, storage)
                    }
                    ExternalUpdate::DropMesh(id) => GpuUpdate::DropMesh(*id),
                    ExternalUpdate::DropTexture(id) => GpuUpdate::DropTexture(*id),
                })
            })
            .collect::<Result<_, &'static str>>()?;
        for upload in uploads {
            match upload {
                GpuUpdate::Mesh(id, mesh) => {
                    self.meshes.insert(id, mesh);
                }
                GpuUpdate::Texture(id, texture) => {
                    self.textures.insert(id, texture);
                }
                GpuUpdate::Storage(id, sampled, storage) => {
                    self.textures.insert(id, sampled);
                    self.storage.insert(id, storage);
                }
                GpuUpdate::DropMesh(id) => {
                    self.meshes.remove(&id);
                }
                GpuUpdate::DropTexture(id) => {
                    self.textures.remove(&id);
                    self.storage.remove(&id);
                }
            }
        }
        Ok(())
    }

    fn upload_texture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &TextureData<'_>,
    ) -> Result<wgpu::BindGroup, &'static str> {
        let color = material::upload_texture(device, queue, data, true, false)?;
        Ok(self.sampled_texture(device, &color.view, &color.sampler))
    }

    fn sampled_texture(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HOST PORT texture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }
}

fn reserve_id(ids: &mut BTreeSet<u32>, id: u32) -> Result<(), &'static str> {
    if id == 0 || ids.len() >= MAX_RESOURCES_PER_KIND || !ids.insert(id) {
        return Err("invalid, duplicate or over-budget HOST PORT resource");
    }
    Ok(())
}

impl GpuMesh {
    fn upload(
        device: &wgpu::Device,
        vertices: &[[f32; 5]],
        indices: &[u16],
    ) -> Result<Self, &'static str> {
        if !(3..=u16::MAX as usize + 1).contains(&vertices.len())
            || !(3..=u16::MAX as usize).contains(&indices.len())
            || !indices.len().is_multiple_of(3)
            || indices
                .iter()
                .any(|&index| usize::from(index) >= vertices.len())
            || !vertices.iter().flatten().all(|value| value.is_finite())
        {
            return Err("invalid external mesh");
        }
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("HOST PORT vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("HOST PORT indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Ok(Self {
            vertices: vertex_buffer,
            indices: index_buffer,
            count: indices.len() as u32,
        })
    }
}

fn create_depth_target(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("HOST PORT depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn screen_triangle(device: &wgpu::Device) -> wgpu::Buffer {
    const VERTICES: [[f32; 5]; 3] = [
        [-1.0, -1.0, 0.5, 0.0, 1.0],
        [3.0, -1.0, 0.5, 2.0, 1.0],
        [-1.0, 3.0, 0.5, 0.0, -1.0],
    ];
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("HOST PORT screen triangle"),
        contents: bytemuck::cast_slice(&VERTICES),
        usage: wgpu::BufferUsages::VERTEX,
    })
}

enum BoundGeometry {
    Indexed(GpuMesh),
    Screen(wgpu::Buffer),
}

struct BoundDraw {
    geometry: BoundGeometry,
    pipeline: wgpu::RenderPipeline,
    texture: wgpu::BindGroup,
}

pub(super) struct IndexedPass {
    pub(super) compute: Option<ComputeWork>,
    draws: Vec<BoundDraw>,
    offset: wgpu::Buffer,
    pub(super) depth: Option<wgpu::TextureView>,
}

impl IndexedPass {
    pub(super) fn encode(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(1, self.offset.slice(..));
        for (index, draw) in self.draws.iter().enumerate() {
            pass.set_pipeline(&draw.pipeline);
            pass.set_bind_group(0, &draw.texture, &[]);
            let instance = index as u32;
            match &draw.geometry {
                BoundGeometry::Indexed(mesh) => {
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
                    pass.draw_indexed(0..mesh.count, 0, instance..instance + 1);
                }
                BoundGeometry::Screen(vertices) => {
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.draw(0..3, instance..instance + 1);
                }
            }
        }
    }
}
