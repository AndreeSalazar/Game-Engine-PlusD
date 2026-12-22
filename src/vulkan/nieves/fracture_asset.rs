//! Offline convex GLB fracture cooker and bounded runtime asset reader.
use super::scene::AnyError;
use plusd_animation::{Node, Transform};
use plusd_destruction::{
    Bounds, CookedPiece, Face, MAX_PIECES, Material, Profiles, Structure, clip_convex,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io::{Read, Write},
    path::Path,
};

#[path = "fracture_volume.rs"]
mod volume;

const LIMIT: u64 = 2 * 1024 * 1024;
const MAX_SOURCE_FACES: usize = 256;
type Point = [f32; 3];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Surface {
    Brick,
    Stone,
    Wood,
    Steel,
}
impl From<Material> for Surface {
    fn from(value: Material) -> Self {
        match value {
            Material::Masonry => Self::Brick,
            Material::Stone => Self::Stone,
            Material::Timber => Self::Wood,
            Material::Steel => Self::Steel,
        }
    }
}
impl Surface {
    fn material(self) -> Material {
        match self {
            Self::Brick => Material::Masonry,
            Self::Stone => Material::Stone,
            Self::Wood => Material::Timber,
            Self::Steel => Material::Steel,
        }
    }
    fn finish(self) -> f32 {
        match self {
            Self::Wood => 0.25,
            Self::Steel => 0.5,
            Self::Stone => 0.75,
            Self::Brick => 0.0,
        }
    }

    fn exterior(self, original: Point) -> Point {
        match self {
            Self::Brick => original,
            Self::Stone => [0.32, 0.38, 0.43],
            Self::Wood => [0.38, 0.19, 0.064],
            Self::Steel => [0.27, 0.32, 0.36],
        }
    }

