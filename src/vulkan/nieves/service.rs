//! Nieves is the first level to bind a shared PlusD signal link to level assets.
use super::{
    scene::{AnyError, Mesh, Scene},
    walk::Walk,
};
pub(super) use crate::scene_service::ServiceLinkData as Authored;
use plusd_game::{SignalLink, SignalStage, aimed_use};
use std::time::Instant;

const LENS: f32 = 425.0;
const CONSOLE: f32 = 426.0;
const RADIO: f32 = 427.0;
const HOUSING: f32 = 428.0;
pub(super) const GUIDES: usize = crate::scene_service::MAX_GUIDES;

pub(super) struct LightLook {
    pub bloom: bool,
    pub studio_detail: bool,
    pub studio_focus: bool,
    pub practicals: bool,
    pub storm_art: bool,
}

impl LightLook {
    fn flags(&self) -> f32 {
        let room = if self.studio_detail {
            if self.studio_focus { 3 } else { 2 }
        } else {
            1
        };
        f32::from(room + 4 * u8::from(self.practicals) + 8 * u8::from(self.storm_art))
    }
}

pub(super) struct Layout {
    console: [f32; 3],
    receiver: [f32; 3],
    mast: [f32; 3],
    studio: [f32; 3],
    guides: [Vec<[f32; 3]>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cue {
    Start,
    RadioStatic,
    RadioClear,
    RadioSearching,
}

impl Layout {
    pub(super) fn load(scene: &Scene, config: Authored) -> Result<Self, AnyError> {
        config.validate()?;
        let anchor = |[x, z]: [f32; 2], p: [f32; 3]| -> Result<[f32; 3], AnyError> {
            Ok([
                x + p[0],
                scene.floor([x, z]).ok_or("invalid service link floor")? + p[1],
                z + p[2],
            ])
        };
        let mut guides: [Vec<[f32; 3]>; 2] = Default::default();
        for (i, sector) in config.guides.into_iter().enumerate() {
            for [x, z] in sector {
                let [cx, cz] = scene.origins[i];
                guides[i].push(anchor([x + cx, z + cz], [0.0, 1.08, 0.0])?);
            }
        }
        Ok(Self {
            console: anchor(scene.relay_position, config.console)?,
            receiver: anchor(scene.refuge_position, config.receiver)?,
            mast: anchor(scene.relay_position, [0.0, 10.08, 0.0])?,
            studio: anchor(scene.refuge_position, [2.26, 2.91, -1.14])?,
            guides,
        })
    }

    pub(super) fn append(&self, sector: usize, mesh: &mut Mesh) {
        for &center in &self.guides[sector] {
            let [x, y, z] = center;
            box_mesh(
                mesh,
                [x, y - 0.53, z],
                [0.065, 0.55, 0.065],
                HOUSING,
                [0.16, 0.20, 0.19],
            );
            box_mesh(
                mesh,
                center,
                [0.163, 0.116, 0.117],
                HOUSING,
                [0.31, 0.32, 0.24],
            );
            box_mesh(
                mesh,
                center,
                [0.170, 0.074, 0.124],
                LENS,
                [0.17, 0.67, 0.57],
            );
            beacon_cap(mesh, [x, y + 0.134, z]);
        }
        if sector == 0 {
            let [sx, sy, sz] = self.studio;
            box_mesh(
                mesh,
                [sx, sy + 0.15, sz],
                [0.66, 0.051, 0.39],
                HOUSING,
                [0.16, 0.21, 0.19],
            );
            for side in [-1.0, 1.0] {
                box_mesh(
                    mesh,
                    [sx + side * 0.651, sy + 0.073, sz],
                    [0.025, 0.065, 0.40],
                    HOUSING,
                    [0.12, 0.17, 0.16],
                );
                box_mesh(
                    mesh,
                    [sx + side * 0.41, sy + 0.31, sz],
                    [0.021, 0.13, 0.028],
                    HOUSING,
                    [0.16, 0.20, 0.18],
                );
            }
            for row in 0..5 {
                box_mesh(
                    mesh,
                    [sx, sy + 0.097, sz - 0.301 + row as f32 * 0.151],
                    [0.608, 0.018, 0.049],
                    429.0,
                    [0.19, 0.78, 0.90],
                );
            }
            // Recessed supply box at the ceiling and keyed plugs at both ends.
            box_mesh(
                mesh,
                [sx - 1.27, 3.215 + (sy - 2.91), sz + 0.24],
                [0.128, 0.058, 0.135],
                431.0,
                [0.20, 0.23, 0.22],
            );
            for (offset, sag, radius) in [(-0.08, 0.38, 0.021), (0.065, 0.27, 0.016)] {
                let z = sz + 0.24 + offset;
                for (cx, cy) in [(sx - 1.27, sy + 0.238), (sx - 0.28, sy + 0.134)] {
                    box_mesh(
                        mesh,
                        [cx, cy, z],
                        [0.037, 0.033, 0.031],
                        431.0,
                        [0.15, 0.17, 0.15],
                    );
                }
                cable_mesh(
                    mesh,
                    [sx - 1.27, sy + 0.213, z],
                    [sx - 0.28, sy + 0.116, z],
                    sag,
                    radius,
                );
            }
            let [x, y, z] = self.receiver;
            box_mesh(
                mesh,
                [x + 0.125, y - 0.038, z + 0.035],
                [0.017, 0.009, 0.004],
                430.0,
                [0.70, 0.10, 0.05],
            );
            box_mesh(
                mesh,
                [x, y, z - 0.107],
                [0.177, 0.083, 0.104],
                HOUSING,
                [0.115, 0.155, 0.135],
            );
            box_mesh(
                mesh,
                [x + 0.078, y + 0.019, z + 0.001],
                [0.062, 0.026, 0.009],
                RADIO,
                [0.11, 0.70, 0.44],
            );
            for i in 0..5 {
                box_mesh(
                    mesh,
                    [x - 0.112 + i as f32 * 0.019, y, z + 0.001],
                    [0.003, 0.041, 0.003],
                    HOUSING,
                    [0.044, 0.058, 0.051],
                );
            }
            box_mesh(
                mesh,
                [x - 0.127, y + 0.19, z - 0.165],
                [0.011, 0.18, 0.011],
                HOUSING,
                [0.16, 0.18, 0.17],
            );
            box_mesh(
                mesh,
                [x + 0.096, y - 0.038, z + 0.013],
                [0.034, 0.024, 0.021],
                HOUSING,
                [0.23, 0.26, 0.23],
            );
        } else {
            let [x, y, z] = self.console;
            box_mesh(
                mesh,
                [x, y, z - 0.05],
                [0.259, 0.196, 0.078],
                HOUSING,
                [0.20, 0.24, 0.22],
            );
            box_mesh(
                mesh,
                [x, y + 0.03, z + 0.035],
                [0.189, 0.066, 0.014],
                CONSOLE,
                [0.18, 0.68, 0.56],
            );
            box_mesh(
                mesh,
                [x, y - 0.094, z + 0.038],
                [0.075, 0.031, 0.021],
                HOUSING,
                [0.47, 0.49, 0.38],
            );
            box_mesh(
                mesh,
                self.mast,
                [0.178, 0.128, 0.178],
                LENS,
                [0.18, 0.69, 0.56],
            );
        }
    }

    pub(super) fn frame(
        &self,
        sector: usize,
        stage: SignalStage,
        look: LightLook,
    ) -> [[f32; 4]; GUIDES + 1] {
        let mut out = [[0.0; 4]; GUIDES + 1];
        let lamps = &self.guides[sector];
        out[0] = [
            match stage {
                SignalStage::Offline => 0.0,
                SignalStage::Starting => 1.0,
                SignalStage::Online => 2.0,
            },
            if look.bloom { 0.0 } else { 1.0 },
            lamps.len() as f32,
            look.flags(),
        ];
        for (slot, &[x, y, z]) in out[1..].iter_mut().zip(lamps) {
            *slot = [x, y, z, 4.0];
        }
        out
    }

    fn probe(&self, scene: &Scene, sector: usize, toward: [f32; 3]) -> Result<Walk, AnyError> {
        let p = if sector == 0 {
            [toward[0] - 0.20, toward[2] + 0.92]
        } else {
            [toward[0], toward[2] + 2.22]
        };
        let floor = scene.floor(p).ok_or("missing service camera floor")?
            + if sector == 0 { 0.5 } else { 0.0 };
        let mut walk = Walk::new(p, p, floor);
        face(&mut walk, toward, 1.55);
        Ok(walk)
    }

    pub(super) fn console_camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        self.probe(scene, 1, self.console)
    }

    pub(super) fn receiver_camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        self.probe(scene, 0, self.receiver)
    }

