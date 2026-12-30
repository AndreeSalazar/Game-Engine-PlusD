//! Conservative caster range culling with explicit vertex motion bounds.
use super::{Mesh, VisibilityRanges, VisibilitySelection};
type ShadowCameraData = [[f32; 4]; 4];

// Chosen from the repeatable RTX 3060 Nieves A/B sweep; override for other scenes.
const DEFAULT_TRIANGLES: usize = 128;

fn parse_size(value: Option<&str>) -> Result<usize, crate::Error> {
    let triangles = match value {
        None => DEFAULT_TRIANGLES,
        Some(v) => v
            .parse::<usize>()
            .map_err(|_| crate::Error::Unsupported("visibility batch triangle count"))?,
    };
    if !matches!(triangles, 64 | 128 | 256 | 512 | 1024 | 2048 | 4096) {
        return Err(crate::Error::Unsupported("visibility batch triangle count"));
    }
    Ok(triangles * 3)
}

pub(super) fn configured_size() -> Result<usize, crate::Error> {
    match std::env::var("PLUSD_VISIBILITY_BATCH_TRIANGLES") {
        Ok(value) => parse_size(Some(&value)),
        Err(std::env::VarError::NotPresent) => parse_size(None),
        Err(_) => Err(crate::Error::Unsupported("visibility batch triangle count")),
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Batch {
    first: u32,
    count: u32,
    lo: [f32; 3],
    hi: [f32; 3],
    bounded: bool,
}

// Matches the position-deformation branches in scene/terrain.vert.
// Unknown or unbounded materials are never rejected by spatial culling.
fn displacement(material: f32) -> Option<[f32; 3]> {
    match material {
        0.0 | 7.0 | 8.0 | 9.0 | 11.0 | 14.0 | 15.0 | 16.0 | 28.0 | 29.0 | 32.0 | 37.0 | 38.0
        | 425.0 | 426.0 | 427.0 | 428.0 | 429.0 | 430.0 | 431.0 | 434.0 | 436.0 | 437.0 | 438.0 => {
            Some([0.0; 3])
        }
        // terrain.vert: maximum anchored crown displacement is 0.21m on X.
        10.0 | 12.0 | 13.0 => Some([0.22, 0.0, 0.0]),
        // Positive fractional atlas flex <=0.5, wind amplitude <=1+0.24+
        // storm*(0.21+0.88*gust) <=2.33, storm clamped to [0,1].
        // winterWindAxis components <=1, so 1.2m covers X and Z.
        17.0 => Some([1.2, 0.0, 1.2]),
        _ => None,
    }
}

// CPU kernel has no shader/material semantics. Unknown or moving material
// always follows the original conservative displacement policy.
fn static_batches(
    vertices: &[[f32; 10]],
    indices: &[u32],
    indices_per_batch: usize,
    backend: plusd_cpu_kernels::bounds::Backend,
) -> Option<(Vec<Batch>, plusd_cpu_kernels::bounds::Backend)> {
    if !vertices.iter().all(|v| displacement(v[6]) == Some([0.; 3])) {
        return None;
    }
    let input = plusd_cpu_kernels::bounds::Indexed::new(vertices, indices).ok()?;
    let (bounds, actual) = input.reduce(indices_per_batch, backend).ok()?;
    let batches = bounds
        .into_iter()
        .enumerate()
        .map(|(i, b)| {
            let first = i * indices_per_batch;
            Batch {
                first: first as u32,
                count: (indices.len() - first).min(indices_per_batch) as u32,
                lo: b.lo,
                hi: b.hi,
                bounded: true,
            }
        })
        .collect();
    Some((batches, actual))
}
#[test]
fn static_numerical_bounds_preserve_legacy_and_reject_wind() {
    let mut v = (0..9)
        .map(|i| [i as f32, -(i as f32), -0., 0., 1., 0., 438., 1., 1., 1.])
        .collect::<Vec<_>>();
    let i = (0..27).map(|i| (i % 9) as u32).collect::<Vec<_>>();
    let expected = build(&v, &i, 9);
    for backend in [
        plusd_cpu_kernels::bounds::Backend::Rust,
        plusd_cpu_kernels::bounds::Backend::Nasm,
    ] {
        let (actual, _) = static_batches(&v, &i, 9, backend).unwrap();
        assert_eq!(expected.len(), actual.len());
        for (a, b) in expected.iter().zip(actual) {
            assert_eq!(
                (a.first, a.count, a.lo, a.hi, a.bounded),
                (b.first, b.count, b.lo, b.hi, b.bounded)
            );
        }
    }
    v[0][6] = 17.;
    assert!(static_batches(&v, &i, 9, plusd_cpu_kernels::bounds::Backend::Nasm).is_none());
    v[0][6] = 12345.;
    assert!(static_batches(&v, &i, 9, plusd_cpu_kernels::bounds::Backend::Nasm).is_none());
}
pub(super) fn build(
    vertices: &[[f32; 10]],
    indices: &[u32],
    indices_per_batch: usize,
) -> Vec<Batch> {
    debug_assert!(indices_per_batch > 0 && indices_per_batch.is_multiple_of(3));
    if indices.len() <= indices_per_batch {
        return Vec::new();
    }
    let audit = std::env::var_os("PLUSD_CPU_BOUNDS_AUDIT").is_some();
    let start = audit.then(std::time::Instant::now);
    let mode = std::env::var("PLUSD_CPU_BOUNDS").unwrap_or_default();
    if matches!(mode.as_str(), "rust" | "nasm")
        && let Some((batches, actual)) = static_batches(
            vertices,
            indices,
            indices_per_batch,
            if mode == "nasm" {
                plusd_cpu_kernels::bounds::Backend::Nasm
            } else {
                plusd_cpu_kernels::bounds::Backend::Rust
            },
        )
    {
        if let Some(t) = start {
            eprintln!(
                "C07_CPU_BOUNDS mode={actual:?} vertices={} indices={} elapsed_ns={}",
                vertices.len(),
                indices.len(),
                t.elapsed().as_nanos()
            );
        }
        return batches;
    }
    let batches: Vec<_> = indices
        .chunks(indices_per_batch)
        .enumerate()
        .map(|(i, chunk)| {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            let mut bounded = true;
            for &index in chunk {
                let vertex = vertices[index as usize]; // already validated by Mesh::new_with_uv
                let pad = match displacement(vertex[6]) {
                    Some(pad) => pad,
                    None => {
                        bounded = false;
                        [0.; 3]
                    }
                };
                for axis in 0..3 {
                    lo[axis] = lo[axis].min(vertex[axis] - pad[axis]);
                    hi[axis] = hi[axis].max(vertex[axis] + pad[axis]);
                }
            }
            Batch {
                first: (i * indices_per_batch) as u32,
                count: chunk.len() as u32,
                lo,
                hi,
                bounded,
            }
        })
        .collect();
    if let Some(t) = start {
        eprintln!(
            "C07_CPU_BOUNDS mode=Legacy vertices={} indices={} elapsed_ns={}",
            vertices.len(),
            indices.len(),
            t.elapsed().as_nanos()
        );
    }
    if batches.iter().any(|batch| batch.bounded) {
        batches
    } else {
        Vec::new()
    }
}
#[derive(PartialEq, Eq)]
enum Coverage {
    Outside,
    Partial,
    Inside,
}

impl Batch {
    #[cfg(test)]
    fn visible(&self, camera: &ShadowCameraData) -> bool {
        self.coverage(camera) != Coverage::Outside
    }

    fn coverage(&self, camera: &ShadowCameraData) -> Coverage {
        if !self.bounded || camera.iter().flatten().any(|v| !v.is_finite()) {
            return Coverage::Partial;
        }
        // Compute conservative intervals in light space; no center-only test.
        // Padding accounts for the GPU's f32 position/projection arithmetic.
        let center: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(self.lo[i]) + f64::from(self.hi[i])) * 0.5 - f64::from(camera[0][i])
        });
        let half: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(self.hi[i]) - f64::from(self.lo[i])) * 0.5
                + (f64::from(
                    self.lo[i]
                        .abs()
                        .max(self.hi[i].abs())
                        .max(camera[0][i].abs()),
                ) * 1e-6)
                    .max(0.05)
        });
        let interval = |axis: usize| {
            let c: f64 = (0..3).map(|i| center[i] * f64::from(camera[axis][i])).sum();
            let r: f64 = (0..3)
                .map(|i| half[i] * f64::from(camera[axis][i].abs()))
                .sum();
            (c - r, c + r)
        };
        let (xmin, xmax) = interval(1);
        let (ymin, ymax) = interval(2);
        let (zmin, zmax) = interval(3);
        let far = f64::from(camera[3][3]);
        let near = f64::from(camera[2][3]).max(0.0);
        if zmax < near || zmin > far {
            return Coverage::Outside;
        }
        let mut fully_inside = zmin >= near && zmax <= far;
        if camera[2][3] < 0.0 {
            let radius = f64::from(camera[1][3]);
            return if xmin > radius || xmax < -radius || ymin > radius || ymax < -radius {
                Coverage::Outside
            } else if fully_inside
                && xmin >= -radius
                && xmax <= radius
                && ymin >= -radius
                && ymax <= radius
            {
                Coverage::Inside
            } else {
                Coverage::Partial
            };
        }
        // Test each actual side plane, preserving the correlation between
        // depth and lateral position. Never reject a box crossing a plane.
        let aspect = f64::from(camera[0][3]);
        let focal = f64::from(camera[1][3]);
        if !(aspect.is_finite() && aspect > 0.0 && focal.is_finite() && focal > 0.0) {
            return Coverage::Partial;
        }
        for (axis, scale) in [(1, aspect / focal), (2, 1.0 / focal)] {
            for sign in [-1.0, 1.0] {
                let normal: [f64; 3] = std::array::from_fn(|i| {
                    scale * f64::from(camera[3][i]) + sign * f64::from(camera[axis][i])
                });
                let middle: f64 = (0..3).map(|i| center[i] * normal[i]).sum();
                let radius: f64 = (0..3).map(|i| half[i] * normal[i].abs()).sum();
                if middle + radius < 0.0 {
                    return Coverage::Outside;
                }
                fully_inside &= middle - radius >= 0.0;
            }
        }
        if fully_inside {
            Coverage::Inside
        } else {
            Coverage::Partial
        }
    }
}

