//! Low wind-driven powder: a compact height grid and a shared visual/audio wake.
use super::{
    scene::{AnyError, Scene},
    walk::Walk,
};
use plusd_game::WinterSample;

const SIDE: usize = 17;
const STEP: f32 = 2.0;
const WIND: [f32; 2] = [0.88, 0.48];

pub(super) fn grid(scene: &Scene, sector: usize) -> Result<([f32; 4], [[f32; 4]; 73]), AnyError> {
    let [x, z] = scene.origins[sector];
    let o = [x - 16.0, z - 21.0];
    let mut heights = [[0.0; 4]; 73];
    for j in 0..SIDE {
        for i in 0..SIDE {
            let index = j * SIDE + i;
            heights[index / 4][index % 4] = scene
                .floor([o[0] + STEP * i as f32, o[1] + STEP * j as f32])
                .ok_or("drifting snow height grid is outside terrain")?;
        }
    }
    Ok(([o[0], o[1], STEP, 1.0], heights))
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Math matches spindrift.glsl, with the same authored shelter AABB.
fn wake_box([x, y, z]: [f32; 3], [[ax, ay, az, _], [bx, by, bz, _]]: [[f32; 4]; 2]) -> f32 {
    let [dx, dz] = [x - 0.5 * (ax + bx), z - 0.5 * (az + bz)];
    let [ex, ez] = [0.5 * (bx - ax), 0.5 * (bz - az)];
    let down = dx * WIND[0] + dz * WIND[1];
    let side = (dz * WIND[0] - dx * WIND[1]).abs();
    let reach = WIND[0] * ex + WIND[1] * ez;
    let cross = WIND[1] * ex + WIND[0] * ez;
    let lee = down - reach;
    smooth(-0.8, 1.3, lee)
        * (1.0 - smooth(3.3, 10.4, lee))
        * (1.0 - smooth(cross * 0.54, cross + 0.63, side))
        * smooth(ay - 0.70, ay, y)
        * (1.0 - smooth(by + 0.12, by + 1.06, y))
}

pub(super) fn wake(scene: &Scene, p: [f32; 3]) -> f32 {
    scene
        .light_blockers
        .iter()
        .take(4)
        .fold(0.0, |a, b| a.max(wake_box(p, *b)))
}

pub(super) fn force(sample: WinterSample) -> f32 {
    let loose =
        (0.40 + 0.60 * smooth(0.0, 14.0, sample.fresh_snow_mm)) * (1.0 - 0.7 * sample.wetness);
    smooth(2.8, 11.3, sample.wind_mps) * loose
}

pub(super) fn wind_gain(wind_mps: f32, wake: f32) -> f32 {
    (0.44 + 1.24 * smooth(2.8, 11.3, wind_mps)) * (1.0 - 0.83 * wake)
}

pub(super) fn probe(scene: &Scene, sheltered: bool) -> Result<Walk, AnyError> {
    let [x, z] = scene.refuge_position;
    let p = if sheltered {
        [x + 5.75, z + 2.82]
    } else {
        [x + 12.2, z + 9.8]
    };
    let mut walk = Walk::new(
        scene.targets[0].map(|v| v as f32),
        p,
        scene.floor(p).ok_or("drift probe floor")?,
    );
    walk.face([p[0] + 6.0, p[1] + 1.0]);
    walk.set_photo_pose(1.35, 0.14);
    Ok(walk)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelter_reduces_wind_only_in_the_lee() {
        let b = [[-4., 0.2, -2.55, 0.0], [4., 3.25, 2.55, 0.0]];
        let lee = wake_box([5.6, 1.6, 2.9], b);
        assert!(lee > 0.85);
        assert_eq!(wake_box([-5.6, 1.6, -2.9], b), 0.0);
        assert_eq!(wake_box([5.6, 5.0, 2.9], b), 0.0);
        assert!(wind_gain(11.3, lee) < wind_gain(11.3, 0.0) * 0.4);
    }
}