    fn practical_relay_camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        let [x, y, z] = self.guides[1][0];
        let p = [x - 1.6, z + 4.3];
        let floor = scene.floor(p).ok_or("missing relay light camera floor")?;
        let mut camera = Walk::new(p, p, floor);
        face(&mut camera, [x, y - 0.51, z], 1.56);
        Ok(camera)
    }

    pub(super) fn guide_camera(&self, scene: &Scene) -> Result<Walk, AnyError> {
        let [x, y, z] = self.guides[0][1.min(self.guides[0].len() - 1)];
        let p = [x + 3.0, z + 3.2];
        let floor = scene.floor(p).ok_or("missing beacon camera floor")?;
        let mut walk = Walk::new(p, p, floor);
        face(&mut walk, [x - 1.2, y + 0.12, z - 1.9], 1.70);
        Ok(walk)
    }
}

fn face(walk: &mut Walk, at: [f32; 3], height: f32) {
    walk.face([at[0], at[2]]);
    walk.set_photo_pose(height, 0.0);
    let eye = walk.view().0;
    walk.set_photo_pose(
        height,
        (eye[1] - at[1]).atan2((eye[0] - at[0]).hypot(eye[2] - at[2])),
    );
}

#[derive(Default)]
pub(super) struct Link {
    state: SignalLink,
    heard_return: bool,
    last_radio: Option<f64>,
}