use plusd_cpu_kernels::frustum;
struct Frustum<'a> {
    camera: &'a ShadowCameraData,
    prepared: Option<frustum::Prepared>,
    audit: bool,
    audited: std::cell::Cell<usize>,
}
impl<'a> Frustum<'a> {
    fn new(camera: &'a ShadowCameraData) -> Self {
        static MODE: std::sync::OnceLock<(Option<frustum::Backend>, bool)> =
            std::sync::OnceLock::new();
        let (mode, audit) = *MODE.get_or_init(|| {
            (
                match std::env::var("PLUSD_CPU_FRUSTUM").as_deref() {
                    Ok("rust") => Some(frustum::Backend::Rust),
                    Ok("nasm") => Some(frustum::Backend::Nasm),
                    _ => None,
                },
                std::env::var_os("PLUSD_CPU_FRUSTUM_AUDIT").is_some(),
            )
        });
        let prepared = mode.and_then(|m| frustum::Prepared::new(*camera, m));
        Self {
            camera,
            prepared,
            audit,
            audited: std::cell::Cell::new(0),
        }
    }
    fn coverage(&self, b: &Batch) -> Coverage {
        if let Some(p) = &self.prepared
            && b.bounded
            && let Some(result) = p.coverage(b.lo, b.hi)
        {
            let actual = match result {
                frustum::Coverage::Outside => Coverage::Outside,
                frustum::Coverage::Partial => Coverage::Partial,
                frustum::Coverage::Inside => Coverage::Inside,
            };
            if self.audit {
                self.audited.set(self.audited.get() + 1);
                let reference = b.coverage(self.camera);
                if actual != reference {
                    eprintln!("C07_CPU_FRUSTUM_MISMATCH backend={:?}", p.backend());
                    return reference;
                }
            }
            actual
        } else {
            b.coverage(self.camera)
        }
    }
    fn visible(&self, b: &Batch) -> bool {
        self.coverage(b) != Coverage::Outside
    }
    fn report(&self, tested: usize) {
        if self.audit
            && let Some(p) = &self.prepared
        {
            eprintln!(
                "C07_CPU_FRUSTUM backend={:?} tested={tested} audited={}",
                p.backend(),
                self.audited.get()
            );
        }
    }
}

