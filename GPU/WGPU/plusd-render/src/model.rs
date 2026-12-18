use alloc::vec::Vec;
use wgpu::util::DeviceExt;

use crate::{ModelData, ModelInstance, ModelPart, material};

pub(crate) type Instance = [[f32; 4]; 5];
pub(crate) const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub(crate) fn instance(transform: [[f32; 4]; 4], tint: [f32; 4]) -> Instance {
    let [x, y, z, translation] = transform;
    [x, y, z, translation, tint]
}

#[derive(Clone)]
pub(crate) struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    pub(crate) count: u32,
    vertex_count: usize,
}

impl Mesh {
    pub(crate) fn new(
        device: &wgpu::Device,
        vertices: &[[f32; 6]],
        indices: &[u32],
        dynamic: bool,
    ) -> Result<Self, &'static str> {
        let extra = if dynamic {
            wgpu::BufferUsages::COPY_DST
        } else {
            wgpu::BufferUsages::empty()
        };
        Self::with_vertex_usage(device, vertices, indices, extra)
    }

    pub(crate) fn terrain(
        device: &wgpu::Device,
        vertices: &[[f32; 6]],
        indices: &[u32],
    ) -> Result<Self, &'static str> {
        Self::with_vertex_usage(device, vertices, indices, wgpu::BufferUsages::COPY_SRC)
    }

    fn with_vertex_usage(
        device: &wgpu::Device,
        vertices: &[[f32; 6]],
        indices: &[u32],
        extra: wgpu::BufferUsages,
    ) -> Result<Self, &'static str> {
        let count = u32::try_from(indices.len()).map_err(|_| "too many indices")?;
        if count == 0
            || !count.is_multiple_of(3)
            || indices
                .iter()
                .any(|&index| index as usize >= vertices.len())
            || vertices.iter().flatten().any(|value| !value.is_finite())
        {
            return Err("invalid mesh data");
        }
        let vertex_bytes = bytemuck::cast_slice(vertices);
        let index_bytes = bytemuck::cast_slice(indices);
        let vertex_count = vertices.len();
        let limit = device.limits().max_buffer_size;
        if vertex_bytes.len() as u64 > limit || index_bytes.len() as u64 > limit {
            return Err("mesh exceeds the device buffer size limit");
        }
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene vertices"),
            contents: vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX | extra,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene indices"),
            contents: index_bytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        Ok(Self {
            vertices,
            indices,
            count,
            vertex_count,
        })
    }

    pub(crate) fn reuse_terrain_vertices(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[[f32; 6]],
        copies: &[crate::VertexCopy],
    ) -> Result<(Self, usize), &'static str> {
        if vertices.len() != self.vertex_count
            || !self.vertices.usage().contains(wgpu::BufferUsages::COPY_SRC)
        {
            return Err("incompatible reusable terrain mesh");
        }
        let mut previous_end = 0;
        for copy in copies {
            let valid = |start| {
                (0..vertices.len()).contains(&start) && copy.count <= vertices.len() - start
            };
            if copy.count == 0
                || copy.destination < previous_end
                || !valid(copy.source)
                || !valid(copy.destination)
            {
                return Err("invalid terrain vertex copy range");
            }
            previous_end = copy.destination + copy.count;
        }
        if vertices.iter().flatten().any(|value| !value.is_finite()) {
            return Err("invalid terrain vertices");
        }
        let stride = core::mem::size_of::<[f32; 6]>();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Streamed terrain vertices"),
            size: self.vertices.size(),
            usage: wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Copy resident terrain pages"),
        });
        let mut end = 0;
        let mut uploaded = 0;
        for copy in copies {
            if end < copy.destination {
                let data = bytemuck::cast_slice(&vertices[end..copy.destination]);
                queue.write_buffer(&buffer, (end * stride) as u64, data);
                uploaded += data.len();
            }
            encoder.copy_buffer_to_buffer(
                &self.vertices,
                (copy.source * stride) as u64,
                &buffer,
                (copy.destination * stride) as u64,
                (copy.count * stride) as u64,
            );
            end = copy.destination + copy.count;
        }
        if end < vertices.len() {
            let data = bytemuck::cast_slice(&vertices[end..]);
            queue.write_buffer(&buffer, (end * stride) as u64, data);
            uploaded += data.len();
        }
        queue.submit([encoder.finish()]);
        Ok((
            Self {
                vertices: buffer,
                indices: self.indices.clone(),
                count: self.count,
                vertex_count: self.vertex_count,
            },
            uploaded,
        ))
    }

    pub(crate) fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }
}

