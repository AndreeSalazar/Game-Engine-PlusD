use alloc::{borrow::Cow, vec::Vec};
use core::ops::Range;
use wgpu::util::DeviceExt;

const MAX_PAGES: usize = 4096;
type PageWords = [u32; 16];
type View = [[f32; 4]; 5];

/// Bounds and index ranges for one page in the current terrain mesh.
pub struct TerrainChunk {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub indices: [Range<u32>; 3],
    pub errors: [f32; 2],
}

pub(crate) struct TerrainKernel {
    pipeline: wgpu::ComputePipeline,
    view: wgpu::Buffer,
    pages: Option<Pages>,
    previous_view: Option<View>,
}

struct Pages {
    source: Vec<PageWords>,
    records: wgpu::Buffer,
    draws: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    count: u32,
}

impl TerrainKernel {
    pub(crate) fn new(device: &wgpu::Device, wgsl: &'static str) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Terrain visibility kernel"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(wgsl)),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Terrain visibility kernel"),
            layout: None,
            module: &module,
            entry_point: Some("select_terrain"),
            compilation_options: Default::default(),
            cache: None,
        });
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain visibility view"),
            size: core::mem::size_of::<View>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            view,
            pages: None,
            previous_view: None,
        }
    }

    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        chunks: &[TerrainChunk],
        index_count: u32,
    ) -> Result<(), &'static str> {
        if !(1..=MAX_PAGES).contains(&chunks.len()) {
            return Err("invalid terrain kernel page count");
        }
        let records: Vec<_> = chunks
            .iter()
            .map(|chunk| pack(chunk, index_count))
            .collect::<Result<_, _>>()?;
        let count = records.len() as u32;
        if let Some(pages) = &mut self.pages
            && pages.count == count
        {
            for range in changed_runs(&pages.source, &records) {
                let offset = (range.start * core::mem::size_of::<PageWords>()) as u64;
                queue.write_buffer(
                    &pages.records,
                    offset,
                    bytemuck::cast_slice(&records[range]),
                );
                self.previous_view = None;
            }
            pages.source = records;
            return Ok(());
        }
        self.previous_view = None;
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain page bounds and LOD history"),
            contents: bytemuck::cast_slice(&records),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let draws = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain indirect draws"),
            size: u64::from(count)
                * core::mem::size_of::<wgpu::util::DrawIndexedIndirectArgs>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Terrain visibility data"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.view.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: draws.as_entire_binding(),
                },
            ],
        });
        self.pages = Some(Pages {
            source: records,
            records: buffer,
            draws,
            bindings,
            count,
        });
        Ok(())
    }

    pub(crate) fn select(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: [[f32; 3]; 4],
        size: [u32; 2],
        projection: [f32; 3],
        (culling, error_pixels): (bool, f32),
    ) -> Result<(), &'static str> {
        let pages = self
            .pages
            .as_ref()
            .ok_or("missing terrain kernel page data")?;
        let [width, height] = size.map(|value| value as f32);
        let view = core::array::from_fn(|index| {
            let [x, y, z] = if index < 4 { camera[index] } else { projection };
            let w = [
                width / height,
                u8::from(culling) as f32,
                error_pixels,
                height,
                0.0,
            ][index];
            [x, y, z, w]
        });
        if self.previous_view != Some(view) {
            queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&view));
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Select terrain pages and LOD"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &pages.bindings, &[]);
            pass.dispatch_workgroups(pages.count.div_ceil(64), 1, 1);
            self.previous_view = Some(view);
        }
        Ok(())
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> Result<(), &'static str> {
        let pages = self
            .pages
            .as_ref()
            .ok_or("missing terrain kernel page data")?;
        pass.multi_draw_indexed_indirect(&pages.draws, 0, pages.count);
        Ok(())
    }
}

fn changed_runs<'a>(
    previous: &'a [PageWords],
    current: &'a [PageWords],
) -> impl Iterator<Item = Range<usize>> + 'a {
    let mut index = 0;
    core::iter::from_fn(move || {
        while index < current.len() && previous[index] == current[index] {
            index += 1;
        }
        let start = index;
        while index < current.len() && previous[index] != current[index] {
            index += 1;
        }
        (start < index).then_some(start..index)
    })
}

fn pack(chunk: &TerrainChunk, index_count: u32) -> Result<PageWords, &'static str> {
    if chunk
        .min
        .iter()
        .zip(chunk.max)
        .any(|(&min, max)| !min.is_finite() || !max.is_finite() || min > max)
        || chunk
            .errors
            .iter()
            .any(|error| !error.is_finite() || *error < 0.0)
    {
        return Err("invalid terrain kernel bounds or error");
    }
    let [low, high] = [chunk.min, chunk.max].map(|bound| bound.map(f32::to_bits));
    let [error1, error2] = chunk.errors.map(f32::to_bits);
    let mut words = [0; 16];
    words[..8].copy_from_slice(&[
        low[0], low[1], low[2], error1, high[0], high[1], high[2], error2,
    ]);
    for (slot, range) in words[8..14]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(&chunk.indices)
    {
        if range.is_empty()
            || range.end > index_count
            || !range.start.is_multiple_of(3)
            || !range.end.is_multiple_of(3)
        {
            return Err("invalid terrain kernel index range");
        }
        slot.copy_from_slice(&[range.start, range.end - range.start]);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploads_only_changed_page_runs() {
        let previous = [[0; 16]; 6];
        let mut current = previous;
        assert_eq!(changed_runs(&previous, &current).count(), 0);
        for i in [0, 1, 4, 5] {
            current[i][0] = 1;
        }
        assert_eq!(
            changed_runs(&previous, &current).collect::<Vec<_>>(),
            [0..2, 4..6]
        );
    }

    #[test]
    fn packs_index_counts_and_rejects_invalid_ranges() {
        let mut chunk = TerrainChunk {
            min: [0.0; 3],
            max: [1.0; 3],
            indices: [0..12, 12..18, 18..21],
            errors: [0.1, 0.2],
        };
        assert_eq!(pack(&chunk, 21).unwrap()[8..], [0, 12, 12, 6, 18, 3, 0, 0]);
        assert!(pack(&chunk, 20).is_err());
        chunk.indices[2].start = 19;
        assert!(pack(&chunk, 21).is_err());
    }
}