pub(crate) fn vector_mode() -> u8 {
    match std::env::var("PLUSD_VECTOR_LANTERN").as_deref() {
        Ok("1") => 1,
        Ok("2") => 2,
        Ok("3") => 3,
        Ok("4") => 4,
        Ok("5") => 5,
        Ok("6") => 6,
        Ok("7") => 7,
        Ok("8") => 8,
        Ok("9") => 9,
        Ok("10") => 10,
        Ok("11") => 11,
        Ok("12") => 12,
        _ => 0,
    }
}

// First level of the Vector Lantern: immutable aggregate bounds in draw order.
// A parent can reject the entire subtree; uncertain children keep their parent
// open. The escape index makes traversal iterative, with no draw reordering.
#[derive(Debug, Clone, Copy)]
pub(super) struct VectorNode {
    bound: Batch,
    escape: usize,
    begin: usize,
    len: usize,
}

fn admitted(
    batches: &[Batch],
    static_mesh: bool,
    fresh_residency: bool,
    mode: u8,
) -> Option<usize> {
    match mode {
        1 => Some(1),
        2 if static_mesh
            && batches.len() >= 32
            && batches.iter().filter(|b| b.bounded).count()
                >= batches.len() - batches.len() / 8 =>
        {
            Some(8)
        }
        3..=12
            if static_mesh
                && fresh_residency
                && batches.len() >= 128
                && batches.iter().all(|b| b.bounded) =>
        {
            Some(8)
        }
        _ => None,
    }
}

