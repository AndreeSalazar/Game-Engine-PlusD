//! Drive the existing walker, door and boot sampler; no injected wet decals.
use super::{
    Scene, Walk,
    refuge_room::{Room, Use},
    scene::AnyError,
    snow_surface::Surface,
    tracks::Tracks,
    wet_trail::{Floor, WetTrail},
};
use std::time::{Duration, Instant};

pub(super) fn camera(scene: &Scene, r: &Room) -> Result<Walk, AnyError> {
    let p = r.world_xz([2.36, -0.16]);
    let mut w = Walk::new(
        p,
        p,
        r.floor(scene, p).ok_or("missing wet trail camera floor")?,
    );
    w.face(r.world_xz([0.98, 1.61]));
    w.set_photo_pose(1.51, 0.72);
    Ok(w)
}

pub(super) fn run(
    scene: &Scene,
    room: &mut Room,
    trail: &mut WetTrail,
    dry: bool,
    age: u64,
) -> Result<Instant, AnyError> {
    let entry = room.world_xz([1.02, 7.32]);
    let threshold = room.world_xz([1.02, 3.05]);
    let end = room.world_xz([1.02, -0.63]);
    let start = Instant::now() - Duration::from_secs(12);
    let mut walk = Walk::new(
        entry,
        entry,
        room.floor(scene, entry)
            .ok_or("missing wet trail test floor")?,
    );
    walk.face(threshold);
    let mut tracks = Tracks::new(true);
    let mut walls = Vec::new();
    let mut phase = 0;
    let mut done = None;
    let mut outdoor = 0;
    let mut wooden = 0;
    for i in 0..335 {
        let now = start + Duration::from_millis(i * 17);
        room.tick(1.0 / 60.0, walk.position());
        walls.clear();
        walls.extend_from_slice(&scene.obstacles);
        room.obstacles(&mut walls);
        let from = walk.position();
        let goal = if phase == 0 { threshold } else { end };
        if phase == 1 && room.draft(walk.view().0).opening < 0.95 {
            continue;
        }
        let arrived = walk.guide(goal, 1.0 / 60.0, &walls, |p| room.floor(scene, p));
        let to = walk.position();
        match room.walking_surface(to) {
            Floor::Snow => {
                if let Some(boot) = tracks.step(from, to, now, scene, Surface::default()) {
                    outdoor += 1;
                    if !dry {
                        trail.snow(boot.foot, boot.landing, now);
                    }
                }
            }
            surface => {
                if let Some(boot) = tracks.stride(from, to, now) {
                    if surface == Floor::Wood {
                        wooden += 1;
                    }
                    trail.solid(boot, surface, now);
                }
            }
        }
        if arrived {
            if phase == 0 {
                room.aim_door(&mut walk);
                if room.interact(&walk) != Some(Use::Door) {
                    return Err("wet trail probe could not open refuge".into());
                }
                phase = 1;
            } else {
                done = Some(now);
                break;
            }
        }
    }
    let end = done.ok_or("wet trail traversal did not finish")?;
    if outdoor < 3 || wooden < 3 || (dry && trail.transfers != 0) || (!dry && trail.transfers < 3) {
        return Err(format!(
            "wet trail probe failed: outdoor={outdoor}, wood={wooden}, transfer={}",
            trail.transfers
        )
        .into());
    }
    let sample = end + Duration::from_secs(age);
    let packet = trail.packet(sample, true);
    let wet: Vec<_> = packet[1..]
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|v| v[0][2] > 0.001)
        .map(|v| v[0][2])
        .collect();
    let snow = packet[1..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| v[0][3])
        .fold(0.0, f32::max);
    println!(
        "{}",
        serde_json::json!({"type":"nieves_wet_run","age_s":age,"dry_boots":dry,
        "outdoor_steps":outdoor,"wood_steps":wooden,"transfers":trail.transfers,
        "visible":wet.len(),"wet":wet,"max_slush":snow})
    );
    Ok(sample)
}
