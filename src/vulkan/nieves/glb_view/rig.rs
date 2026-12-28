//! Bake a single GLB clip into the existing Vulkan actor palette.
//! Vertex positions stay in bind space; the vertex shader performs skinning.
use super::{AnyError, Bounds, Mesh};
use plusd_animation::{
    Animator, Interpolation, Keys, Matrix, Node, Playback, Skin, Track, Transform,
};
use plusd_assets::{Model, Values};

const GROUND_VERTICES: u32 = 4;
const SAMPLE_HZ: f32 = 30.0;
const MAX_VERTEX_SAMPLES: usize = 8_000_000;

pub(super) struct Rig {
    pub(super) words: Vec<u32>,
    pub(super) duration: f32,
    pub(super) name: String,
}

impl Rig {
    pub(super) fn bake(
        model: &Model,
        slots: &[u16],
        selected: Option<&str>,
    ) -> Result<(Self, Mesh, Bounds), AnyError> {
        let skin = model.skin.as_ref().ok_or("GLB animado requiere skin")?;
        let names = || {
            model
                .clips
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let clip = if let Some(name) = selected {
            let mut matches = model.clips.iter().filter(|c| c.name == name);
            let clip = matches.next().ok_or_else(|| {
                format!("Clip GLB no encontrado: {name}; disponibles: {}", names())
            })?;
            if matches.next().is_some() {
                return Err(format!("Nombre de clip GLB ambiguo: {name}").into());
            }
            clip
        } else if let [clip] = model.clips.as_slice() {
            clip
        } else {
            return Err(format!(
                "Selecciona un clip GLB con --clip; disponibles: {}",
                names()
            )
            .into());
        };
        if clip.channels.iter().any(|t| t.step) {
            return Err("El visor rig no admite canales STEP en la paleta interpolada".into());
        }
        let duration = clip
            .channels
            .iter()
            .flat_map(|t| t.times.iter().copied())
            .fold(0.0_f32, f32::max);
        if !(0.001..=136.0).contains(&duration) {
            return Err("Duración fuera del presupuesto del visor rig (0.001..136 s)".into());
        }
        // Even number of intervals ensures the midpoint is always an exact sample.
        let steps = ((duration * SAMPLE_HZ / 2.0).ceil() as usize).max(1) * 2;
        let frames = steps + 1;
        let count = model.vertices.len();
        let joints = skin.joints.len();
        if !(1..=2048).contains(&joints)
            || frames > 4096
            || count == 0
            || count.saturating_mul(frames) > MAX_VERTEX_SAMPLES
            || 9 + 5 * count + 12 * joints * frames > 16_000_000
        {
            return Err("GLB excede el presupuesto de paleta o de validación de poses".into());
        }
        // Keep the shader weights exactly equal to the CPU bounds oracle by
        // quantizing first; Skin validates and normalizes them again.
        let pair = |a: u16, b: u16| u32::from(a) | (u32::from(b) << 16);
        let mut words = vec![
            GROUND_VERTICES,
            count as u32,
            joints as u32,
            frames as u32,
            duration.to_bits(),
            0,
            0,
            0,
            0,
        ];
        let mut influences = Vec::with_capacity(count);
        for &(ids, weights) in &skin.influences {
            let total: f32 = weights.iter().sum();
            if !total.is_finite() || total <= 0.0 || weights.iter().any(|w| *w < 0.0) {
                return Err("Pesos de skin inválidos".into());
            }
            let q = weights.map(|w| ((w / total) * 65535.0).round() as u16);
            words.extend([
                pair(ids[0], ids[1]),
                pair(ids[2], ids[3]),
                pair(q[0], q[1]),
                pair(q[2], q[3]),
                17,
            ]);
            influences.push((ids, q.map(|w| f32::from(w) / 65535.0)));
        }
        let mut deformer = Skin::new(
            model.vertices.clone(),
            influences,
            skin.joints.clone(),
            skin.inverse_bind.clone(),
        )?;
        let nodes = model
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
        let tracks = clip
            .channels
            .iter()
            .map(|t| Track {
                node: t.node,
                times: t.times.clone(),
                keys: match &t.values {
                    Values::Translation(v) => Keys::Translation(v.clone()),
                    Values::Rotation(v) => Keys::Rotation(v.clone()),
                    Values::Scale(v) => Keys::Scale(v.clone()),
                },
                interpolation: Interpolation::Linear,
            })
            .collect();
        let mut animator = Animator::new(nodes, vec![tracks])?;
        let mut low = [f32::INFINITY; 10];
        let mut high = [f32::NEG_INFINITY; 10];
        for frame in 0..frames {
            animator.play(0, Playback::Once)?;
            animator.advance(duration * frame as f32 / steps as f32);
            let pose = animator.pose();
            for vertex in deformer.deform(pose)? {
                for i in 0..3 {
                    low[i] = low[i].min(vertex[i]);
                    high[i] = high[i].max(vertex[i]);
                }
            }
            for (&joint, bind) in skin.joints.iter().zip(&skin.inverse_bind) {
                let matrix = multiply(&pose[joint], bind);
                if matrix.iter().flatten().any(|x| !x.is_finite()) {
                    return Err("Paleta rig no finita".into());
                }
                for row in 0..3 {
                    for col in &matrix {
                        words.push(col[row].to_bits());
                    }
                }
            }
        }
        let bounds = Bounds::from_vertices(&[low, high])?;
        let mesh = bind_mesh(model, slots)?;
        Ok((
            Self {
                words,
                duration,
                name: clip.name.clone(),
            },
            mesh,
            bounds,
        ))
    }
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|col| {
        std::array::from_fn(|row| (0..4).map(|k| a[k][row] * b[col][k]).sum())
    })
}

