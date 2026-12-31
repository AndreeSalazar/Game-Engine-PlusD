//! Real authored gait bank, simulated actor trajectories and terrain probes.
use glam::{Mat4, Vec3};
use plusd_animation::{
    ContactFrame, ContactSettings, Director, DirectorBank, FootContacts, FootSpec, PhasePolicy,
    Playback,
};
use std::{env, fs};
type Probes = [[(usize, Vec3); 2]; 2];
fn points(d: &Director, frame: ContactFrame, probes: &Probes) -> [Vec3; 4] {
    let a = probes.map(|f| {
        f.map(|(j, p)| {
            Vec3::from_array(
                frame.world(
                    Mat4::from_cols_array_2d(&d.pose()[j])
                        .transform_point3(p)
                        .to_array(),
                ),
            )
        })
    });
    [a[0][0], a[0][1], a[1][0], a[1][1]]
}
fn depth(points: [Vec3; 4], ground: impl Fn([f32; 2]) -> Option<f32>) -> [f32; 4] {
    points.map(|p| (ground([p.x, p.z]).unwrap() - p.y).max(0.))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 3 {
        return Err("usage: director_floor_audit BANK PATIO_RECIPE".into());
    }
    let bytes = fs::read(&a[1])?;
    let mut raw = DirectorBank::decode(&bytes)?;
    let mut legacy = DirectorBank::decode(&bytes)?;
    let mut guarded = DirectorBank::decode(&bytes)?;
    let recipe: serde_json::Value = serde_json::from_slice(&fs::read(&a[2])?)?;
    let contacts = &recipe["presentation"]["contacts"];
    let feet: [FootSpec; 2] = serde_json::from_value(contacts["feet"].clone())?;
    let settings: ContactSettings = serde_json::from_value(contacts["settings"].clone())?;
    let mut normal = FootContacts::new(&legacy.director, feet, settings)?;
    let mut guard = FootContacts::new(&guarded.director, feet, settings)?;
    guard.enable_floor_guard(true);
    let bind = raw.director.bind_pose()?;
    let probes = feet.map(|f| {
        f.probes.map(|p| {
            (
                p.joint,
                Mat4::from_cols_array_2d(&bind[p.joint])
                    .inverse()
                    .transform_point3(Vec3::from_array(p.rest_point)),
            )
        })
    });
    let cases = [
        ("M46 | Marcha corregida", [0., 0., 1.4]),
        ("M34 | Carrera", [0., 0., 2.8]),
        ("M29 | Atras", [0., 0., -1.1]),
        ("M29 | Lateral izquierda", [-1.1, 0., 0.]),
        ("M29 | Lateral derecha", [1.1, 0., 0.]),
    ];
    let mut total = [0_f64; 3];
    let mut peak = [0_f32; 3];
    let mut root_exact = 0u64;
    let mut floor_fixed = 0u64;
    let mut floor_rejected = 0u64;
    let mut horizontal = [0_f64; 2];
    let mut shift_max = 0_f32;
    for (name, velocity) in cases {
        let clip = raw.clip_index(name).ok_or("clip absent")?;
        let duration = raw.director.clip_duration(clip).ok_or("duration")?;
        for slope in [0., 0.035] {
            for hz in [60., 120.] {
                normal.reset();
                guard.reset();
                let count = (duration * hz * 2.).ceil() as usize;
                for bank in [&mut raw, &mut legacy, &mut guarded] {
                    bank.director
                        .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
                }
                let mut sums = [0_f64; 3];
                let mut fixed = 0u64;
                for i in 0..count {
                    let time = i as f32 / hz;
                    let phase = (time / duration).fract();
                    for bank in [&mut raw, &mut legacy, &mut guarded] {
                        bank.director.seek_base_phase(phase)?;
                        bank.director.compose_phase_layers(&[])?;
                    }
                    let mut origin = Vec3::from_array(velocity) * time;
                    origin.y = origin.x * slope;
                    let frame = ContactFrame {
                        origin: origin.to_array(),
                        yaw: 0.,
                        dt: 1. / hz,
                        enabled: true,
                        support: [None; 2],
                    };
                    let ground = |xz: [f32; 2]| Some(xz[0] * slope);
                    let a = points(&raw.director, frame, &probes);
                    let r0 = normal.apply(&mut legacy.director, frame, ground);
                    let b = points(&legacy.director, frame, &probes);
                    let r = guard.apply(&mut guarded.director, frame, ground);
                    let c = points(&guarded.director, frame, &probes);
                    if raw.director.pose()[0] != guarded.director.pose()[0]
                        || legacy.director.pose()[0] != guarded.director.pose()[0]
                    {
                        return Err("root moved".into());
                    }
                    if r.floor_after > r.floor_before + 1e-5 {
                        return Err("guard increased depth".into());
                    }
                    let ds = [depth(a, ground), depth(b, ground), depth(c, ground)];
                    for (j, (sum, depths)) in sums.iter_mut().zip(ds).enumerate() {
                        *sum += depths.iter().map(|x| f64::from(*x)).sum::<f64>() / f64::from(hz);
                        peak[j] = peak[j].max(depths.into_iter().fold(0., f32::max));
                    }
                    for (p, q) in b.into_iter().zip(c) {
                        shift_max = shift_max.max((p.x - q.x).hypot(p.z - q.z));
                    }
                    if (r.horizontal_before - r0.horizontal_before).abs() > 1e-6
                        || (r.horizontal_after - r0.horizontal_after).abs() > 1e-6
                    {
                        return Err("existing anchor behavior changed".into());
                    }
                    horizontal[0] += f64::from(r.horizontal_before) / f64::from(hz);
                    horizontal[1] += f64::from(r.horizontal_after) / f64::from(hz);
                    floor_fixed += u64::from(r.floor_fixed);
                    floor_rejected += u64::from(r.floor_rejected);
                    fixed += u64::from(r.floor_fixed);
                    root_exact += 1;
                }
                for (t, s) in total.iter_mut().zip(sums) {
                    *t += s;
                }
                println!("CASE {name} hz={hz} slope={slope} depth_integral={sums:?} fixes={fixed}");
            }
        }
    }
    if shift_max > 0.00501 || floor_fixed == 0 || total[2] >= total[1] {
        return Err("guard failed acceptance".into());
    }
    println!(
        "PASS root_exact={root_exact} floor_fixed={floor_fixed} floor_rejected={floor_rejected} depth_integral={total:?} peak_depth={peak:?} horizontal_anchor_integral={horizontal:?} guard_incremental_horizontal_max={shift_max:.6}"
    );
    Ok(())
}