pub(crate) struct Model {
    pub(crate) visible: bool,
    pub(crate) casts_shadow: bool,
    mesh: Mesh,
    parts: Vec<ModelPart>,
    instances: Vec<Instance>,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    placements: u32,
    batched: bool,
    vertices_reactive: bool,
    uvs: wgpu::Buffer,
    materials: Vec<wgpu::BindGroup>,
    shadow_batch: Option<(wgpu::Buffer, u32)>,
    shadow_instances: Vec<Instance>,
}

impl Model {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        material_layout: &wgpu::BindGroupLayout,
        data: ModelData<'_>,
    ) -> Result<Self, &'static str> {
        let ModelData {
            vertices,
            uvs,
            indices,
            parts,
            textures,
        } = data;
        if parts.is_empty()
            || parts.len() > 256
            || parts.iter().any(|part| {
                part.indices.is_empty()
                    || part.indices.end as usize > indices.len()
                    || !part.indices.len().is_multiple_of(3)
                    || !part.color.iter().all(|value| value.is_finite())
                    || part.alpha_mask.is_some_and(|(factor, cutoff)| {
                        !(0.0..=1.0).contains(&factor) || !cutoff.is_finite() || cutoff < 0.0
                    })
                    || part
                        .texture
                        .into_iter()
                        .chain(part.maps.into_iter().flatten())
                        .any(|slot| slot >= textures.len())
                    || ![part.surface[0], part.surface[1], part.surface[3]]
                        .into_iter()
                        .chain(part.emissive)
                        .all(|value| (0.0..=1.0).contains(&value))
                    || !part.surface[2].is_finite()
            })
        {
            return Err("invalid model parts");
        }
        if uvs.len() != vertices.len() || uvs.iter().flatten().any(|value| !value.is_finite()) {
            return Err("invalid model UVs");
        }
        let mesh = Mesh::new(device, vertices, indices, true)?;
        let uvs = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Model UVs"),
            contents: bytemuck::cast_slice(uvs),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let white = material::upload_texture(device, queue, &material::WHITE, false, false)?;
        let mut cache: Vec<[Option<material::GpuTexture>; 2]> =
            (0..textures.len()).map(|_| [None, None]).collect();
        let mut materials = Vec::with_capacity(parts.len());
        for part in &parts {
            let [normal, mr, ao, emission] = part.maps;
            let slots = [part.texture, normal, mr, ao, emission];
            let spaces = [true, false, false, false, true];
            for (slot, srgb) in slots.into_iter().zip(spaces) {
                if let Some(slot) = slot {
                    let cached = &mut cache[slot][usize::from(srgb)];
                    if cached.is_none() {
                        *cached = Some(material::upload_texture(
                            device,
                            queue,
                            &textures[slot],
                            srgb,
                            true,
                        )?);
                    }
                }
            }
            let maps = core::array::from_fn(|i| {
                slots[i]
                    .and_then(|slot| cache[slot][usize::from(spaces[i])].as_ref())
                    .unwrap_or(&white)
            });
            let [r, g, b] = part.emissive;
            let pbr = normal.is_some() || mr.is_some() || ao.is_some();
            materials.push(material::bind(
                device,
                material_layout,
                maps,
                [part.surface, [r, g, b, if pbr { 1.0 } else { 0.0 }]],
            ));
        }
        let instances: Vec<_> = parts
            .iter()
            .map(|part| material_instance(IDENTITY, part))
            .collect();
        let instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Model node transforms"),
            contents: bytemuck::cast_slice(&instances),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let instance_capacity = instances.len();
        Ok(Self {
            visible: true,
            casts_shadow: true,
            mesh,
            parts,
            instances,
            instance_buffer,
            instance_capacity,
            placements: 1,
            batched: false,
            vertices_reactive: false,
            uvs,
            materials,
            shadow_batch: None,
            shadow_instances: Vec::new(),
        })
    }

    pub(crate) fn pose(
        &mut self,
        queue: &wgpu::Queue,
        matrices: &[[[f32; 4]; 4]],
        origin: [f32; 3],
    ) -> Result<(), &'static str> {
        if self.batched {
            return Err("a model batch cannot accept an animated pose");
        }
        for (part, instance_data) in self.parts.iter().zip(&mut self.instances) {
            let mut matrix = *matrices
                .get(part.node)
                .ok_or("model pose is missing a node")?;
            for (offset, position) in origin.into_iter().zip(&mut matrix[3]) {
                *position += offset;
            }
            if !matrix.iter().flatten().all(|value| value.is_finite()) {
                return Err("model pose is not finite");
            }
            *instance_data = material_instance(matrix, part);
            instance_data[3][3] = 1.0;
        }
        queue.write_buffer(
            &self.instance_buffer,
            0,
            bytemuck::cast_slice(&self.instances),
        );
        Ok(())
    }

    pub(crate) fn batch(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        placements: &[ModelInstance],
    ) -> Result<(), &'static str> {
        let count = u32::try_from(placements.len()).map_err(|_| "too many model placements")?;
        let size = self
            .parts
            .len()
            .checked_mul(placements.len())
            .ok_or("too many instances")?;
        let max_size = device.limits().max_buffer_size / core::mem::size_of::<Instance>() as u64;
        if size as u64 > max_size
            || u32::try_from(size).is_err()
            || self
                .parts
                .iter()
                .any(|part| part.node != self.parts[0].node)
            || placements.iter().any(|p| {
                !(-1.0..=1.0).contains(&p.fade)
                    || !(0.0..=1.0).contains(&p.wind)
                    || p.transform.iter().flatten().any(|v| !v.is_finite())
            })
        {
            return Err("invalid rigid model batch");
        }
        if size > self.instance_capacity {
            let capacity = size.next_power_of_two().min(max_size as usize);
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Rigid model instances"),
                size: (capacity * core::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = capacity;
        }
        let old_placements = self.placements as usize;
        let was_batched = self.batched;
        let mut changed = Vec::with_capacity(size);
        for part_index in 0..self.parts.len() {
            for (index, placement) in placements.iter().enumerate() {
                let old_index = part_index * old_placements + index;
                changed.push(
                    !was_batched
                        || old_placements != placements.len()
                        || self
                            .instances
                            .get(old_index)
                            .is_none_or(|previous| !same_transform(previous, placement.transform)),
                );
            }
        }
        self.instances.clear();
        for (part_index, part) in self.parts.iter().enumerate() {
            self.instances
                .extend(placements.iter().enumerate().map(|(index, p)| {
                    let instance_index = part_index * placements.len() + index;
                    let mut data = material_instance(p.transform, part);
                    data[1][3] = p.fade;
                    data[2][3] = p.wind;
                    data[3][3] =
                        if self.vertices_reactive || p.wind > 0.0 || changed[instance_index] {
                            1.0
                        } else {
                            0.0
                        };
                    data
                }));
        }
        self.placements = count;
        self.batched = true;
        if size > 0 {
            queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.instances),
            );
        }
        Ok(())
    }

    pub(crate) fn write_vertices(
        &mut self,
        queue: &wgpu::Queue,
        vertices: &[[f32; 6]],
    ) -> Result<(), &'static str> {
        if vertices.len() != self.mesh.vertex_count
            || vertices.iter().flatten().any(|value| !value.is_finite())
        {
            return Err("invalid model vertex update");
        }
        queue.write_buffer(&self.mesh.vertices, 0, bytemuck::cast_slice(vertices));
        self.vertices_reactive = true;
        for instance in &mut self.instances {
            instance[3][3] = 1.0;
        }
        if !self.instances.is_empty() {
            queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.instances),
            );
        }
        Ok(())
    }

    pub(crate) fn set_shadow_batch(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        placements: &[[[f32; 4]; 4]],
        wind: f32,
    ) -> Result<(), &'static str> {
        let count = u32::try_from(placements.len()).map_err(|_| "too many shadow placements")?;
        let size = count
            .checked_mul(self.parts.len() as u32)
            .ok_or("too many shadow instances")?;
        let stride = core::mem::size_of::<Instance>() as u64;
        if u64::from(size) * stride > device.limits().max_buffer_size
            || !(0.0..=1.0).contains(&wind)
            || self
                .parts
                .iter()
                .any(|part| part.node != self.parts[0].node)
            || placements
                .iter()
                .flatten()
                .flatten()
                .any(|value| !value.is_finite())
        {
            return Err("invalid shadow instances");
        }
        if self
            .shadow_batch
            .as_ref()
            .is_none_or(|(buffer, _)| buffer.size() < u64::from(size) * stride)
        {
            let capacity = u64::from(size.max(1)).next_power_of_two() * stride;
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Shadow caster instances"),
                size: capacity.min(device.limits().max_buffer_size),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.shadow_batch = Some((buffer, count));
        }
        if let Some((buffer, active)) = &mut self.shadow_batch {
            *active = count;
            if count > 0 {
                self.shadow_instances.clear();
                for part in &self.parts {
                    self.shadow_instances
                        .extend(placements.iter().map(|&matrix| {
                            let mut instance = material_instance(matrix, part);
                            instance[2][3] = wind;
                            instance
                        }));
                }
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.shadow_instances));
            }
        }
        Ok(())
    }

    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: [&wgpu::RenderPipeline; 2],
    ) {
        self.draw_instances(pass, pipelines, &self.instance_buffer, self.placements);
    }

    pub(crate) fn draw_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: [&wgpu::RenderPipeline; 2],
    ) {
        if !self.visible || !self.casts_shadow {
            return;
        }
        let (buffer, count) = self.shadow_batch.as_ref().map_or(
            (&self.instance_buffer, self.placements),
            |(buffer, count)| (buffer, *count),
        );
        self.draw_instances(pass, pipelines, buffer, count);
    }

    fn draw_instances(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: [&wgpu::RenderPipeline; 2],
        buffer: &wgpu::Buffer,
        count: u32,
    ) {
        if count == 0 {
            return;
        }
        self.mesh.bind(pass);
        pass.set_vertex_buffer(1, buffer.slice(..));
        pass.set_vertex_buffer(2, self.uvs.slice(..));
        for (index, part) in self.parts.iter().enumerate() {
            pass.set_pipeline(pipelines[usize::from(part.double_sided)]);
            pass.set_bind_group(1, &self.materials[index], &[]);
            let start = index as u32 * count;
            pass.draw_indexed(part.indices.clone(), 0, start..start + count);
        }
    }
}

fn material_instance(matrix: [[f32; 4]; 4], part: &ModelPart) -> Instance {
    let [r, g, b] = part.color;
    let (alpha, cutoff) = part.alpha_mask.unwrap_or((1.0, -1.0));
    let mut data = instance(matrix, [r, g, b, alpha]);
    data[0][3] = cutoff;
    data[3][3] = 0.0;
    data
}

fn same_transform(instance: &Instance, transform: [[f32; 4]; 4]) -> bool {
    (0..3).all(|row| (0..3).all(|column| instance[row][column] == transform[row][column]))
        && (0..3).all(|column| instance[3][column] == transform[3][column])
}
