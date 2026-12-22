//! Nieves scene and regression fixtures.
use super::*;
#[test]
fn polish_keeps_both_fixtures_and_places_contact_and_paths() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
    let scene = Scene::load(&p, true, true, false, true, true, true).unwrap();
    assert_eq!(scene.counts, [43, 43]);
    assert!(scene.contacts.iter().all(|stamps| stamps.len() >= 43));
    assert_eq!(scene.lights.len(), 4);
    assert!(
        scene
            .lights
            .iter()
            .all(|v| v[0][2] > scene.light_blockers[0][1][2])
    );
    let props = scene.props(0).unwrap();
    assert!(
        props
            .mesh
            .vertices
            .iter()
            .any(|v| v[6] == refuge_art::WINDOW_KIND)
    );
    assert!(
        props
            .mesh
            .vertices
            .iter()
            .any(|v| v[6] == refuge_art::ROOF_SNOW_KIND)
    );
    assert_eq!(scene.packed_snow([-15.2, 6.2]), 1.0);
    assert_eq!(scene.packed_snow([1028.0, -33.0]), 1.0);
    assert_eq!(scene.packed_snow([-30.0, 6.2]), 0.0);
    let tree = look::variation("Abeto.glb", [12.0, 10.0], true);
    let neighbor = look::variation("Abeto.glb", [14.0, 11.0], true);
    assert!(tree.pine && tree.sink > 0.0 && tree.scale != neighbor.scale);
}

#[test]
fn refuge_cup_marks_an_entire_authored_mesh_and_no_other_enamel() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
    let scene = Scene::load_variant(
        &p,
        true,
        true,
        false,
        true,
        scene::Art {
            refuge: true,
            window_light: true,
            interior: true,
            finish: 0,
        },
    )
    .unwrap();
    let mesh = scene.props(0).unwrap().mesh;
    assert!(
        mesh.vertices.iter().filter(|v| v[6] == 434.0).count() >= 96,
        "authored paper must keep a distinct surface ID"
    );
    let origin = scene.refuge_position;
    let y0 = scene.floor(origin).unwrap();
    let mut count = 0;
    let mut bounds = [f32::INFINITY, f32::NEG_INFINITY];
    for tri in mesh.indices.as_chunks::<3>().0 {
        let v = std::array::from_fn::<_, 3, _>(|i| mesh.vertices[tri[i] as usize]);
        if v.iter().any(|p| p[6] == refuge_art::CUP_KIND) {
            assert!(v.iter().all(|p| p[6] == refuge_art::CUP_KIND));
            assert!(refuge_art::cup_triangle(v.map(|p| [
                p[0] - origin[0],
                p[1] - y0,
                p[2] - origin[1]
            ])));
            for p in v {
                bounds[0] = bounds[0].min(p[1] - y0);
                bounds[1] = bounds[1].max(p[1] - y0);
            }
            count += 1;
        }
    }
    assert_eq!(count, (refuge_art::CUP_SIDES * 20) as usize);
    assert!(bounds[0] < 1.411 && bounds[1] > 1.533);
    assert!(
        scene
            .props(1)
            .unwrap()
            .mesh
            .vertices
            .iter()
            .all(|v| v[6] != refuge_art::CUP_KIND)
    );
}

#[test]
fn refuge_wood_changes_material_coordinates_not_geometry() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
    let mut scene = Scene::load(&p, true, true, false, true, true, true).unwrap();
    let polished = scene.props(0).unwrap();
    assert!(
        scene
            .props(1)
            .unwrap()
            .mesh
            .vertices
            .iter()
            .all(|v| v[6] != refuge_art::WOOD_KIND)
    );
    scene.refuge_wood = false;
    let old = scene.props(0).unwrap();
    assert_eq!(polished.mesh.indices, old.mesh.indices);
    assert_eq!(polished.mesh.vertices.len(), old.mesh.vertices.len());
    let mut wood = 0;
    for (i, (a, b)) in old
        .mesh
        .vertices
        .iter()
        .zip(&polished.mesh.vertices)
        .enumerate()
    {
        assert_eq!(&a[..6], &b[..6]);
        if b[6] == refuge_art::WOOD_KIND {
            wood += 1;
            assert_eq!(a[6], 17.0);
            let [x, y, z] = polished.mesh.uvs[i];
            assert!(x.abs() < 4.25 && (0.35..4.9).contains(&y) && z.abs() < 3.0);
        } else {
            assert_eq!(a, b);
            assert_eq!(old.mesh.uvs[i], polished.mesh.uvs[i]);
        }
    }
    assert!(wood > 500);
}

#[test]
fn snow_drifts_leave_sector_geometry_and_lod_unchanged() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
    let mut scene = Scene::load(&p, true, false, false, true, true, true).unwrap();
    scene.drift_patches = Some([0, 1].map(|i| deep_snow::Patch::new(&scene, i, false)));
    let workers = PageWorkers::new(5).unwrap();
    for target in scene.targets {
        scene.snow_drifts = false;
        let before = scene.ground(target, &workers).unwrap();
        scene.snow_drifts = true;
        let after = scene.ground(target, &workers).unwrap();
        assert_eq!(before.mesh.indices, after.mesh.indices);
        assert_eq!(before.mesh.vertices.len(), after.mesh.vertices.len());
        let mut visible = 0;
        for (a, b) in before.mesh.vertices.iter().zip(&after.mesh.vertices) {
            assert_eq!(a[..8], b[..8]);
            assert!(b[8..].iter().all(|v| (0.0..=1.0).contains(v)));
            visible += usize::from(b[8] > 0.3 || b[9] > 0.3);
        }
        assert!(visible > 1000);
    }
}

#[test]
fn real_nieves_has_two_disjoint_dense_sectors_and_paged_ground() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
    let scene = Scene::load(&p, true, true, false, false, false, false).unwrap();
    assert_eq!(scene.counts, [43, 43]);
    assert_eq!(scene.light_blockers.len(), 1);
    assert_eq!(scene.obstacles.len(), 2);
    assert!(scene.floor(scene.spawn).is_some());
    assert!(scene.lights[0][0][2] > scene.light_blockers[0][1][2]);
    let workers = PageWorkers::new(5).unwrap();
    for (i, target) in scene.targets.into_iter().enumerate() {
        let terrain = scene.ground(target, &workers).unwrap();
        assert_eq!((terrain.pages, terrain.workers), (169, 5));
        assert!(
            terrain
                .mesh
                .vertices
                .iter()
                .all(|v| v[6] == 16.0 && (0.0..=1.0).contains(&v[7]))
        );
        let props = scene.props(i).unwrap();
        assert_eq!(props.models, 43);
        assert_eq!(props.mesh.uvs.len(), props.mesh.vertices.len());
        assert!(props.mesh.vertices.iter().all(|v| v[6] == 17.0));
        assert!(
            props
                .mesh
                .uvs
                .iter()
                .all(|uv| (0.0..576.0).contains(&uv[2]))
        );
        assert!(!props.mesh.indices.is_empty());
        assert!(
            props
                .mesh
                .indices
                .iter()
                .all(|&i| (i as usize) < props.mesh.vertices.len())
        );
    }
}
