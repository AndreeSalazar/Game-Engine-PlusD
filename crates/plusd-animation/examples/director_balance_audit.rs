//! Artist-calibrated candidate for one real rig; engine has no character IDs.
use glam::{Mat4, Vec3};
use plusd_animation::{
    BalanceJoint, BodyBalance, BodyBalanceRecipe, ContactFrame, ContactSettings, DirectorBank,
    FootContacts, FootSpec, PhasePolicy, Playback,
};
use std::{env, fs, io::Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 4 && a.len() != 5 {
        return Err(
            "usage: director_balance_audit BANK MANIFEST PATIO_RECIPE [CANDIDATE_OUT]".into(),
        );
    }
    let bytes = fs::read(&a[1])?;
    let mut base = DirectorBank::decode(&bytes)?;
    let mut body = DirectorBank::decode(&bytes)?;
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&a[2])?)?;
    let names: Vec<String> = serde_json::from_value(manifest["bones"].clone())?;
    if names.len() != body.director.pose().len() {
        return Err("rig manifest mismatch".into());
    }
    let binding = body.director.bind_pose()?;
    // Gains are authored for this candidate, not universal anatomical laws.
    // Forward (-Z), strafe (+X) and turn use model -X, -Z, Y axes in bind local.
    let profile = [
        ("pelvis", [0.035, 0.040, 0.045], 0.075),
        ("spine_01", [0.028, 0.026, 0.032], 0.105),
        ("spine_03", [0.022, 0.018, 0.025], 0.135),
        ("spine_05", [0.010, -0.008, -0.010], 0.165),
        ("neck_01", [-0.015, -0.025, -0.025], 0.185),
        ("head", [-0.025, -0.025, -0.025], 0.210),
        ("clavicle_r", [0.008, -0.012, 0.012], 0.12),
        ("clavicle_l", [-0.008, -0.012, -0.012], 0.12),
        ("upperarm_r", [-0.030, 0.020, -0.025], 0.17),
        ("upperarm_l", [0.030, 0.020, 0.025], 0.17),
    ];
    let mut joints = Vec::new();
    for (name, gains, half_life) in profile {
        let j = names
            .iter()
            .position(|n| n == name)
            .ok_or("profile joint missing")?;
        let (_, rotation, _) =
            Mat4::from_cols_array_2d(&binding[j]).to_scale_rotation_translation();
        let inverse = rotation.normalize().conjugate();
        let response = [-Vec3::X, -Vec3::Z, Vec3::Y]
            .into_iter()
            .zip(gains)
            .map(|(axis, gain)| (inverse * axis * gain).to_array())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        joints.push(BalanceJoint {
            joint: j,
            response,
            half_life,
            max_angle: 0.10,
        });
    }
    let mut recipe: serde_json::Value = serde_json::from_slice(&fs::read(&a[3])?)?;
    let contacts = &recipe["presentation"]["contacts"];
    let feet: [FootSpec; 2] = serde_json::from_value(contacts["feet"].clone())?;
    let settings: ContactSettings = serde_json::from_value(contacts["settings"].clone())?;
    let mut base_ik = FootContacts::new(&base.director, feet, settings)?;
    let mut body_ik = FootContacts::new(&body.director, feet, settings)?;
    base_ik.enable_floor_guard(true);
    body_ik.enable_floor_guard(true);
    let selected: Vec<_> = joints.iter().map(|s| s.joint).collect();
    let json_joints:Vec<_>=joints.iter().map(|s|serde_json::json!({"joint":s.joint,"response":s.response,"half_life":s.half_life,"max_angle":s.max_angle})).collect();
    let mut balance = BodyBalance::new(
        &body.director,
        BodyBalanceRecipe {
            joints,
            protected: vec![0],
        },
    )?;
    let signals = [
        ("M46 | Marcha corregida", [1., 0., 0.], [0., 0., -1.4]),
        ("M34 | Carrera", [1., 0., 0.], [0., 0., -2.8]),
        ("M29 | Atras", [-1., 0., 0.], [0., 0., 1.1]),
        ("M29 | Lateral izquierda", [0., -1., -0.2], [-1.1, 0., 0.]),
        ("M29 | Lateral derecha", [0., 1., 0.2], [1.1, 0., 0.]),
    ];
    let mut roots = 0;
    let mut updates = 0;
    let mut max_angle = 0_f32;
    let mut peaks = vec![0_f32; selected.len()];
    let mut anchor = [0_f64; 2];
    let mut residual = [0_f64; 2];
    let mut reject = [0u32; 2];
    for (name, signal, velocity) in signals {
        let clip = base.clip_index(name).ok_or("movement absent")?;
        let duration = base.director.clip_duration(clip).ok_or("duration")?;
        for hz in [60., 120.] {
            base_ik.reset();
            body_ik.reset();
            balance.reset();
            let ticks = (duration * hz * 2.).ceil() as usize;
            for bank in [&mut base, &mut body] {
                bank.director
                    .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
            }
            for i in 0..ticks {
                let time = i as f32 / hz;
                let phase = (time / duration).fract();
                for bank in [&mut base, &mut body] {
                    bank.director.seek_base_phase(phase)?;
                    bank.director.compose_phase_layers(&[])?;
                }
                // Inertia goes from rest into motion and relaxes just before
                // the end of the authored loop test. No gameplay is modified.
                let active = if i + ((hz / 4.) as usize) < ticks {
                    1.
                } else {
                    0.
                };
                let report = balance.apply(&mut body.director, 1. / hz, signal, active)?;
                updates += u64::from(report.driven);
                max_angle = max_angle.max(report.max_angle);
                for (j, peak) in selected.iter().zip(&mut peaks) {
                    for (a, b) in body.director.pose()[*j]
                        .iter()
                        .flatten()
                        .zip(base.director.pose()[*j].iter().flatten())
                    {
                        *peak = peak.max((a - b).abs());
                    }
                }
                let origin = (Vec3::from_array(velocity) * time).to_array();
                let frame = ContactFrame {
                    origin,
                    yaw: 0.,
                    dt: 1. / hz,
                    enabled: true,
                    support: [None; 2],
                };
                let a = base_ik.apply(&mut base.director, frame, |_| Some(0.));
                let b = body_ik.apply(&mut body.director, frame, |_| Some(0.));
                if body.director.pose()[0] != base.director.pose()[0]
                    || body.director.base_phase() != base.director.base_phase()
                {
                    return Err("root or clock changed".into());
                }
                for (j, r) in [a, b].into_iter().enumerate() {
                    anchor[j] += f64::from(r.horizontal_after) / f64::from(hz);
                    residual[j] += f64::from(r.floor_after) / f64::from(hz);
                    reject[j] += r.rejected + r.floor_rejected;
                }
                roots += 1;
            }
        }
    }
    println!(
        "PASS roots={roots} updates={updates} max_angle={max_angle:.6} anchor_integral={anchor:?} floor_residual={residual:?} rejected={reject:?}"
    );
    for (j, peak) in selected.iter().zip(peaks) {
        println!("JOINT {} delta={peak:.7}", names[*j]);
        if peak == 0. {
            return Err("one body channel did not respond".into());
        }
    }
    if reject[1] > reject[0]
        || residual[1] > residual[0] + 0.0002
        || anchor[1] > anchor[0] * 1.15 + 0.0001
    {
        return Err("body recipe exceeds contact regression budget".into());
    }
    if a.len() == 5 {
        if !recipe["presentation"]["body_balance"].is_null() {
            return Err("will not overwrite existing body balance".into());
        }
        recipe["presentation"]["body_balance"] =
            serde_json::json!({"joints":json_joints,"protected":[0]});
        let mut out = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&a[4])?;
        out.write_all(&serde_json::to_vec_pretty(&recipe)?)?;
        println!("CANDIDATE {}", a[4]);
    }
    Ok(())
}
