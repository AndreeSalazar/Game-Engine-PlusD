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

impl Asset {
    pub(super) fn look(&self) -> Option<&WallLook> {
        self.look.as_ref()
    }

    /// Slice the actual hull in its rest coordinates; GPU translation is applied later.
    /// A shared axis plane keeps both physics boxes disjoint before they move.
    pub(super) fn prepare_cut(
        &self,
        id: usize,
        local_hit: Point,
        profiles: Profiles,
        power: f32,
    ) -> Option<LiveCut> {
        let p = self.fragments.get(id)?;
        let material = profiles.for_material(self.material());
        if self.fragments.len() >= MAX_PIECES
            || material.cuts == 0
            || power < material.chip_at * self.material.chip_multiplier()
            || !local_hit.iter().all(|v| v.is_finite())
        {
            return None;
        }
        let width = p.max[0] - p.min[0];
        let height = p.max[1] - p.min[1];
        let axes: &[usize] = match self.material {
            Surface::Wood => &[1], // split parallel to X grain, never saw across it
            _ if width >= height => &[0, 1],
            _ => &[1, 0],
        };
        let base: Vec<_> = p
            .faces
            .iter()
            .map(|f| Face {
                points: f.points.clone(),
                normal: f.normal,
                interior: f.inside,
            })
            .collect();
        for &axis in axes {
            let size = p.max[axis] - p.min[axis];
            let min_size = if matches!(self.material, Surface::Wood) {
                0.22
            } else {
                0.38
            };
            if size < min_size {
                continue;
            }
            let fraction = ((local_hit[axis] - p.min[axis]) / size).clamp(0.24, 0.76);
            for shift in [0.0, 0.057, -0.071, 0.118] {
                let plane = p.min[axis] + size * (fraction + shift).clamp(0.24, 0.76);
                if base
                    .iter()
                    .flat_map(|f| &f.points)
                    .any(|v| (v[axis] - plane).abs() < 0.00022)
                {
                    continue;
                }
                let [mut lo, mut hi] = [base.clone(), base.clone()];
                range(&mut lo, axis, p.min[axis], plane);
                range(&mut hi, axis, plane, p.max[axis]);
                let mut pieces = Vec::with_capacity(2);
                if append_fragment(&mut pieces, lo, false).is_err()
                    || append_fragment(&mut pieces, hi, false).is_err()
                {
                    continue;
                }
                let Ok(mut fragments): Result<[Fragment; 2], _> = pieces.try_into() else {
                    continue;
                };
                let sum = fragments.iter().map(|f| f.volume).sum::<f32>();
                if (sum - p.volume).abs() > p.volume * 0.001
                    || fragments.iter().any(|f| {
                        f.volume < p.volume * 0.08
                            || !f.faces.iter().any(|face| {
                                face.inside
                                    && face
                                        .points
                                        .iter()
                                        .all(|v| (v[axis] - plane).abs() < 0.00002)
                            })
                    })
                {
                    continue;
                }
                for frag in &mut fragments {
                    frag.live_planes.clone_from(&p.live_planes);
                    frag.oblique_planes.clone_from(&p.oblique_planes);
                    frag.spatial_planes.clone_from(&p.spatial_planes);
                    frag.live_planes.push((axis, plane));
                }
                return Some(LiveCut {
                    id,
                    fragments,
                    axis,
                    plane,
                    before_volume: p.volume,
                });
            }
        }
        None
    }
    pub(super) fn prepare_cells(
        &self,
        parent: usize,
        hit: Point,
        profiles: Profiles,
        power: f32,
    ) -> Option<CellCut> {
        let p = self.fragments.get(parent)?;
        let profile = profiles.for_material(self.material.material());
        if !p.oblique_planes.is_empty()
            || profile.cuts == 0
            || power < profile.chip_at * self.material.chip_multiplier()
            || hit.iter().any(|v| !v.is_finite())
        {
            return None;
        }
        let n = match self.material {
            Surface::Wood => 3,
            Surface::Stone => 5,
            _ => 4,
        };
        if self.fragments.len() + n - 1 > MAX_PIECES {
            return None;
        }
        let [w, h, _] = sub(p.max, p.min);
        if w < 0.24 || h < 0.23 {
            return None;
        }
        let reference: Vec<_> = p
            .faces
            .iter()
            .map(|f| Face {
                points: f.points.clone(),
                normal: f.normal,
                interior: f.inside,
            })
            .collect();
        let b = Bounds {
            min: p.min,
            max: p.max,
        };
        let c = b.center();
        let anchor = [
            c[0] + (hit[0] - c[0]).clamp(-0.23 * w, 0.23 * w) * 0.74,
            c[1] + (hit[1] - c[1]).clamp(-0.23 * h, 0.23 * h) * 0.74,
        ];
        let hash = self.seed
            ^ ((parent as u32).wrapping_mul(0x9e37_79b9))
            ^ ((hit[0] * 136.0).round() as i32 as u32).rotate_left(9)
            ^ ((hit[1] * 139.0).round() as i32 as u32);
        let random = |v: u32| (mix_seed(v) >> 8) as f32 / 16_777_216.0;
        for attempt in 0..10u32 {
            let key = mix_seed(hash ^ attempt.wrapping_mul(0x85eb_ca6b));
            let phase = random(key) * std::f32::consts::TAU;
            let mut seeds = vec![anchor];
            for ring in 0..n - 1 {
                let k = mix_seed(key.wrapping_add(ring as u32 + 1));
                let phi = phase
                    + std::f32::consts::TAU * ring as f32 / (n - 1) as f32
                    + mix(-0.27, 0.27, random(k ^ 17));
                let radius = mix(0.31, 0.52, random(k ^ 38));
                let (s, d) = phi.sin_cos();
                seeds.push([
                    (anchor[0] + w * d * radius).clamp(p.min[0] + w * 0.06, p.max[0] - w * 0.06),
                    (anchor[1] + h * s * radius).clamp(p.min[1] + h * 0.06, p.max[1] - h * 0.06),
                ]);
            }
            let mut fragments = Vec::with_capacity(n);
            let mut hulls = Vec::with_capacity(n);
            for (i, &a) in seeds.iter().enumerate() {
                let mut faces = reference.clone();
                let mut planes = Vec::new();
                for (j, &other) in seeds.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let stretch = if self.material.material() == Material::Timber {
                        0.23
                    } else {
                        1.0
                    };
                    let mut normal = [(other[0] - a[0]) * stretch, other[1] - a[1], 0.0];
                    let len = normal[0].hypot(normal[1]);
                    if len < 0.010 {
                        faces.clear();
                        break;
                    }
                    normal[0] /= len;
                    normal[1] /= len;
                    let offset = dot(
                        normal,
                        [(a[0] + other[0]) * 0.5, (a[1] + other[1]) * 0.5, 0.0],
                    );
                    clip_convex(&mut faces, normal, offset);
                    planes.push([normal[0], normal[1], offset]);
                }
                if append_fragment(&mut fragments, faces, false).is_err() {
                    break;
                }
                let f = fragments.last_mut().expect("pushed");
                if f.volume < p.volume * 0.035 {
                    break;
                }
                f.live_planes.clone_from(&p.live_planes);
                f.oblique_planes = planes;
                let b = Bounds {
                    min: f.min,
                    max: f.max,
                };
                let Some(hull) = plusd_destruction::PrismHull::from_mesh(
                    f.faces.iter().flat_map(|f| f.points.iter().copied()),
                    b,
                ) else {
                    break;
                };
                hulls.push(hull);
            }
            let after = fragments.iter().map(|f| f.volume).sum::<f32>();
            if hulls.len() == n && (after - p.volume).abs() <= p.volume * 0.001 {
                return Some(CellCut {
                    parent,
                    fragments,
                    hulls,
                    seeds,
                    before: p.volume,
                });
            }
        }
        None
    }

    pub(super) fn commit_cells(&mut self, cut: CellCut, ids: &[usize]) -> serde_json::Value {
        let volumes: Vec<_> = cut.fragments.iter().map(|f| f.volume).collect();
        let b: Vec<_> = cut
            .fragments
            .iter()
            .map(|f| Bounds {
                min: f.min,
                max: f.max,
            })
            .collect();
        let overlaps = b
            .iter()
            .enumerate()
            .map(|(i, a)| b[i + 1..].iter().filter(|&c| a.overlaps(*c)).count())
            .sum::<usize>();
        let surfaces = cut
            .fragments
            .iter()
            .flat_map(|f| &f.faces)
            .filter(|f| f.inside && f.normal[0].abs() > 0.07 && f.normal[1].abs() > 0.07)
            .count();
        for (id, child) in ids.iter().copied().zip(cut.fragments) {
            if id == cut.parent {
                self.fragments[id] = child;
            } else {
                debug_assert_eq!(id, self.fragments.len());
                self.fragments.push(child);
            }
        }
        serde_json::json!({"mode":"voronoi_xy","parent":cut.parent,"children":ids,
            "cell_sites_xy":cut.seeds,"source_volume_m3":cut.before,"child_volumes_m3":volumes,
            "overlapping_envelopes":overlaps,"oblique_cap_faces":surfaces})
    }

    pub(super) fn commit_cut(&mut self, cut: LiveCut, new_id: usize) -> serde_json::Value {
        debug_assert_eq!(self.fragments.len(), new_id);
        let [lo, hi] = cut.fragments;
        let info = serde_json::json!({"parent":cut.id,"created":new_id,"axis":cut.axis,
            "plane_m":cut.plane,"source_volume_m3":cut.before_volume,
            "child_volumes_m3":[lo.volume,hi.volume]});
        self.fragments[cut.id] = lo;
        self.fragments.push(hi);
        info
    }

    #[cfg(test)]
    fn generate_pair(
        project: &Path,
        world_seed: u32,
        seed_override: Option<u32>,
    ) -> Result<[Asset; 2], AnyError> {
        Self::generate_pair_for_material(project, world_seed, seed_override, None)
    }

    pub(super) fn generate_pair_for_material(
        project: &Path,
        world_seed: u32,
        seed_override: Option<u32>,
        material: Option<Material>,
    ) -> Result<[Asset; 2], AnyError> {
        let (recipe, faces, exterior) = wall_source(project)?;
        let surface = material.map(Surface::from).unwrap_or(recipe.material);
        let exterior = surface.exterior(exterior);
        let base = seed_override.unwrap_or(world_seed ^ recipe.seed);
        let build = |index: u32| {
            let key = mix_seed(base ^ index.wrapping_mul(0xa24b_aed5));
            let cells = recipe.rows * recipe.columns;
            let budget = (cells + usize::try_from(key % 7).unwrap_or(0)).clamp(8, 48);
            procedural(&faces, exterior, surface, key, budget)
        };
        Ok([build(0)?, build(1)?])
    }

    pub(super) fn material(&self) -> Material {
        self.material.material()
    }

    pub(super) fn signature(&self) -> (u32, u64) {
        let mut digest = 0xcbf2_9ce4_8422_2325_u64;
        for f in &self.fragments {
            for x in f.min.into_iter().chain(f.max) {
                digest = (digest ^ u64::from(x.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        (self.seed, digest)
    }

    pub(super) fn load(project: &Path) -> Result<Self, AnyError> {
        let root = project.canonicalize()?;
        let path = root
            .join("Assets/Fracture/Muro.baked.json")
            .canonicalize()?;
        if !path.starts_with(&root) {
            return Err("cooked fracture must stay inside the project".into());
        }
        let result: Self = serde_json::from_slice(&read(&path, LIMIT)?)?;
        result.validate()?;
        Ok(result)
    }
    fn validate(&self) -> Result<(), AnyError> {
        if self.version != 1
            || !(2..=MAX_PIECES).contains(&self.fragments.len())
            || !self.exterior.iter().all(|v| (0.0..=1.0).contains(v))
            || self.joints.len() > self.fragments.len() * 8
            || self.joints.iter().any(|&[a, b]| {
                a >= b
                    || b >= self.fragments.len()
                    || !touches(&self.fragments[a], &self.fragments[b])
            })
            || self.interior_count() == 0
        {
            return Err("invalid cooked fracture header or joints".into());
        }
        for f in &self.fragments {
            if f.faces.is_empty()
                || f.faces.len() > MAX_SOURCE_FACES + 4
                || !(0..3).all(|i| {
                    (-16.001..=16.001).contains(&f.min[i])
                        && (-16.001..=16.001).contains(&f.max[i])
                        && f.min[i] < f.max[i]
                })
                || f.faces.iter().any(|p| {
                    !(3..=MAX_SOURCE_FACES).contains(&p.points.len())
                        || !(0.999..=1.001).contains(&dot(p.normal, p.normal))
                        || p.points.iter().any(|p| {
                            (0..3).any(|i| !(f.min[i] - 0.0001..=f.max[i] + 0.0001).contains(&p[i]))
                        })
                })
                || !welded_closed(f.faces.iter().map(|p| p.points.as_slice()))
            {
                return Err("invalid cooked fracture mesh".into());
            }
            let b = Bounds {
                min: f.min,
                max: f.max,
            };
            let mesh_bounds = bounds(f.faces.iter().flat_map(|p| &p.points));
            let volume = signed_volume(&f.faces, b.center());
            if b != mesh_bounds || volume <= 0.0 || (f.volume - volume).abs() > volume * 0.001 {
                return Err("cooked fracture bounds or volume disagree with the mesh".into());
            }
        }
        self.structure([0.0; 3], Profiles::default())?;
        Ok(())
    }
    pub(super) fn restore_rigid(
        &mut self,
        base: &Self,
        saved: &plusd_destruction::RigidCheckpoint,
        origin: Point,
        profiles: Profiles,
    ) -> Option<Structure> {
        if self.version != base.version
            || self.seed != base.seed
            || self.material() != base.material()
            || self.joints != base.joints
            || self.exterior != base.exterior
            || !(base.fragments.len()..=MAX_PIECES).contains(&self.fragments.len())
        {
            return None;
        }
        let outer = base.intact_bounds([0.0; 3]);
        for f in &self.fragments {
            if f.faces.is_empty()
                || f.faces.len() > MAX_SOURCE_FACES + 4
                || f.spatial_planes.len() > MAX_SOURCE_FACES
                || f.spatial_planes.iter().any(|p| {
                    !(0.999..=1.001).contains(&p[..3].iter().map(|x| x * x).sum::<f32>())
                        || !(-32.0..=32.0).contains(&p[3])
                })
                || !(0..3).all(|i| {
                    f.min[i] >= outer.min[i] - 0.0002
                        && f.max[i] <= outer.max[i] + 0.0002
                        && f.min[i] < f.max[i]
                })
                || f.faces.iter().any(|p| {
                    !(3..=MAX_SOURCE_FACES).contains(&p.points.len())
                        || !(0.999..=1.001).contains(&dot(p.normal, p.normal))
                        || p.points.iter().any(|p| {
                            (0..3).any(|i| !(f.min[i] - 0.0001..=f.max[i] + 0.0001).contains(&p[i]))
                        })
                })
            {
                return None;
            }
            let b = Bounds {
                min: f.min,
                max: f.max,
            };
            if bounds(f.faces.iter().flat_map(|p| &p.points)) != b {
                return None;
            }
        }
        let parts = self
            .fragments
            .iter()
            .zip(self.rigid_hulls()?)
            .map(|(f, hull)| {
                (
                    CookedPiece {
                        bounds: Bounds {
                            min: f.min,
                            max: f.max,
                        }
                        .translated(origin),
                        volume: f.volume,
                        anchored: f.anchored,
                    },
                    hull,
                )
            })
            .collect();
        let state = Structure::from_rigid_checkpoint(
            saved,
            parts,
            &base.joints,
            base.material(),
            profiles,
            base.signature().0,
        )?;
        self.look.clone_from(&base.look);
        Some(state)
    }

    pub(super) fn intact_bounds(&self, origin: Point) -> Bounds {
        Bounds {
            min: std::array::from_fn(|i| {
                origin[i]
                    + self
                        .fragments
                        .iter()
                        .map(|f| f.min[i])
                        .fold(f32::INFINITY, f32::min)
            }),
            max: std::array::from_fn(|i| {
                origin[i]
                    + self
                        .fragments
                        .iter()
                        .map(|f| f.max[i])
                        .fold(f32::NEG_INFINITY, f32::max)
            }),
        }
    }

    pub(super) fn fragment_count(&self) -> usize {
        self.fragments.len()
    }

    pub(super) fn interior_count(&self) -> usize {
        self.fragments
            .iter()
            .flat_map(|p| &p.faces)
            .filter(|p| p.inside)
            .count()
    }
    pub(super) fn structure(
        &self,
        origin: Point,
        profiles: Profiles,
    ) -> Result<Structure, AnyError> {
        let parts: Vec<_> = self
            .fragments
            .iter()
            .map(|f| CookedPiece {
                bounds: Bounds {
                    min: f.min,
                    max: f.max,
                },
                volume: f.volume,
                anchored: f.anchored,
            })
            .collect();
        Structure::from_cooked(&parts, &self.joints, self.material(), profiles, origin)
            .ok_or_else(|| "invalid baked fracture support or collision proxies".into())
    }
    pub(super) fn load_structure(
        &self,
        origin: Point,
        profiles: Profiles,
        strength: f64,
    ) -> Result<Structure, AnyError> {
        let parts: Vec<_> = self
            .fragments
            .iter()
            .map(|f| CookedPiece {
                bounds: Bounds {
                    min: f.min,
                    max: f.max,
                },
                volume: f.volume,
                anchored: f.anchored,
            })
            .collect();
        let (ids, areas): (Vec<_>, Vec<_>) = self
            .joints
            .iter()
            .filter_map(|&[a, b]| {
                let area = support_face_area(&self.fragments[a], &self.fragments[b]);
                (area > 1.0e-5).then_some(([a, b], area))
            })
            .unzip();
        Structure::from_cooked(&parts, &ids, self.material(), profiles, origin)
            .and_then(|s| s.with_support_areas(strength, Some(&areas)))
            .ok_or_else(|| "could not build a grounded structural graph from wall faces".into())
    }

    /// Horizontal projection of exterior faces carrying downward pressure.
    /// Excludes internal surfaces, so a roof is not counted once per layer.
    pub(super) fn support_pressure_areas(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.fragments
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.anchored)
            .map(|(i, f)| {
                let area = f
                    .faces
                    .iter()
                    .filter(|p| !p.inside && p.normal[1] > 0.0001)
                    .map(|p| {
                        p.points
                            .iter()
                            .zip(p.points.iter().cycle().skip(1))
                            .map(|(a, b)| {
                                f64::from(a[0]) * f64::from(b[2])
                                    - f64::from(a[2]) * f64::from(b[0])
                            })
                            .sum::<f64>()
                            .abs()
                            * 0.5
                    })
                    .sum();
                (i, area)
            })
    }

    pub(super) fn detailed(&self, profiles: Profiles) -> bool {
        profiles.for_material(self.material()).cuts > 0
    }
    fn break_faces(&self, id: usize, piece: &Fragment, profiles: Profiles) -> Vec<Face> {
        let mut faces: Vec<_> = piece
            .faces
            .iter()
            .map(|p| Face {
                points: p.points.clone(),
                normal: p.normal,
                interior: p.inside,
            })
            .collect();
        let profile = profiles.for_material(self.material());
        let center = Bounds {
            min: piece.min,
            max: piece.max,
        }
        .center();
        let half = std::array::from_fn::<_, 3, _>(|i| (piece.max[i] - piece.min[i]) * 0.5);
        let seed = self
            .seed
            .wrapping_add((id as u32).wrapping_mul(0x9e37_79b9));
        for step in 0..u32::from(profile.cuts.min(4)) {
            let hash = seed.rotate_left(step * 7).wrapping_mul(0x85eb_ca6b);
            let signs = (hash >> 21) ^ step;
            let direction = match self.material {
                Surface::Wood => [0.075, 1.0, 0.38],
                Surface::Stone => match step % 3 {
                    0 => [1.0, 0.52, 0.89],
                    1 => [0.55, 1.0, 0.71],
                    _ => [0.83, 0.87, 0.62],
                },
                _ => [1.0, 0.92, 0.67],
            };
            let n = std::array::from_fn(|i| {
                if signs & (1 << i) == 0 {
                    direction[i] / half[i]
                } else {
                    -direction[i] / half[i]
                }
            });
            let reach = direction.iter().sum::<f32>();
            let cut = reach * (1.0 - profile.depth * (0.82 - step as f32 * 0.10));
            clip_convex(&mut faces, n, dot(n, center) + cut);
        }
        faces
    }
    pub(super) fn mesh(
        &self,
        origin: Point,
        profiles: Profiles,
        detail: bool,
    ) -> (Vec<[f32; 10]>, Vec<u32>) {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let inside = profiles.for_material(self.material()).interior;
        for (id, piece) in self.fragments.iter().enumerate() {
            let faces = if detail && piece.spatial_planes.is_empty() {
                self.break_faces(id, piece, profiles)
            } else {
                piece
                    .faces
                    .iter()
                    .map(|p| Face {
                        points: p.points.clone(),
                        normal: p.normal,
                        interior: p.inside,
                    })
                    .collect()
            };
            for face in &faces {
                let fresh = face.interior
                    && (piece.live_planes.iter().any(|&(axis, plane)| {
                        face.points
                            .iter()
                            .all(|p| (p[axis] - plane).abs() < 0.00002)
                    }) || piece.oblique_planes.iter().any(|&[a, b, offset]| {
                        face.points
                            .iter()
                            .all(|p| (p[0] * a + p[1] * b - offset).abs() < 0.00004)
                    }) || piece.spatial_planes.iter().any(|&[a, b, c, offset]| {
                        face.points
                            .iter()
                            .all(|p| (dot(*p, [a, b, c]) - offset).abs() < 0.00009)
                    }));
                let tint = if fresh {
                    inside.map(|v| (v * 1.24 + 0.025).min(1.0))
                } else if face.interior {
                    inside
                } else {
                    self.exterior
                };
                let tag = match (detail, face.interior) {
                    (false, false) => 40.0,
                    (false, true) => 168.0,
                    (true, false) => 104.0,
                    (true, true) => 232.0,
                };
                let tag = tag + id as f32 + self.material.finish();
                let finish = |p: Point| {
                    [
                        p[0] + origin[0],
                        p[1] + origin[1],
                        p[2] + origin[2],
                        face.normal[0],
                        face.normal[1],
                        face.normal[2],
                        tag,
                        tint[0],
                        tint[1],
                        tint[2],
                    ]
                };
                let first = vertices.len() as u32;
                let count = face.points.len() as u32;
                // A centroid fan preserves collinear boundary subdivisions in cut caps.
                let center = std::array::from_fn(|i| {
                    face.points.iter().map(|p| p[i]).sum::<f32>() / count as f32
                });
                vertices.push(finish(center));
                vertices.extend(face.points.iter().map(|&p| finish(p)));
                for i in 0..count {
                    indices.extend([first, first + 1 + i, first + 1 + (i + 1) % count]);
                }
            }
        }
        (vertices, indices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_shuffles_complete_bags_without_immediate_repeats() {
        for key in 0..64 {
            let order: Vec<_> = (0..48).map(|i| shuffled_choice::<6>(key, i)).collect();
            assert!(order.windows(2).all(|w| w[0] != w[1]));
            for sample in order.chunks_exact(6) {
                let mut sample = sample.to_vec();
                sample.sort_unstable();
                assert_eq!(sample, [0, 1, 2, 3, 4, 5]);
            }
            let materials: Vec<_> = (0..48).map(|i| shuffled_choice::<3>(key, i)).collect();
            assert!(materials.windows(2).all(|w| w[0] != w[1]));
            assert!(materials.chunks_exact(3).all(|w| w[0] != w[2]));
        }
    }

    #[test]
    fn chaos_wall_changes_material_dimensions_and_keeps_convex_proxies() {
        let project =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let mut recipe = Variety::load(&project, 21, None).unwrap();
        recipe.chaos = true;
        let walls: Vec<_> = (0..6).map(|g| recipe.generate(0, g).unwrap()).collect();
        let mut families = std::collections::BTreeSet::new();
        for (i, wall) in walls.iter().enumerate() {
            assert!(families.insert(wall.look().unwrap().family));
            assert!(wall.rigid_hulls().is_some());
            wall.validate().unwrap();
            if i > 0 {
                assert_ne!(walls[i - 1].material(), wall.material());
            }
        }
        let repeat = recipe.generate(0, 3).unwrap();
        assert_eq!(walls[3].signature(), repeat.signature());
        assert_ne!(
            walls[0].look().unwrap().size_m,
            walls[5].look().unwrap().size_m
        );
        for seed in [0, 1, 17, 72, 201, 56789, u32::MAX] {
            recipe.seed = seed;
            for g in 0..6 {
                let wall = recipe
                    .generate(g as usize % 2, g)
                    .unwrap_or_else(|e| panic!("chaos seed {seed} generation {g}: {e}"));
                assert!(
                    wall.rigid_hulls().is_some(),
                    "chaos seed {seed} generation {g}"
                );
            }
        }
    }

    #[test]
    fn support_area_clips_the_real_faces_not_their_bounding_rectangles() {
        let cap = |points: Vec<Point>, normal| Fragment {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
            volume: 0.5,
            anchored: false,
            faces: vec![Polygon {
                points,
                normal,
                inside: true,
            }],
            live_planes: vec![],
            oblique_planes: vec![],
            spatial_planes: vec![],
        };
        let a = cap(
            vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [1.0, 0.0, 0.0],
        );
        let b = cap(
            vec![[0.0, 0.5, 0.0], [0.0, 0.5, 1.0], [0.0, 1.0, 0.0]],
            [-1.0, 0.0, 0.0],
        );
        assert!((support_face_area(&a, &b) - 0.125).abs() < 1.0e-10);
        assert!((support_face_area(&a, &b) - support_face_area(&b, &a)).abs() < 1.0e-10);
        assert_eq!(support_face_area(&a, &a), 0.0);
    }
    const ROOT: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/projects/Test 3D World/Labs/Nieves/Assets/Fracture/"
    );
    fn cooked() -> Asset {
        let r = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/projects/Test 3D World/Labs/Nieves/Assets/Fracture/Muro.recipe.json"
        )))
        .unwrap();
        cook(&Path::new(ROOT).join("Muro.glb"), r).unwrap()
    }
    #[test]
    fn authored_wall_rebuilds_and_fractures_real_fragments() {
        let asset = cooked();
        assert_eq!(asset.fragments.len(), 20);
        assert!(asset.interior_count() > 20);
        let mut s = asset.structure([0.0; 3], Profiles::default()).unwrap();
        assert_eq!(s.pieces().len(), 20);
        assert!(s.intact_bonds() > 20);
        let report = s.fracture([-0.85, 0.87, 0.65], 5.5);
        assert!(report.detached >= 5 && report.broken_bonds >= 5);
        assert_eq!(report.chipped, 0);
        let contacts = (0..240)
            .map(|_| s.step(|_| Some(0.0), &[]).contacts)
            .sum::<u32>();
        assert!(contacts > 0);
        assert!(s.pieces().any(|p| p.translation[2].abs() > 0.15));
        assert_eq!(
            std::fs::read(Path::new(ROOT).join("Muro.baked.json")).unwrap(),
            [serde_json::to_vec(&asset).unwrap(), vec![b'\n']].concat()
        );
    }
    #[test]
    fn local_cell_seeds_change_on_the_same_solid_and_prisms_accept_diagonal_neighbors() {
        let project = Path::new(ROOT).parent().unwrap().parent().unwrap();
        let [mut asset, _] = Asset::generate_pair(project, 5, Some(21)).unwrap();
        let profile = Profiles::default();
        let hit = [-1.75, 0.87, 0.65];
        let mut sim = asset
            .structure([0.0; 3], profile)
            .unwrap()
            .with_tumble()
            .with_impact_field(asset.seed);
        let id = sim
            .pieces()
            .min_by(|a, b| {
                a.bounds()
                    .distance_sq(hit)
                    .total_cmp(&b.bounds().distance_sq(hit))
            })
            .unwrap()
            .id;
        let cell = asset
            .prepare_cells(id, hit, profile, 5.5)
            .expect("four clipped cells");
        let other = asset
            .prepare_cells(id, [hit[0] + 0.11, hit[1] - 0.09, hit[2]], profile, 5.5)
            .expect("shifted cells");
        assert_ne!(cell.seeds, other.seeds);
        assert_eq!(
            asset.prepare_cells(id, hit, profile, 5.5).unwrap().seeds,
            cell.seeds
        );
        let old = sim.pieces().len();
        assert!(sim.fracture(hit, 5.5).detached > 0);
        let ids = sim
            .split_prisms(id, &cell.physics([0.0; 3]), hit, 1.0)
            .expect("nonoverlapping actual prisms");
        assert_eq!(ids.len(), 4);
        assert_eq!(sim.pieces().len(), old + 3);
        assert_eq!(sim.prism_count(), 4);
        let report = asset.commit_cells(cell, &ids);
        assert!(report["overlapping_envelopes"].as_u64().unwrap() > 0);
        assert!(report["oblique_cap_faces"].as_u64().unwrap() >= 4);
        let contacts = (0..420)
            .map(|_| sim.step(|_| Some(0.0), &[]).contacts)
            .sum::<u32>();
        assert!(contacts > 0);
        assert!(
            sim.pieces()
                .all(|p| sim.collider_bounds(p.id).unwrap().min[1] > -0.005)
        );
    }

    #[test]
    fn runtime_cut_creates_two_closed_hulls_and_separately_colliding_bodies() {
        let project = Path::new(ROOT).parent().unwrap().parent().unwrap();
        let [mut asset, _] = Asset::generate_pair(project, 5, Some(21)).unwrap();
        let profiles = Profiles::default();
        let hit = [-1.75, 0.87, 0.65];
        let mut sim = asset
            .structure([0.0; 3], profiles)
            .unwrap()
            .with_impact_field(asset.seed);
        let target = sim
            .pieces()
            .min_by(|a, b| {
                a.bounds()
                    .distance_sq(hit)
                    .total_cmp(&b.bounds().distance_sq(hit))
            })
            .unwrap();
        let first_count = sim.pieces().len();
        let plan = asset.prepare_cut(target.id, hit, profiles, 5.5).unwrap();
        for fragment in &plan.fragments {
            assert!(welded_closed(
                fragment.faces.iter().map(|f| f.points.as_slice())
            ));
            assert!(fragment.faces.iter().any(|f| {
                f.inside
                    && f.points
                        .iter()
                        .all(|p| (p[plan.axis] - plan.plane).abs() < 0.00002)
            }));
        }
        let (children, axis) = plan.physics([0.0; 3]);
        assert!(sim.split_detached(target.id, children, axis, 0.8).is_none());
        assert_eq!(sim.pieces().len(), first_count);
        assert!(asset.prepare_cut(target.id, hit, profiles, 0.75).is_none());
        assert!(sim.fracture(hit, 5.5).detached > 0);
        let created = sim.split_detached(target.id, children, axis, 0.8).unwrap();
        let event = asset.commit_cut(plan, created);
        assert_eq!(sim.pieces().len(), first_count + 1);
        assert_eq!(asset.fragments.len(), first_count + 1);
        assert_eq!(event["created"], created);
        assert!(!children[0].bounds.overlaps(children[1].bounds));
        let contacts = (0..240)
            .map(|_| sim.step(|_| Some(0.0), &[]).contacts)
            .sum::<u32>();
        let [a, b] = [target.id, created].map(|id| sim.pieces().nth(id).unwrap());
        assert!(contacts > 0 && a.dynamic && b.dynamic && a.translation != b.translation);
    }

    #[test]
    fn structural_reserve_keeps_varied_rebuilds_in_equilibrium() {
        let project = Path::new(ROOT).parent().unwrap().parent().unwrap();
        for seed in [7, 21, 2026, 89073] {
            let input = Variety::load(project, seed, None).unwrap();
            for revision in 0..8 {
                for sector in 0..2 {
                    let wall = input.generate(sector, revision).unwrap();
                    let mut model = wall
                        .load_structure([0.0; 3], Profiles::default(), 38_000.0)
                        .unwrap_or_else(|e| {
                            panic!("seed {seed} revision {revision} sector {sector}: {e}")
                        });
                    model.give_support_reserve(0.9);
                    let s = model.support_probe().unwrap();
                    assert!(!model.support_active());
                    assert!((s.attached_mass_kg * 9.81 - s.foundation_reaction_n).abs() < 0.00001);
                    assert!(s.peak_ratio <= 0.9);
                    for [x, z] in [[-1.5, 0.4], [0.0, 0.4], [1.5, 0.4]] {
                        let cmd = model.remove_support_at([x, 0.2, z]);
                        if cmd == 0 {
                            break;
                        }
                        for _ in 0..90 {
                            if !model.support_active() {
                                break;
                            }
                            let _ = model.step(|_| Some(0.0), &[]);
                        }
                        let p = model.support_probe().unwrap();
                        assert!(
                            (p.attached_mass_kg * 9.81 - p.foundation_reaction_n).abs() < 0.00001
                        );
                        assert!(
                            model
                                .support_failures()
                                .windows(2)
                                .all(|f| f[0].tick < f[1].tick)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rebuilt_variety_changes_the_intact_silhouette_and_replays() {
        let project = Path::new(ROOT).parent().unwrap().parent().unwrap();
        let input = Variety::load(project, 2026, None).unwrap();
        let mut shapes = std::collections::HashSet::new();
        for revision in 0..16 {
            for sector in 0..2 {
                let wall = input.generate(sector, revision).unwrap();
                let other = input.generate(sector, revision).unwrap();
                assert_eq!(wall.signature(), other.signature());
                assert!(shapes.insert(wall.signature().1));
                let look = wall.look().unwrap();
                assert_eq!(look.generation, revision);
                assert_eq!(wall.validate().ok(), Some(()));
                if revision > 0 {
                    let previous = input.generate(sector, revision - 1).unwrap();
                    assert_ne!(look.family, previous.look().unwrap().family);
                    assert_ne!(look.size_m, previous.look().unwrap().size_m);
                    assert_ne!(wall.material(), previous.material());
                }
            }
        }
    }

    #[test]
    fn procedural_seeds_change_real_geometry_and_reproduce() {
        let project = Path::new(ROOT).parent().unwrap().parent().unwrap();
        let [a, b] = Asset::generate_pair(project, 5, Some(21)).unwrap();
        let [again, again_b] = Asset::generate_pair(project, 5, Some(21)).unwrap();
        assert_eq!(a.signature(), again.signature());
        assert_eq!(b.signature(), again_b.signature());
        assert_ne!(a.signature().1, b.signature().1);
        let mut signatures = std::collections::HashSet::new();
        for seed in 0..32 {
            for wall in Asset::generate_pair(project, 5, Some(seed)).unwrap() {
                assert!(signatures.insert(wall.signature().1));
                assert!((8..=48).contains(&wall.fragments.len()));
                assert!(wall.joints.len() > wall.fragments.len());
            }
        }
        let bodies = |x: f32, y: f32, power: f32| {
            let mut solid = a
                .structure([0.0; 3], Profiles::default())
                .unwrap()
                .with_impact_field(a.seed);
            let report = solid.fracture([x, y, 0.65], power);
            let ids = solid
                .pieces()
                .filter(|p| p.dynamic)
                .map(|p| p.id)
                .collect::<Vec<_>>();
            (report, ids)
        };
        let left = bodies(-1.75, 0.87, 5.5);
        let right = bodies(1.75, 0.87, 5.5);
        assert!(!left.1.is_empty() && !right.1.is_empty());
        assert_ne!(left.1, right.1);
        assert_eq!(left, bodies(-1.75, 0.87, 5.5));
        assert!(bodies(-1.75, 0.87, 2.0).0.broken_bonds < left.0.broken_bonds);
    }

    #[test]
    fn diagonal_finish_keeps_closed_meshes_inside_the_original_proxies() {
        let asset = cooked();
        let profiles = Profiles::default();
        let mut trimmed = 0;
        for (id, fragment) in asset.fragments.iter().enumerate() {
            let mesh = asset.break_faces(id, fragment, profiles);
            assert!(
                welded_closed(mesh.iter().map(|face| face.points.as_slice())),
                "open fragment {id}"
            );
            assert!(mesh.iter().flat_map(|face| &face.points).all(|p| {
                (0..3).all(|i| (fragment.min[i] - 1e-4..=fragment.max[i] + 1e-4).contains(&p[i]))
            }));
            let caps = mesh
                .iter()
                .filter(|f| f.interior && f.normal.iter().filter(|x| x.abs() > 0.022).count() > 1)
                .count();
            trimmed += usize::from(caps > 0);
        }
        assert!(trimmed > 15);
    }

    #[test]
    fn material_variants_change_geometry_and_response_to_the_same_impact() {
        let project = Path::new(ROOT).parent().unwrap().parent().unwrap();
        let select = |kind| {
            Asset::generate_pair_for_material(project, 5, Some(21), Some(kind)).unwrap()[0].clone()
        };
        let [brick, stone, wood] =
            [Material::Masonry, Material::Stone, Material::Timber].map(select);
        let profiles = Profiles::default();
        let slenderness = |a: &Asset| {
            a.fragments
                .iter()
                .map(|p| (p.max[0] - p.min[0]) / (p.max[1] - p.min[1]))
                .sum::<f32>()
                / a.fragments.len() as f32
        };
        assert_ne!(brick.signature(), stone.signature());
        assert_ne!(stone.signature(), wood.signature());
        assert!(slenderness(&wood) > 1.25 * slenderness(&brick));
        let compare = |asset: &Asset| {
            let mut structure = asset
                .structure([0.0; 3], profiles)
                .unwrap()
                .with_impact_field(asset.seed);
            let impact = structure.fracture([-1.75, 0.87, 0.65], 2.0);
            for p in structure.pieces() {
                assert_eq!(p.material, asset.material());
            }
            (impact.broken_bonds, impact.detached)
        };
        assert!(compare(&brick).1 > 0);
        assert_ne!(compare(&brick), compare(&stone));
        assert!(brick.fragments.iter().enumerate().all(|(id, p)| {
            brick
                .prepare_cut(
                    id,
                    Bounds {
                        min: p.min,
                        max: p.max,
                    }
                    .center(),
                    profiles,
                    2.0,
                )
                .is_none()
        }));
        assert!(
            wood.fragments
                .iter()
                .enumerate()
                .filter_map(|(id, p)| {
                    wood.prepare_cut(
                        id,
                        Bounds {
                            min: p.min,
                            max: p.max,
                        }
                        .center(),
                        profiles,
                        5.5,
                    )
                })
                .any(|split| split.axis == 1)
        );
        let [brick_tag, stone_tag, wood_tag] = [&brick, &stone, &wood]
            .map(|asset| asset.mesh([0.0; 3], profiles, false).0[0][6].fract());
        assert_eq!([brick_tag, stone_tag, wood_tag], [0.0, 0.75, 0.25]);
    }

    #[test]
    fn malformed_cached_asset_cannot_forge_bounds_or_remove_support() {
        let mut asset = cooked();
        asset.fragments[0].max[0] += 0.15;
        assert!(asset.validate().is_err());
        let mut asset = cooked();
        asset.fragments[0].faces.pop();
        assert!(asset.validate().is_err());
        let mut asset = cooked();
        asset.joints.clear();
        assert!(asset.validate().is_err());
    }
}