pub(super) fn gpu_atlas(batches: &[Batch], capacity: u32) -> Option<Vec<[u32; 12]>> {
    if !(128..=4096).contains(&batches.len()) {
        return None;
    }
    let mut next = 0;
    let mut out = Vec::with_capacity(batches.len());
    for b in batches {
        if !b.bounded
            || b.first != next
            || b.count == 0
            || !b.count.is_multiple_of(3)
            || b.first
                .checked_add(b.count)
                .is_none_or(|end| end > capacity)
            || (0..3).any(|a| !b.lo[a].is_finite() || !b.hi[a].is_finite() || b.lo[a] > b.hi[a])
        {
            return None;
        }
        next = b.first + b.count;
        let mut words = [0; 12];
        for a in 0..3 {
            words[a] = b.lo[a].to_bits();
            words[4 + a] = b.hi[a].to_bits();
        }
        words[8] = b.first;
        words[9] = b.count;
        words[10] = 1;
        out.push(words);
    }
    (next == capacity).then_some(out)
}

pub(super) fn adaptive_hierarchy(
    batches: &[Batch],
    static_mesh: bool,
    fresh_residency: bool,
) -> Vec<VectorNode> {
    let mode = vector_mode();
    let nodes = admitted(batches, static_mesh, fresh_residency, mode)
        .map_or_else(Vec::new, |leaf| hierarchy(batches, leaf));
    if !nodes.is_empty() && std::env::var_os("PLUSD_VECTOR_STATS").is_some() {
        eprintln!(
            "PlusD LV: mode={mode} leaves={} nodes={} static={static_mesh}",
            batches.len(),
            nodes.len()
        );
    }
    nodes
}

fn hierarchy(batches: &[Batch], leaf_limit: usize) -> Vec<VectorNode> {
    fn build(batches: &[Batch], nodes: &mut Vec<VectorNode>, begin: usize, leaf_limit: usize) {
        let i = nodes.len();
        let mut bound = batches[0];
        for b in &batches[1..] {
            for axis in 0..3 {
                bound.lo[axis] = bound.lo[axis].min(b.lo[axis]);
                bound.hi[axis] = bound.hi[axis].max(b.hi[axis]);
            }
            bound.count += b.count;
            bound.bounded &= b.bounded;
        }
        let leaf = batches.len() <= leaf_limit;
        nodes.push(VectorNode {
            bound,
            escape: 0,
            begin,
            len: if leaf { batches.len() } else { 0 },
        });
        if !leaf {
            let mid = batches.len() / 2;
            build(&batches[..mid], nodes, begin, leaf_limit);
            build(&batches[mid..], nodes, begin + mid, leaf_limit);
        }
        nodes[i].escape = nodes.len();
    }
    let mut nodes = Vec::new();
    if !batches.is_empty() {
        build(batches, &mut nodes, 0, leaf_limit);
    }
    nodes
}

