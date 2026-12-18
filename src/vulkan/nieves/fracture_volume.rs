//! Bounded, deterministic Voronoi clipping of a closed convex fragment in XYZ.
//! All geometry and hulls are prepared before changing any existing piece ID.
use super::{Asset, Fragment, Point, Surface, append_fragment, cross, dot, mix, mix_seed, sub};
use plusd_destruction::{Bounds, CookedPiece, Face, MAX_PIECES, Profiles, RigidHull, clip_convex};

const MIN_EXTENT: f32 = 0.031;
const CAP_SLOP: f32 = 0.00013;
const MAX_ATTEMPTS: u32 = 14;

#[derive(Clone, Copy)]
struct Plane {
    n: Point,
    d: f32,
}
impl Plane {
    fn flipped(self) -> Self {
        Self {
            n: self.n.map(|v| -v),
            d: -self.d,
        }
    }
    fn from_sites(a: Point, b: Point, metric: Point) -> Option<Self> {
        let n: Point = std::array::from_fn(|i| (b[i] - a[i]) * metric[i]);
        let len = dot(n, n).sqrt();
        if len < 1e-5 {
            return None;
        }
        let n = n.map(|v| v / len);
        Some(Self {
            n,
            d: dot(n, std::array::from_fn(|i| (a[i] + b[i]) * 0.5)),
        })
    }
    fn face_of(self, part: &Fragment) -> Option<&super::Polygon> {
        part.faces.iter().find(|f| {
            f.inside
                && dot(self.n, f.normal) > 0.998
                && f.points
                    .iter()
                    .all(|&p| (dot(p, self.n) - self.d).abs() <= CAP_SLOP)
        })
    }
    fn array(self) -> [f32; 4] {
        [self.n[0], self.n[1], self.n[2], self.d]
    }
}

pub(in super::super) struct VolumeCut {
    parent: usize,
    fragments: Vec<Fragment>,
    hulls: Vec<RigidHull>,
    sites: Vec<Point>,
    seed: u32,
    before: f32,
    cap_pairs: usize,
    depth_cap_pairs: usize,
    oblique_cap_pairs: usize,
    depth_cells: usize,
}
impl VolumeCut {
    pub(in super::super) fn physics(&self, origin: Point) -> Option<Vec<(CookedPiece, RigidHull)>> {
        if origin.iter().any(|v| !v.is_finite()) {
            return None;
        }
        Some(
            self.fragments
                .iter()
                .zip(&self.hulls)
                .map(|(f, hull)| {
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
                        hull.clone(),
                    )
                })
                .collect(),
        )
    }
}

fn as_faces(frag: &Fragment) -> Vec<Face> {
    frag.faces
        .iter()
        .map(|f| Face {
            points: f.points.clone(),
            normal: f.normal,
            interior: f.inside,
        })
        .collect()
}

fn hull(frag: &Fragment) -> Option<RigidHull> {
    // RigidHull centres the vertices around these same rest coordinates.
    RigidHull::from_faces(
        &as_faces(frag),
        Bounds {
            min: frag.min,
            max: frag.max,
        },
    )
}

fn random(key: u32) -> f32 {
    (mix_seed(key) >> 8) as f32 / 16_777_216.0
}

fn site_cloud(key: u32, count: usize, hit: Point, min: Point, max: Point) -> Option<Vec<Point>> {
    let span = sub(max, min);
    let normalized: Point = std::array::from_fn(|i| ((hit[i] - min[i]) / span[i]).clamp(0.0, 1.0));
    // Pull the anchor towards the hit without allowing empty wall-edge cells.
    let anchor: Point =
        std::array::from_fn(|i| mix(0.5, normalized[i], if i == 2 { 0.41 } else { 0.33 }));
    let phase = random(key) * std::f32::consts::TAU;
    let mut pts = Vec::with_capacity(count);
    pts.push(anchor);
    for k in 0..count - 1 {
        let r = mix_seed(key.wrapping_add((k as u32 + 1).wrapping_mul(0xa24b_aed5)));
        let phi = phase
            + std::f32::consts::TAU * k as f32 / (count - 1) as f32
            + mix(-0.29, 0.29, random(r ^ 17));
        let radial = mix(0.32, 0.46, random(r ^ 41));
        let (s, c) = phi.sin_cos();
        let dz = if k % 2 == 0 { 0.30 } else { -0.30 };
        pts.push([
            (anchor[0] + c * radial).clamp(0.09, 0.91),
            (anchor[1] + s * radial).clamp(0.09, 0.91),
            (0.5 + dz + mix(-0.09, 0.09, random(r ^ 73))).clamp(0.10, 0.90),
        ]);
    }
    // Non-coplanarity in normalized space; planar sites are never accepted.
    let a = sub(pts[1], pts[0]);
    let b = sub(pts[2], pts[0]);
    if !pts
        .iter()
        .skip(3)
        .any(|&p| dot(cross(a, b), sub(p, pts[0])).abs() > 0.012)
    {
        return None;
    }
    Some(
        pts.into_iter()
            .map(|p| std::array::from_fn(|i| min[i] + p[i] * span[i]))
            .collect(),
    )
}

