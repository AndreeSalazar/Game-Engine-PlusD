//! Validated ASH1/VZR1 model bank. A wave remains a single renderer layer.
use super::super::{Props, read_actor};
use super::{behavior::Behavior, fall, rig, shell};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    error::Error,
    path::{Component, Path},
};

const MAX_MODELS: usize = 4;
const CPU_BYTES: usize = 96 * 1024 * 1024;
const MAX_BATCH_VERTICES: usize = 96_000;
const MAX_BATCH_INDICES: usize = 288_000;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Variant {
    pub mesh: String,
    pub animation: String,
    #[serde(default)]
    pub behavior: Option<Behavior>,
    pub ragdoll: Option<fall::Profile>,
}
pub(super) struct Model {
    pub mesh: Props,
    pub rig: Option<rig::Rig>,
    pub behavior: Behavior,
    pub ragdoll: Option<fall::Profile>,
    mesh_name: String,
    animation_name: Option<String>,
    pub shell: Vec<shell::Fragment>,
}
fn relative(name: &str) -> bool {
    let p = Path::new(name);
    !name.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_)))
}
pub(super) fn rooted(
    dir: &Path,
    name: &str,
    strict: bool,
) -> Result<std::path::PathBuf, Box<dyn Error>> {
    if strict && !relative(name) {
        return Err("modelo multi-rig requiere ruta relativa sin ..".into());
    }
    let file = dir.join(name).canonicalize()?;
    if !file.starts_with(dir) || !file.is_file() {
        return Err("modelo fuera del sector".into());
    }
    Ok(file)
}
fn mesh_bytes(mesh: &Props) -> usize {
    std::mem::size_of_val(mesh.vertices.as_slice()) + std::mem::size_of_val(mesh.indices.as_slice())
}
impl Model {
    fn bytes(&self) -> usize {
        mesh_bytes(&self.mesh)
            + self.rig.as_ref().map_or(0, rig::Rig::bytes)
            + self.ragdoll.as_ref().map_or(0, fall::Profile::bytes)
            + shell::bytes(&self.shell)
    }
}
pub(super) struct LoadOptions<'a> {
    pub explicit_human_check: bool,
    pub shell_contract: Option<&'a str>,
}
pub(super) fn load(
    dir: &Path,
    mesh: &str,
    animation: Option<&str>,
    base_behavior: Option<Behavior>,
    variants: &[Variant],
    profile: Option<&fall::Profile>,
    options: LoadOptions<'_>,
) -> Result<Vec<Model>, Box<dyn Error>> {
    let multiple = !variants.is_empty();
    if variants.len() >= MAX_MODELS || (multiple && animation.is_none()) {
        return Err("multi-rig: maximo 4 modelos rigged".into());
    }
    if animation.is_none() && profile.is_some() {
        return Err("ragdoll requiere esqueleto".into());
    }
    let mut shell_bank = shell::read(dir, options.shell_contract)?;
    let mut result = Vec::new();
    let mut total = 0;
    let mut mesh_paths = BTreeSet::new();
    let mut animation_paths = BTreeSet::new();
    for (mesh_name, animation_name, authored_behavior, profile) in
        std::iter::once((mesh, animation, base_behavior, profile)).chain(variants.iter().map(|v| {
            (
                v.mesh.as_str(),
                Some(v.animation.as_str()),
                v.behavior,
                v.ragdoll.as_ref(),
            )
        }))
    {
        let behavior = authored_behavior.unwrap_or_default();
        if !behavior.valid() || (authored_behavior.is_some() && animation_name.is_none()) {
            return Err("perfil de infectado fuera de rango o sin rig".into());
        }
        let file = rooted(dir, mesh_name, multiple)?;
        if file.metadata()?.len() > 1_000_000 || !mesh_paths.insert(file.clone()) {
            return Err("ruta, duplicado o tamano de infectado invalido".into());
        }
        let mut mesh = read_actor(&file)?;
        if mesh.vertices.len() > 12_000
            || mesh.indices.len() > 36_000
            || mesh.material_uv.is_some()
            || mesh
                .indices
                .iter()
                .any(|&i| i as usize >= mesh.vertices.len())
            || mesh
                .vertices
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 16.)
        {
            return Err("malla de infectado invalida".into());
        }
        let stem = Path::new(mesh_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid model name")?;
        let authored = shell_bank.remove(stem).unwrap_or_default();
        if !authored.is_empty() && animation_name.is_none() {
            return Err("shell requires an animated rig".into());
        }
        let (shell, shell_skin) = shell::append(&mut mesh, authored);
        if mesh.vertices.len() > 12_000 || mesh.indices.len() > 36_000 {
            return Err("shell model mesh budget".into());
        }
        total += mesh_bytes(&mesh) + profile.map_or(0, fall::Profile::bytes) + shell::bytes(&shell);
        if total > CPU_BYTES {
            return Err("presupuesto CPU de infectados excedido".into());
        }
        let rig = if let Some(name) = animation_name {
            let file = rooted(dir, name, multiple)?;
            if multiple && !animation_paths.insert(file) {
                return Err("rig repetido: exportar un rig por malla".into());
            }
            let r = rig::Rig::read(
                dir,
                name,
                &mesh.vertices,
                profile,
                CPU_BYTES - total,
                multiple || options.explicit_human_check || !shell.is_empty(),
                &shell_skin,
            )?;
            total += r.bytes();
            Some(r)
        } else {
            None
        };
        result.push(Model {
            mesh,
            rig,
            behavior,
            ragdoll: profile.cloned(),
            mesh_name: mesh_name.to_owned(),
            animation_name: animation_name.map(str::to_owned),
            shell,
        });
    }
    if !shell_bank.is_empty() {
        return Err("shell contract contains unmatched model".into());
    }
    Ok(result)
}

