//! GLB decoding for opaque models and animated scenes.

use std::{error::Error, fmt, fs::File, io::Read, path::Path};

use gltf::{
    accessor::{DataType, Dimensions},
    animation::{Property, util::ReadOutputs},
    mesh::Semantic,
    scene::Transform,
};

const MAX_BYTES: usize = 32 * 1024 * 1024;
const TEXTURE_BUDGET: u64 = 64 * 1024 * 1024;

mod skin;
mod texture;
pub use skin::Skin;
pub use texture::{Filter, Texture, Wrap, load_png};

pub struct Model {
    pub nodes: Vec<Node>,
    pub vertices: Vec<[f32; 6]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    pub textures: Vec<Texture>,
    pub clips: Vec<Clip>,
    pub skin: Option<Skin>,
}

pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
}

pub struct Part {
    pub node: usize,
    pub material_name: Option<String>,
    pub indices: core::ops::Range<u32>,
    pub color: [f32; 3],
    pub texture: Option<usize>,
    /// Normal, metallic/roughness, occlusion and emissive texture slots.
    pub maps: [Option<usize>; 4],
    pub surface: [f32; 4],
    pub emissive: [f32; 3],
    pub alpha_mask: Option<(f32, f32)>,
    pub double_sided: bool,
}

pub struct Clip {
    pub name: String,
    pub channels: Vec<Channel>,
}

pub struct Channel {
    pub node: usize,
    pub times: Vec<f32>,
    pub values: Values,
    pub step: bool,
}

pub enum Values {
    Translation(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
}

#[derive(Debug)]
pub struct ImportError(String);

impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for ImportError {}

pub fn load_glb(path: &Path) -> Result<Model, ImportError> {
    read_glb(path, true, false)
}

/// Read mesh data and UVs without decoding the embedded images.
/// Use only when matching material images have already been validated and uploaded.
/// The resulting parts do not contain texture indices.
pub fn load_glb_geometry(path: &Path) -> Result<Model, ImportError> {
    read_glb(path, false, false)
}

/// Opt-in shared-skin Blender export. Keeps the ordinary importer strict.
pub fn load_glb_shared_skin(path: &Path) -> Result<Model, ImportError> {
    read_glb(path, false, true)
}
fn read_glb(path: &Path, decode_images: bool, shared_skin: bool) -> Result<Model, ImportError> {
    let with_path =
        |message: &dyn fmt::Display| ImportError(format!("{}: {message}", path.display()));
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| with_path(&error))?;
    decode_glb_inner(&bytes, decode_images, shared_skin).map_err(|error| with_path(&error))
}

pub fn decode_glb(bytes: &[u8]) -> Result<Model, ImportError> {
    decode_glb_inner(bytes, true, false)
}