fn bind_mesh(model: &Model, slots: &[u16]) -> Result<Mesh, AnyError> {
    if slots.len() != model.parts.len() || model.uvs.len() != model.vertices.len() {
        return Err("Rig GLB: materiales o UV inconsistentes".into());
    }
    let mut owner = vec![None; model.vertices.len()];
    for (part_id, part) in model.parts.iter().enumerate() {
        for &i in model
            .indices
            .get(part.indices.start as usize..part.indices.end as usize)
            .ok_or("Rango de parte rig inválido")?
        {
            let entry = owner
                .get_mut(i as usize)
                .ok_or("Índice rig fuera de malla")?;
            if entry.is_some_and(|p| p != part_id) {
                return Err("Vértice rig compartido entre materiales".into());
            }
            *entry = Some(part_id);
        }
    }
    let mut mesh = Mesh {
        indices: model.indices.clone(),
        ..Mesh::default()
    };
    for (i, &[x, y, z, nx, ny, nz]) in model.vertices.iter().enumerate() {
        let part_id = owner[i].ok_or("Vértice rig sin material")?;
        let part = &model.parts[part_id];
        let [r, g, b] = std::array::from_fn(|j| part.color[j] + part.emissive[j] * 0.35);
        mesh.vertices.push([x, y, z, nx, ny, nz, 3.0, r, g, b]);
        let [u, v] = model.uvs[i];
        mesh.uvs.push([u, v, f32::from(slots[part_id])]);
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn rejects_unrepresented_tracks_and_invalid_influences() {
        let mut model = plusd_assets::load_glb(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rigged-two-joint.glb"),
        )
        .unwrap();
        model.clips[0].channels[0].step = true;
        assert!(Rig::bake(&model, &[0, 1], None).is_err());
        model.clips[0].channels[0].step = false;
        model.skin.as_mut().unwrap().influences[0].1 = [0.0; 4];
        assert!(Rig::bake(&model, &[0, 1], None).is_err());
    }

    fn gpu_position(words: &[u32], frame: usize, vertex: usize, p: [f32; 3]) -> [f32; 3] {
        let base = 9 + 5 * words[1] as usize;
        let row = &words[9 + 5 * vertex..9 + 5 * vertex + 5];
        let unpack = |a: u32, b: u32| [a & 65535, a >> 16, b & 65535, b >> 16];
        let ids = unpack(row[0], row[1]);
        let weights = unpack(row[2], row[3]);
        let total: u32 = weights.iter().sum();
        std::array::from_fn(|r| {
            ids.into_iter()
                .zip(weights)
                .map(|(j, w)| {
                    let offset = base + 12 * (frame * words[2] as usize + j as usize) + r * 4;
                    let point = (0..3)
                        .map(|c| f32::from_bits(words[offset + c]) * p[c])
                        .sum::<f32>()
                        + f32::from_bits(words[offset + 3]);
                    point * w as f32 / total as f32
                })
                .sum()
        })
    }

    #[test]
    fn mixed_weights_two_named_clips_match_analytic_poses() {
        let mut model = plusd_assets::load_glb(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/rigged-mixed-two-clips.glb"),
        )
        .unwrap();
        assert_eq!(model.vertices.len(), 6);
        assert_eq!(model.textures.len(), 1);
        assert_eq!(model.clips.len(), 2);
        assert!(Rig::bake(&model, &[0], None).is_err());
        assert!(Rig::bake(&model, &[0], Some("Unknown")).is_err());
        let (bend, mesh, _) = Rig::bake(&model, &[0], Some("Bend and shift")).unwrap();
        let (lift, _, _) = Rig::bake(&model, &[0], Some("Lift")).unwrap();
        assert_eq!(bend.name, "Bend and shift");
        assert_eq!(lift.name, "Lift");
        let near = |a: [f32; 3], b: [f32; 3]| {
            assert!(
                a.iter().zip(b).all(|(a, b)| (*a - b).abs() < 0.00002),
                "{a:?} != {b:?}"
            );
        };
        let s = 3.0_f32.sqrt() * 0.5;
        for (i, v) in mesh.vertices.iter().enumerate() {
            let p = [v[0], v[1], v[2]];
            let expected = match i / 2 {
                0 => p,
                1 => [
                    (p[0] + 0.5 * p[0] + 0.5) * 0.5,
                    (p[1] + 1.0 + s * p[0]) * 0.5,
                    0.0,
                ],
                _ => [
                    0.5 * p[0] - s * (p[1] - 1.0) + 0.5,
                    s * p[0] + 0.5 * (p[1] - 1.0) + 1.0,
                    0.0,
                ],
            };
            near(gpu_position(&bend.words, 15, i, p), expected);
            near(
                gpu_position(&lift.words, 15, i, p),
                [p[0], p[1] + 0.6, p[2]],
            );
            near(gpu_position(&bend.words, 0, i, p), p);
            near(gpu_position(&bend.words, 30, i, p), p);
            near(gpu_position(&lift.words, 30, i, p), p);
        }
        assert_eq!(bend.words[9 + 5 * 2 + 2], 0x8000_8000);
        model.clips[1].name = "Bend and shift".into();
        assert!(Rig::bake(&model, &[0], Some("Bend and shift")).is_err());
    }

    #[test]
    fn packed_palette_matches_fixture_midpoint_and_loop() {
        let model = plusd_assets::load_glb(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rigged-two-joint.glb"),
        )
        .unwrap();
        let (rig, mesh, bounds) = Rig::bake(&model, &[0, 1], None).unwrap();
        let w = &rig.words;
        assert_eq!(&w[..4], &[4, model.vertices.len() as u32, 2, 31]);
        assert_eq!(rig.duration, 1.0);
        let base = 9 + 5 * mesh.vertices.len();
        let matrix = |frame: usize, joint: usize, row: usize, col: usize| {
            f32::from_bits(w[base + 12 * (frame * 2 + joint) + row * 4 + col])
        };
        let point = |frame, joint, p: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|row| {
                (0..3)
                    .map(|col| matrix(frame, joint, row, col) * p[col])
                    .sum::<f32>()
                    + matrix(frame, joint, row, 3)
            })
        };
        assert_eq!(point(0, 1, [0.25, 2., 0.]), [0.25, 2., 0.]);
        let bent = point(15, 1, [0.25, 2., 0.]);
        assert!((bent[0] + 1.).abs() < 1e-5 && (bent[1] - 1.25).abs() < 1e-5);
        assert_eq!(point(15, 0, [0.25, 0., 0.]), [0.25, 0., 0.]);
        assert_eq!(point(30, 1, [0.25, 2., 0.]), [0.25, 2., 0.]);
        assert!(bounds.center[0] < 0.0 && bounds.radius > 1.0);
        assert!(mesh.vertices.iter().all(|v| v[6] == 3.0));
        assert_eq!(w.len(), base + 31 * 2 * 12);
    }
}
