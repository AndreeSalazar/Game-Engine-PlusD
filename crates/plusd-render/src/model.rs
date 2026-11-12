use alloc::vec::Vec;
use wgpu::util::DeviceExt;

use crate::{ModelData, ModelPart, material};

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
            usage: if dynamic {
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
            } else {
                wgpu::BufferUsages::VERTEX
            },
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

    pub(crate) fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }
}

pub(crate) struct Model {
    pub(crate) visible: bool,
    mesh: Mesh,
    parts: Vec<ModelPart>,
    instances: Vec<Instance>,
    instance_buffer: wgpu::Buffer,
    uvs: wgpu::Buffer,
    textures: Vec<wgpu::BindGroup>,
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
                        .is_some_and(|texture| texture >= textures.len())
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
        let textures = textures
            .iter()
            .map(|texture| material::upload(device, queue, material_layout, texture))
            .collect::<Result<Vec<_>, _>>()?;
        let instances: Vec<_> = parts
            .iter()
            .map(|part| material_instance(IDENTITY, part))
            .collect();
        let instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Model node transforms"),
            contents: bytemuck::cast_slice(&instances),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        Ok(Self {
            visible: true,
            mesh,
            parts,
            instances,
            instance_buffer,
            uvs,
            textures,
        })
    }

    pub(crate) fn pose(
        &mut self,
        queue: &wgpu::Queue,
        matrices: &[[[f32; 4]; 4]],
        origin: [f32; 3],
    ) -> Result<(), &'static str> {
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
        }
        queue.write_buffer(
            &self.instance_buffer,
            0,
            bytemuck::cast_slice(&self.instances),
        );
        Ok(())
    }

    pub(crate) fn write_vertices(
        &self,
        queue: &wgpu::Queue,
        vertices: &[[f32; 6]],
    ) -> Result<(), &'static str> {
        if vertices.len() != self.mesh.vertex_count
            || vertices.iter().flatten().any(|value| !value.is_finite())
        {
            return Err("invalid model vertex update");
        }
        queue.write_buffer(&self.mesh.vertices, 0, bytemuck::cast_slice(vertices));
        Ok(())
    }

    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        fallback: &wgpu::BindGroup,
        pipelines: [&wgpu::RenderPipeline; 2],
    ) {
        self.mesh.bind(pass);
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_vertex_buffer(2, self.uvs.slice(..));
        for (index, part) in self.parts.iter().enumerate() {
            pass.set_pipeline(pipelines[usize::from(part.double_sided)]);
            let material = part
                .texture
                .map_or(fallback, |texture| &self.textures[texture]);
            pass.set_bind_group(1, material, &[]);
            let index = index as u32;
            pass.draw_indexed(part.indices.clone(), 0, index..index + 1);
        }
    }
}

fn material_instance(matrix: [[f32; 4]; 4], part: &ModelPart) -> Instance {
    let [r, g, b] = part.color;
    let (alpha, cutoff) = part.alpha_mask.unwrap_or((1.0, -1.0));
    let mut data = instance(matrix, [r, g, b, alpha]);
    data[0][3] = cutoff;
    data
}
