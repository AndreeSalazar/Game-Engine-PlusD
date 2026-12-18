//! Same in-engine step sampler, deterministic trajectories at the refuge entrance.
use super::{Scene, Walk, scene::AnyError, snow_surface::Surface, tracks::Tracks};
use std::time::{Duration, Instant};

pub(super) fn camera(scene: &Scene) -> Result<Walk, AnyError> {
    let [x, z] = scene.refuge_position;
    let p = [x + 8.4, z + 5.35];
    let dest = [x + 3.6, z + 2.25];
    let mut w = Walk::new(
        p,
        p,
        scene.floor(p).ok_or("missing snow boot camera terrain")?,
    );
    w.face(dest);
    w.set_photo_pose(2.72, 0.50);
    Ok(w)
}

pub(super) fn stamp(
    scene: &Scene,
    tracks: &mut Tracks,
    now: Instant,
    surface: Surface,
) -> Vec<super::snow_surface::Landing> {
    let mut result = Vec::with_capacity(6);
    let [x, z] = scene.refuge_position;
    let plans = [
        ("packed", [x + 0.90, z + 4.01], [0.995, 0.10]),
        ("powder", [x + 6.27, z + 2.35], [-0.91, -0.4146]),
    ];
    for (material, at, dir) in plans {
        tracks.break_stride();
        for i in 0..30 {
            let p = |d: f32| [at[0] + d * dir[0], at[1] + d * dir[1]];
            let mut clock = now + Duration::from_millis(16 * i);
            // Keep capture deterministic even when it is computed in one frame.
            clock -= Duration::from_millis(500);
            if let Some(boot) = tracks.step(
                p(i as f32 * 0.061),
                p((i + 1) as f32 * 0.061),
                clock,
                scene,
                surface,
            ) {
                let l = boot.landing;
                result.push(l);
                println!(
                    "{}",
                    serde_json::json!({"type":"nieves_step_transition","zone":material,
                    "point":boot.point,"hardness":l.hardness,"pressure":l.pressure,"sink_m":l.sink,
                    "cover_m":l.cover.map_or(0.0,|c|c[2]),"foley_mix":super::sound::foley_weights(l.hardness),
                    "powder_candidates":plusd_vulkan::FractureBurst::boot_candidates(l.hardness)})
                );
            }
        }
    }
    result
}
