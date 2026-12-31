//! Authored LVC chain intake and actual bounded Loader decode. Diagnostics only.
use super::{Layer, inspection::Prepared, streaming::Cache, surfaces};
use plusd_loading::{
    assets::Kind,
    payload::{Format, inspect},
};
use plusd_lvc::{Chain, Tier, Variant};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    error::Error,
    fs::File,
    path::{Component, Path, PathBuf},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    error_m: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declared {
    version: u32,
    #[serde(default = "default_importance")]
    importance: f64,
    #[serde(default)]
    retain_offscreen_medium: bool,
    low: Entry,
    medium: Entry,
    bounds3: [[f32; 3]; 2],
}
fn default_importance() -> f64 {
    1.
}
pub(crate) struct Candidate {
    pub path: PathBuf,
    pub source_bytes: u64,
    pub cpu_reservation: u64,
    pub gpu_bytes: u64,
    pub error_m: f64,
}
pub(crate) struct Recipe {
    pub candidates: [Candidate; 3],
    pub bounds: [[f32; 3]; 2],
    pub(super) layers: [Layer; 3],
    pub(super) chain: Chain,
    pub(super) importance: f64,
    pub(super) retain_offscreen_medium: bool,
}
fn relative(base: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let p = Path::new(name);
    if name.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err("invalid LVC relative path".into());
    }
    let p = base.join(p).canonicalize()?;
    if !p.starts_with(base) || !p.is_file() {
        return Err("LVC file escapes scene directory".into());
    }
    Ok(p)
}
fn inspect_candidate(base: &Path, file: &str, error_m: f64) -> Result<Candidate, Box<dyn Error>> {
    let path = relative(base, file)?;
    let mut f = File::open(&path)?;
    let source_bytes = f.metadata()?.len();
    let c = inspect(Kind::Geometry, file, source_bytes, &mut f)
        .map_err(|e| format!("LVC header {e:?}"))?;
    if c.format != Format::Ash2 {
        return Err("LVC V2 requires authored ASH2".into());
    }
    let cpu_reservation = c.candidate_cpu_reservation.ok_or("missing LVC CPU cost")?;
    if cpu_reservation > 64 * 1024 * 1024 {
        return Err("LVC candidate exceeds Loader 64 MiB staging cap".into());
    }
    Ok(Candidate {
        path,
        source_bytes,
        cpu_reservation,
        gpu_bytes: c.gpu_payload_bytes.ok_or("missing LVC GPU cost")?,
        error_m,
    })
}
impl Recipe {
    pub(crate) fn parse(base: &Path, layer: &Value) -> Result<Option<Self>, Box<dyn Error>> {
        let Some(raw) = layer.get("lvc") else {
            return Ok(None);
        };
        let d: Declared = serde_json::from_value(raw.clone())?;
        let template: Layer = serde_json::from_value(layer.clone())?;
        if !(0.5..=2.).contains(&d.importance) {
            return Err("LVC importance outside 0.5..2".into());
        }
        if d.version != 1
            || template.material != surfaces::AUTHORED
            || template.ambient.is_some()
            || template.cine_ray_group
            || template.irradiance_from_mesh
        {
            return Err("LVC V2 only supports static authored opaque layers, without ambient/cine/probe ownership".into());
        }
        if d.bounds3.iter().flatten().any(|v| !v.is_finite())
            || (0..3).any(|i| d.bounds3[0][i] >= d.bounds3[1][i])
            || template.bounds
                != [
                    d.bounds3[0][0],
                    d.bounds3[0][2],
                    d.bounds3[1][0],
                    d.bounds3[1][2],
                ]
        {
            return Err("LVC invalid shared bounds".into());
        }
        let candidates = [
            inspect_candidate(base, &d.low.file, d.low.error_m)?,
            inspect_candidate(base, &d.medium.file, d.medium.error_m)?,
            inspect_candidate(base, &template.file, 0.)?,
        ];
        if candidates[0].path == candidates[1].path
            || candidates[0].path == candidates[2].path
            || candidates[1].path == candidates[2].path
        {
            return Err("duplicate LVC representations".into());
        }
        let chain = Chain::new(std::array::from_fn(|i| Variant {
            key: i as u64,
            error_m: candidates[i].error_m,
            bytes: candidates[i].gpu_bytes,
        }))
        .map_err(|e| format!("LVC chain {e:?}"))?;
        let layers = std::array::from_fn(|i| {
            let mut l = template.clone();
            l.path = candidates[i].path.clone();
            l.file = l.path.to_string_lossy().into_owned();
            l.resident = false;
            l
        });
        Ok(Some(Self {
            candidates,
            bounds: d.bounds3,
            importance: d.importance,
            retain_offscreen_medium: d.retain_offscreen_medium,
            layers,
            chain,
        }))
    }
    pub(crate) fn report(&self, ids: [usize; 3]) -> Value {
        let rows=(0..3).map(|i|json!({"tier":format!("{:?}",Tier::ALL[i]),"node":ids[i],"error_m":self.candidates[i].error_m,"source_bytes":self.candidates[i].source_bytes,"cpu_reservation":self.candidates[i].cpu_reservation,"gpu_payload_bytes":self.candidates[i].gpu_bytes})).collect::<Vec<_>>();
        json!({"variants":rows,"bounds3":self.bounds,"importance":self.importance,"retain_offscreen_medium":self.retain_offscreen_medium,"legacy_reference":ids[2],"runtime_streaming":false})
    }
    pub(crate) fn verify(&mut self) -> Result<Value, Box<dyn Error>> {
        // Diagnostics owns one instance of the existing pool. No extra runtime pool.
        let mut cache = Cache::lvc_exam()?;
        let mut rows = Vec::new();
        for (i, tier) in Tier::ALL.into_iter().enumerate() {
            let mesh = cache.lvc_exam_take(&mut self.layers, i)?;
            let aabb = verify_bounds(&mesh, self.bounds, self.chain.variant(tier).error_m)?;
            rows.push(json!({"tier":format!("{tier:?}"),"vertices":mesh.vertices.len(),"triangles":mesh.indices.len()/3,"aabb":aabb}));
        }
        Ok(
            json!({"decoded":rows,"peak_staging_bytes":cache.lvc_exam_peak(),"reference_error":"author-declared; bounds corroborated, not surface-distance proof","gpu_upload":false}),
        )
    }
}
pub(super) fn verify_bounds(
    mesh: &Prepared,
    declared: [[f32; 3]; 2],
    error_m: f64,
) -> Result<[[f32; 3]; 2], Box<dyn Error>> {
    let mut b = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for v in &mesh.vertices {
        for (axis, x) in v[..3].iter().enumerate() {
            b[0][axis] = b[0][axis].min(*x);
            b[1][axis] = b[1][axis].max(*x);
        }
    }
    for axis in 0..3 {
        let lo = f64::from(b[0][axis]);
        let hi = f64::from(b[1][axis]);
        let dlo = f64::from(declared[0][axis]);
        let dhi = f64::from(declared[1][axis]);
        if !lo.is_finite()
            || !hi.is_finite()
            || lo < dlo - 0.001
            || hi > dhi + 0.001
            || lo - dlo > error_m + 0.001
            || dhi - hi > error_m + 0.001
        {
            return Err("LVC mesh differs from declared bounds beyond tolerance".into());
        }
    }
    Ok(b)
}