fn append_range(result: &mut Vec<(u32, u32)>, batch: &Batch) {
    if let Some((first, count)) = result.last_mut()
        && *first + *count == batch.first
    {
        *count += batch.count;
    } else {
        result.push((batch.first, batch.count));
    }
}

fn vector_ranges(
    nodes: &[VectorNode],
    batches: &[Batch],
    camera: &ShadowCameraData,
) -> (Vec<(u32, u32)>, usize) {
    let mut result = Vec::new();
    let frustum = Frustum::new(camera);
    let mut i = 0;
    let mut tested = 0;
    while let Some(node) = nodes.get(i) {
        tested += 1;
        match frustum.coverage(&node.bound) {
            Coverage::Outside => i = node.escape,
            Coverage::Inside => {
                append_range(&mut result, &node.bound);
                i = node.escape;
            }
            Coverage::Partial => {
                if node.len == 1 {
                    append_range(&mut result, &node.bound);
                } else if node.len > 1 {
                    for batch in &batches[node.begin..node.begin + node.len] {
                        tested += 1;
                        if frustum.visible(batch) {
                            append_range(&mut result, batch);
                        }
                    }
                }
                i += 1;
            }
        }
    }
    frustum.report(tested);
    (result, tested)
}

fn ranges(batches: &[Batch], camera: &ShadowCameraData) -> Vec<(u32, u32)> {
    let mut result: Vec<(u32, u32)> = Vec::new();
    let frustum = Frustum::new(camera);
    for batch in batches.iter().filter(|batch| frustum.visible(batch)) {
        append_range(&mut result, batch);
    }
    frustum.report(batches.len());
    result
}

impl Mesh {
    pub(crate) fn optical_minimum(
        &self,
        camera: &ShadowCameraData,
        blockers: &[crate::vector_occlusion::SolidBox],
    ) -> Vec<(u32, u32)> {
        let eye = std::array::from_fn(|i| f64::from(camera[0][i]));
        let forward = std::array::from_fn(|i| f64::from(camera[3][i]));
        let near = f64::from(camera[2][3]);
        let mut result = Vec::new();
        let frustum = Frustum::new(camera);
        for batch in &self.shadow_batches {
            if frustum.visible(batch)
                && !(batch.bounded
                    && blockers.iter().any(|b| {
                        b.covers(
                            eye,
                            forward,
                            near,
                            batch.lo.map(f64::from),
                            batch.hi.map(f64::from),
                        )
                    }))
            {
                append_range(&mut result, batch);
            }
        }
        frustum.report(self.shadow_batches.len());
        result
    }