fn decode_glb_inner(
    bytes: &[u8],
    decode_images: bool,
    shared_skin: bool,
) -> Result<Model, ImportError> {
    let reject = |reason: &str| ImportError(reason.into());
    if bytes.len() > MAX_BYTES || !bytes.starts_with(b"glTF") {
        return Err(reject("expected a binary glTF asset of at most 32 MiB"));
    }
    let asset = gltf::Gltf::from_slice(bytes).map_err(|error| ImportError(error.to_string()))?;
    let blob = asset
        .blob
        .as_deref()
        .ok_or_else(|| reject("GLB is missing its binary chunk"))?;
    if asset.buffers().len() != 1
        || asset.buffers().any(|buffer| {
            !matches!(buffer.source(), gltf::buffer::Source::Bin) || buffer.length() > blob.len()
        })
        || asset.extensions_required().next().is_some()
    {
        return Err(reject(
            "only embedded GLB scenes without required extensions are supported",
        ));
    }
    validate_ranges(&asset.document, blob.len())?;

    let scene = asset
        .default_scene()
        .or_else(|| asset.scenes().next())
        .ok_or_else(|| reject("GLB is missing a scene"))?;
    if asset.nodes().len() > if shared_skin { 512 } else { 256 } {
        return Err(reject("scene exceeds node budget"));
    }
    let mut parents = vec![None; asset.nodes().len()];
    let mut visited = vec![false; parents.len()];
    let mut pending: Vec<_> = scene.nodes().map(|node| (None, node)).collect();
    while let Some((parent, node)) = pending.pop() {
        let index = node.index();
        if visited[index] {
            return Err(reject(
                "scene hierarchy has a cycle or a node with multiple parents",
            ));
        }
        visited[index] = true;
        parents[index] = parent;
        pending.extend(node.children().map(|child| (Some(index), child)));
    }
    if visited.contains(&false) {
        return Err(reject("every node must belong to the active scene"));
    }

    let mut model = Model {
        nodes: Vec::new(),
        vertices: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        parts: Vec::new(),
        textures: Vec::new(),
        clips: Vec::new(),
        skin: Skin::read(&asset.document, blob, shared_skin)?,
    };
    let mut texture_slots = decode_images.then(|| vec![None; asset.textures().len()]);
    for node in asset.nodes() {
        let Transform::Decomposed {
            translation,
            rotation,
            scale,
        } = node.transform()
        else {
            return Err(reject(
                "node matrices must be exported as translation, rotation and scale",
            ));
        };
        if !scale[0].is_finite()
            || scale[0] <= 0.0
            || scale[1..].iter().any(|v| {
                !v.is_finite() || (*v - scale[0]).abs() > if shared_skin { 0.0001 } else { 0.0 }
            })
        {
            return Err(reject("only positive uniform node scales are supported"));
        }
        model.nodes.push(Node {
            name: node.name().unwrap_or("").to_owned(),
            parent: parents[node.index()],
            translation,
            rotation,
            scale: scale[0],
        });
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                append_part(
                    &mut model,
                    node.index(),
                    primitive,
                    blob,
                    texture_slots.as_deref_mut(),
                )?;
            }
        }
    }
    if model.parts.is_empty() {
        return Err(reject("scene does not contain a renderable mesh"));
    }

    for animation in asset.animations() {
        let mut channels = Vec::new();
        for channel in animation.channels() {
            let sampler = channel.sampler();
            let step = match sampler.interpolation() {
                gltf::animation::Interpolation::Linear => false,
                gltf::animation::Interpolation::Step => true,
                gltf::animation::Interpolation::CubicSpline => {
                    return Err(reject("cubic spline animation is not supported"));
                }
            };
            let dimensions = match channel.target().property() {
                Property::Translation => Dimensions::Vec3,
                Property::Rotation => Dimensions::Vec4,
                Property::Scale if shared_skin => Dimensions::Vec3,
                _ => {
                    return Err(reject(
                        "only translation and rotation animation channels are supported",
                    ));
                }
            };
            if !is_float(&sampler.input(), Dimensions::Scalar)
                || !is_float(&sampler.output(), dimensions)
            {
                return Err(reject("animation needs float times and float vector keys"));
            }
            let reader = channel.reader(|_| Some(blob));
            let times = reader
                .read_inputs()
                .ok_or_else(|| reject("missing animation input times"))?
                .collect();
            let values = match reader.read_outputs() {
                Some(ReadOutputs::Translations(keys)) => Values::Translation(keys.collect()),
                Some(ReadOutputs::Rotations(keys)) => Values::Rotation(keys.into_f32().collect()),
                Some(ReadOutputs::Scales(keys)) if shared_skin => Values::Scale(keys.collect()),
                _ => {
                    return Err(reject(
                        "only translation and rotation animation channels are supported",
                    ));
                }
            };
            channels.push(Channel {
                node: channel.target().node().index(),
                times,
                values,
                step,
            });
        }
        model.clips.push(Clip {
            name: animation.name().unwrap_or("").into(),
            channels,
        });
    }
    Ok(model)
}

fn validate_ranges(document: &gltf::Document, bytes: usize) -> Result<(), ImportError> {
    for view in document.views() {
        if view
            .offset()
            .checked_add(view.length())
            .is_none_or(|end| end > bytes)
        {
            return Err(ImportError("buffer view exceeds the binary chunk".into()));
        }
    }
    for accessor in document.accessors() {
        let Some(view) = accessor.view() else {
            return Err(ImportError("accessor needs a buffer view".into()));
        };
        let size = accessor.size();
        let stride = view.stride().unwrap_or(size);
        let end = accessor
            .count()
            .checked_sub(1)
            .and_then(|count| count.checked_mul(stride))
            .and_then(|offset| offset.checked_add(accessor.offset()))
            .and_then(|offset| offset.checked_add(size));
        if accessor.sparse().is_some() || stride < size || end.is_none_or(|end| end > view.length())
        {
            return Err(ImportError("sparse, empty or out-of-range accessor".into()));
        }
    }
    Ok(())
}

fn is_float(accessor: &gltf::Accessor<'_>, dimensions: Dimensions) -> bool {
    accessor.dimensions() == dimensions && accessor.data_type() == DataType::F32
}

