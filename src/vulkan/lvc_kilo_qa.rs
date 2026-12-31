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
    if std::env::var("PLUSD_SHADOW_MACRO_QA").as_deref() == Ok("1") {
        return macro_shadow_event(p, frame, v, out);
    }
    if std::env::var("PLUSD_AREA_LIGHT_HISTORY_QA").as_deref() == Ok("1") {
        return area_light_history(p, frame, v, out);
    }
    if std::env::var("PLUSD_PROBE_TURN_QA").as_deref() == Ok("1") {
        return probe_turn(p, frame, v, out);
    }
    if std::env::var("PLUSD_SHADOW_EVENT_QA").as_deref() == Ok("1") {
        return shadow_event(p, frame, v, out);
    }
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
    if std::env::var_os("PLUSD_PROBE_GRID_DIAG").is_some() {
        p.set_material_view(11);
    }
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

fn shadow_event<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    p.set_actor_locomotion([0.; 4], 0., 0., 0.);
    // The tall caster is fully off-screen at x=26..32, z=-12..-15. Its
    // receiver is visible because light comes from the right.
    let dir = [230u8, 204, 128, 3];
    let daylight = [
        u32::from_le_bytes(dir),
        u32::from_le_bytes([255, 245, 230, 0]),
        u32::from_le_bytes([160, 190, 230, 80]),
        1.5f32.to_bits(),
        0f32.to_bits(),
    ];
    p.set_daylight(if frame >= 240 {
        [
            u32::from_le_bytes([220, 215, 115, 3]),
            daylight[1],
            daylight[2],
            daylight[3],
            daylight[4],
        ]
    } else {
        daylight
    });
    v.basis = [[0., 2.2, 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]];
    v.focal = 1.;
    v.near = 0.1;
    v.far = 300.;
    let id = 201;
    if frame == 0 || frame == 80 || frame == 240 {
        let x = if frame == 80 { 32. } else { 26. };
        let z = if frame == 80 { -15. } else { -12. };
        let vertices = [
            [x, 0., z, 0., 0., 1., 8., 0.4, 0.5, 0.6],
            [x + 2., 0., z, 0., 0., 1., 8., 0.4, 0.5, 0.6],
            [x + 2., 20., z, 0., 0., 1., 8., 0.4, 0.5, 0.6],
            [x, 20., z, 0., 0., 1., 8., 0.4, 0.5, 0.6],
            [x, 0., z - 2., -1., 0., 0., 8., 0.4, 0.5, 0.6],
            [x, 20., z - 2., -1., 0., 0., 8., 0.4, 0.5, 0.6],
            [x + 2., 0., z - 2., 0., 0., -1., 8., 0.4, 0.5, 0.6],
            [x + 2., 20., z - 2., 0., 0., -1., 8., 0.4, 0.5, 0.6],
        ];
        let indices = [
            0, 1, 2, 0, 2, 3, 4, 0, 3, 4, 3, 5, 6, 4, 5, 6, 5, 7, 1, 6, 7, 1, 7, 2, 3, 2, 7, 3, 7,
            5,
        ];
        p.load_world_layer_with_uv(id, &vertices, &indices, None)?;
        eprintln!("LVC_SHADOW_EVENT frame={frame} action=install");
    } else if frame == 160 {
        p.release_world_layer(id)?;
        eprintln!("LVC_SHADOW_EVENT frame={frame} action=release");
    }
    p.set_material_view(13);
    if frame % 80 == 79 {
        eprintln!("LVC_SHADOW_QA frame={frame}");
        Ok(Some(out.join(format!("shadow-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}

fn probe_turn<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    p.set_actor_locomotion([0.; 4], 0., 0., 0.);
    p.set_validation_frame(Some(frame));
    let changed = frame >= 240;
    let daylight = if changed {
        [
            u32::from_le_bytes([220, 205, 100, 3]),
            u32::from_le_bytes([200, 95, 75, 0]),
            u32::from_le_bytes([60, 90, 160, 40]),
            0.7f32.to_bits(),
            0f32.to_bits(),
        ]
    } else {
        [
            u32::from_le_bytes([71, 165, 19, 3]),
            u32::from_le_bytes([255, 245, 230, 0]),
            u32::from_le_bytes([160, 190, 230, 80]),
            1.5f32.to_bits(),
            0f32.to_bits(),
        ]
    };
    p.set_daylight(daylight);
    if frame == 0 || frame == 240 {
        let color = if changed {
            [0.12, 0.3, 1., 1600.]
        } else {
            [1., 0.3, 0.12, 1600.]
        };
        p.set_adaptive_local_lights(&[[[15., 4., -5., 25.], color]], &[[[0.; 4]; 2]])?;
    }
    v.basis = if (80..160).contains(&frame) {
        [[0., 2.2, 0.], [-1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
    } else {
        [[0., 2.2, 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]]
    };
    v.focal = 1.;
    v.near = 0.1;
    v.far = 300.;
    if std::env::var_os("PLUSD_PROBE_GRID_DIAG").is_some() {
        p.set_material_view(11);
    }
    if frame % 80 == 79 {
        eprintln!("LVC_PROBE_TURN frame={frame} changed={changed}");
        Ok(Some(out.join(format!("shadow-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}

// Stationary fixture: same light slot, position, lumens, direction of sun,
// pose, camera and time. Only the area emitter orientation changes.
fn area_light_history<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    p.set_validation_frame(Some(0));
    p.set_actor_locomotion([0.; 4], 0., 0., 0.);
    v.basis = [[0., 2.2, 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]];
    v.focal = 1.;
    v.near = 0.1;
    v.far = 300.;
    if frame.is_multiple_of(80) {
        let light = [[[0., 4., -8., 22.], [0.18, 0.7, 1., 1600.]]];
        let facing = if (frame / 80).is_multiple_of(2) {
            -1.
        } else {
            1.
        };
        let shape = [[[0., facing, 0., 2.], [1., 0., 0., 1.]]];
        let forced = std::env::var_os("PLUSD_AREA_LIGHT_FORCE_RESET").is_some();
        if frame == 0 || forced {
            p.set_adaptive_local_lights(&light, &shape)?;
        } else {
            p.set_area_light_shapes(&shape)?;
        }
        eprintln!("AREA_LIGHT_EVENT frame={frame} facing={facing} forced={forced}");
    }
    if frame.is_multiple_of(80) || frame % 80 == 79 {
        Ok(Some(out.join(format!("area-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}

// A 900 m distant opaque panel is outside the ordinary eye frustum and
// legacy directional depth interval. It still blocks a finite receiver
// in the pilot. No gameplay, external fixture, or extra GPU resource.
fn macro_shadow_event<W>(
    p: &mut Present<W>,
    frame: u32,
    v: &mut TerrainView,
    out: &Path,
) -> Result<Option<PathBuf>, Box<dyn Error>> {
    p.set_validation_frame(Some(0));
    p.set_actor_locomotion([0.; 4], 0., 0., 0.);
    let dir = if frame >= 240 {
        [150u8, 250, 110, 3]
    } else {
        [128u8, 255, 128, 3]
    };
    p.set_daylight([
        u32::from_le_bytes(dir),
        u32::from_le_bytes([255, 245, 230, 0]),
        u32::from_le_bytes([160, 190, 230, 80]),
        1.5f32.to_bits(),
        0f32.to_bits(),
    ]);
    v.basis = [[0., 2.2, 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]];
    v.focal = 1.;
    v.near = 0.1;
    v.far = 300.;
    let id = 203;
    if matches!(frame, 0 | 80 | 240) {
        // Decode the same quantized direction as shadow_prepare::basis.
        let normalize = |d: [f32; 3]| {
            let len = d[0].hypot(d[1]).hypot(d[2]);
            d.map(|x| x / len)
        };
        let sun = normalize([0, 1, 2].map(|i| f32::from(dir[i]) / 127.5 - 1.0));
        let right = normalize([sun[2], 0., -sun[0]]);
        let up = [
            sun[1] * right[2] - sun[2] * right[1],
            sun[2] * right[0] - sun[0] * right[2],
            sun[0] * right[1] - sun[1] * right[0],
        ];
        let receiver = [0., 0., -8.];
        let shift = if frame == 80 { 4. } else { 0. };
        let vertices = [[-1.5, -1.5], [1.5, -1.5], [1.5, 1.5], [-1.5, 1.5]].map(|[u, v]| {
            let pos: [f32; 3] = std::array::from_fn(|i| {
                receiver[i] + 900. * sun[i] + (u + shift) * right[i] + v * up[i]
            });
            [
                pos[0], pos[1], pos[2], sun[0], sun[1], sun[2], 8., 0.4, 0.5, 0.6,
            ]
        });
        p.load_world_layer_with_uv(id, &vertices, &[0, 1, 2, 0, 2, 3], None)?;
        eprintln!("MACRO_SHADOW_EVENT frame={frame} action=install distance=900 shift={shift}");
    } else if frame == 160 {
        p.release_world_layer(id)?;
        eprintln!("MACRO_SHADOW_EVENT frame={frame} action=release");
    }
    p.set_material_view(13);
    if frame % 80 == 79 {
        Ok(Some(out.join(format!("macro-shadow-{frame:03}.png"))))
    } else {
        Ok(None)
    }
}