impl Link {
    pub(super) fn stage(&self, seconds: f64) -> SignalStage {
        self.state.stage(seconds)
    }

    pub(super) fn press(
        &mut self,
        layout: &Layout,
        sector: usize,
        inside: bool,
        walk: &Walk,
        seconds: f64,
    ) -> Option<Cue> {
        let (eye, yaw, pitch) = walk.view();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let ray = [-sy * cp, -sp, -cy * cp];
        if sector == 1 && aimed_use(eye, ray, layout.console, 0.44, 3.20).is_some() {
            if self.state.request(seconds) {
                return Some(Cue::Start);
            }
        } else if sector == 0
            && inside
            && aimed_use(eye, ray, layout.receiver, 0.19, 2.30).is_some()
        {
            return self.listen(seconds);
        }
        None
    }

    fn listen(&mut self, seconds: f64) -> Option<Cue> {
        if self.last_radio.is_some_and(|last| seconds - last < 1.2) {
            return None;
        }
        self.last_radio = Some(seconds);
        Some(match self.stage(seconds) {
            SignalStage::Offline => Cue::RadioStatic,
            SignalStage::Starting => Cue::RadioSearching,
            SignalStage::Online => {
                self.heard_return = true;
                Cue::RadioClear
            }
        })
    }

    pub(super) fn arrival(
        &mut self,
        layout: &Layout,
        sector: usize,
        inside: bool,
        walk: &Walk,
        seconds: f64,
    ) -> Option<Cue> {
        if sector != 0 || !inside || self.heard_return || self.stage(seconds) != SignalStage::Online
        {
            return None;
        }
        let [x, z] = walk.position();
        let [rx, _, rz] = layout.receiver;
        ((x - rx).hypot(z - rz) < 3.0)
            .then(|| self.listen(seconds))
            .flatten()
    }
}

