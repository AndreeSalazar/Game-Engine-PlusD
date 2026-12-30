//! Bounded metadata-only asset plan for declared Coast files. No asset decoding or playback.
use super::{Project, SurfaceQuality, paths};
use plusd_loading::assets::{Demand, Graph, Kind, Node};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    error::Error,
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};
const SCENE_LIMIT: u64 = 8 * 1024 * 1024;
struct Builder {
    root: PathBuf,
    nodes: Vec<Node>,
    by_key: BTreeMap<String, usize>,
}
impl Builder {
    fn add(
        &mut self,
        key: String,
        kind: Kind,
        bytes: u64,
        demand: Demand,
        requires: &[usize],
    ) -> Result<usize, Box<dyn Error>> {
        if let Some(&id) = self.by_key.get(&key) {
            let n = &mut self.nodes[id];
            if n.kind != kind || n.bytes != bytes {
                return Err("inconsistent shared asset role or size".into());
            }
            n.demand = n.demand.min(demand);
            n.requires.extend_from_slice(requires);
            n.requires.sort_unstable();
            n.requires.dedup();
            return Ok(id);
        }
        let mut requires = requires.to_vec();
        requires.sort_unstable();
        requires.dedup();
        let id = self.nodes.len();
        self.by_key.insert(key.clone(), id);
        self.nodes.push(Node {
            key,
            kind,
            bytes,
            demand,
            requires,
        });
        Ok(id)
    }
    fn file(
        &mut self,
        path: &Path,
        kind: Kind,
        demand: Demand,
        requires: &[usize],
    ) -> Result<usize, Box<dyn Error>> {
        let path = path.canonicalize()?;
        if !path.starts_with(&self.root) || !path.is_file() {
            return Err("asset outside project or not a file".into());
        }
        let key = path
            .strip_prefix(&self.root)?
            .to_string_lossy()
            .replace('\\', "/");
        self.add(key, kind, path.metadata()?.len(), demand, requires)
    }
    fn bundle(
        &mut self,
        label: &str,
        demand: Demand,
        requires: &[usize],
    ) -> Result<usize, Box<dyn Error>> {
        self.add(format!("bundle:{label}"), Kind::Bundle, 0, demand, requires)
    }
}
fn relative(base: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let rel = Path::new(name);
    if name.is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("invalid relative asset path".into());
    }
    let path = base.join(rel).canonicalize()?;
    if !path.starts_with(base) || !path.is_file() {
        return Err("asset escapes scene directory".into());
    }
    Ok(path)
}
fn field<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v.get(name).and_then(Value::as_str)
}
fn atlas(
    b: &mut Builder,
    path: &Path,
    scene: usize,
    demand: Demand,
) -> Result<Vec<usize>, Box<dyn Error>> {
    ["color.rgba", "surface.rgba"]
        .iter()
        .map(|ext| {
            let p = path.with_extension(ext).canonicalize()?;
            if p.parent() != path.parent() {
                return Err("atlas outside geometry directory".into());
            }
            b.file(&p, Kind::Texture, demand, &[scene])
        })
        .collect()
}
fn geometry(
    b: &mut Builder,
    base: &Path,
    name: &str,
    scene: usize,
    demand: Demand,
) -> Result<(usize, PathBuf), Box<dyn Error>> {
    let path = relative(base, name)?;
    let id = b.file(&path, Kind::Geometry, demand, &[scene])?;
    Ok((id, path))
}
fn actor(
    b: &mut Builder,
    base: &Path,
    mesh: &str,
    motion: Option<&str>,
    scene: usize,
    demand: Demand,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    let (id, path) = geometry(b, base, mesh, scene, demand)?;
    let mut magic = [0; 4];
    File::open(&path)?.read_exact(&mut magic)?;
    let mut deps = vec![id];
    if &magic == b"ASH2" {
        deps.extend(atlas(b, &path, scene, demand)?);
    }
    if let Some(motion) = motion {
        let p = relative(base, motion)?;
        deps.push(b.file(&p, Kind::Animation, demand, &[id])?);
    }
    b.bundle(label, demand, &deps)?;
    Ok(())
}
pub(crate) fn report(directory: &Path) -> Result<Value, Box<dyn Error>> {
    let root = directory.canonicalize()?;
    let manifest = root.join("ProjectSettings/Project.json").canonicalize()?;
    if !manifest.starts_with(root.join("ProjectSettings")) {
        return Err("project manifest escaped root".into());
    }
    let project: Project = paths::read_json(&manifest)?;
    project.validate()?;
    let scene_path = paths::asset_path(&root, &project.start_scene)?;
    let base = scene_path.parent().ok_or("scene without parent")?;
    let mut bytes = Vec::new();
    File::open(&scene_path)?
        .take(SCENE_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > SCENE_LIMIT {
        return Err("scene manifest too large".into());
    }
    let v: Value = serde_json::from_slice(&bytes)?;
    let mut b = Builder {
        root,
        nodes: vec![],
        by_key: BTreeMap::new(),
    };
    let m = b.file(&manifest, Kind::Manifest, Demand::Boot, &[])?;
    let scene = b.file(&scene_path, Kind::Manifest, Demand::Boot, &[m])?;
    let lights = scene_path.with_extension("lights.json");
    if lights.exists() {
        let _ = b.file(&lights, Kind::Manifest, Demand::Boot, &[scene])?;
    }
    if let Some(mesh) = field(&v, "prop_file") {
        actor(
            &mut b,
            base,
            mesh,
            field(&v, "motion_file"),
            scene,
            Demand::Boot,
            "actor",
        )?;
    }
    let high = matches!(project.surface_quality, SurfaceQuality::High);
    if let Some(layers) = v.get("layers").and_then(Value::as_array) {
        for (n, layer) in layers.iter().enumerate() {
            let name = field(layer, "file").ok_or("layer file missing")?;
            let (id, path) = geometry(&mut b, base, name, scene, Demand::Near)?;
            if high && layer.get("material").and_then(Value::as_u64) == Some(437) {
                let mut deps = vec![id];
                deps.extend(atlas(&mut b, &path, scene, Demand::Near)?);
                b.bundle(&format!("layer-{n}"), Demand::Near, &deps)?;
            }
        }
    }
    let mut unknown = Vec::new();
    if let Some(o) = v.get("outbreak").filter(|x| x.is_object()) {
        if let Some(pulse) = o.get("resonance") {
            for (key, kind) in [
                ("mesh", Kind::Geometry),
                ("inhale", Kind::Audio),
                ("blast", Kind::Audio),
            ] {
                if let Some(name) = field(pulse, key) {
                    b.file(&relative(base, name)?, kind, Demand::Near, &[scene])?;
                }
            }
        }
        if let Some(mesh) = field(o, "mesh") {
            actor(
                &mut b,
                base,
                mesh,
                field(o, "animation"),
                scene,
                Demand::Near,
                "enemy",
            )?;
        }
        if let Some(variants) = o.get("variants").and_then(Value::as_array) {
            for (i, var) in variants.iter().enumerate() {
                if let Some(mesh) = field(var, "mesh") {
                    actor(
                        &mut b,
                        base,
                        mesh,
                        field(var, "animation"),
                        scene,
                        Demand::Near,
                        &format!("enemy-{i}"),
                    )?;
                }
            }
        }
        if let Some(shell) = field(o, "shell_contract") {
            let p = relative(base, shell)?;
            b.file(&p, Kind::Manifest, Demand::Near, &[scene])?;
            unknown.push("nested shell resources");
        }
        if o.get("front").is_some_and(|x| !x.is_null()) {
            unknown.push("front resources");
        }
    }
    if let Some(w) = v.get("world_life").filter(|x| x.is_object()) {
        let mut deps = vec![];
        if let Some(name) = w.get("kaiju").and_then(|x| field(x, "file")) {
            deps.push(b.file(&relative(base, name)?, Kind::Mixed, Demand::Near, &[scene])?);
        }
        if let Some(e) = w.get("effects").filter(|x| x.is_object()) {
            for key in ["activity", "voice"] {
                if let Some(name) = field(e, key) {
                    deps.push(b.file(
                        &relative(base, name)?,
                        Kind::Audio,
                        Demand::Near,
                        &[scene],
                    )?);
                }
            }
        }
        if !deps.is_empty() {
            b.bundle("world-life", Demand::Near, &deps)?;
        }
        unknown.push("procedural world-life allocations");
    }
    let g = Graph::new(b.nodes).map_err(|e| format!("asset graph: {e:?}"))?;
    let plan = g
        .plan(32 * 1024 * 1024, 4)
        .map_err(|e| format!("asset plan: {e:?}"))?;
    let nodes=g.nodes().iter().enumerate().map(|(id,n)|json!({"id":id,"key":n.key,"kind":format!("{:?}",n.kind),"source_bytes":n.bytes,"demand":format!("{:?}",g.effective(id)),"requires":n.requires})).collect::<Vec<_>>();
    let total = g
        .nodes()
        .iter()
        .try_fold(0u64, |n, x| n.checked_add(x.bytes))
        .ok_or("asset size overflow")?;
    Ok(
        json!({"schema":"plusd.loader.metadata.v1","project":project.name,"source_bytes":total,"source_budget_per_wave":32*1024*1024,
    "declared_high":high,"max_jobs":4,"nodes":nodes,"waves":plan.batches,"blocked":plan.blocked.iter().map(|(i,b)|json!({"id":i,"reason":format!("{b:?}")})).collect::<Vec<_>>(),
    "unmodeled":unknown,"runtime_streaming":false,"note":"Declared source bytes only; proposed priority, not runtime RAM/VRAM or readiness."}),
    )
}

#[test]
fn shared_cue_is_one_node_one_dependency() {
    let mut b = Builder {
        root: PathBuf::new(),
        nodes: vec![],
        by_key: BTreeMap::new(),
    };
    let a = b
        .add("same.wav".into(), Kind::Audio, 100, Demand::Near, &[])
        .unwrap();
    let second = b
        .add("same.wav".into(), Kind::Audio, 100, Demand::Boot, &[])
        .unwrap();
    assert_eq!(a, second);
    b.bundle("voice+activity", Demand::Boot, &[a, second])
        .unwrap();
    let g = Graph::new(b.nodes).unwrap();
    assert_eq!(g.nodes().len(), 2);
    assert_eq!(g.effective(a), Demand::Boot);
    assert_eq!(g.nodes()[1].requires, vec![a]);
}