pub(super) fn select(wave: usize, spawn: usize, models: usize) -> usize {
    (wave + spawn) % models.max(1)
}
fn batch(models: &[Model], waves: &[Vec<[f32; 3]>]) -> Result<(usize, usize), Box<dyn Error>> {
    if models.is_empty() {
        return Err("banco de modelos vacio".into());
    }
    let max = if waves.is_empty() {
        (
            models
                .iter()
                .map(|m| m.mesh.vertices.len())
                .max()
                .unwrap_or(0)
                * 8,
            models
                .iter()
                .map(|m| m.mesh.indices.len())
                .max()
                .unwrap_or(0)
                * 8,
        )
    } else {
        let mut max = (0, 0);
        for (w, wave) in waves.iter().enumerate() {
            let mut v = 0;
            let mut i = 0;
            for n in 0..wave.len() {
                let m = &models[select(w, n, models.len())];
                v +=
                    m.mesh.vertices.len() + m.shell.iter().map(|f| f.vertices.len()).sum::<usize>();
                i += m.mesh.indices.len() + m.shell.iter().map(|f| f.indices.len()).sum::<usize>();
            }
            max = (max.0.max(v), max.1.max(i));
        }
        max
    };
    if max.0 > MAX_BATCH_VERTICES || max.1 > MAX_BATCH_INDICES {
        return Err("presupuesto de batch de infectados excedido".into());
    }
    Ok(max)
}
pub(super) fn report(
    models: &[Model],
    waves: &[Vec<[f32; 3]>],
) -> Result<serde_json::Value, Box<dyn Error>> {
    let (vertices, indices) = batch(models, waves)?;
    let bytes: usize = models.iter().map(Model::bytes).sum();
    // Present packs 17 f32 per vertex; old and replacement meshes may coexist.
    let one = vertices * 17 * 4 + indices * 4;
    Ok(serde_json::json!({
        "model_count":models.len(),"max_active_ragdoll_nodes":8*64,"max_active_ragdoll_links":8*256,"cpu_model_bytes":bytes,"cpu_model_byte_limit":CPU_BYTES,
        "max_batch_vertices":vertices,"max_batch_indices":indices,"estimated_batch_gpu_bytes":one,
        "estimated_two_batches_gpu_bytes":2*one,"gpu_measured":false,
        "models":models.iter().map(|m|serde_json::json!({"mesh":m.mesh_name,"animation":m.animation_name,"vertices":m.mesh.vertices.len(),"triangles":m.mesh.indices.len()/3,"cpu_bytes":m.bytes(),"rig":m.rig.as_ref().map(rig::Rig::report),"behavior":m.behavior,"ragdoll":m.ragdoll.as_ref().map(fall::Profile::report),"shell":shell::report(&m.shell)})).collect::<Vec<_>>(),
        "wave_model_indices":waves.iter().enumerate().map(|(w,wave)|(0..wave.len()).map(|n|select(w,n,models.len())).collect::<Vec<_>>()).collect::<Vec<_>>()
    }))
}

