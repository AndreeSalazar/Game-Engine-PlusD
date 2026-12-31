//! Audit every authored clip and every legacy baked action without game logic.
use plusd_animation::{
    BakedActions, DirectorBank, JointPalette, PhaseLayer, PhasePolicy, Playback,
};
use std::{env, fs};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: director_coverage BANK MOTION".into());
    }
    let mut bank = DirectorBank::decode(&fs::read(&args[1])?)?;
    let n = bank.director.pose().len();
    let full = vec![1.; n];
    let mask: Vec<f32> = (0..n).map(|i| if i % 2 == 0 { 0. } else { 1. }).collect();
    let palette = JointPalette::from_bind_pose(&bank.director.bind_pose()?)?;
    let mut rows = vec![[0.; 12]; n];
    let mut frames = 0;
    let mut cycles = 0;
    for i in 0..bank.names.len() {
        let duration = bank.director.clip_duration(i).ok_or("duration")?;
        let count = (duration * bank.fps as f32).round() as usize + 1;
        let seam = bank.director.loop_report(i)?;
        let slope = bank
            .director
            .loop_velocity(i, (1. / bank.fps as f32).min(duration / 2.))?;
        println!(
            "VELOCITY {i:02} translation={:.5} angular={:.5} scale={:.5}",
            slope.translation, slope.rotation, slope.scale
        );
        bank.director
            .play_base(i, Playback::Once, 1., 0., PhasePolicy::Restart)?;
        for f in 0..count {
            let phase = f as f32 / (count - 1) as f32;
            bank.director.seek_base_phase(phase)?;
            palette.write_rows(bank.director.pose(), &mut rows)?;
            let expected = rows.clone();
            bank.director.compose_phase_layers(&[PhaseLayer {
                clip: i,
                phase,
                weight: 1.,
                mask: &full,
            }])?;
            palette.write_rows(bank.director.pose(), &mut rows)?;
            if expected != rows {
                return Err(format!("palette mismatch clip {i} frame {f}").into());
            }
            bank.director.compose_phase_layers(&[
                PhaseLayer {
                    clip: (i + 1) % bank.names.len(),
                    phase,
                    weight: 0.5,
                    mask: &mask,
                },
                PhaseLayer {
                    clip: i,
                    phase,
                    weight: 0.25,
                    mask: &mask,
                },
            ])?;
            palette.write_rows(bank.director.pose(), &mut rows)?;
            bank.director.compose_phase_layers(&[])?;
            palette.write_rows(bank.director.pose(), &mut rows)?;
            if expected != rows {
                return Err("clearing layers changed base pose".into());
            }
            frames += 1;
        }
        let loop_candidate =
            seam.translation < 0.001 && seam.rotation_radians < 0.002 && seam.scale < 0.001;
        if loop_candidate {
            let window = (1. / bank.fps as f32).min(duration / 2.);
            let probe = window / 64.;
            bank.director
                .set_clip_interpolation(i, plusd_animation::Interpolation::Linear)?;
            let raw = bank.director.loop_velocity(i, probe)?;
            bank.director.smooth_closed_loop(i, window)?;
            let fixed = bank.director.loop_velocity_smoothed(i, probe)?;
            if raw.translation > 0.1 && fixed.translation > raw.translation * 0.25 {
                return Err(format!(
                    "loop translation tangent not improved {i}: {raw:?} -> {fixed:?}"
                )
                .into());
            }
            if raw.rotation > 0.1 && fixed.rotation > raw.rotation * 0.35 {
                return Err(
                    format!("loop angular tangent not improved {i}: {raw:?} -> {fixed:?}").into(),
                );
            }
            println!(
                "SEAM {i:02} translation {:.5}->{:.5} angular {:.5}->{:.5}",
                raw.translation, fixed.translation, raw.rotation, fixed.rotation
            );
            bank.director
                .play_base(i, Playback::Loop, 1., 0., PhasePolicy::Restart)?;
            for _ in 0..600 {
                bank.director
                    .play_base(i, Playback::Loop, 1., 0., PhasePolicy::Restart)?;
                bank.director.advance(1. / 120.)?;
                palette.write_rows(bank.director.pose(), &mut rows)?;
                if !(0. ..1.).contains(&bank.director.base_phase()) {
                    return Err("bad cyclic phase".into());
                }
                cycles += 1;
            }
            bank.director
                .set_clip_interpolation(i, plusd_animation::Interpolation::Step)?;
        }
        println!(
            "CLIP {i:02} {} frames={count} loop_endpoint_candidate={loop_candidate} seam={:.6}/{:.6}/{:.6}",
            bank.names[i], seam.translation, seam.rotation_radians, seam.scale
        );
    }
    let bytes = fs::read(&args[2])?;
    if !bytes.len().is_multiple_of(4) {
        return Err("unaligned motion".into());
    }
    let words: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|x| u32::from_le_bytes(*x))
        .collect();
    let actions = BakedActions::from_motion(&words)?.ok_or("no baked actions")?;
    let mut samples = 0;
    for i in 0..actions.slots() {
        let mut changes = 0;
        for f in 0..51 {
            let phase = (i as f32 + f as f32 / 50.) / actions.slots() as f32;
            for travel in [0., 0.5, 1.] {
                let mut output = rows.clone();
                actions.apply(&words, phase, travel, &mut output)?;
                if !output.iter().flatten().all(|x| x.is_finite()) {
                    return Err("invalid baked pose".into());
                }
                changes += usize::from(output != rows);
                samples += 1;
            }
        }
        if changes == 0 {
            return Err(format!("inactive baked action {i}").into());
        }
        println!("BAKED {i} changed_samples={changes}");
    }
    println!(
        "PASS clips={} authored_frames={frames} loop_ticks={cycles} baked_slots={} baked_samples={samples}",
        bank.names.len(),
        actions.slots()
    );
    Ok(())
}