pub(super) fn seconds(start: Instant) -> f64 {
    start.elapsed().as_secs_f64()
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Shot {
    Dark,
    Lit,
    Tower,
    PracticalRelay,
    Radio,
    Doorway,
    Art,
    Studio,
}

pub(super) enum ReplayAction {
    None,
    Doorway,
    Art,
    Studio,
    Cross(usize),
    Sound(Cue),
}

// Scenario uses the ordinary sector activation and the same sight-ray rule as F.
// It stages cameras, not a walkability or human wayfinding test.
pub(super) struct Replay {
    shot: Shot,
    phase: u8,
    at: u32,
    settled: bool,
    crossings: u8,
    gaps: Vec<f64>,
    cpu: Vec<f64>,
    gpu: Vec<[f64; 4]>,
    last: Option<Instant>,
}

impl Replay {
    pub(super) fn new(shot: Shot) -> Self {
        Self {
            shot,
            phase: 0,
            at: 0,
            settled: false,
            crossings: 0,
            gaps: Vec::with_capacity(180),
            cpu: Vec::with_capacity(180),
            gpu: Vec::with_capacity(180),
            last: None,
        }
    }

    pub(super) fn studio_walk_time(&self) -> Option<f32> {
        self.settled.then_some(self.gaps.len() as f32 / 60.0)
    }

    pub(super) fn ready(&self) -> bool {
        self.settled && self.gaps.len() >= 100
    }

    pub(super) fn step(
        &mut self,
        scene: &Scene,
        link: &mut Link,
        walk: &mut Walk,
        sector: usize,
        frame: u32,
    ) -> Result<ReplayAction, AnyError> {
        let layout = scene
            .service
            .as_ref()
            .ok_or("service replay needs an authored link")?;
        let t = f64::from(frame) / 60.0;
        let event = match self.phase {
            0 => {
                *walk = layout.guide_camera(scene)?;
                self.phase = 1;
                if self.shot == Shot::Dark {
                    self.settled = true;
                }
                ReplayAction::None
            }
            1 if !self.settled && frame >= 24 => {
                self.phase = 2;
                ReplayAction::Cross(1)
            }
            2 if sector == 1 => {
                self.crossings += 1;
                *walk = layout.console_camera(scene)?;
                if link.press(layout, 1, false, walk, t) != Some(Cue::Start) {
                    return Err("service console was not reachable by the use ray".into());
                }
                self.phase = 3;
                self.at = frame;
                ReplayAction::Sound(Cue::Start)
            }
            3 if frame - self.at >= 75 => {
                if link.stage(t) != SignalStage::Online {
                    return Err("service link failed to start".into());
                }
                if matches!(self.shot, Shot::Tower | Shot::PracticalRelay) {
                    if self.shot == Shot::PracticalRelay {
                        *walk = layout.practical_relay_camera(scene)?;
                    }
                    self.settled = true;
                    self.phase = 5;
                    ReplayAction::None
                } else {
                    self.phase = 4;
                    ReplayAction::Cross(0)
                }
            }
            4 if sector == 0 => {
                self.crossings += 1;
                if link.stage(t) != SignalStage::Online {
                    return Err("link was lost across the atlas".into());
                }
                self.phase = 5;
                self.at = frame;
                match self.shot {
                    Shot::Doorway => ReplayAction::Doorway,
                    Shot::Art => ReplayAction::Art,
                    Shot::Studio => ReplayAction::Studio,
                    Shot::Radio => {
                        *walk = layout.receiver_camera(scene)?;
                        ReplayAction::None
                    }
                    _ => {
                        *walk = layout.guide_camera(scene)?;
                        ReplayAction::None
                    }
                }
            }
            5 if frame - self.at >= 24 => {
                self.settled = true;
                ReplayAction::None
            }
            _ => ReplayAction::None,
        };
        Ok(event)
    }

    pub(super) fn sample(&mut self, start: Instant, now: Instant, gpu: Option<[f64; 4]>) {
        if !self.settled {
            return;
        }
        if let Some(last) = self.last.replace(start) {
            self.gaps.push((start - last).as_secs_f64() * 1000.0);
            self.cpu.push((now - start).as_secs_f64() * 1000.0);
            if let Some(sample) = gpu.filter(|v| v.iter().all(|t| t.is_finite() && *t >= 0.0)) {
                self.gpu.push(sample);
            }
        }
    }

    pub(super) fn report(
        &self,
        link: &Link,
        frame: u32,
        sector: usize,
    ) -> Result<serde_json::Value, AnyError> {
        if self.shot == Shot::Radio && !link.heard_return {
            return Err("clean radio cue did not arrive in the refuge".into());
        }
        let pct = |series: &[f64]| {
            let mut values = series.to_vec();
            values.sort_unstable_by(f64::total_cmp);
            values
                .get((values.len() * 95).div_ceil(100).saturating_sub(1))
                .copied()
        };
        let stage = |index: usize| {
            pct(&self
                .gpu
                .iter()
                .map(|sample| sample[index])
                .collect::<Vec<_>>())
        };
        let total = pct(&self
            .gpu
            .iter()
            .map(|sample| sample.iter().sum())
            .collect::<Vec<_>>());
        Ok(
            serde_json::json!({"type":"nieves_service","crossings":self.crossings,
            "online":link.stage(f64::from(frame)/60.0)==SignalStage::Online,
            "radio_clear":link.heard_return,"sector":sector,"samples":self.gaps.len(),
            "frame_gap_p95_ms":pct(&self.gaps),"cpu_wall_p95_ms":pct(&self.cpu),
            "gpu_samples":self.gpu.len(),"gpu_setup_cascades_p95_ms":stage(0),"gpu_local_shadow_p95_ms":stage(1),
            "gpu_scene_p95_ms":stage(2),"gpu_compose_p95_ms":stage(3),"gpu_total_p95_ms":total}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::refuge_room::{Room, Use};
    use super::*;
    use std::path::Path;

    #[test]
    fn replay_gpu_report_uses_individual_completed_samples() {
        let mut replay = Replay::new(Shot::Dark);
        replay.settled = true;
        let now = Instant::now();
        let tick = std::time::Duration::from_millis(16);
        // First completed sample may precede the settled interval.
        replay.sample(now, now, Some([99.0; 4]));
        replay.sample(now + tick, now + tick, Some([1., 2., 3., 4.]));
        replay.sample(now + tick * 2, now + tick * 2, Some([4., 3., 2., 1.]));
        replay.sample(now + tick * 3, now + tick * 3, Some([f64::NAN; 4]));
        let report = replay.report(&Link::default(), 4, 0).unwrap();
        assert_eq!(report["samples"], 3);
        assert_eq!(report["gpu_samples"], 2);
        assert_eq!(report["gpu_setup_cascades_p95_ms"], 4.0);
        assert_eq!(report["gpu_local_shadow_p95_ms"], 3.0);
        // Total percentile comes from frame sums, not sum of pass percentiles.
        assert_eq!(report["gpu_total_p95_ms"], 10.0);
    }

    #[test]
    fn beacon_cap_bevels_are_bounded_and_face_outward() {
        let mut mesh = Mesh::default();
        beacon_cap(&mut mesh, [0.0; 3]);
        assert_eq!(mesh.vertices.len(), mesh.uvs.len());
        assert_eq!(mesh.indices.len(), 180);
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v[0].abs() <= 0.1701 && v[1].abs() <= 0.0351 && v[2].abs() <= 0.1251)
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|v| v[4].abs() > 0.15 && v[4].abs() < 0.95)
        );
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
            let u: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let v: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            assert!(cross.iter().zip(&a[3..6]).map(|(x, y)| x * y).sum::<f32>() > 0.0);
        }
    }

    #[test]
    fn walkable_nieves_route_reaches_panel_and_returns_to_workbench() {
        let project = Path::new("projects/Test 3D World/Labs/Nieves");
        // Always test the shipped scenario. Licensed local Fab imports are
        // optional; when installed, additionally exercise the same route with them.
        assert_walkable_route(project, false);
        if project.join("ProjectSettings/LocalModels.json").is_file() {
            assert_walkable_route(project, true);
        }
    }

    fn assert_walkable_route(project: &Path, fab_local: bool) {
        let scene = Scene::load_variant(
            project,
            true,
            false,
            fab_local,
            true,
            super::super::scene::Art {
                refuge: true,
                window_light: true,
                interior: true,
                finish: 0,
            },
        )
        .unwrap();
        let layout = scene.service.as_ref().unwrap();
        let mut room = Room::new(&scene).unwrap();
        let mut link = Link::default();
        let arrival = |sector: usize| {
            let p = scene.targets[sector].map(|v| v as f32);
            Walk::new(p, p, scene.floor(p).unwrap())
        };
        let follow = |walk: &mut Walk, p: [f32; 2], room: &Room| {
            let mut obstacles = scene.obstacles.clone();
            room.obstacles(&mut obstacles);
            assert!(
                (0..1300).any(|_| walk.guide(p, 1.0 / 60.0, &obstacles, |q| room.floor(&scene, q))),
                "path stuck at {:?}, target {:?}",
                walk.position(),
                p
            );
        };
        let mut tower = arrival(1);
        for b in &layout.guides[1] {
            follow(&mut tower, [b[0], b[2]], &room);
        }
        let [x, _, z] = layout.console;
        follow(&mut tower, [x, z + 2.22], &room);
        face(&mut tower, layout.console, 1.55);
        assert_eq!(link.press(layout, 1, false, &tower, 1.0), Some(Cue::Start));
        assert_eq!(link.stage(2.2), SignalStage::Online);
        for b in layout.guides[1][..3].iter().rev() {
            follow(&mut tower, [b[0], b[2]], &room);
        }
        follow(
            &mut tower,
            [scene.origins[1][0], scene.origins[1][1] + 1.2],
            &room,
        );
        let mut walk = arrival(0);
        follow(
            &mut walk,
            [scene.origins[0][0] + 0.7, scene.origins[0][1] + 1.0],
            &room,
        );
        for b in &layout.guides[0] {
            follow(&mut walk, [b[0], b[2]], &room);
        }
        let outside = room.world_xz([0.96, 3.47]);
        follow(&mut walk, outside, &room);
        room.aim_door(&mut walk);
        assert_eq!(room.interact(&walk), Some(Use::Door));
        for _ in 0..65 {
            room.tick(1.0 / 60.0, walk.position());
        }
        follow(&mut walk, room.world_xz([1.0, 0.72]), &room);
        assert!(room.inside(walk.position()));
        assert_eq!(
            link.arrival(layout, 0, true, &walk, 5.0),
            Some(Cue::RadioClear)
        );
        assert_eq!(link.arrival(layout, 0, true, &walk, 7.0), None);
    }
}