/// Reproducible isolated floor/column test, never runs during normal loading.
pub(super) fn inspect_project(
    models: &[Model],
    waves: &[Vec<[f32; 3]>],
) -> Result<serde_json::Value, Box<dyn Error>> {
    let mut result = report(models, waves)?;
    for (index, model) in models.iter().enumerate() {
        if !model.shell.is_empty() {
            let probe = shell::probe(model);
            if probe["finite"] != true
                || probe["indices_conserved"] != true
                || probe["duplicate_events"] != 0
            {
                return Err("shell diagnostic violated geometry/state conservation".into());
            }
            result["models"][index]["shell"]["cpu_probe"] = probe;
            let geometric = super::contact_objects::probe(model);
            if geometric["contact_found"] != true
                || geometric["far_control_rejected"] != true
                || geometric["finite"] != true
            {
                return Err("geometric contact fixture did not pass".into());
            }
            result["models"][index]["shell"]["geometric_probe"] = geometric;
        }
        let Some((rig, profile)) = model.rig.as_ref().zip(model.ragdoll.as_ref()) else {
            continue;
        };
        let mut game = super::Game::default();
        game.spawn(&[[0., 0., 1.]]);
        let enemy = &mut game.enemies[0];
        enemy.stride = 0.3;
        enemy.attack = 0.32;
        enemy.blend = 0.5;
        let pose = rig.pose(enemy);
        result["models"][index]["ragdoll"]["cpu_probe"] =
            profile.probe(enemy, &pose, rig.skin.len(), models.len() > 1);
    }
    Ok(result)
}

pub(super) fn inspect(
    dir: &Path,
    args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<serde_json::Value, Box<dyn Error>> {
    let names = args
        .take(MAX_MODELS * 2 + 1)
        .map(|s| s.into_string().map_err(|_| "nombre de infectado no UTF-8"))
        .collect::<Result<Vec<_>, _>>()?;
    if names.is_empty()
        || names.len() > MAX_MODELS * 2
        || !names.len().is_multiple_of(2)
        || names.iter().any(|n| !relative(n))
    {
        return Err("inspect-infected requiere 1..4 pares relativos mesh animation".into());
    }
    let variants = names[2..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Variant {
            mesh: p[0].clone(),
            animation: p[1].clone(),
            behavior: None,
            ragdoll: None,
        })
        .collect::<Vec<_>>();
    let dir = dir.canonicalize()?;
    let all = load(
        &dir,
        &names[0],
        Some(&names[1]),
        None,
        &variants,
        None,
        LoadOptions {
            explicit_human_check: true,
            shell_contract: None,
        },
    )?;
    report(&all, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_wave_assignment_and_relative_paths() {
        assert_eq!(
            (0..8).map(|n| select(0, n, 3)).collect::<Vec<_>>(),
            vec![0, 1, 2, 0, 1, 2, 0, 1]
        );
        assert_eq!(
            (0..5).map(|n| select(1, n, 3)).collect::<Vec<_>>(),
            vec![1, 2, 0, 1, 2]
        );
        assert_eq!(select(7, 4, 0), 0);
        assert!(relative("Actors/Runner.ashmesh"));
        assert!(!relative("../Runner.ashmesh"));
        assert!(!relative(""));
    }
}
