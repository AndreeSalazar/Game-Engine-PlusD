//! GLB-to-Mesh baking shared by the scene loader and the static GLB viewer.
//! Moved out of scene.rs to respect the 1000-line gate; no logic changes.
use plusd_animation::{Node, Transform};
use plusd_assets::Texture;
use std::collections::HashMap;

use super::scene::{AnyError, Mesh};

pub(super) fn flatten(
    model: &plusd_assets::Model,
    slots: Option<&[u16]>,
    refuge: bool,
    weathered_wood: bool,
) -> Result<Mesh, AnyError> {
    use super::refuge_art as art;
    if slots.is_some_and(|slots| slots.len() != model.parts.len()) {
        return Err("Nieves model changed after preparing its material atlas".into());
    }
    if model.skin.is_some() {
        return Err("Nieves expects unskinned static GLB models".into());
    }
    let nodes: Vec<_> = model
        .nodes
        .iter()
        .map(|n| Node {
            parent: n.parent,
            rest: Transform {
                translation: n.translation,
                rotation: n.rotation,
                scale: n.scale,
            },
        })
        .collect();
    let pose = plusd_animation::rest_pose(&nodes)?;
    let mut mesh = Mesh::default();
    for (part_index, part) in model.parts.iter().enumerate() {
        let slot = slots.map(|ids| ids[part_index]);
        let interior_kind = if refuge && slot.is_some() {
            art::interior_kind(part.material_name.as_deref())
        } else {
            None
        };
        if refuge && part.material_name.as_deref() == Some(art::ROOF_POWDER) {
            art::append_roof(&mut mesh, slot);
            continue;
        }
        let window = refuge && part.material_name.as_deref() == Some(art::GLAZING);
        let wood = if weathered_wood && slot.is_some() {
            art::wood_tone(part.material_name.as_deref())
        } else {
            None
        };
        let m = pose.get(part.node).ok_or("invalid Nieves GLB node")?;
        let first = part.indices.start as usize;
        let last = part.indices.end as usize;
        let mut remap = HashMap::new();
        let transform = |p: [f32; 3], w: f32| -> [f32; 3] {
            std::array::from_fn(|j| m[0][j] * p[0] + m[1][j] * p[1] + m[2][j] * p[2] + m[3][j] * w)
        };
        let enamel =
            slot.is_some() && refuge && part.material_name.as_deref() == Some("Forest enamel");
        let paper =
            slot.is_some() && refuge && part.material_name.as_deref() == Some("Weathered maps");
        let mut rebuilt_cup = false;
        let triangles = model
            .indices
            .get(first..last)
            .ok_or("invalid Nieves GLB part")?;
        let (triangles, remainder) = triangles.as_chunks::<3>();
        if !remainder.is_empty() {
            return Err("Nieves GLB part has incomplete triangles".into());
        }
        let corners = triangles.iter().flat_map(|triangle| {
            let cup = enamel
                && art::cup_triangle(std::array::from_fn(|j| {
                    let [x, y, z, ..] = model.vertices[triangle[j] as usize];
                    transform([x, y, z], 1.0)
                }));
            triangle.iter().map(move |&i| (i, cup))
        });
        for (index, cup) in corners {
            let i = index as usize;
            if cup {
                if !rebuilt_cup {
                    art::append_cup(
                        &mut mesh,
                        slot.expect("enamel atlas slot"),
                        model.uvs[i],
                        part.color,
                    );
                    rebuilt_cup = true;
                }
                continue;
            }
            let mapped = *remap.entry(i).or_insert_with(|| {
                let [x, y, z, nx, ny, nz] = model.vertices[i];
                let [x, y, z] = transform([x, y, z], 1.0);
                let [nx, ny, nz] = transform([nx, ny, nz], 0.0);
                let len = nx.hypot(ny).hypot(nz).max(0.0001);
                let tex = if slot.is_some() {
                    [1.0; 3]
                } else {
                    part.texture
                        .map_or([1.0; 3], |id| sample(&model.textures[id], model.uvs[i]))
                };
                let [r, g, b] = if window {
                    if x < 0.0 {
                        [0.65, 0.26, 0.073]
                    } else {
                        [0.82, 0.34, 0.115]
                    }
                } else if let Some(tone) = wood {
                    tone
                } else {
                    std::array::from_fn(|j| part.color[j] * tex[j] + part.emissive[j] * 0.35)
                };
                let next = mesh.vertices.len() as u32;
                let kind = if window {
                    if slot.is_some() {
                        let center = art::WINDOWS[usize::from(x >= 0.0)][0];
                        mesh.uvs
                            .push([(x - center) / 1.49 + 0.5, (y - 1.94) / 0.91 + 0.5, 0.0]);
                    }
                    art::WINDOW_KIND
                } else if wood.is_some() {
                    // Existing material payload, but in metres before the instance transform.
                    mesh.uvs.push([x, y, z]);
                    art::WOOD_KIND
                } else if let Some(slot) = slot {
                    let [u, v] = model.uvs[i];
                    mesh.uvs.push([u, v, f32::from(slot)]);
                    if paper
                        && (x - 1.96).abs() < 0.31
                        && (z + 1.01).abs() < 0.25
                        && (1.40..1.435).contains(&y)
                    {
                        434.0
                    } else if refuge && part.material_name.as_deref() == Some("Warm enamel lamp") {
                        38.0
                    } else {
                        interior_kind.unwrap_or(17.0)
                    }
                } else {
                    9.0
                };
                mesh.vertices
                    .push([x, y, z, nx / len, ny / len, nz / len, kind, r, g, b]);
                next
            });
            mesh.indices.push(mapped);
        }
    }
    Ok(mesh)
}

pub(super) fn sample(image: &Texture, uv: [f32; 2]) -> [f32; 3] {
    let [w, h] = image.size;
    let wrap = |v: f32, mode: plusd_assets::Wrap| match mode {
        plusd_assets::Wrap::Clamp => v.clamp(0.0, 1.0),
        plusd_assets::Wrap::Repeat => v.rem_euclid(1.0),
        plusd_assets::Wrap::Mirror => 1.0 - (v.rem_euclid(2.0) - 1.0).abs(),
    };
    let x = ((wrap(uv[0], image.wrap[0]) * w as f32) as u32).min(w - 1);
    let y = ((wrap(uv[1], image.wrap[1]) * h as f32) as u32).min(h - 1);
    static SRGB: std::sync::LazyLock<[f32; 256]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|v| srgb(v as u8)));
    let table = &*SRGB;
    std::array::from_fn(|c| table[usize::from(image.rgba8[((y * w + x) * 4) as usize + c])])
}

fn srgb(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