    pub(crate) fn visible_ranges(
        &self,
        camera: &ShadowCameraData,
        vector: u8,
    ) -> Option<VisibilitySelection> {
        if self.shadow_batches.is_empty() || self.index_window.is_some() {
            return None;
        }
        let available = self.shadow_batches.len();
        let mut plan = if matches!(vector, 4..=12) {
            self.vector_plan
                .as_ref()
                .map(|p| p.borrow_mut())
                .filter(|p| {
                    p.header.valid_for(
                        self.shadow_id,
                        self.count,
                        available,
                        self.vector_nodes.len(),
                    )
                })
        } else {
            None
        };
        let key = plan
            .as_ref()
            .and_then(|_| super::vector_plan::camera_key(camera));
        if let (Some(plan), Some(key)) = (plan.as_ref(), key)
            && let Some(cached) = plan.cached(key)
        {
            return Some(cached);
        }
        let hierarchical = if matches!(vector, 4..=12) {
            plan.as_mut()
                .is_some_and(|p| key.is_some() && p.hierarchical())
        } else {
            vector != 0 && !self.vector_nodes.is_empty()
        };
        let (ranges, tested) = if hierarchical {
            vector_ranges(&self.vector_nodes, &self.shadow_batches, camera)
        } else {
            (ranges(&self.shadow_batches, camera), available)
        };
        let selection = VisibilitySelection {
            ranges: if key.is_some() {
                VisibilityRanges::Resident(ranges.into())
            } else {
                VisibilityRanges::Direct(ranges)
            },
            tested,
            available,
            hierarchical,
            reused: false,
        };
        if let (Some(plan), Some(key)) = (plan.as_mut(), key) {
            plan.publish(key, &selection);
        }
        Some(selection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(ortho: bool) -> ShadowCameraData {
        [
            [0., 0., 0., 1.],
            [1., 0., 0., if ortho { 2. } else { 1. }],
            [0., 1., 0., if ortho { -1. } else { 0.1 }],
            [0., 0., 1., 10.],
        ]
    }

    #[test]
    fn prepared_culling_matches_production_oracle() {
        for angle in 0..360 {
            let a = (angle as f32).to_radians();
            let mut c = camera(false);
            c[1] = [a.cos(), 0., a.sin(), 1.2];
            c[3] = [-a.sin(), 0., a.cos(), 150.];
            for mode in [frustum::Backend::Rust, frustum::Backend::Nasm] {
                let prepared = Frustum {
                    camera: &c,
                    prepared: frustum::Prepared::new(c, mode),
                    audit: false,
                    audited: std::cell::Cell::new(0),
                };
                for i in -128..128 {
                    let x = i as f32 * 0.125;
                    let b = Batch {
                        first: 0,
                        count: 3,
                        lo: [x, -0.1, 0.1],
                        hi: [x + 0.025, 0.1, 10.],
                        bounded: i % 17 != 0,
                    };
                    assert!(prepared.coverage(&b) == b.coverage(&c));
                }
            }
        }
    }
    #[test]
    fn bounds_intersecting_frustum_are_kept_even_with_center_outside() {
        let across = Batch {
            first: 0,
            count: 3,
            lo: [-1., -1., 1.],
            hi: [20., 1., 4.],
            bounded: true,
        };
        let right = Batch {
            first: 3,
            count: 3,
            lo: [12., 0., 2.],
            hi: [14., 1., 3.],
            bounded: true,
        };
        let back = Batch {
            first: 6,
            count: 3,
            lo: [-1., -1., -3.],
            hi: [1., 1., -2.],
            bounded: true,
        };
        for mode in [true, false] {
            let c = camera(mode);
            assert!(across.visible(&c));
            assert!(!right.visible(&c));
            assert!(!back.visible(&c));
        }
    }

    #[test]
    fn diagonal_camera_rejects_correlated_outside_box_and_keeps_crossing() {
        let mut c = camera(false);
        let a = std::f32::consts::FRAC_1_SQRT_2;
        c[1] = [a, 0., a, 1.];
        c[3] = [-a, 0., a, 20.];
        let mut b = Batch {
            first: 0,
            count: 3,
            lo: [1., -0.1, 3.],
            hi: [2., 0.1, 10.],
            bounded: true,
        };
        assert!(!b.visible(&c));
        b.lo[0] = -0.5;
        assert!(b.visible(&c));
        b.lo[0] = 1.;
        c[1][3] = f32::NAN;
        assert!(b.visible(&c));
    }

    #[test]
    fn visible_ranges_are_coalesced_without_reordering() {
        let b = |first, x| Batch {
            first,
            count: 3,
            lo: [x, 0., 1.],
            hi: [x + 0.1, 1., 2.],
            bounded: true,
        };
        let batches = [b(0, 0.), b(3, 0.), b(6, 9.), b(9, 0.)];
        assert_eq!(ranges(&batches, &camera(true)), vec![(0, 6), (9, 3)]);
    }

    #[test]
    fn vector_hierarchy_matches_flat_draw_order_and_skips_subtrees() {
        let batches: Vec<_> = (0..128)
            .map(|i| {
                let x = if i < 64 { 40.0 + i as f32 } else { 0.0 };
                Batch {
                    first: i * 3,
                    count: 3,
                    lo: [x, -0.2, 1.],
                    hi: [x + 0.1, 0.2, 2.],
                    bounded: true,
                }
            })
            .collect();
        let nodes = hierarchy(&batches, 1);
        let c = camera(false);
        let (actual, tested) = vector_ranges(&nodes, &batches, &c);
        assert_eq!(actual, ranges(&batches, &c));
        // The left half is skipped as a single node; no individual leaf tested.
        assert!(!nodes[1].bound.visible(&c));
        assert_eq!(nodes[1].escape, 128);
        assert_eq!(tested, 3); // root, outside left, fully inside right
        for angle in 0..360 {
            let a = (angle as f32).to_radians();
            let mut c = camera(false);
            c[1] = [a.cos(), 0., a.sin(), 1.];
            c[3] = [-a.sin(), 0., a.cos(), 200.];
            assert_eq!(vector_ranges(&nodes, &batches, &c).0, ranges(&batches, &c));
        }
        assert_eq!(admitted(&batches, true, true, 2), Some(8));
        assert_eq!(admitted(&batches, false, true, 2), None);
        assert_eq!(admitted(&batches[..16], true, true, 2), None);
        assert_eq!(admitted(&batches, true, true, 0), None);
        assert_eq!(admitted(&batches, true, true, 3), Some(8));
        assert_eq!(admitted(&batches, true, false, 3), None);
        assert_eq!(admitted(&batches[..51], true, true, 3), None);
        let coarse = hierarchy(&batches, 8);
        assert_eq!(coarse.len(), 31);
        for angle in 0..360 {
            let a = (angle as f32).to_radians();
            let mut c = camera(false);
            c[1] = [a.cos(), 0., a.sin(), 1.];
            c[3] = [-a.sin(), 0., a.cos(), 200.];
            assert_eq!(vector_ranges(&coarse, &batches, &c).0, ranges(&batches, &c));
        }
        let mut uncertain = batches;
        uncertain[0].bounded = false;
        let nodes = hierarchy(&uncertain, 1);
        assert!(!nodes[0].bound.bounded);
        assert_eq!(
            vector_ranges(&nodes, &uncertain, &c).0,
            ranges(&uncertain, &c)
        );
        assert_eq!(
            vector_ranges(&nodes, &uncertain, &c).0.first(),
            Some(&(0, 3))
        );
    }

    #[test]
    fn gpu_atlas_requires_full_ordered_bounded_index_coverage() {
        let mut batches: Vec<_> = (0..128)
            .map(|i| Batch {
                first: i * 3,
                count: 3,
                lo: [0.; 3],
                hi: [1.; 3],
                bounded: true,
            })
            .collect();
        let atlas = gpu_atlas(&batches, 384).unwrap();
        assert_eq!(atlas.len(), 128);
        assert_eq!(&atlas[127][8..], &[381, 3, 1, 0]);
        assert!(gpu_atlas(&batches, 387).is_none());
        batches[1].first = 0;
        assert!(gpu_atlas(&batches, 384).is_none());
        batches[1].first = 3;
        batches[1].bounded = false;
        assert!(gpu_atlas(&batches, 384).is_none());
    }

    #[test]
    fn batch_size_is_bounded_and_preserves_triangles() {
        assert_eq!(parse_size(None).unwrap(), DEFAULT_TRIANGLES * 3);
        for n in ["64", "128", "256", "512", "1024", "2048", "4096"] {
            let size = parse_size(Some(n)).unwrap();
            assert!(size.is_multiple_of(3));
        }
        for n in ["0", "-256", "100", "99999999", "bad"] {
            assert!(parse_size(Some(n)).is_err());
        }
    }

    #[test]
    fn known_geometry_and_wind_are_bounded_unknown_keeps_full_range() {
        let mut vertices = vec![[0.; 10]; 3];
        for vertex in &mut vertices {
            vertex[6] = 16.;
        }
        let size = DEFAULT_TRIANGLES * 3;
        let indices = (0..size + 3).map(|i| (i % 3) as u32).collect::<Vec<_>>();
        let batches = build(&vertices, &indices, size);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[1].count, 3);
        vertices[1][6] = 17.;
        let wind = build(&vertices, &indices, size);
        assert!(wind.iter().all(|b| b.bounded));
        assert!(wind[0].lo[0] <= -1.2 && wind[0].hi[2] >= 1.2);
        vertices[1][6] = 33.; // hinged door: keep any batch that contains it
        assert!(build(&vertices, &indices, size).is_empty());
        let unknown = Batch {
            first: 0,
            count: 3,
            lo: [50., 50., 50.],
            hi: [51., 51., 51.],
            bounded: false,
        };
        assert!(unknown.visible(&camera(true)));
    }
}