fn polygon_area(points: &[Point], n: Point) -> f32 {
    let a = points[0];
    points[1..]
        .windows(2)
        .map(|pair| dot(n, cross(sub(pair[0], a), sub(pair[1], a))))
        .sum::<f32>()
        * 0.5
}

fn contains_polygon(a: &[Point], b: &[Point], n: Point) -> bool {
    a.iter().zip(a.iter().cycle().skip(1)).all(|(&p, &q)| {
        let edge = sub(q, p);
        let slop = CAP_SLOP * dot(edge, edge).sqrt();
        b.iter().all(|&x| dot(cross(edge, sub(x, p)), n) >= -slop)
    })
}

fn cap_pairs(parts: &[Fragment], planes: &[Vec<Option<Plane>>]) -> Option<[usize; 3]> {
    let mut stats = [0; 3];
    for i in 0..parts.len() {
        for j in i + 1..parts.len() {
            let plane = planes[i][j]?;
            match (plane.face_of(&parts[i]), plane.flipped().face_of(&parts[j])) {
                (None, None) => {}
                (Some(a), Some(b)) => {
                    let aa = polygon_area(&a.points, a.normal);
                    let ab = polygon_area(&b.points, b.normal);
                    if aa.min(ab) <= 1e-7
                        || (aa - ab).abs() > 0.000001 + aa.max(ab) * 0.002
                        || !contains_polygon(&a.points, &b.points, a.normal)
                        || !contains_polygon(&b.points, &a.points, b.normal)
                    {
                        return None;
                    }
                    stats[0] += 1;
                    stats[1] += usize::from(plane.n[2].abs() >= 0.19);
                    stats[2] +=
                        usize::from(plane.n.iter().filter(|&&v| v.abs() >= 0.11).count() >= 2);
                }
                _ => return None,
            }
        }
    }
    Some(stats)
}

impl Asset {
    pub(in super::super) fn rigid_hulls(&self) -> Option<Vec<RigidHull>> {
        self.fragments.iter().map(hull).collect()
    }

