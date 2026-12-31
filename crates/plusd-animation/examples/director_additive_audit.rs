//! Reuse one authored organic loop as pose-relative motion on a different walk.
use plusd_animation::{
    AdditiveComposer, AdditiveLayer, DirectorBank, JointMask, PhasePolicy, Playback,
};
use std::{env, fs};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 2 {
        return Err("usage: director_additive_audit M62_BANK".into());
    }
    let mut bank = DirectorBank::decode(&fs::read(&a[1])?)?;
    let walk = bank
        .clip_index("M46 | Marcha corregida")
        .ok_or("walk missing")?;
    let organic = bank
        .clip_index("M62 | Berserker A - CONTENCION vivo")
        .ok_or("loop missing")?;
    let d = &mut bank.director;
    if d.pose().len() != 115 {
        return Err("unexpected fixture rig".into());
    }
    let protected = [0, 1, 86, 89, 94, 97, 108, 109, 110];
    let mut upper = JointMask::subtrees(d, &[(2, 1.)], &[])?;
    upper.protect_paths(d, &protected)?;
    let mut composer = AdditiveComposer::new(d);
    d.play_base(walk, Playback::Loop, 1., 0., PhasePolicy::Restart)?;
    let mut updates = 0;
    let mut peak = 0_f32;
    let mut exact = 0;
    for tick in 0..240 {
        d.advance(1. / 60.)?;
        d.compose_phase_layers(&[])?;
        let base = d.pose().to_vec();
        let clock = d.base_phase();
        let phase = (tick % 120) as f32 / 120.;
        let layer = AdditiveLayer {
            clip: organic,
            phase,
            reference_phase: 0.,
            weight: 0.6,
            mask: upper.weights(),
        };
        updates += composer.apply(d, &[layer])?.joint_updates;
        for j in protected {
            if d.pose()[j] != base[j] {
                return Err(format!("protected joint {j} moved at {tick}").into());
            }
            exact += 1;
        }
        if phase == 0. && d.pose() != base {
            return Err("reference endpoint changed pose".into());
        }
        if d.base_phase() != clock {
            return Err("base clock moved".into());
        }
        for (x, y) in d
            .pose()
            .iter()
            .flatten()
            .flatten()
            .zip(base.iter().flatten().flatten())
        {
            peak = peak.max((x - y).abs());
        }
        let first = d.pose().to_vec();
        d.compose_phase_layers(&[])?;
        composer.apply(d, &[layer])?;
        if d.pose() != first {
            return Err("non-repeatable additive result".into());
        }
    }
    if updates == 0 || peak == 0. {
        return Err("organic layer had no actual effect".into());
    }
    println!(
        "PASS clips={} ticks=240 protected_exact={exact} joint_updates={updates} peak_matrix_delta={peak:.7} recompositions_exact=240",
        bank.names.len()
    );
    Ok(())
}
