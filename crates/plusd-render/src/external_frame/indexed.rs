use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};

use super::{
    DEPTH_FORMAT, ExternalDraw, ExternalUpdate, PipelineState, RetainedDraw, make_pipeline,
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
    DropMesh(u32),
    DropTexture(u32),
}

pub(crate) struct IndexedResources {
    meshes: BTreeMap<u32, GpuMesh>,
    textures: BTreeMap<u32, wgpu::BindGroup>,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipeline: wgpu::RenderPipeline,
    pipelines: BTreeMap<PipelineState, wgpu::RenderPipeline>,
    depth_target: Option<([u32; 2], wgpu::TextureView)>,
    format: wgpu::TextureFormat,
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
            label: Some("HOST PORT per-frame offset"),
            size: size_of::<[[f32; 2]; MAX_DRAWS]>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            meshes: BTreeMap::new(),
            textures: BTreeMap::new(),
            layout,
            pipeline_layout,
            pipeline,
            pipelines: BTreeMap::new(),
            depth_target: None,
            format,
            offset,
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
        let mut offsets = [[0.0f32; 2]; MAX_DRAWS];
        let (draws, use_depth) = match draw {
            ExternalDraw::Indexed(mesh) => {
                let mesh_gpu = GpuMesh::upload(device, mesh.vertices, mesh.indices)?;
                let texture = self.upload_texture(device, queue, &mesh.texture)?;
                (
                    alloc::vec![BoundDraw {
                        mesh: mesh_gpu,
                        pipeline: self.pipeline.clone(),
                        texture
                    }],
                    false,
                )
            }
            ExternalDraw::Retained {
                changes,
                depth,
                draws,
            } => {
                if draws.len() > MAX_DRAWS {
                    return Err("too many HOST PORT draws");
                }
                if draws.iter().any(|draw| draw.pipeline.color_mask > 15) {
                    return Err("invalid HOST PORT color mask");
                }
                self.apply(device, queue, changes, draws)?;
                let bound: Vec<_> = draws
                    .iter()
                    .zip(&mut offsets)
                    .map(|(draw, offset)| {
                        *offset = draw.offset;
                        let mesh = self
                            .meshes
                            .get(&draw.mesh)
                            .ok_or("unknown HOST PORT mesh")?;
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
                            mesh: mesh.clone(),
                            pipeline,
                            texture: texture.clone(),
                        })
                    })
                    .collect::<Result<_, &'static str>>()?;
                (bound, *depth)
            }
            _ => return Err("HOST PORT indexed draw expected"),
        };
        if draws.is_empty() {
            return Ok(None);
        }
        queue.write_buffer(
            &self.offset,
            0,
            bytemuck::cast_slice(&offsets[..draws.len()]),
        );
        let depth = if use_depth {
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
        draws: &[RetainedDraw],
    ) -> Result<(), &'static str> {
        if draws
            .iter()
            .any(|draw| !draw.offset.iter().all(|value| (-2.0..=2.0).contains(value)))
        {
            return Err("invalid HOST PORT offset");
        }
        if changes.is_empty() {
            return Ok(());
        }
        let mut meshes: BTreeSet<_> = self.meshes.keys().copied().collect();
        let mut textures: BTreeSet<_> = self.textures.keys().copied().collect();
        for change in changes {
            match change {
                ExternalUpdate::UploadMesh { id, .. } => reserve_id(&mut meshes, *id)?,
                ExternalUpdate::UploadTexture { id, .. } => reserve_id(&mut textures, *id)?,
                ExternalUpdate::DropMesh(id) if meshes.remove(id) => (),
                ExternalUpdate::DropTexture(id) if textures.remove(id) => (),
                _ => return Err("cannot drop an unknown HOST PORT resource"),
            }
        }
        if draws
            .iter()
            .any(|draw| !(meshes.contains(&draw.mesh) && textures.contains(&draw.texture)))
        {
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
                GpuUpdate::DropMesh(id) => {
                    self.meshes.remove(&id);
                }
                GpuUpdate::DropTexture(id) => {
                    self.textures.remove(&id);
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
        Ok(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HOST PORT texture"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&color.sampler),
                },
            ],
        }))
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

struct BoundDraw {
    mesh: GpuMesh,
    pipeline: wgpu::RenderPipeline,
    texture: wgpu::BindGroup,
}

pub(super) struct IndexedPass {
    draws: Vec<BoundDraw>,
    offset: wgpu::Buffer,
    pub(super) depth: Option<wgpu::TextureView>,
}

impl IndexedPass {
    pub(super) fn encode(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(1, self.offset.slice(..));
        for (index, draw) in self.draws.iter().enumerate() {
            pass.set_pipeline(&draw.pipeline);
            pass.set_vertex_buffer(0, draw.mesh.vertices.slice(..));
            pass.set_index_buffer(draw.mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.set_bind_group(0, &draw.texture, &[]);
            let instance = index as u32;
            pass.draw_indexed(0..draw.mesh.count, 0, instance..instance + 1);
        }
    }
}
