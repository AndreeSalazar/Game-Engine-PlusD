//! Host-only optional scene adapter. The shared recipe and Director own animation;
//! this adapter maps navigation signals to state IDs declared by the scene.
use plusd_animation::{
    BakedActions, DirectorBank, GraphRecipe, JointPalette, PhaseLayer, StateGraph, UpperAim,
    UpperAimRecipe,
};
use serde::Deserialize;
mod collision_guard;
use collision_guard::CollisionGuard;
mod presentation;
use plusd_animation::ContactFrame;
use presentation::{Presentation, PresentationRecipe};
use std::{error::Error, fs::File, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    #[serde(default)]
    distance_cadence: bool,
    #[serde(default)]
    pub(super) enabled_by_default: bool,
    bank: String,
    graph: String,
    states: [String; 8], // idle,forward,back,left,right,turn_left,turn_right,run
    #[serde(default)]
    presentation: Option<PresentationRecipe>,
    #[serde(default)]
    collision: Option<plusd_animation::CollisionRecipe>,
    #[serde(default)]
    upper_aim: Option<UpperAimRecipe>,
    #[serde(default)]
    muscle_skin: Option<plusd_animation::MuscleSkinRecipe>,
}
pub(crate) fn enabled_by_scene(default: bool) -> bool {
    match std::env::var_os("PLUSD_DIRECTOR").as_deref() {
        None => default,
        Some(flag) => flag == std::ffi::OsStr::new("1"),
    }
}
#[derive(Clone, Copy)]
pub(crate) struct MotionInput {
    pub dt: f32,
    pub side: f32,
    pub front: f32,
    pub turn: f32,
    pub speed: f32,
    pub run: bool,
    pub turn_delta: f32,
    pub velocity: [f32; 2],
}
impl MotionInput {
    /// Use displacement in the displayed actor's basis, including the deceleration
    /// after a key is released. Keep the input events for start/stop gestures.
    fn direction(self, measured: bool) -> (f32, f32) {
        let [forward, lateral] = self.velocity;
        if measured && forward.hypot(lateral) > 0.001 {
            let snap = |v: f32| if v.abs() < 0.025 { 0. } else { v };
            (snap(lateral), snap(forward))
        } else {
            (self.side, self.front)
        }
    }
    fn cadence(self, base: f32, moving: bool) -> f32 {
        if moving {
            (base * self.speed.clamp(0.08, 1.65)).clamp(0.05, 4.)
        } else {
            base
        }
    }
}
pub(super) struct PaletteInput {
    pub action: Option<f32>,
    pub travel: f32,
    pub gallery: Option<u32>,
    pub traversal: Option<f32>,
    pub frame: Option<ContactFrame>,
    pub look: Option<[f32; 2]>,
}