    fn chip_multiplier(self) -> f32 {
        match self {
            Self::Brick => 2.0, // intact brick can release before its core chips
            Self::Stone => 2.25,
            Self::Wood => 1.35,
            Self::Steel => 1.7,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    version: u32,
    seed: u32,
    rows: usize,
    columns: usize,
    material: Surface,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asset {
    version: u32,
    seed: u32,
    material: Surface,
    exterior: Point,
    fragments: Vec<Fragment>,
    joints: Vec<[usize; 2]>,
    #[serde(skip)]
    look: Option<WallLook>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fragment {
    min: Point,
    max: Point,
    volume: f32,
    anchored: bool,
    faces: Vec<Polygon>,
    #[serde(skip)]
    live_planes: Vec<(usize, f32)>,
    #[serde(skip)]
    oblique_planes: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spatial_planes: Vec<[f32; 4]>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Polygon {
    points: Vec<Point>,
    normal: Point,
    inside: bool,
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Point, b: Point) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn bounds<'a>(points: impl Iterator<Item = &'a Point>) -> Bounds {
    let mut b = Bounds {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };
    for p in points {
        for (i, &v) in p.iter().enumerate() {
            b.min[i] = b.min[i].min(v);
            b.max[i] = b.max[i].max(v);
        }
    }
    b
}
fn signed_volume(faces: &[Polygon], center: Point) -> f32 {
    faces
        .iter()
        .map(|f| {
            let a = sub(f.points[0], center);
            f.points[1..]
                .windows(2)
                .map(|p| dot(a, cross(sub(p[0], center), sub(p[1], center))))
                .sum::<f32>()
        })
        .sum::<f32>()
        / 6.0
}
fn welded_closed<'a>(faces: impl Iterator<Item = &'a [Point]>) -> bool {
    let key = |p: Point| p.map(|v| (v * 10_000.0).round() as i32);
    let mut edges = BTreeMap::new();
    for points in faces {
        for i in 0..points.len() {
            let a = key(points[i]);
            let b = key(points[(i + 1) % points.len()]);
            if a == b {
                continue;
            }
            let count = edges
                .entry(if a < b { (a, b) } else { (b, a) })
                .or_insert([0, 0]);
            count[usize::from(a > b)] += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|v| *v == [1, 1])
}
fn source(path: &Path) -> Result<(Vec<Face>, Point), AnyError> {
    let model = plusd_assets::load_glb(path)?;
    if model.parts.len() != 1 || model.skin.is_some() || !model.clips.is_empty() {
        return Err("fracture source must be one static opaque GLB primitive".into());
    }
    let part = &model.parts[0];
    if part.texture.is_some() || part.maps.iter().any(Option::is_some) || part.alpha_mask.is_some()
    {
        return Err("fracture v1 supports a solid color, not textured or masked GLBs".into());
    }
    let indices = &model.indices[part.indices.start as usize..part.indices.end as usize];
    if indices.len() < 12 || indices.len() > MAX_SOURCE_FACES * 3 {
        return Err("fracture source needs 4..=256 triangles".into());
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
    let m = &pose[part.node];
    let mut faces = Vec::new();
    let (triangles, remainder) = indices.as_chunks::<3>();
    if !remainder.is_empty() {
        return Err("incomplete source triangle".into());
    }
    for tri in triangles {
        let points: Vec<Point> = tri
            .iter()
            .map(|&id| {
                let [x, y, z, ..] = model.vertices[id as usize];
                std::array::from_fn(|i| m[0][i] * x + m[1][i] * y + m[2][i] * z + m[3][i])
            })
            .collect();
        if points.iter().flatten().any(|v| !(-50.0..=50.0).contains(v)) {
            return Err("fracture source exceeds the local 50 m coordinate limit".into());
        }
        let n = cross(sub(points[1], points[0]), sub(points[2], points[0]));
        let len = dot(n, n).sqrt();
        if len < 1e-6 {
            return Err("degenerate GLB fracture triangle".into());
        }
        faces.push(Face {
            points,
            normal: n.map(|x| x / len),
            interior: false,
        });
    }
    let b = bounds(faces.iter().flat_map(|f| &f.points));
    if (0..3).any(|i| !(0.08..=16.0).contains(&(b.max[i] - b.min[i])))
        || !welded_closed(faces.iter().map(|f| f.points.as_slice()))
        || faces.iter().any(|f| {
            faces
                .iter()
                .flat_map(|g| &g.points)
                .any(|p| dot(f.normal, sub(*p, f.points[0])) > 0.0001)
        })
    {
        return Err(
            "fracture source must be closed, convex and outward-wound (0.08–16 m per axis)".into(),
        );
    }
    // Align without resizing: X and Z centered, the lowest point at floor level.
    let [x, _, z] = b.center();
    for p in faces.iter_mut().flat_map(|f| &mut f.points) {
        *p = sub(*p, [x, b.min[1], z]);
    }
    Ok((faces, part.color))
}
fn partition(count: usize, seed: u32, row: usize, lo: f32, hi: f32) -> Vec<f32> {
    let mut values = vec![lo];
    for i in 1..count {
        let h = seed
            .wrapping_add((row as u32).wrapping_mul(0x9e37_79b9))
            .wrapping_add((i as u32).wrapping_mul(0x85eb_ca6b));
        let h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
        let variation = ((h >> 24) as f32 / 255.0 - 0.5) * 0.46;
        let stagger = if row % 2 == 1 { 0.28 } else { 0.0 };
        values.push(lo + (hi - lo) * (i as f32 + variation + stagger) / count as f32);
    }
    values.push(hi);
    values
}
fn range(faces: &mut Vec<Face>, axis: usize, lo: f32, hi: f32) {
    let spans = bounds(faces.iter().flat_map(|f| &f.points));
    for (sign, edge, old) in [(-1.0, lo, spans.min[axis]), (1.0, hi, spans.max[axis])] {
        if (old - edge) * sign > 0.00001 {
            let mut n = [0.0; 3];
            n[axis] = sign;
            clip_convex(faces, n, sign * edge);
        }
    }
}
fn touches(a: &Fragment, b: &Fragment) -> bool {
    (0..2).any(|axis| {
        let gap = (a.min[axis] - b.max[axis])
            .abs()
            .min((b.min[axis] - a.max[axis]).abs());
        gap < 0.0002
            && (0..3)
                .filter(|&j| j != axis)
                .all(|j| a.max[j].min(b.max[j]) - a.min[j].max(b.min[j]) > 0.002)
    })
}
fn support_face_area(a: &Fragment, b: &Fragment) -> f64 {
    // Both generated joint planes are X/Y-aligned. Clip their actual convex
    // faces in the other two coordinates, not their bounding rectangles.
    let mut area = 0.0;
    for fa in a.faces.iter().filter(|f| f.inside) {
        let Some(axis) = (0..2).find(|&i| fa.normal[i].abs() > 0.9999) else {
            continue;
        };
        let [u, v] = if axis == 0 { [1, 2] } else { [0, 2] };
        let project = |p: &Point| [f64::from(p[u]), f64::from(p[v])];
        for fb in b.faces.iter().filter(|f| f.inside) {
            if (fa.normal[axis] + fb.normal[axis]).abs() > 0.0001
                || (fa.points[0][axis] - fb.points[0][axis]).abs() > 0.0002
            {
                continue;
            }
            let mut polygon: Vec<_> = fa.points.iter().map(project).collect();
            let clip: Vec<_> = fb.points.iter().map(project).collect();
            let signed_area = |p: &[[f64; 2]]| {
                p.iter()
                    .zip(p.iter().cycle().skip(1))
                    .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
                    .sum::<f64>()
                    * 0.5
            };
            let sign = signed_area(&clip).signum();
            for (a, b) in clip.iter().zip(clip.iter().cycle().skip(1)) {
                if polygon.is_empty() {
                    break;
                }
                let signed = |p: [f64; 2]| {
                    sign * ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]))
                };
                let mut out = Vec::with_capacity(polygon.len() + 1);
                for (&p, &q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                    let [sp, sq] = [signed(p), signed(q)];
                    if (sp >= 0.0) != (sq >= 0.0) {
                        let t = sp / (sp - sq);
                        out.push(std::array::from_fn(|i| p[i] + (q[i] - p[i]) * t));
                    }
                    if sq >= 0.0 {
                        out.push(q);
                    }
                }
                polygon = out;
            }
            area += signed_area(&polygon).abs();
        }
    }
    area
}

fn cook(source_path: &Path, recipe: Recipe) -> Result<Asset, AnyError> {
    if recipe.version != 1 || !(2..=6).contains(&recipe.rows) || !(2..=8).contains(&recipe.columns)
    {
        return Err("recipe v1 needs 2..=6 rows and 2..=8 columns".into());
    }
    let (source, exterior) = source(source_path)?;
    let b = bounds(source.iter().flat_map(|f| &f.points));
    let y = partition(recipe.rows, recipe.seed, 0, b.min[1], b.max[1]);
    let mut fragments = Vec::new();
    for (row, sy) in y.windows(2).enumerate() {
        let mut course = source.clone();
        range(&mut course, 1, sy[0], sy[1]);
        let x = partition(recipe.columns, recipe.seed, row, b.min[0], b.max[0]);
        for sx in x.windows(2) {
            let mut cell = course.clone();
            range(&mut cell, 0, sx[0], sx[1]);
            if cell.is_empty() {
                continue;
            }
            append_fragment(&mut fragments, cell, row == 0)?;
        }
    }
    finish(
        &source,
        exterior,
        b,
        fragments,
        recipe.seed,
        recipe.material,
    )
}

fn append_fragment(
    fragments: &mut Vec<Fragment>,
    cell: Vec<Face>,
    anchored: bool,
) -> Result<(), AnyError> {
    let b = bounds(cell.iter().flat_map(|f| &f.points));
    let faces: Vec<_> = cell
        .into_iter()
        .map(|f| Polygon {
            points: f.points,
            normal: f.normal,
            inside: f.interior,
        })
        .collect();
    if !welded_closed(faces.iter().map(|f| f.points.as_slice())) {
        return Err("a slice did not close cleanly".into());
    }
    fragments.push(Fragment {
        min: b.min,
        max: b.max,
        volume: signed_volume(&faces, b.center()),
        faces,
        anchored,
        live_planes: Vec::new(),
        oblique_planes: Vec::new(),
        spatial_planes: Vec::new(),
    });
    Ok(())
}

fn mix_seed(mut v: u32) -> u32 {
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
    v ^ (v >> 16)
}

/// Deterministic hierarchical cuts. Bounds of sibling cells never overlap in volume,
/// which is required by the current translation-only collision solver.
fn split_chunk(
    fragments: &mut Vec<Fragment>,
    cell: Vec<Face>,
    seed: u32,
    budget: usize,
    material: Surface,
) -> Result<(), AnyError> {
    let b = bounds(cell.iter().flat_map(|f| &f.points));
    let ext = [b.max[0] - b.min[0], b.max[1] - b.min[1]];
    if budget <= 1 || ext[0].max(ext[1]) < 0.38 {
        return append_fragment(fragments, cell, b.min[1] < 0.00025);
    }
    let sample = |shift| ((seed >> shift) & 255_u32) as f32 / 255.0;
    // Timber's grain follows local X: prefer split planes with a Y normal
    // so whole planks remain long along the fibres. Rock keeps a less uniform grid.
    let bias = match material {
        Surface::Wood => mix(1.85, 3.6, sample(8)),
        Surface::Stone => mix(0.72, 1.46, sample(8)),
        _ => mix(0.59, 1.68, sample(8)),
    };
    let a = usize::from(ext[0] <= ext[1] * bias);
    let ratio = match (material, budget > 6) {
        (Surface::Stone, true) => mix(0.25, 0.75, sample(0)),
        (Surface::Stone, false) => mix(0.30, 0.70, sample(0)),
        (Surface::Wood, _) => mix(0.40, 0.60, sample(0)),
        (_, true) => mix(0.30, 0.70, sample(0)),
        _ => mix(0.35, 0.65, sample(0)),
    };
    let edge = mix(b.min[a], b.max[a], ratio);
    let mut low = cell.clone();
    let mut high = cell;
    range(&mut low, a, b.min[a], edge);
    range(&mut high, a, edge, b.max[a]);
    if low.is_empty() || high.is_empty() {
        return Err("empty procedural cell".into());
    }
    let portion = (budget as f32 * ratio + (sample(16) - 0.5) * 1.6).round() as usize;
    let portion = portion.clamp(1, budget - 1);
    split_chunk(
        fragments,
        low,
        mix_seed(seed ^ 0xa53b_9dc1),
        portion,
        material,
    )?;
    split_chunk(
        fragments,
        high,
        mix_seed(seed ^ 0x475b_75a1),
        budget - portion,
        material,
    )
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn procedural(
    source: &[Face],
    exterior: Point,
    material: Surface,
    requested: u32,
    budget: usize,
) -> Result<Asset, AnyError> {
    let b = bounds(source.iter().flat_map(|f| &f.points));
    // Some seeds hit a near-coincident source edge. Retry reproducibly instead of
    // returning invalid pieces, falling back to the fixed cache or hanging.
    for attempt in 0..12u32 {
        let seed = mix_seed(requested.wrapping_add(attempt.wrapping_mul(0x9e37_79b9)));
        let mut fragments = Vec::with_capacity(budget);
        if split_chunk(&mut fragments, source.to_vec(), seed, budget, material).is_ok()
            && let Ok(asset) = finish(source, exterior, b, fragments, seed, material)
        {
            return Ok(asset);
        }
    }
    Err("procedural fracture could not produce a valid wall for this mesh".into())
}

fn finish(
    source: &[Face],
    exterior: Point,
    b: Bounds,
    fragments: Vec<Fragment>,
    seed: u32,
    material: Surface,
) -> Result<Asset, AnyError> {
    let before: Vec<_> = source
        .iter()
        .map(|f| Polygon {
            points: f.points.clone(),
            normal: f.normal,
            inside: false,
        })
        .collect();
    let source_volume = signed_volume(&before, b.center());
    let baked_volume = fragments.iter().map(|f| f.volume).sum::<f32>();
    if (source_volume - baked_volume).abs() > source_volume * 0.001 {
        return Err("fracture did not conserve solid volume".into());
    }
    let mut joints = Vec::new();
    for i in 0..fragments.len() {
        for j in i + 1..fragments.len() {
            if touches(&fragments[i], &fragments[j]) {
                joints.push([i, j]);
            }
        }
    }
    let result = Asset {
        version: 1,
        seed,
        material,
        exterior,
        fragments,
        joints,
        look: None,
    };
    result.validate()?;
    Ok(result)
}

fn read(path: &Path, max: u64) -> Result<Vec<u8>, AnyError> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err("fracture data exceeds its file limit".into());
    }
    Ok(bytes)
}
pub(crate) fn run(mut args: impl Iterator<Item = OsString>) -> Result<(), AnyError> {
    let source = args
        .next()
        .ok_or("usage: --cook-fracture <source.glb> <recipe.json> <new.baked.json>")?;
    let recipe = args.next().ok_or("missing fracture recipe JSON")?;
    let output = args.next().ok_or("missing new cooked JSON output")?;
    if args.next().is_some() {
        return Err("unexpected cook argument".into());
    }
    let recipe = serde_json::from_slice(&read(Path::new(&recipe), 8192)?)?;
    let result = cook(Path::new(&source), recipe)?;
    let bytes = serde_json::to_vec(&result)?;
    if bytes.len() as u64 + 1 > LIMIT {
        return Err("cooked fracture exceeds 2 MiB".into());
    }
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    output.write_all(&bytes)?;
    output.write_all(b"\n")?;
    println!(
        "{}",
        serde_json::json!({"type":"fracture_cooked","parts":result.fragments.len(),
        "joints":result.joints.len(),"interior_faces":result.interior_count()})
    );
    Ok(())
}
/// Cells inserted at impact. Rest meshes and projections stay paired with stable IDs.
pub(super) struct CellCut {
    parent: usize,
    fragments: Vec<Fragment>,
    hulls: Vec<plusd_destruction::PrismHull>,
    seeds: Vec<[f32; 2]>,
    before: f32,
}
impl CellCut {
    pub(super) fn physics(
        &self,
        origin: Point,
    ) -> Vec<(CookedPiece, plusd_destruction::PrismHull)> {
        self.fragments
            .iter()
            .zip(&self.hulls)
            .map(|(f, &h)| {
                (
                    CookedPiece {
                        bounds: Bounds {
                            min: f.min,
                            max: f.max,
                        }
                        .translated(origin),
                        volume: f.volume,
                        anchored: false,
                    },
                    h,
                )
            })
            .collect()
    }
}

pub(super) struct LiveCut {
    id: usize,
    fragments: [Fragment; 2],
    axis: usize,
    plane: f32,
    before_volume: f32,
}
impl LiveCut {
    pub(super) fn physics(&self, origin: Point) -> ([CookedPiece; 2], usize) {
        (
            self.fragments.each_ref().map(|part| CookedPiece {
                bounds: Bounds {
                    min: part.min,
                    max: part.max,
                }
                .translated(origin),
                volume: part.volume,
                anchored: false,
            }),
            self.axis,
        )
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct WallLook {
    pub generation: u32,
    pub family: &'static str,
    size_m: Point,
}
pub(super) struct Variety {
    source: Vec<Face>,
    exterior: Point,
    material: Option<Material>,
    pub seed: u32,
    pub chaos: bool,
}

// Seeded shuffle bags guarantee a full catalogue per block and no repeat at bag boundaries.
fn shuffled_choice<const N: usize>(key: u32, generation: u32) -> usize {
    let bag = |epoch: u32| {
        let mut order: [usize; N] = std::array::from_fn(|i| i);
        let mut code = mix_seed(key ^ epoch.wrapping_mul(0x9e37_79b9));
        for j in (1..N).rev() {
            code = mix_seed(code ^ j as u32);
            order.swap(j, (code as usize) % (j + 1));
        }
        order
    };
    let epoch = generation / N as u32;
    let mut order = bag(epoch);
    if epoch > 0 && order[0] == bag(epoch - 1)[N - 1] {
        order.swap(0, 1);
    }
    order[generation as usize % N]
}

fn wall_source(project: &Path) -> Result<(Recipe, Vec<Face>, Point), AnyError> {
    let root = project.canonicalize()?;
    let folder = root.join("Assets/Fracture");
    let src = folder.join("Muro.glb").canonicalize()?;
    let spec = folder.join("Muro.recipe.json").canonicalize()?;
    if !src.starts_with(&root) || !spec.starts_with(&root) {
        return Err("procedural fracture inputs must stay inside the project".into());
    }
    let recipe: Recipe = serde_json::from_slice(&read(&spec, 8192)?)?;
    if recipe.version != 1 || !(2..=6).contains(&recipe.rows) || !(2..=8).contains(&recipe.columns)
    {
        return Err("recipe v1 needs 2..=6 rows and 2..=8 columns".into());
    }
    let (faces, exterior) = source(&src)?;
    Ok((recipe, faces, exterior))
}
impl Variety {
    pub(super) fn load(
        project: &Path,
        seed: u32,
        material: Option<Material>,
    ) -> Result<Self, AnyError> {
        let (_, source, exterior) = wall_source(project)?;
        Ok(Self {
            source,
            exterior,
            material,
            seed,
            chaos: false,
        })
    }
    pub(super) fn generate(&self, index: usize, generation: u32) -> Result<Asset, AnyError> {
        let site_key = mix_seed(self.seed ^ (index as u32).wrapping_mul(0x9e37_79b9));
        let class = if self.chaos {
            shuffled_choice::<6>(site_key, generation)
        } else {
            (site_key.wrapping_add(generation) % 4) as usize
        };
        let surface_index = if self.chaos {
            shuffled_choice::<3>(site_key ^ 0x27d4_eb2d, generation)
        } else {
            ((site_key.rotate_right(8) % 3 + generation % 3) % 3) as usize
        };
        let surface = self
            .material
            .map(Surface::from)
            .unwrap_or([Surface::Brick, Surface::Stone, Surface::Wood][surface_index]);
        let family = ["cresta", "rampa", "bajo", "contrafuerte", "pilar", "punta"][class];
        let key = mix_seed(site_key ^ generation.wrapping_mul(0x9e37_79b9));
        let b = bounds(self.source.iter().flat_map(|f| &f.points));
        for attempt in 0..if self.chaos { 18u32 } else { 6u32 } {
            let seed = mix_seed(key.wrapping_add(attempt.wrapping_mul(0xc2b2_ae35)));
            let sample =
                |n: u32| (mix_seed(seed ^ n.wrapping_mul(0x85eb_ca6b)) >> 8) as f32 / 16_777_216.0;
            let width = match (self.chaos, class) {
                (true, 4) => mix(2.30, 3.05, sample(1)),
                (true, 2) => mix(4.90, 5.40, sample(1)),
                _ => mix(3.90, 5.40, sample(1)),
            };
            let height = match class {
                0 => mix(2.22, 2.86, sample(2)),
                1 => mix(2.00, 2.53, sample(2)),
                2 if self.chaos => mix(1.06, 1.32, sample(2)),
                2 => mix(1.35, 1.69, sample(2)),
                4 => mix(2.66, 3.15, sample(2)),
                5 => mix(2.57, 3.02, sample(2)),
                _ => mix(1.91, 2.46, sample(2)),
            };
            let thick = mix(0.24, 0.50, sample(3));
            let dims = [width, height, thick];
            let scale: Point = std::array::from_fn(|i| dims[i] / (b.max[i] - b.min[i]));
            let mut hull = self.source.clone();
            for f in &mut hull {
                for p in &mut f.points {
                    for i in 0..3 {
                        p[i] *= scale[i];
                    }
                }
                let n: Point = std::array::from_fn(|i| f.normal[i] / scale[i]);
                let len = dot(n, n).sqrt();
                f.normal = n.map(|v| v / len);
            }
            let half = width * 0.5;
            let dir = if sample(4) > 0.5 { 1.0 } else { -1.0 };
            match class {
                0 => {
                    clip_convex(
                        &mut hull,
                        [height * mix(0.43, 0.62, sample(5)) / half, 1.0, 0.0],
                        height * 0.99,
                    );
                    clip_convex(
                        &mut hull,
                        [-height * mix(0.35, 0.56, sample(6)) / half, 1.0, 0.0],
                        height * 0.93,
                    );
                }
                1 => clip_convex(
                    &mut hull,
                    [dir * height * mix(0.35, 0.49, sample(5)) / half, 1.0, 0.0],
                    height * 0.72,
                ),
                2 => clip_convex(&mut hull, [dir * 0.46, 1.0, 0.0], height + half * 0.18),
                4 => {
                    clip_convex(&mut hull, [dir, 0.28, 0.0], half + 0.12);
                    clip_convex(&mut hull, [-dir * 0.64, 1.0, 0.0], height * 0.92);
                }
                5 => {
                    clip_convex(&mut hull, [height * 0.76 / half, 1.0, 0.0], height * 0.97);
                    clip_convex(&mut hull, [-height * 0.68 / half, 1.0, 0.0], height);
                }
                _ => {
                    clip_convex(
                        &mut hull,
                        [1.0, mix(0.33, 0.65, sample(5)), 0.0],
                        half * 0.96,
                    );
                    clip_convex(
                        &mut hull,
                        [-1.0, mix(0.34, 0.63, sample(6)), 0.0],
                        half * 0.98,
                    );
                }
            }
            if !welded_closed(hull.iter().map(|f| f.points.as_slice())) {
                continue;
            }
            for f in &mut hull {
                f.interior = false;
            }
            let base = if self.chaos {
                match surface {
                    Surface::Brick => [0.60, 0.195, 0.106],
                    Surface::Stone => [0.23, 0.32, 0.41],
                    Surface::Wood => [0.48, 0.30, 0.113],
                    Surface::Steel => [0.23, 0.28, 0.33],
                }
            } else {
                surface.exterior(self.exterior)
            };
            let color = base.map(|c| (c * mix(0.83, 1.16, sample(7))).min(1.0));
            let count = if self.chaos {
                match surface {
                    Surface::Brick => 24 + (seed % 15) as usize,
                    Surface::Stone => 13 + (seed % 7) as usize,
                    Surface::Wood => 16 + (seed % 10) as usize,
                    Surface::Steel => 14 + (seed % 4) as usize,
                }
            } else {
                13 + (seed % 24) as usize
            };
            if let Ok(mut asset) = procedural(&hull, color, surface, seed, count) {
                if self.chaos && asset.rigid_hulls().is_none() {
                    continue;
                }
                let bounds = bounds(hull.iter().flat_map(|f| &f.points));
                asset.look = Some(WallLook {
                    generation,
                    family,
                    size_m: sub(bounds.max, bounds.min),
                });
                return Ok(asset);
            }
        }
        Err("could not generate a closed variant of the wall".into())
    }
}

mod runtime;

#[cfg(test)]
mod tests;
