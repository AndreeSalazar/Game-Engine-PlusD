use wgpu::util::DeviceExt;

#[derive(Clone, Copy)]
pub enum Wrap {
    Clamp,
    Repeat,
    Mirror,
}

#[derive(Clone, Copy)]
pub enum Filter {
    Nearest,
    Linear,
}

pub struct TextureData<'a> {
    pub size: [u32; 2],
    pub rgba8: &'a [u8],
    pub wrap: [Wrap; 2],
    pub min: Filter,
    pub mag: Filter,
}

pub(crate) const WHITE: TextureData<'static> = TextureData {
    size: [1, 1],
    rgba8: &[255; 4],
    wrap: [Wrap::Clamp; 2],
    min: Filter::Nearest,
    mag: Filter::Nearest,
};

pub(crate) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entries: [wgpu::BindGroupLayoutEntry; 11] = core::array::from_fn(|index| {
        let ty = match index {
            10 => wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(32),
            },
            _ if index % 2 == 0 => wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            _ => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        };
        wgpu::BindGroupLayoutEntry {
            binding: index as u32,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        }
    });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Material layout"),
        entries: &entries,
    })
}

pub(crate) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    data: &TextureData<'_>,
) -> Result<wgpu::BindGroup, &'static str> {
    let color = upload_texture(device, queue, data, true, false)?;
    Ok(bind(device, layout, [&color; 5], [[0.0; 4]; 2]))
}

pub(crate) struct GpuTexture {
    pub(crate) view: wgpu::TextureView,
    pub(crate) sampler: wgpu::Sampler,
}

pub(crate) fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &TextureData<'_>,
    srgb: bool,
    mipmaps: bool,
) -> Result<GpuTexture, &'static str> {
    let [width, height] = data.size;
    let limit = device.limits().max_texture_dimension_2d;
    if width == 0
        || height == 0
        || width > limit
        || height > limit
        || u64::from(width) * u64::from(height) * 4 != data.rgba8.len() as u64
    {
        return Err("invalid material texture dimensions or byte count");
    }
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let mip_count = if mipmaps {
        width.max(height).ilog2() + 1
    } else {
        1
    };
    let anisotropy_clamp = anisotropy_clamp(mip_count, data.min, data.mag);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Material texture"),
        size,
        mip_level_count: mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let write_level = |level, data: &[u8], size: wgpu::Extent3d| {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
                rows_per_image: Some(size.height),
            },
            size,
        )
    };
    write_level(0, data.rgba8, size);
    if mip_count > 1 {
        let downsample = crate::mipmap::Downsample::new(srgb);
        let mut current = alloc::vec::Vec::new();
        let mut dims = [width as usize, height as usize];
        for level in 1..mip_count {
            let pixels = if level == 1 { data.rgba8 } else { &current };
            (current, dims) = downsample.next(pixels, dims);
            write_level(
                level,
                &current,
                wgpu::Extent3d {
                    width: dims[0] as u32,
                    height: dims[1] as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    let address = |wrap| match wrap {
        Wrap::Clamp => wgpu::AddressMode::ClampToEdge,
        Wrap::Repeat => wgpu::AddressMode::Repeat,
        Wrap::Mirror => wgpu::AddressMode::MirrorRepeat,
    };
    let filter = |filter| match filter {
        Filter::Nearest => wgpu::FilterMode::Nearest,
        Filter::Linear => wgpu::FilterMode::Linear,
    };
    let view = texture.create_view(&Default::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Material sampler"),
        address_mode_u: address(data.wrap[0]),
        address_mode_v: address(data.wrap[1]),
        min_filter: filter(data.min),
        mag_filter: filter(data.mag),
        mipmap_filter: match data.min {
            Filter::Nearest => wgpu::MipmapFilterMode::Nearest,
            Filter::Linear => wgpu::MipmapFilterMode::Linear,
        },
        anisotropy_clamp,
        ..Default::default()
    });
    Ok(GpuTexture { view, sampler })
}

fn anisotropy_clamp(mip_count: u32, min: Filter, mag: Filter) -> u16 {
    if mip_count > 1 && matches!(min, Filter::Linear) && matches!(mag, Filter::Linear) {
        8
    } else {
        1
    }
}

pub(crate) fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    textures: [&GpuTexture; 5],
    params: [[f32; 4]; 2],
) -> wgpu::BindGroup {
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Material factors"),
        contents: bytemuck::bytes_of(&params),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let entries: [wgpu::BindGroupEntry<'_>; 11] = core::array::from_fn(|index| {
        let resource = match index {
            10 => buffer.as_entire_binding(),
            _ if index % 2 == 0 => wgpu::BindingResource::TextureView(&textures[index / 2].view),
            _ => wgpu::BindingResource::Sampler(&textures[index / 2].sampler),
        };
        wgpu::BindGroupEntry {
            binding: index as u32,
            resource,
        }
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Material maps and factors"),
        layout,
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::{Filter, anisotropy_clamp};

    #[test]
    fn material_anisotropy_requires_linear_mipmapped_sampling() {
        assert_eq!(anisotropy_clamp(8, Filter::Linear, Filter::Linear), 8);
        assert_eq!(anisotropy_clamp(1, Filter::Linear, Filter::Linear), 1);
        assert_eq!(anisotropy_clamp(8, Filter::Nearest, Filter::Linear), 1);
        assert_eq!(anisotropy_clamp(8, Filter::Linear, Filter::Nearest), 1);
    }
}
