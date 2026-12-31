//! Audit a real authored bank without changing its data or game semantics.
use plusd_animation::{DirectorBank, JointMask, PhaseLayer, PhasePolicy, Playback, PriorityLayer};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 2 {
        return Err("usage: director_priority_audit M62_CANDIDATE_BANK".into());
    }
    let bytes = fs::read(&a[1])?;
    let mut bank = DirectorBank::decode(&bytes)?;
    let walk = bank
        .clip_index("M46 | Marcha corregida")
        .ok_or("walk absent")?;
    let gesture = bank
        .clip_index("M62 | Berserker - cinco fases organicas")
        .ok_or("gesture absent")?;
    let look = bank
        .clip_index("REI FLUID | scan_context")
        .ok_or("look absent")?;
    let hold = bank
        .clip_index("M41 | Moving Hold | Calma")
        .ok_or("hold absent")?;
    let d = &mut bank.director;
    if d.pose().len() != 115 {
        return Err("unexpected authored rig dimensions".into());
    }
    // Joint IDs belong to this particular audit fixture, never engine policy.
    let protected = [0, 1, 86, 89, 94, 97, 108, 109, 110];
    let mut upper = JointMask::subtrees(d, &[(2, 0.85)], &[])?;
    let mut head = JointMask::subtrees(d, &[(7, 1.)], &[])?;
    let mut arm = JointMask::subtrees(d, &[(30, 1.)], &[])?;
    for mask in [&mut upper, &mut head, &mut arm] {
        mask.protect_paths(d, &protected)?;
    }
    d.play_base(walk, Playback::Loop, 1., 0., PhasePolicy::Restart)?;
    let mut exact = 0;
    let mut max_head_delta = 0_f32;
    let mut max_arm_delta = 0_f32;
    let mut comparisons = 0;
    for tick in 0..240 {
        d.advance(1. / 60.)?;
        let phase = d.base_phase();
        d.compose_phase_layers(&[])?;
        let baseline = d.pose().to_vec();
        let p = (tick as f32 / 180.).min(1.);
        let layers = [
            PriorityLayer {
                priority: 10,
                layer: PhaseLayer {
                    clip: gesture,
                    phase: p,
                    weight: 0.8,
                    mask: upper.weights(),
                },
            },
            PriorityLayer {
                priority: 20,
                layer: PhaseLayer {
                    clip: look,
                    phase,
                    weight: 0.6,
                    mask: head.weights(),
                },
            },
            PriorityLayer {
                priority: 30,
                layer: PhaseLayer {
                    clip: hold,
                    phase,
                    weight: 0.7,
                    mask: arm.weights(),
                },
            },
        ];
        d.compose_phase_layers(&[layers[0].layer, layers[1].layer, layers[2].layer])?;
        let expected = d.pose().to_vec();
        for permutation in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            d.compose_priority_layers(&permutation.map(|i| layers[i]))?;
            if d.pose() != expected || d.base_phase() != phase {
                return Err(
                    format!("priority changed ordered result or clock at tick {tick}").into(),
                );
            }
            comparisons += d.pose().len();
            for j in protected {
                if d.pose()[j] != baseline[j] {
                    return Err(format!("protected matrix {j} changed at tick {tick}").into());
                }
                exact += 1;
            }
        }
        for (j, peak) in [(9, &mut max_head_delta), (35, &mut max_arm_delta)] {
            for (a, b) in d.pose()[j]
                .iter()
                .flatten()
                .zip(baseline[j].iter().flatten())
            {
                *peak = peak.max((a - b).abs());
            }
        }
    }
    if max_head_delta == 0. || max_arm_delta == 0. {
        return Err("one layer failed to produce a visible change".into());
    }
    println!(
        "PASS ticks=240 permutations=6 matrix_comparisons={comparisons} protected_exact={exact} head_delta={max_head_delta:.6} arm_delta={max_arm_delta:.6} clips={}",
        bank.names.len()
    );
    Ok(())
}
