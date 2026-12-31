//! Independent audit of a true authored clip and explicitly protected joints.
use plusd_animation::{DirectorBank, FollowRecipe, PhasePolicy, Playback, SecondaryPose};
use std::{env, fs};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 4 {
        return Err("usage: director_follow_audit BANK CLIP RECIPE".into());
    }
    let bytes = fs::read(&a[1])?;
    let mut raw = DirectorBank::decode(&bytes)?;
    let mut animated = DirectorBank::decode(&bytes)?;
    let names = raw.names.clone();
    let clip = names.iter().position(|n| n == &a[2]).ok_or("clip absent")?;
    let recipe: FollowRecipe = serde_json::from_str(&fs::read_to_string(&a[3])?)?;
    let protected = recipe.protected.clone();
    let mut follow = SecondaryPose::new(&animated.director, recipe)?;
    let d = raw.director.clip_duration(clip).ok_or("duration")?;
    let count = (d * raw.fps as f32).round() as usize + 1;
    for bank in [&mut raw, &mut animated] {
        bank.director
            .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
    }
    let mut filtered = 0u64;
    let mut max_lag = 0f32;
    let mut max_diff = 0f32;
    for i in 0..count {
        let phase = i as f32 / (count - 1) as f32;
        raw.director.seek_base_phase(phase)?;
        animated.director.seek_base_phase(phase)?;
        raw.director.compose_phase_layers(&[])?;
        animated.director.compose_phase_layers(&[])?;
        let report = follow.apply(&mut animated.director, 1. / raw.fps as f32)?;
        filtered += u64::from(report.filtered);
        max_lag = max_lag.max(report.max_lag);
        for &j in protected.iter().chain(std::iter::once(&0usize)) {
            if raw.director.pose()[j] != animated.director.pose()[j] {
                return Err(format!("protected joint {j} moved at {i}").into());
            }
        }
        for (x, y) in raw
            .director
            .pose()
            .iter()
            .flatten()
            .flatten()
            .zip(animated.director.pose().iter().flatten().flatten())
        {
            max_diff = max_diff.max((x - y).abs());
        }
    }
    if filtered == 0 || max_diff == 0. {
        return Err("selected joints did not produce observable follow-through".into());
    }
    println!(
        "PASS clip={} frames={count} filtered_joint_ticks={filtered} max_lag={max_lag:.7} max_matrix_delta={max_diff:.7} protected_exact={} plus_root",
        names[clip],
        protected.len()
    );
    Ok(())
}