fn cable_mesh(mesh: &mut Mesh, a: [f32; 3], b: [f32; 3], sag: f32, radius: f32) {
    const SIDES: u32 = 8;
    const SECTIONS: u32 = 14;
    let head = mesh.vertices.len() as u32;
    let dx = b[0] - a[0];
    for row in 0..=SECTIONS {
        let t = row as f32 / SECTIONS as f32;
        let cy = a[1] + (b[1] - a[1]) * t - sag * 4.0 * t * (1.0 - t);
        let dy = b[1] - a[1] - sag * 4.0 * (1.0 - 2.0 * t);
        let len = dx.hypot(dy);
        for side in 0..SIDES {
            let angle = std::f32::consts::TAU * side as f32 / SIDES as f32;
            let (sin, cos) = angle.sin_cos();
            let n = [-dy / len * cos, dx / len * cos, sin];
            mesh.vertices.push([
                a[0] + dx * t + radius * n[0],
                cy + radius * n[1],
                a[2] + radius * sin,
                n[0],
                n[1],
                n[2],
                431.0,
                0.020,
                0.026,
                0.028,
            ]);
            mesh.uvs.push([t, side as f32 / SIDES as f32, 0.0]);
            if row < SECTIONS {
                let i = head + row * SIDES + side;
                let j = head + row * SIDES + (side + 1) % SIDES;
                mesh.indices
                    .extend([i, j, i + SIDES, j, j + SIDES, i + SIDES]);
            }
        }
    }
}

