//! Extreme-scale physical QA: 180 km tall ASH2; far clip 6,000 km.
use plusd_vulkan::{Present, TerrainView};
use std::{
    error::Error,
    path::{Path, PathBuf},
};
pub(crate) fn prepare<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    if std::env::var("PLUSD_SHADOW_CASCADE_QA").as_deref() == Ok("1") {
        return shadow_cadence(p, frame, v, out);
    }
    if std::env::var("PLUSD_TEMPORAL_LOD_QA").as_deref() == Ok("1") {
        return temporal(frame, v, out);
    }
    if std::env::var("PLUSD_LVC_GROUND").as_deref() == Ok("1") {
        return ground(p, frame, v, out);
    }
    let phase = frame / 80;
    let mut z = [4_000_000., 600_000., 120_000., 4_000_000.][phase as usize];
    let eye_test = std::env::var("PLUSD_LVC_KILO_EYE").as_deref() == Ok("1");
    if eye_test {
        // Last checkpoint turns away at the same location; no distance trick.
        if phase == 3 {
            z = 120_000.;
        }
        let pitch = (90_000_f32 / z).atan();
        let (s, c) = pitch.sin_cos();
        v.basis = if phase == 3 {
            [[0., 1.7, z], [-1., 0., 0.], [0., c, -s], [0., s, c]]
        } else {
            [[0., 1.7, z], [1., 0., 0.], [0., c, s], [0., s, -c]]
        };
    } else {
        v.basis = [[0., 90_000., z], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]];
    }
    v.focal = 1.;
    v.near = if eye_test { 0.5 } else { 2000. };
    v.far = 6_000_000.;
    let n = p.world_layer_indices(0).ok_or("kilo missing base")?;
    if ![1116, 2268, 7452].contains(&n) {
        return Err("kilo invalid representation".into());
    }
    if std::env::var_os("PLUSD_LVC_KILO_ALBEDO").is_some() {
        p.set_material_view(1);
    }
    if frame % 80 == 79 {
        // Previous frame was rendered at the same stationary checkpoint.
        let (depth, covered) = p.world_scale_depth_probe()?;
        eprintln!(
            "LVC_KILO_QA frame={frame} indices={n} depth={depth:?} covered={covered} camera_z={z}"
        );
        Ok(Some(out.join(format!("kilo-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}

fn ground<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let phase = (frame / 80) as usize;
    let z = [125_000., 125_000., 240_000., 240_000.][phase];
    let pitch = [22_f32, 65., 30., 30.][phase].to_radians();
    let (s, c) = pitch.sin_cos();
    v.basis = [[0., 1.7, z], [1., 0., 0.], [0., c, s], [0., s, -c]];
    v.focal = 0.68;
    v.near = 0.5;
    v.far = 700_000.;
    if phase == 3 {
        p.set_material_view(1);
    }
    if frame % 80 == 79 {
        let (depth, covered) = p.world_scale_depth_probe()?;
        eprintln!(
            "LVC_GROUND frame={frame} eye_y=1.7 camera_z={z} pitch={pitch} depth={depth:?} covered={covered}"
        );
        Ok(Some(out.join(format!("ground-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}

fn temporal(
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let z = if frame >= 240 { -65. } else { 0. };
    let yaw: f32 = if (80..160).contains(&frame) {
        if frame.is_multiple_of(2) { 0.04 } else { -0.04 }
    } else {
        0.
    };
    let (s, c) = yaw.sin_cos();
    v.basis = [[0., 1.7, z], [c, 0., s], [0., 1., 0.], [s, 0., -c]];
    v.focal = 1.;
    v.near = 0.1;
    v.far = 500.;
    if frame % 80 == 79 {
        eprintln!("LVC_TEMPORAL_QA frame={frame} z={z}");
        Ok(Some(out.join(format!("temporal-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}

fn shadow_cadence<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    // Bank contains only static geometry; freeze the unused actor clock for A/B.
    p.set_actor_locomotion([0.; 4], 0., 0., 0.);
    // Motion in the directional-light plane; far texels are larger.
    let r = [-0.85_f32, 0.44];
    let n = r[0].hypot(r[1]);
    let (offset, yaw) = match frame {
        0..80 => (0., 0.),
        80..160 => ((frame - 80) as f32 * 0.006, 0.),
        160..240 => (
            0.48 + (frame - 160) as f32 * 0.04,
            0.002 * (frame - 160) as f32,
        ),
        _ => (4.0, 0.15),
    };
    let (s, c) = yaw.sin_cos();
    v.basis = [
        [offset * r[0] / n, 2.2, offset * r[1] / n],
        [c, 0., s],
        [0., 1., 0.],
        [s, 0., -c],
    ];
    v.focal = 1.;
    v.near = 0.1;
    v.far = 300.;
    if std::env::var_os("PLUSD_SHADOW_CASCADE_DIAG").is_some() {
        p.set_material_view(13);
    }
    if frame % 80 == 79 {
        eprintln!("LVC_SHADOW_QA frame={frame} offset={offset}");
        Ok(Some(out.join(format!("shadow-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}
