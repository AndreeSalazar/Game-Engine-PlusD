//! Optional, scene-declared animation presentation. Receives existing movement
//! and traversal signals; never decides movement, damage or world state.
use plusd_animation::{
    BodyBalance, BodyBalanceRecipe, ContactFrame, ContactSettings, FollowRecipe, FootContacts,
    FootSpec, GraphRecipe, GripContact, Interpolation, JointMask, PhaseLayer, PoseBridge,
    PriorityLayer, SecondaryPose, StateGraph,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PresentationRecipe {
    contacts: Option<ContactsRecipe>,
    hold: Option<HoldRecipe>,
    grip: Option<GripRecipe>,
    transitions: Option<TransitionsRecipe>,
    transition_root: Option<usize>,
    traversal: Option<[Option<String>; 8]>,
    traversal_links: Option<[String; 4]>,
    #[serde(default)]
    live_ink: bool,
    #[serde(default)]
    air_tail: Option<String>,
    traversal_fade: Option<f32>,
    secondary_follow: Option<FollowRecipe>,
    body_balance: Option<BodyBalanceRecipe>,
    #[serde(default)]
    momentum: Option<plusd_animation::MomentumRecipe>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactsRecipe {
    feet: [FootSpec; 2],
    settings: ContactSettings,
    #[serde(default)]
    floor_guard: bool,
    support: Vec<SupportRecipe>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SupportRecipe {
    state: String,
    offsets: [f32; 2],
    fraction: f32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoldRecipe {
    clip: String,
    roots: Vec<usize>,
    weight: f32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GripRecipe {
    clip: String,
    phase: f32,
    chain: [usize; 3],
    driver: usize,
    weight: f32,
    max_distance: f32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransitionsRecipe {
    start_walk: String,
    stop_walk: String,
    start_run: String,
    stop_run: String,
    turn_left: String,
    turn_right: String,
    walk_to_run: Option<String>,
    run_to_walk: Option<String>,
}
#[derive(Clone, Copy)]
struct Cue {
    clip: usize,
    duration: f32,
    age: f32,
    scale: f32,
}
impl Cue {
    fn phase(self) -> f32 {
        (self.age / self.duration).clamp(0., 1.)
    }
    fn weight(self) -> f32 {
        let p = self.phase();
        let smooth = |t: f32| {
            let u = t.clamp(0., 1.);
            u * u * (3. - 2. * u)
        };
        smooth(p / 0.18) * (1. - smooth((p - 0.72) / 0.28)) * self.scale
    }
}
struct Hold {
    clip: usize,
    duration: f32,
    mask: JointMask,
    maximum: f32,
    weight: f32,
}
struct Grip {
    binding: GripContact,
    maximum: f32,
    weight: f32,
}
pub(super) struct Presentation {
    contacts: Option<FootContacts>,
    support: Vec<(usize, [f32; 2], f32)>,
    hold: Option<Hold>,
    grip: Option<Grip>,
    cues: Option<[(usize, f32); 8]>,
    transition_mask: Option<JointMask>,
    switch_cues: bool,
    cue: Option<Cue>,
    previous: Option<Cue>,
    moving: bool,
    running: bool,
    turn: f32,
    traversal: [Option<usize>; 8],
    pub(super) links: Option<[usize; 4]>,
    pub(super) link: Option<(super::TraversalLink, f32)>,
    pub(super) live_ink: bool,
    air_tail: Option<usize>,
    last_traversal: Option<usize>,
    traversal_bridge: Option<PoseBridge>,
    secondary_motion: Option<SecondaryPose>,
    body_balance: Option<BodyBalance>,
    body_input: [f32; 3],
    momentum: Option<plusd_animation::MomentumResponse>,
    clock: f32,
    dt: f32,
    audit: bool,
    count: u32,
    solved: u32,
    rejected: u32,
    before: f32,
    after: f32,
    grip_count: u32,
    grip_before: f32,
    grip_after: f32,
    floor_checked: u32,
    floor_fixed: u32,
    floor_rejected: u32,
    floor_before: f32,
    floor_after: f32,
}
fn clip(names: &[String], name: &str) -> Result<usize, &'static str> {
    names
        .iter()
        .position(|n| n == name)
        .ok_or("presentation clip absent")
}
fn priority_layer(
    priority: i32,
    clip: usize,
    phase: f32,
    weight: f32,
    mask: &[f32],
) -> PriorityLayer<'_> {
    PriorityLayer {
        priority,
        layer: PhaseLayer {
            clip,
            phase,
            weight,
            mask,
        },
    }
}
fn approach(old: f32, goal: f32, dt: f32) -> f32 {
    old + (goal - old).clamp(-dt * 8., dt * 8.)
}
impl Presentation {
    pub(super) fn has_launch_pair(&self) -> bool {
        self.traversal[6].is_some() && self.traversal[7].is_some()
    }

    pub(super) fn new(
        c: PresentationRecipe,
        recipe: &GraphRecipe,
        graph: &mut StateGraph,
        names: &[String],
    ) -> Result<Self, &'static str> {
        let momentum = c
            .momentum
            .map(plusd_animation::MomentumResponse::new)
            .transpose()?;
        let body_balance = c
            .body_balance
            .map(|recipe| BodyBalance::new(graph.director(), recipe))
            .transpose()?;
        let secondary_motion = c
            .secondary_follow
            .map(|mut follow| {
                // The host may protect additional bones; IK chain and probe joints
                // are always protected by the Director, even if omitted by art.
                if let Some(contacts) = &c.contacts {
                    for foot in &contacts.feet {
                        follow.protected.extend(foot.chain);
                        follow
                            .protected
                            .extend(foot.probes.iter().map(|probe| probe.joint));
                    }
                }
                if let Some(grip) = &c.grip {
                    follow.protected.extend(grip.chain);
                    follow.protected.push(grip.driver);
                }
                follow.protected.sort_unstable();
                follow.protected.dedup();
                SecondaryPose::new(graph.director(), follow)
            })
            .transpose()?;
        let mut support = Vec::new();
        let mut contacts = None;
        if let Some(c) = c.contacts {
            if c.support.len() > 128 {
                return Err("support recipe limit");
            }
            for s in c.support {
                let id = recipe.state_id(&s.state).ok_or("support state absent")?;
                if !s.offsets.iter().all(|f| (0. ..1.).contains(f))
                    || !(0.05..=1.).contains(&s.fraction)
                    || support.iter().any(|(i, _, _)| *i == id)
                {
                    return Err("invalid support window");
                }
                support.push((id, s.offsets, s.fraction));
            }
            let mut feet = FootContacts::new(graph.director(), c.feet, c.settings)?;
            feet.enable_floor_guard(c.floor_guard);
            contacts = Some(feet);
        }
        let mut hold = None;
        if let Some(h) = c.hold {
            let i = clip(names, &h.clip)?;
            let d = graph.director_mut();
            let n = d.pose().len();
            if h.roots.is_empty()
                || h.roots.len() > 16
                || h.roots.iter().any(|&r| r >= n)
                || !(0. ..=1.).contains(&h.weight)
            {
                return Err("invalid hold layer");
            }
            let roots: Vec<_> = h.roots.iter().map(|&j| (j, 1.)).collect();
            let mask = JointMask::subtrees(d, &roots, &[])?;
            d.set_clip_interpolation(i, Interpolation::Linear)?;
            let duration = d.clip_duration(i).ok_or("hold duration")?;
            let _ = d.smooth_closed_loop(i, (1. / 24f32).min(duration / 2.));
            hold = Some(Hold {
                clip: i,
                duration,
                mask,
                maximum: h.weight,
                weight: 0.,
            });
        }
        let mut grip = None;
        if let Some(g) = c.grip {
            if !(0. ..=1.).contains(&g.weight) {
                return Err("grip weight");
            }
            let i = clip(names, &g.clip)?;
            let binding = GripContact::capture(
                graph.director_mut(),
                g.chain,
                g.driver,
                i,
                g.phase,
                g.max_distance,
            )?;
            grip = Some(Grip {
                binding,
                maximum: g.weight,
                weight: 0.,
            });
        }
        let transition_mask = c
            .transition_root
            .map(|root| JointMask::subtrees(graph.director(), &[(root, 1.)], &[]))
            .transpose()?;
        let mut cues = None;
        let mut switch_cues = false;
        if let Some(t) = c.transitions {
            let mut slots = [(0, 0.); 8];
            switch_cues = t.walk_to_run.is_some() && t.run_to_walk.is_some();
            if t.walk_to_run.is_some() != t.run_to_walk.is_some() {
                return Err("gait switch cues require both directions");
            }
            let wtr = t.walk_to_run.unwrap_or_else(|| t.start_run.clone());
            let rtw = t.run_to_walk.unwrap_or_else(|| t.start_walk.clone());
            for (slot, name) in slots.iter_mut().zip([
                t.start_walk,
                t.stop_walk,
                t.start_run,
                t.stop_run,
                t.turn_left,
                t.turn_right,
                wtr,
                rtw,
            ]) {
                let i = clip(names, &name)?;
                let d = graph.director_mut();
                d.set_clip_interpolation(i, Interpolation::Linear)?;
                *slot = (i, d.clip_duration(i).ok_or("cue duration")?);
            }
            cues = Some(slots);
        }
        let mut traversal = [None; 8];
        if let Some(t) = c.traversal {
            for (dst, name) in traversal.iter_mut().zip(t) {
                if let Some(name) = name {
                    let i = clip(names, &name)?;
                    graph
                        .director_mut()
                        .set_clip_interpolation(i, Interpolation::Linear)?;
                    *dst = Some(i);
                }
            }
        }
        let links = if let Some(entries) = c.traversal_links {
            if traversal.iter().any(Option::is_none) {
                return Err("traversal_links requires eight traversal clips");
            }
            let mut clips = [0; 4];
            for (dst, name) in clips.iter_mut().zip(entries) {
                *dst = clip(names, &name)?;
                graph
                    .director_mut()
                    .set_clip_interpolation(*dst, Interpolation::Linear)?;
            }
            Some(clips)
        } else {
            None
        };
        let air_tail = c.air_tail.map(|name| clip(names, &name)).transpose()?;
        if let Some(i) = air_tail {
            graph
                .director_mut()
                .set_clip_interpolation(i, Interpolation::Linear)?;
        }
        let traversal_bridge = c
            .traversal_fade
            .map(|seconds| PoseBridge::new(graph.director(), seconds))
            .transpose()?;
        Ok(Self {
            transition_mask,
            contacts,
            support,
            hold,
            grip,
            cues,
            switch_cues,
            cue: None,
            previous: None,
            moving: false,
            running: false,
            turn: 0.,
            traversal,
            links,
            link: None,
            live_ink: c.live_ink,
            air_tail,
            last_traversal: None,
            traversal_bridge,
            secondary_motion,
            body_balance,
            body_input: [0.; 3],
            momentum,
            clock: 0.,
            dt: 0.,
            audit: std::env::var_os("PLUSD_ANIMATION_CONTACT_AUDIT").is_some(),
            count: 0,
            solved: 0,
            rejected: 0,
            before: 0.,
            after: 0.,
            grip_count: 0,
            grip_before: 0.,
            grip_after: 0.,
            floor_checked: 0,
            floor_fixed: 0,
            floor_rejected: 0,
            floor_before: 0.,
            floor_after: 0.,
        })
    }
    pub(super) fn tick(&mut self, input: super::MotionInput) {
        let super::MotionInput {
            dt,
            side,
            front,
            turn_delta,
            speed,
            run,
            velocity,
            ..
        } = input;
        self.dt = (self.dt + dt).min(0.25);
        if self.body_balance.is_some() {
            let magnitude = side.hypot(front).max(1.);
            let motion = (speed / 0.5).clamp(0., 1.);
            self.body_input = [
                front / magnitude * motion,
                side / magnitude * motion,
                (turn_delta / dt.max(1e-5) / 2.).clamp(-1., 1.),
            ];
        }
        if let Some(m) = &mut self.momentum {
            self.body_input = m.sample(
                dt,
                [
                    velocity[0],
                    velocity[1],
                    (turn_delta / dt.max(1e-5) / 2.).clamp(-1., 1.),
                ],
            );
        }
        self.clock = (self.clock + dt).rem_euclid(3600.);
        if let Some(q) = &mut self.cue {
            q.age += dt;
            if q.age >= q.duration {
                self.cue = None;
            }
        }
        if let Some(q) = &mut self.previous {
            q.age += dt;
            q.scale = (q.scale - dt * 10.).max(0.);
            if q.scale == 0. || q.age >= q.duration {
                self.previous = None;
            }
        }
        let moving = side.abs() + front.abs() > 0.01;
        let mut event = if self.switch_cues && moving && self.moving && run != self.running {
            Some(if run { 6 } else { 7 })
        } else if moving && (!self.moving || run != self.running) {
            Some(if run { 2 } else { 0 })
        } else if !moving && self.moving {
            Some(if self.running { 3 } else { 1 })
        } else {
            None
        };
        if speed < 0.04 && !moving && turn_delta.abs() > 0.0001 {
            if self.turn * turn_delta < 0. {
                self.turn = 0.;
            }
            self.turn += turn_delta;
            if self.turn.abs() >= std::f32::consts::PI {
                event = Some(if self.turn > 0. { 4 } else { 5 });
                self.turn = 0.;
            }
        } else {
            self.turn = 0.;
        }
        self.moving = moving;
        self.running = run;
        if let (Some(e), Some(cues)) = (event, self.cues) {
            if let Some(q) = self.cue.take() {
                self.previous = Some(q);
            }
            let (clip, duration) = cues[e];
            self.cue = Some(Cue {
                clip,
                duration,
                age: 0.,
                scale: 1.,
            });
            if self.audit {
                eprintln!("Director transition cue {e} clip={clip}");
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn compose(
        &mut self,
        graph: &mut StateGraph,
        full: &[f32],
        diagonal: Option<(usize, f32, f32)>,
        action: Option<f32>,
        travel: f32,
        traversal: Option<f32>,
        frame: Option<ContactFrame>,
        ground: impl FnMut([f32; 2]) -> Option<f32>,
    ) -> Result<(f32, bool), &'static str> {
        let dt = std::mem::take(&mut self.dt);
        let mut layers = [priority_layer(0, 0, 0., 0., full); 4];
        let mut len = 0;
        if let Some((i, p, w)) = diagonal {
            layers[len] = priority_layer(10, i, p, w, full);
            len += 1;
        }
        let traversal_sample = traversal.and_then(|v| {
            if let (Some((gesture, phase)), Some(links)) = (self.link, self.links) {
                let i = gesture as usize;
                return Some((8 + i, links[i], phase.clamp(0., 1.)));
            }
            let u = (v.clamp(0., 0.999999)) * 8.;
            let i = u as usize;
            self.traversal[i].map(|clip| (i, clip, ((u.fract() * 49. - 6.) / 36.).clamp(0., 1.)))
        });
        if let Some(h) = &mut self.hold {
            h.weight = approach(
                h.weight,
                if action.is_none() && traversal.is_none() {
                    travel * h.maximum
                } else {
                    0.
                },
                dt,
            );
            if h.weight > 0.001 {
                layers[len] = priority_layer(
                    20,
                    h.clip,
                    (self.clock / h.duration).fract(),
                    h.weight,
                    h.mask.weights(),
                );
                len += 1;
            }
        }
        if traversal.is_none() && action.is_none() {
            for (order, q) in [self.previous, self.cue].into_iter().enumerate() {
                let Some(q) = q else { continue };
                let weight = q.weight();
                if weight > 0.001 {
                    // Authoring the start/brake as an upper layer keeps the
                    // planted leg and its contact clock on the directional gait.
                    let mask = self
                        .transition_mask
                        .as_ref()
                        .map_or(full, JointMask::weights);
                    layers[len] =
                        priority_layer(30 + order as i32, q.clip, q.phase(), weight, mask);
                    len += 1;
                }
            }
        }
        if let Some((slot, clip, phase)) = traversal_sample {
            if self.audit && self.last_traversal != Some(slot) {
                eprintln!("Director traversal slot={slot} clip={clip}");
            }
            self.last_traversal = Some(slot);
            layers[0] = priority_layer(40, clip, phase, 1., full);
            len = 1;
            if slot == 4
                && let Some(tail) = self.air_tail
            {
                layers[0].layer.phase = (phase / 0.65).min(1.);
                let p = ((phase - 0.45) / 0.20).clamp(0., 1.);
                if p > 0. {
                    layers[1] = priority_layer(
                        41,
                        tail,
                        ((phase - 0.45) / 0.55).clamp(0., 1.),
                        p * p * (3. - 2. * p),
                        full,
                    );
                    len = 2;
                }
            }
        } else {
            self.last_traversal = None;
        }
        let active = frame.is_some_and(|f| f.enabled) && traversal.is_none();
        graph
            .director_mut()
            .compose_priority_layers(&layers[..len])?;
        if let Some(bridge) = &mut self.traversal_bridge {
            let report = bridge.apply(
                graph.director_mut(),
                traversal_sample.map(|(slot, _, _)| slot as u32),
                dt,
            )?;
            if self.audit && report.started {
                eprintln!(
                    "Director presentation bridge key={:?} progress={:.3}",
                    traversal_sample.map(|(slot, _, _)| slot),
                    report.progress
                );
            }
        }
        if let Some(balance) = &mut self.body_balance {
            if action.is_some() || traversal.is_some() {
                balance.reset();
                if let Some(m) = &mut self.momentum {
                    m.reset();
                }
            } else {
                let report = balance.apply(graph.director_mut(), dt, self.body_input, 1.)?;
                if self.audit && self.count.is_multiple_of(60) {
                    if self.momentum.is_some() {
                        eprintln!(
                            "Director momentum front={:.5} side={:.5} turn={:.5}",
                            self.body_input[0], self.body_input[1], self.body_input[2]
                        );
                    }
                    eprintln!(
                        "Director body_balance joints={} max_angle={:.6}",
                        report.driven, report.max_angle
                    );
                }
            }
        }
        if let Some(follow) = &mut self.secondary_motion {
            let report = follow.apply(graph.director_mut(), dt)?;
            if self.audit && self.count.is_multiple_of(60) {
                eprintln!(
                    "Director secondary joints={} max_lag={:.6}",
                    report.filtered, report.max_lag
                );
            }
        }
        let mut protection = 0.;
        if let Some(contacts) = &mut self.contacts {
            if let Some(mut f) = frame.filter(|_| active) {
                f.dt = dt;
                f.support = [None; 2];
                if diagonal.is_none()
                    && (self.transition_mask.is_some()
                        || (self.cue.is_none() && self.previous.is_none()))
                    && let Some((_, off, fraction)) =
                        self.support.iter().find(|(i, _, _)| *i == graph.current())
                {
                    let phase = graph.director().base_phase();
                    f.support = off.map(|v| Some((phase + v).fract() < *fraction));
                }
                let stats = contacts.apply(graph.director_mut(), f, ground);
                protection = stats.weight;
                self.solved += stats.solved;
                self.rejected += stats.rejected;
                self.before += stats.before;
                self.after += stats.after;
                if self.audit {
                    self.floor_checked = self.floor_checked.saturating_add(stats.floor_checked);
                    self.floor_fixed = self.floor_fixed.saturating_add(stats.floor_fixed);
                    self.floor_rejected = self.floor_rejected.saturating_add(stats.floor_rejected);
                    self.floor_before += stats.floor_before;
                    self.floor_after += stats.floor_after;
                }
            } else {
                contacts.reset();
            }
        }
        if let Some(g) = &mut self.grip {
            g.weight = approach(
                g.weight,
                if active && action.is_none() {
                    g.maximum
                } else {
                    0.
                },
                dt,
            );
            if g.weight > 0.001
                && let Ok(Some((before, after))) = g.binding.apply(graph.director_mut(), g.weight)
            {
                self.grip_count += 1;
                self.grip_before += before;
                self.grip_after += after;
            }
        }
        if self.audit {
            self.count += 1;
            if self.count.is_multiple_of(60) {
                eprintln!(
                    "Director contacts frames={} solved={} rejected={} error_before={:.5} error_after={:.5} grips={} grip_before={:.5} grip_after={:.5}",
                    self.count,
                    self.solved,
                    self.rejected,
                    self.before,
                    self.after,
                    self.grip_count,
                    self.grip_before,
                    self.grip_after
                );
                if self.floor_checked > 0 {
                    eprintln!(
                        "Director sole_guard checks={} fixed={} rejected={} depth_before={:.6} depth_after={:.6}",
                        self.floor_checked,
                        self.floor_fixed,
                        self.floor_rejected,
                        self.floor_before,
                        self.floor_after
                    );
                }
            }
        }
        Ok((protection, traversal_sample.is_some()))
    }
}
