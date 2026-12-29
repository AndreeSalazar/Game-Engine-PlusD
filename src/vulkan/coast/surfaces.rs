//! Static opaque materials use the existing pair of scene atlas bindings.
//! A textured character already owns that pair, so do not silently replace it.
use super::{Coast, Props, character_atlas_bytes, read_character_atlas};
use std::error::Error;

// 435 is reserved for the animated door in terrain.vert.
pub(super) const PBR: u16 = 437;
pub(super) const EMISSIVE: u16 = 436;
// ASH2 extra attributes interpreted as roughness, metallic, dielectric F0.
pub(super) const AUTHORED: u16 = 438;

pub(super) fn install(scene: &mut Coast, high: bool) -> Result<(), Box<dyn Error>> {
    let mut layers = scene.layers.iter_mut().filter(|l| l.material == PBR);
    let Some(layer) = layers.next() else {
        return Ok(());
    };
    if layers.next().is_some() {
        return Err("solo se admite una capa de atlas PBR por escena".into());
    }
    if !high {
        layer.material = 9;
        eprintln!("PlusD · superficies estándar · color de vértice");
        return Ok(());
    }
    let props = scene
        .props
        .as_mut()
        .ok_or("faltan datos de escena para el atlas")?;
    if props.color_atlas.is_some() || props.surface_atlas.is_some() {
        return Err("el personaje ya ocupa el atlas de esta escena".into());
    }
    props.color_atlas = Some(read_character_atlas(&layer.path, "color.rgba")?);
    props.surface_atlas = Some(read_character_atlas(&layer.path, "surface.rgba")?);
    eprintln!(
        "PlusD · atlas PBR 2048² · 6 niveles · {} bytes",
        2 * character_atlas_bytes()
    );
    Ok(())
}

fn valid(uv: &[[f32; 3]], indices: &[u32]) -> bool {
    // Slots 0..3 are dry. Bit 2 enables the wet coating.
    !uv.is_empty()
        && uv.iter().all(|&[u, v, code]| {
            u.abs() <= 4096.0
                && v.abs() <= 4096.0
                && (0.0..=7.0).contains(&code)
                && code.fract() == 0.0
        })
        && !indices.is_empty()
        && indices.len().is_multiple_of(3)
        && indices.as_chunks::<3>().0.iter().all(|tri| {
            let [Some(a), Some(b), Some(c)] = tri.map(|i| uv.get(i as usize)) else {
                return false;
            };
            a[2] == b[2] && b[2] == c[2]
        })
}

pub(super) fn validate_uv(mesh: &Props) -> Result<(), Box<dyn Error>> {
    if !mesh
        .material_uv
        .as_ref()
        .is_some_and(|uv| uv.len() == mesh.vertices.len() && valid(uv, &mesh.indices))
    {
        return Err("la capa PBR requiere ASH2, UV finitas y un material por triángulo".into());
    }
    Ok(())
}

fn authored_valid(values: &[[f32; 3]], indices: &[u32]) -> bool {
    !values.is_empty()
        && values.iter().flatten().all(|x| (0.0..=1.0).contains(x))
        && !indices.is_empty()
        && indices.len().is_multiple_of(3)
        && indices.as_chunks::<3>().0.iter().all(|tri| {
            let [Some(a), Some(b), Some(c)] = tri.map(|i| values.get(i as usize)) else {
                return false;
            };
            a == b && b == c
        })
}
pub(super) fn validate_authored(mesh: &Props) -> Result<(), Box<dyn Error>> {
    if !mesh
        .material_uv
        .as_ref()
        .is_some_and(|v| v.len() == mesh.vertices.len() && authored_valid(v, &mesh.indices))
        || mesh
            .vertices
            .iter()
            .any(|v| v[6..9].iter().any(|x| !(0.0..=1.0).contains(x)))
    {
        return Err("authored PBR requires finite linear RGB and per-triangle roughness, metallic, F0 in [0,1]".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_surface_payload_rejects_missing_or_mixed_materials() {
        let mut values = [[0.35, 0.08, 0.04]; 3];
        assert!(authored_valid(&values, &[0, 1, 2]));
        values[1][0] = 0.4;
        assert!(!authored_valid(&values, &[0, 1, 2]));
        assert!(!authored_valid(&[[f32::NAN, 0., 0.]; 3], &[0, 1, 2]));
        assert!(!authored_valid(&[[0., 1.1, 0.]; 3], &[0, 1, 2]));
        assert!(!authored_valid(&values, &[0, 1, 3]));
    }

    #[test]
    fn tiled_uv_and_wet_flag_share_the_same_triangle() {
        let mut uv = [[0.0, 0.0, 4.0], [3.0, 0.0, 4.0], [0.0, -2.0, 4.0]];
        assert!(valid(&uv, &[0, 1, 2]));
        assert!(!valid(&uv, &[0, 1, 3]));
        uv[1][2] = 3.0;
        assert!(!valid(&uv, &[0, 1, 2]));
        for invalid in [-1.0, 0.5, 8.0, f32::NAN] {
            assert!(!valid(&[[0.0, 1.0, invalid]; 3], &[0, 1, 2]));
        }
        assert!(!valid(&[[f32::NAN, 0.0, 0.0]; 3], &[0, 1, 2]));
        assert_eq!(character_atlas_bytes(), 22_364_160);
    }
}