fn append_part(
    model: &mut Model,
    node: usize,
    primitive: gltf::Primitive<'_>,
    blob: &[u8],
    mut texture_slots: Option<&mut [Option<usize>]>,
) -> Result<(), ImportError> {
    let reject = |reason: &str| ImportError(reason.into());
    let material = primitive.material();
    let base = material.pbr_metallic_roughness();
    if primitive.mode() != gltf::mesh::Mode::Triangles
        || material.alpha_mode() == gltf::material::AlphaMode::Blend
        || primitive.morph_targets().next().is_some()
    {
        return Err(reject(
            "only opaque and alpha-masked triangles are supported",
        ));
    }
    let mut needs_uv = false;
    let mut register = |source: gltf::Texture<'_>, uv| -> Result<Option<usize>, ImportError> {
        needs_uv = true;
        if uv != 0 {
            return Err(reject("material textures need TEXCOORD_0"));
        }
        let Some(slots) = texture_slots.as_deref_mut() else {
            return Ok(None);
        };
        let slot = &mut slots[source.index()];
        if slot.is_none() {
            let used: u64 = model
                .textures
                .iter()
                .map(|texture| texture.rgba8.len() as u64)
                .sum();
            let decoded = texture::decode(source, blob, TEXTURE_BUDGET - used)?;
            *slot = Some(model.textures.len());
            model.textures.push(decoded);
        }
        Ok(*slot)
    };
    let color_texture = base
        .base_color_texture()
        .map(|info| register(info.texture(), info.tex_coord()))
        .transpose()?
        .flatten();
    let normal = material.normal_texture();
    let occlusion = material.occlusion_texture();
    let maps = [
        normal
            .as_ref()
            .map(|info| register(info.texture(), info.tex_coord()))
            .transpose()?
            .flatten(),
        base.metallic_roughness_texture()
            .map(|info| register(info.texture(), info.tex_coord()))
            .transpose()?
            .flatten(),
        occlusion
            .as_ref()
            .map(|info| register(info.texture(), info.tex_coord()))
            .transpose()?
            .flatten(),
        material
            .emissive_texture()
            .map(|info| register(info.texture(), info.tex_coord()))
            .transpose()?
            .flatten(),
    ];
    let surface = [
        base.metallic_factor(),
        base.roughness_factor(),
        normal.as_ref().map_or(0.0, |texture| texture.scale()),
        occlusion.as_ref().map_or(0.0, |texture| texture.strength()),
    ];
    let emissive = material.emissive_factor();
    if ![surface[0], surface[1], surface[3]]
        .into_iter()
        .chain(emissive)
        .all(|value| (0.0..=1.0).contains(&value))
        || !surface[2].is_finite()
    {
        return Err(reject("invalid PBR factors"));
    }
    if [Semantic::Positions, Semantic::Normals]
        .iter()
        .any(|semantic| {
            primitive
                .get(semantic)
                .is_none_or(|accessor| !is_float(&accessor, Dimensions::Vec3))
        })
    {
        return Err(reject("mesh needs float positions and normals"));
    }
    if primitive.indices().is_some_and(|indices| {
        indices.dimensions() != Dimensions::Scalar
            || !matches!(
                indices.data_type(),
                DataType::U8 | DataType::U16 | DataType::U32
            )
    }) {
        return Err(reject("mesh indices need unsigned scalar values"));
    }
    let reader = primitive.reader(|_| Some(blob));
    let positions = reader
        .read_positions()
        .ok_or_else(|| reject("mesh needs positions"))?;
    let normals = reader
        .read_normals()
        .ok_or_else(|| reject("mesh needs normals"))?;
    if positions.len() != normals.len()
        || positions.len() > 500_000usize.saturating_sub(model.vertices.len())
    {
        return Err(reject(
            "invalid mesh attribute counts or vertex limit exceeded",
        ));
    }
    let vertex_count = positions.len() as u32;
    if let Some(skin) = &mut model.skin {
        skin.append(&primitive, blob, positions.len())?;
    }
    if let Some(uv) = primitive.get(&Semantic::TexCoords(0)) {
        let valid_type = uv.data_type() == DataType::F32
            || (matches!(uv.data_type(), DataType::U8 | DataType::U16) && uv.normalized());
        if uv.dimensions() != Dimensions::Vec2 || !valid_type || uv.count() != positions.len() {
            return Err(reject("invalid TEXCOORD_0"));
        }
        let coordinates = reader
            .read_tex_coords(0)
            .ok_or_else(|| reject("unreadable TEXCOORD_0"))?;
        for coordinate in coordinates.into_f32() {
            if !coordinate.iter().all(|value| value.is_finite()) {
                return Err(reject("non-finite TEXCOORD_0"));
            }
            model.uvs.push(coordinate);
        }
    } else if needs_uv {
        return Err(reject("textured mesh is missing TEXCOORD_0"));
    } else {
        model
            .uvs
            .resize(model.uvs.len() + positions.len(), [0.0; 2]);
    }
    let offset = model.vertices.len() as u32;
    let begin = model.indices.len() as u32;
    for ([x, y, z], [nx, ny, nz]) in positions.zip(normals) {
        if ![x, y, z, nx, ny, nz].iter().all(|value| value.is_finite()) || [nx, ny, nz] == [0.0; 3]
        {
            return Err(reject("mesh has an invalid position or normal"));
        }
        model.vertices.push([x, y, z, nx, ny, nz]);
    }
    let mut append = |index| {
        if index >= vertex_count || model.indices.len() >= 3_000_000 {
            return Err(reject(
                "mesh index is out of bounds or index limit exceeded",
            ));
        }
        model.indices.push(offset + index);
        Ok(())
    };
    if let Some(indices) = reader.read_indices() {
        for index in indices.into_u32() {
            append(index)?;
        }
    } else {
        for index in 0..vertex_count {
            append(index)?;
        }
    }
    let end = model.indices.len() as u32;
    if end == begin || !(end - begin).is_multiple_of(3) {
        return Err(reject("mesh must contain complete triangles"));
    }
    let [r, g, b, alpha] = base.base_color_factor();
    let alpha_mask = (material.alpha_mode() == gltf::material::AlphaMode::Mask)
        .then(|| (alpha, material.alpha_cutoff().unwrap_or(0.5)));
    if alpha_mask.is_some_and(|(factor, cutoff)| {
        !(0.0..=1.0).contains(&factor) || !cutoff.is_finite() || cutoff < 0.0
    }) {
        return Err(reject("invalid material alpha factor or cutoff"));
    }
    model.parts.push(Part {
        node,
        material_name: material.name().map(str::to_owned),
        indices: begin..end,
        color: [r, g, b],
        texture: color_texture,
        maps,
        surface,
        emissive,
        alpha_mask,
        double_sided: material.double_sided(),
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_demo_mesh_hierarchy_and_clips() {
        let model = decode_glb(include_bytes!("../../../assets/demo/pup.glb")).unwrap();
        assert!(model.nodes.iter().any(|node| node.parent.is_some()));
        assert!(model.parts.len() > 4);
        assert_eq!(
            model
                .clips
                .iter()
                .map(|clip| clip.name.as_str())
                .collect::<Vec<_>>(),
            ["Idle", "Celebrate", "Sleep"]
        );
    }

    #[test]
    fn rejects_a_truncated_glb() {
        assert!(decode_glb(b"glTF\x02\0\0\0").is_err());
    }

    #[test]
    fn geometry_only_keeps_exact_mesh_and_uvs_without_texture_allocations() {
        let bytes = include_bytes!("../../../assets/demo/log.glb");
        let full = decode_glb(bytes).unwrap();
        let mesh = decode_glb_inner(bytes, false, false).unwrap();
        assert_eq!(full.vertices, mesh.vertices);
        assert_eq!(full.indices, mesh.indices);
        assert_eq!(full.uvs, mesh.uvs);
        assert_eq!(full.parts.len(), mesh.parts.len());
        assert!(mesh.textures.is_empty());
        assert!(
            mesh.parts
                .iter()
                .all(|p| p.texture.is_none() && p.maps == [None; 4])
        );
    }

    #[test]
    fn reads_uvs_and_embedded_base_color_for_a_static_prop() {
        let model = decode_glb(include_bytes!("../../../assets/demo/log.glb")).unwrap();
        assert!(model.clips.is_empty());
        assert_eq!(model.parts[0].texture, Some(0));
        assert_eq!(model.uvs.len(), model.vertices.len());
        assert!(model.uvs.iter().any(|&[_, v]| v > 0.5));
        let texture = &model.textures[0];
        assert_eq!(texture.size, [128, 128]);
        assert_eq!(texture.rgba8.len(), 128 * 128 * 4);
        assert_ne!(texture.rgba8[0], texture.rgba8[96 * 128 * 4]);
    }
}
