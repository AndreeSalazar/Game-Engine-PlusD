use std::io::Cursor;

use gltf::texture::{MagFilter, MinFilter, WrappingMode};

use crate::ImportError;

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

pub struct Texture {
    pub size: [u32; 2],
    pub rgba8: Vec<u8>,
    pub wrap: [Wrap; 2],
    pub min: Filter,
    pub mag: Filter,
}

pub(crate) fn decode(
    texture: gltf::Texture<'_>,
    blob: &[u8],
    budget: u64,
) -> Result<Texture, ImportError> {
    let gltf::image::Source::View { view, mime_type } = texture.source().source() else {
        return Err(ImportError(
            "base-color images must be embedded in the GLB".into(),
        ));
    };
    let format = match mime_type {
        "image/png" => image::ImageFormat::Png,
        "image/jpeg" => image::ImageFormat::Jpeg,
        _ => return Err(ImportError("base-color image must be PNG or JPEG".into())),
    };
    let bytes = &blob[view.offset()..view.offset() + view.length()];
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader
        .into_decoder()
        .map_err(|error| ImportError(format!("image {}: {error}", texture.source().index())))?;
    let (width, height) = image::ImageDecoder::dimensions(&decoder);
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || u64::from(width) * u64::from(height) * 4 > budget
    {
        return Err(ImportError(
            "base-color image exceeds the decoded texture budget".into(),
        ));
    }
    let rgba8 = image::DynamicImage::from_decoder(decoder)
        .map_err(|error| ImportError(format!("image {}: {error}", texture.source().index())))?
        .into_rgba8()
        .into_raw();
    let sampler = texture.sampler();
    let wrap = |mode| match mode {
        WrappingMode::ClampToEdge => Wrap::Clamp,
        WrappingMode::Repeat => Wrap::Repeat,
        WrappingMode::MirroredRepeat => Wrap::Mirror,
    };
    let min = match sampler.min_filter() {
        Some(
            MinFilter::Nearest | MinFilter::NearestMipmapNearest | MinFilter::NearestMipmapLinear,
        ) => Filter::Nearest,
        _ => Filter::Linear,
    };
    let mag = match sampler.mag_filter() {
        Some(MagFilter::Nearest) => Filter::Nearest,
        _ => Filter::Linear,
    };
    Ok(Texture {
        size: [width, height],
        rgba8,
        wrap: [wrap(sampler.wrap_s()), wrap(sampler.wrap_t())],
        min,
        mag,
    })
}
