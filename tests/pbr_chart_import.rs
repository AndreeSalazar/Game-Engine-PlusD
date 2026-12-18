use plusd_assets::decode_glb;

const PBR_CHART: &[u8] =
    include_bytes!("../projects/Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb");

#[test]
fn imports_pbr_chart_uv_normals_and_surface_maps() {
    let model = decode_glb(PBR_CHART).expect("the versioned PBR chart should import");
    assert!(!model.vertices.is_empty());
    assert_eq!(model.uvs.len(), model.vertices.len());
    assert_eq!(model.textures.len(), 8);

    for texture in &model.textures {
        assert!(texture.size.iter().all(|&dimension| dimension > 0));
        assert_eq!(
            texture.rgba8.len(),
            texture.size[0] as usize * texture.size[1] as usize * 4
        );
    }

    let mapped_relief = model
        .parts
        .iter()
        .find(|part| part.texture.is_some() && part.maps[0].is_some() && part.maps[1].is_some());
    let mapped_relief = mapped_relief.expect("wood and brick use color, normal and surface maps");
    assert!(mapped_relief.surface[1] > 0.5);
    assert!(mapped_relief.surface[2] > 0.0);

    assert!(
        model
            .parts
            .iter()
            .any(|part| { part.surface[0] == 1.0 && part.maps[1].is_some() })
    );
}