#[test]
fn measured_gait_keeps_lateral_and_reverse_braking_without_retiming_idle() {
    let mut m = MotionInput {
        dt: 1. / 60.,
        side: 0.,
        front: 0.,
        turn: 0.,
        speed: 0.4,
        run: false,
        turn_delta: 0.,
        velocity: [0.001, -0.4],
    };
    assert_eq!(m.direction(true), (-0.4, 0.));
    assert_eq!(m.direction(false), (0., 0.));
    m.velocity = [-0.4, 0.];
    assert_eq!(m.direction(true), (0., -0.4));
    assert_eq!(m.cadence(2., true), 0.8);
    assert_eq!(m.cadence(2., false), 2.);
    m.speed = 1.65;
    assert_eq!(m.cadence(3., true), 4.);
}
pub(crate) struct Runtime {
    distance_cadence: bool,
    recipe: GraphRecipe,
    graph: StateGraph,
    palette: JointPalette,
    rows: Vec<[f32; 12]>,
    slots: [usize; 8],
    next: Vec<Vec<Option<usize>>>,
    last: usize,
    actions: Option<BakedActions>,
    names: Vec<String>,
    full_mask: Vec<f32>,
    gallery_last: Option<usize>,
    diagonal: Option<usize>,
    diagonal_weight: f32,
    presentation: Option<Presentation>,
    collision: Option<CollisionGuard>,
    contact_audit: bool,
    upper_aim: Option<UpperAim>,
    aim_dt: f32,
    aim_side: f32,
    aim_speed: f32,
    aim_turn: f32,
    aim_frames: u32,
    muscle_skin: Option<plusd_animation::MuscleSkin>,
    muscle_dt: f32,
    muscle_frames: u32,
}
fn bounded(dir: &Path, name: &str, limit: u64) -> Result<Vec<u8>, Box<dyn Error>> {
    if Path::new(name).file_name().and_then(|s| s.to_str()) != Some(name) {
        return Err("director filename invalid".into());
    }
    let path = dir.join(name).canonicalize()?;
    if !path.starts_with(dir) {
        return Err("director path outside scene".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("director input limit".into());
    }
    Ok(bytes)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum TraversalLink {
    Push,
    Stand,
    BrakeRight,
    BrakeLeft,
}
impl Runtime {
    pub(crate) fn has_links(&self) -> bool {
        self.presentation
            .as_ref()
            .is_some_and(|p| p.links.is_some())
    }
    pub(crate) fn live_ink(&self) -> bool {
        self.presentation.as_ref().is_some_and(|p| p.live_ink)
    }
    pub(crate) fn set_link(&mut self, link: Option<(TraversalLink, f32)>) {
        if let Some(p) = &mut self.presentation {
            p.link = link;
        }
    }
    pub(crate) fn has_launch_pair(&self) -> bool {
        self.presentation
            .as_ref()
            .is_some_and(Presentation::has_launch_pair)
    }

    pub(super) fn load(
        config: Recipe,
        dir: &Path,
        joints: usize,
        motion: &[u32],
    ) -> Result<Self, Box<dyn Error>> {
        let recipe = GraphRecipe::decode(&bounded(dir, &config.graph, 1024 * 1024)?)?;
        let bank = DirectorBank::decode(&bounded(dir, &config.bank, 128 * 1024 * 1024)?)?;
        if bank.director.pose().len() != joints {
            return Err("director joint count mismatch".into());
        }
        let palette = JointPalette::from_bind_pose(&bank.director.bind_pose()?)?;
        let names = bank.names.clone();
        let actions = BakedActions::from_motion(motion)?;
        eprintln!(
            "Director actions: {} baked slots, {} authored clips",
            actions.as_ref().map_or(0, BakedActions::slots),
            names.len()
        );
        let mut graph = recipe.bind(bank)?;
        let upper_aim = config
            .upper_aim
            .map(|recipe| UpperAim::new(graph.director(), recipe))
            .transpose()?;
        let muscle_skin = config
            .muscle_skin
            .map(|r| plusd_animation::MuscleSkin::new(graph.director(), r))
            .transpose()?;
        let presentation = config
            .presentation
            .map(|c| Presentation::new(c, &recipe, &mut graph, &names))
            .transpose()?;
        let collision = config
            .collision
            .map(|c| CollisionGuard::new(graph.director(), c))
            .transpose()?;
        let mut slots = [0; 8];
        for (slot, name) in slots.iter_mut().zip(config.states) {
            *slot = recipe
                .state_id(&name)
                .ok_or("scene director state missing")?;
        }
        if slots[0] != recipe.initial()? {
            return Err("scene initial must be idle".into());
        }
        let edges = recipe.transitions()?;
        let n = recipe.state_count();
        let mut next = vec![vec![None; n]; n];
        for (from, row) in next.iter_mut().enumerate() {
            row[from] = Some(from);
            let mut queue = vec![from];
            let mut i = 0;
            while i < queue.len() {
                let source = queue[i];
                i += 1;
                for e in &edges {
                    if e.from == source && row[e.to].is_none() {
                        row[e.to] = if source == from {
                            Some(e.to)
                        } else {
                            row[source]
                        };
                        queue.push(e.to);
                    }
                }
            }
        }
        // A navigation state must be able to return to every other requested state.
        if slots
            .iter()
            .any(|&a| slots.iter().any(|&b| next[a][b].is_none()))
        {
            return Err("navigation graph is not connected".into());
        }
        eprintln!("Director Vulkan: {} states, {} joints", n, joints);
        Ok(Self {
            distance_cadence: config.distance_cadence,
            recipe,
            graph,
            palette,
            rows: vec![[0.; 12]; joints],
            slots,
            next,
            last: 0,
            actions,
            names,
            full_mask: vec![1.; joints],
            gallery_last: None,
            diagonal: None,
            diagonal_weight: 0.,
            presentation,
            collision,
            contact_audit: std::env::var_os("PLUSD_ANIMATION_CONTACT_AUDIT").is_some(),
            upper_aim,
            aim_dt: 0.,
            aim_side: 0.,
            aim_speed: 0.,
            aim_turn: 0.,
            aim_frames: 0,
            muscle_skin,
            muscle_dt: 0.,
            muscle_frames: 0,
        })
    }
    pub(crate) fn tick(&mut self, input: MotionInput) {
        let MotionInput {
            dt,
            turn,
            speed,
            run,
            turn_delta,
            ..
        } = input;
        let (side, front) = input.direction(self.distance_cadence);
        if dt <= 0. {
            return;
        }
        if self.muscle_skin.is_some() {
            self.muscle_dt = (self.muscle_dt + dt).min(0.25);
        }
        if self.upper_aim.is_some() {
            self.aim_dt = (self.aim_dt + dt).min(0.25);
            self.aim_speed = speed.clamp(0., 1.);
            self.aim_side = side.clamp(-1., 1.) * self.aim_speed;
            self.aim_turn = (turn_delta / dt).clamp(-3., 3.);
        }
        let slot = if speed < 0.04 {
            if turn > 0.25 {
                5
            } else if turn < -0.25 {
                6
            } else {
                0
            }
        } else if side.abs() > front.abs() + if self.distance_cadence { 0.025 } else { 0. } {
            if side < 0. { 3 } else { 4 }
        } else if front < 0. {
            2
        } else if (run && (speed >= 0.7 || (self.last == 7 && speed >= 0.55)))
            || (self.distance_cadence && self.last == 7 && input.front == 0. && input.side == 0.)
        {
            7
        } else {
            1
        };
        // Blend the smaller input direction into the dominant gait. Both clips
        // share normalized contact phase, and the weight fades rather than
        // switching at a camera/input threshold. Gameplay movement is untouched.
        let (secondary, weight) = if speed >= 0.04 && side.abs() > 0.01 && front.abs() > 0.01 {
            let sagittal = if front < 0. {
                2
            } else if run {
                7
            } else {
                1
            };
            let lateral = if side < 0. { 3 } else { 4 };
            (
                Some(self.slots[if slot == lateral { sagittal } else { lateral }]),
                side.abs().min(front.abs()) / (side.abs() + front.abs()),
            )
        } else {
            (None, 0.)
        };
        let step = (dt * 8.).min(1.);
        if self.diagonal != secondary && self.diagonal_weight > 0. {
            self.diagonal_weight = (self.diagonal_weight - step).max(0.);
        } else {
            self.diagonal = secondary;
            self.diagonal_weight += (weight - self.diagonal_weight).clamp(-step, step);
            self.diagonal_weight = self.diagonal_weight.clamp(0., 0.5);
        }
        let desired = self.slots[slot];
        let current = self.graph.current();
        let before_clip = self.graph.director().active_base();
        let alignment = if self.contact_audit {
            self.next[current][desired]
                .filter(|&target| target != current)
                .and_then(|target| self.graph.phase_alignment(target))
                .map(|(phase, method)| (self.graph.director().base_phase(), phase, method))
        } else {
            None
        };
        if let Some(target) = self.next[current][desired]
            && let Some(rate) = self.recipe.state_rate(target)
            && self
                .graph
                .request(
                    target,
                    input.cadence(
                        rate,
                        self.distance_cadence
                            && [1, 2, 3, 4, 7].iter().any(|&i| self.slots[i] == target),
                    ),
                )
                .is_ok()
            && self.graph.advance(dt).is_ok()
            && current != target
        {
            eprintln!("Director state: {}", self.graph.current_name());
            if let Some((phase_before, phase, method)) = alignment {
                eprintln!(
                    "Director phase alignment: method={method:?} source={phase_before:.5} candidate={phase:.5}"
                );
            }
        }
        if current == self.graph.current()
            && before_clip != self.graph.director().active_base()
            && self.contact_audit
        {
            eprintln!(
                "Director automatic variant: {} -> {}",
                before_clip,
                self.graph.director().active_base()
            );
        }
        self.last = slot;
        if let Some(p) = self.presentation.as_mut() {
            p.tick(input);
        }
    }
    pub(crate) fn visual_facing(&mut self, camera: f32) -> f32 {
        self.upper_aim.as_mut().map_or(camera, |upper| {
            upper.visual_facing(camera, self.aim_side, self.aim_dt)
        })
    }
    pub(super) fn palette(
        &mut self,
        motion: &[u32],
        input: PaletteInput,
        ground: impl FnMut([f32; 2]) -> Option<f32>,
    ) -> Result<&[[f32; 12]], &'static str> {
        let PaletteInput {
            action,
            travel,
            gallery,
            traversal,
            frame,
            look,
        } = input;
        let mut protection = 0.;
        let mut traversal_replaced = false;
        if let Some(frame) = gallery {
            // Fixed-input QA only, source clips in bank order. Do not request a
            // gameplay state, adjust simulation, or advance a second clock.
            let index = (frame / 60) as usize % self.names.len();
            let phase = (frame % 60) as f32 / 59.;
            if self.gallery_last != Some(index) {
                eprintln!("Director gallery: {index} {}", self.names[index]);
                self.gallery_last = Some(index);
            }
            self.graph
                .director_mut()
                .compose_phase_layers(&[PhaseLayer {
                    clip: index,
                    phase,
                    weight: 1.,
                    mask: &self.full_mask,
                }])?;
        } else if let Some(p) = self.presentation.as_mut() {
            let diagonal = self
                .diagonal
                .filter(|_| self.diagonal_weight > 0.)
                .and_then(|s| self.graph.aligned_sample(s))
                .map(|(i, phase)| (i, phase, self.diagonal_weight));
            (protection, traversal_replaced) = p.compose(
                &mut self.graph,
                &self.full_mask,
                diagonal,
                action,
                travel,
                traversal,
                frame,
                ground,
            )?;
        } else if self.diagonal_weight > 0.
            && let Some((clip, phase)) = self.diagonal.and_then(|s| self.graph.aligned_sample(s))
        {
            self.graph
                .director_mut()
                .compose_phase_layers(&[PhaseLayer {
                    clip,
                    phase,
                    weight: self.diagonal_weight,
                    mask: &self.full_mask,
                }])?;
        }
        self.palette
            .write_rows(self.graph.director().pose(), &mut self.rows)?;
        let mut baked = false;
        if gallery.is_none()
            && !traversal_replaced
            && let (Some(bank), Some(phase)) = (&self.actions, action)
        {
            bank.apply(
                motion,
                phase,
                travel.max(protection * 0.8).clamp(0., 1.),
                &mut self.rows,
            )?;
            baked = true;
        }
        let mut upper_applied = false;
        if let Some(upper) = &mut self.upper_aim {
            let dt = std::mem::take(&mut self.aim_dt);
            if gallery.is_some() || traversal.is_some() {
                upper.reset();
            } else if let (Some(look), Some(frame)) = (look, frame) {
                let delta = look[0] - frame.yaw;
                let yaw =
                    delta.sin().atan2(delta.cos()) + self.aim_turn * 0.12 - self.aim_side * 0.04;
                let report = upper.apply_cadence(
                    &self.palette,
                    &mut self.rows,
                    dt,
                    [yaw, look[1] * 0.7],
                    self.graph.director().base_phase(),
                    travel.max(self.aim_speed).clamp(0., 1.),
                )?;
                upper_applied = report.changed > 0;
                self.aim_frames = self.aim_frames.saturating_add(1);
                if self.contact_audit && self.aim_frames.is_multiple_of(60) {
                    eprintln!(
                        "Director upper_aim yaw={:.6} pitch={:.6} roll={:.6} joints={} baked={baked}",
                        report.yaw, report.pitch, report.roll, report.changed
                    );
                }
            } else {
                upper.reset();
            }
        }
        if let Some(c) = self.collision.as_mut() {
            c.apply(
                &self.palette,
                &mut self.rows,
                self.graph.director().pose(),
                baked,
                upper_applied,
                frame,
                gallery.is_some(),
            );
        }
        if let Some(muscle) = &mut self.muscle_skin {
            let dt = std::mem::take(&mut self.muscle_dt);
            let report = muscle.apply(&self.palette, &mut self.rows, dt, travel.clamp(0., 1.))?;
            self.muscle_frames = self.muscle_frames.saturating_add(1);
            if self.contact_audit && self.muscle_frames.is_multiple_of(60) {
                eprintln!(
                    "Director muscle_skin segments={} radial={:.6}",
                    report.segments, report.peak_radial
                );
            }
        }
        Ok(&self.rows)
    }
}
