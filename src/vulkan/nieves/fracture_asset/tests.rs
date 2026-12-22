//! Regression tests for cooked assets and runtime fracture.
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
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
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
                    assert!((p.attached_mass_kg * 9.81 - p.foundation_reaction_n).abs() < 0.00001);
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
    let [brick, stone, wood] = [Material::Masonry, Material::Stone, Material::Timber].map(select);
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
    let [brick_tag, stone_tag, wood_tag] =
        [&brick, &stone, &wood].map(|asset| asset.mesh([0.0; 3], profiles, false).0[0][6].fract());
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