/// Powder-coated beacon cap: an eight-sided profile with actual rolled lips.
/// The emitter position and pool remain unchanged.
fn beacon_cap(mesh: &mut Mesh, center: [f32; 3]) {
    const PROFILE: [[f32; 2]; 4] = [[-0.035, 0.008], [-0.023, 0.0], [0.021, 0.0], [0.035, 0.010]];
    let ring = |i: usize| {
        let [y, inset] = PROFILE[i];
        let x = 0.170 - inset;
        let z = 0.125 - inset;
        let cut = 0.022 - inset * 0.35;
        [
            [x - cut, y, z],
            [x, y, z - cut],
            [x, y, -z + cut],
            [x - cut, y, -z],
            [-x + cut, y, -z],
            [-x, y, -z + cut],
            [-x, y, z - cut],
            [-x + cut, y, z],
        ]
    };
    let color = [0.24, 0.29, 0.34];
    let mut face = |points: &[[f32; 3]], uc: bool| {
        let a: [f32; 3] = std::array::from_fn(|i| points[1][i] - points[0][i]);
        let b: [f32; 3] = std::array::from_fn(|i| points[2][i] - points[0][i]);
        let raw = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let flip = (0..3)
            .map(|i| raw[i] * points.iter().map(|p| p[i]).sum::<f32>())
            .sum::<f32>()
            < 0.0;
        let norm = raw[0].hypot(raw[1]).hypot(raw[2]) * if flip { -1.0 } else { 1.0 };
        let first = mesh.vertices.len() as u32;
        for (i, &p) in points.iter().enumerate() {
            mesh.vertices.push([
                p[0] + center[0],
                p[1] + center[1],
                p[2] + center[2],
                raw[0] / norm,
                raw[1] / norm,
                raw[2] / norm,
                HOUSING,
                color[0],
                color[1],
                color[2],
            ]);
            let [u, v] = if uc {
                [p[0] / 0.340 + 0.5, p[2] / 0.250 + 0.5]
            } else {
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]][i]
            };
            mesh.uvs.push([u, v, 0.0]);
        }
        for k in 1..points.len() as u32 - 1 {
            let triangle = if flip { [0, k + 1, k] } else { [0, k, k + 1] };
            mesh.indices.extend(triangle.map(|i| first + i));
        }
    };
    face(&ring(0), true);
    for i in 0..3 {
        let low = ring(i);
        let high = ring(i + 1);
        for j in 0..8 {
            let k = (j + 1) % 8;
            face(&[low[j], low[k], high[k], high[j]], false);
        }
    }
    face(&ring(3), true);
}

pub(super) fn box_mesh(mesh: &mut Mesh, c: [f32; 3], h: [f32; 3], kind: f32, color: [f32; 3]) {
    for axis in 0..3 {
        let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        for plus in [false, true] {
            let mut n = [0.0; 3];
            n[axis] = if plus { 1.0 } else { -1.0 };
            let first = mesh.vertices.len() as u32;
            for [a, b] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
                let mut p = c;
                p[axis] += n[axis] * h[axis];
                p[u] += a * h[u];
                p[v] += b * h[v];
                mesh.vertices.push([
                    p[0], p[1], p[2], n[0], n[1], n[2], kind, color[0], color[1], color[2],
                ]);
                mesh.uvs.push([0.5 + 0.5 * a, 0.5 + 0.5 * b, 0.0]);
            }
            mesh.indices.extend(
                if plus {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                }
                .map(|i| first + i),
            );
        }
    }
}