    pub(in super::super) fn prepare_volumes(
        &self,
        parent: usize,
        local_hit: Point,
        profiles: Profiles,
        power: f32,
        variation: u32,
    ) -> Option<VolumeCut> {
        let p = self.fragments.get(parent)?;
        let profile = profiles.for_material(self.material());
        if profile.cuts == 0
            || !(profile.chip_at * self.material.chip_multiplier()..=8.0).contains(&power)
            || local_hit.iter().any(|v| !v.is_finite())
        {
            return None;
        }
        let span = sub(p.max, p.min);
        if span[0].min(span[1]) < 0.21 || span[2] < 0.10 || p.volume < 0.026 {
            return None;
        }
        // Relative material cost in normalized local X/Y/Z. The low X penalty
        // on timber encourages fracture planes that preserve its X-oriented fibres.
        let (count, material_metric) = match self.material {
            Surface::Wood => (4 + usize::from(power >= 6.25), [0.16, 1.0, 0.77]),
            Surface::Stone => (6 + usize::from(power >= 6.25), [1.0, 1.0, 1.16]),
            _ => (5 + usize::from(power >= 6.25), [0.91, 1.0, 0.85]),
        };
        let count = count.min(MAX_PIECES.saturating_sub(self.fragments.len()) + 1);
        if count < 4 {
            return None;
        }
        let metric = std::array::from_fn(|i| material_metric[i] / (span[i] * span[i]));
        let base = as_faces(p);
        // Millimetre quantization stabilizes repeat captures against floating-point noise.
        let hit_ticks = std::array::from_fn::<_, 3, _>(|i| (local_hit[i] * 192.0).round() as i32);
        let hit = hit_ticks.map(|v| v as f32 / 192.0);
        let seed = self.seed
            ^ variation.wrapping_mul(0xc2b2_ae35)
            ^ (parent as u32).wrapping_mul(0x9e37_79b9)
            ^ (hit_ticks[0] as u32).rotate_left(9)
            ^ (hit_ticks[1] as u32).rotate_left(18)
            ^ (hit_ticks[2] as u32).wrapping_mul(0x85eb_ca6b);
        for attempt in 0..MAX_ATTEMPTS {
            let seed = mix_seed(seed.wrapping_add(attempt.wrapping_mul(0x85eb_ca6b)));
            let Some(sites) = site_cloud(seed, count, hit, p.min, p.max) else {
                continue;
            };
            let mut planes = vec![vec![None; count]; count];
            for i in 0..count {
                for j in i + 1..count {
                    let plane = Plane::from_sites(sites[i], sites[j], metric);
                    planes[i][j] = plane;
                    planes[j][i] = plane.map(Plane::flipped);
                }
            }
            let mut fragments = Vec::with_capacity(count);
            'cell: for (i, row) in planes.iter().enumerate() {
                let mut faces = base.clone();
                let mut fresh = Vec::with_capacity(count - 1);
                for (j, plane) in row.iter().enumerate() {
                    if i == j {
                        continue;
                    }
                    let Some(plane) = plane else {
                        break 'cell;
                    };
                    clip_convex(&mut faces, plane.n, plane.d);
                    if faces.is_empty() {
                        break 'cell;
                    }
                    fresh.push(plane.array());
                }
                if append_fragment(&mut fragments, faces, false).is_err() {
                    break;
                }
                let frag = fragments.last_mut().expect("appended cell");
                if !(p.volume * 0.025..p.volume * 0.71).contains(&frag.volume)
                    || (0..3).any(|axis| {
                        frag.max[axis] - frag.min[axis] < MIN_EXTENT
                            || frag.min[axis] < p.min[axis] - CAP_SLOP
                            || frag.max[axis] > p.max[axis] + CAP_SLOP
                    })
                {
                    fragments.pop();
                    break;
                }
                frag.live_planes.clone_from(&p.live_planes);
                frag.oblique_planes.clone_from(&p.oblique_planes);
                frag.spatial_planes.clone_from(&p.spatial_planes);
                frag.spatial_planes.extend(fresh);
            }
            if fragments.len() != count {
                continue;
            }
            let volume = fragments.iter().map(|f| f.volume).sum::<f32>();
            if (volume - p.volume).abs() > p.volume * 0.001 {
                continue;
            }
            let Some([cap_pairs, depth_cap_pairs, oblique_cap_pairs]) =
                cap_pairs(&fragments, &planes)
            else {
                continue;
            };
            let depth_cells = fragments
                .iter()
                .filter(|f| f.max[2] - f.min[2] < span[2] * 0.92)
                .count();
            if cap_pairs < count - 1
                || depth_cap_pairs < 2
                || oblique_cap_pairs < 2
                || depth_cells < 2
            {
                continue;
            }
            let Some(hulls) = fragments.iter().map(hull).collect() else {
                continue;
            };
            return Some(VolumeCut {
                parent,
                fragments,
                hulls,
                sites,
                seed,
                before: p.volume,
                cap_pairs,
                depth_cap_pairs,
                oblique_cap_pairs,
                depth_cells,
            });
        }
        None
    }

    pub(in super::super) fn commit_volumes(
        &mut self,
        cut: VolumeCut,
        ids: &[usize],
    ) -> serde_json::Value {
        let volumes: Vec<_> = cut.fragments.iter().map(|f| f.volume).collect();
        assert_eq!(ids.len(), cut.fragments.len());
        assert_eq!(ids.first().copied(), Some(cut.parent));
        for (i, &id) in ids[1..].iter().enumerate() {
            assert_eq!(id, self.fragments.len() + i);
        }
        for (id, child) in ids.iter().copied().zip(cut.fragments) {
            if id == cut.parent {
                self.fragments[id] = child;
            } else {
                self.fragments.push(child);
            }
        }
        serde_json::json!({
            "mode":"voronoi_xyz","parent":cut.parent,"children":ids,
            "seed":cut.seed,"cell_sites_xyz":cut.sites,
            "source_volume_m3":cut.before,"child_volumes_m3":volumes,
            "cap_pairs":cut.cap_pairs,"depth_cap_pairs":cut.depth_cap_pairs,
            "oblique_cap_faces":cut.oblique_cap_pairs*2,"depth_cells":cut.depth_cells
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plusd_destruction::Material;
    use std::path::Path;

    fn selected(material: Material) -> Asset {
        let project =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let [wall, _] = Asset::generate_pair_for_material(&project, 5, Some(21), Some(material))
            .expect("material test wall");
        wall
    }

    fn nearest(a: &Asset, at: Point) -> usize {
        a.fragments
            .iter()
            .enumerate()
            .min_by(|(_, x), (_, y)| {
                let distance = |part: &Fragment| {
                    Bounds {
                        min: part.min,
                        max: part.max,
                    }
                    .distance_sq(at)
                };
                distance(x).total_cmp(&distance(y))
            })
            .expect("wall cells")
            .0
    }

    #[test]
    fn impact_builds_full_depth_closed_cells_and_replays() {
        let mut a = selected(Material::Masonry);
        let hit = [-1.75, 0.87, 0.65];
        let parent = nearest(&a, hit);
        let profiles = Profiles::default();
        let cut = a
            .prepare_volumes(parent, hit, profiles, 5.5, 0)
            .expect("brick XYZ at left impact");
        let replay = a
            .prepare_volumes(parent, hit, profiles, 5.5, 0)
            .expect("repeat cut");
        let different_depth = a
            .prepare_volumes(parent, [hit[0], hit[1], hit[2] - 0.117], profiles, 5.5, 0)
            .expect("different hit depth");
        assert_eq!(cut.sites, replay.sites);
        assert_ne!(cut.sites, different_depth.sites);
        let variant = a
            .prepare_volumes(parent, hit, profiles, 5.5, 1)
            .expect("same hit, new variant");
        let repeat = a
            .prepare_volumes(parent, hit, profiles, 5.5, 1)
            .expect("same variant replay");
        assert_ne!(cut.sites, variant.sites);
        assert_eq!(variant.sites, repeat.sites);
        assert_eq!(variant.fragments.len(), cut.fragments.len());
        let variant_volume: f32 = variant.fragments.iter().map(|f| f.volume).sum();
        assert!((variant.before - variant_volume).abs() <= variant.before * 0.001);
        assert_eq!(cut.fragments.len(), 5);
        assert!(cut.depth_cells >= 2 && cut.depth_cap_pairs >= 2 && cut.oblique_cap_pairs >= 2);
        assert!(a.rigid_hulls().is_some());
        assert!(a.prepare_volumes(parent, hit, profiles, 1.2, 0).is_none());
        let volume = cut.fragments.iter().map(|f| f.volume).sum::<f32>();
        assert!((cut.before - volume).abs() <= cut.before * 0.001);
        assert_eq!(cut.physics([4.0, 2.0, -3.0]).unwrap().len(), 5);
        let before = a.fragments.len();
        let ids: Vec<_> = std::iter::once(parent).chain(before..before + 4).collect();
        let metadata = a.commit_volumes(cut, &ids);
        assert_eq!(metadata["mode"], "voronoi_xyz");
        assert_eq!(metadata["children"], serde_json::json!(ids));
        assert_eq!(a.fragments.len(), before + 4);
    }

    #[test]
    fn imported_xyz_cells_install_transactionally_and_move_as_rigid_pieces() {
        let mut asset = selected(Material::Masonry);
        let hit = [-1.75, 0.87, 0.65];
        let parent = nearest(&asset, hit);
        let profiles = Profiles::default();
        let mut sim = asset
            .structure([0.0; 3], profiles)
            .unwrap()
            .with_impact_field(asset.seed)
            .with_rigid3();
        for (id, hull) in asset.rigid_hulls().unwrap().into_iter().enumerate() {
            assert!(sim.set_rigid_hull(id, hull));
        }
        let cut = asset
            .prepare_volumes(parent, hit, profiles, 5.5, 0)
            .unwrap();
        let specs = cut.physics([0.0; 3]).unwrap();
        let before = sim.pieces().len();
        assert!(sim.split_volumes(parent, &specs, hit, 1.2).is_none());
        assert_eq!(sim.pieces().len(), before);
        assert!(sim.fracture(hit, 5.5).detached > 0);
        let ids = sim
            .split_volumes(parent, &specs, hit, 1.2)
            .expect("3D SAT accepts shared cap boundaries");
        assert_eq!(ids.len(), 5);
        assert_eq!(sim.volume_count(), 5);
        assert_eq!(sim.pieces().len(), before + 4);
        asset.commit_volumes(cut, &ids);
        let (mut contacts, mut angular) = (0, 0);
        for _ in 0..84 {
            let step = sim.step(|_| Some(0.0), &[]);
            contacts += step.contacts;
            angular += step.angular_contacts;
        }
        assert!(contacts > 0 && angular > 0);
        assert!(
            ids.into_iter()
                .flat_map(|id| sim.orientation_3d(id))
                .any(|q| q[0].abs() + q[1].abs() > 0.1)
        );
    }

    #[test]
    fn rock_and_timber_vary_xyz_site_counts_and_both_make_watertight_hulls() {
        let profiles = Profiles::default();
        for (material, count) in [(Material::Timber, 4), (Material::Stone, 6)] {
            let a = selected(material);
            let cut = a
                .fragments
                .iter()
                .enumerate()
                .find_map(|(id, f)| {
                    let center = Bounds {
                        min: f.min,
                        max: f.max,
                    }
                    .center();
                    a.prepare_volumes(id, [center[0], center[1], f.max[2]], profiles, 5.5, 0)
                })
                .expect("test material has at least one eligible closed cell");
            assert_eq!(cut.sites.len(), count);
            assert!(cut.depth_cap_pairs >= 2);
            assert!(cut.fragments.iter().all(|f| {
                super::super::welded_closed(f.faces.iter().map(|face| face.points.as_slice()))
            }));
        }
    }
}
