//! Data-driven bridge between host decisions and the single existing Director.
//! A graph never decides game rules (speed, input, damage, contacts or camera).
use crate::{
    AlignmentMethod, AnimationEvents, CycleLandmarks, Director, DirectorBank, MarkerReport,
    PhasePolicy, Playback,
};
use alloc::{string::String, vec::Vec};

pub type StateId = usize;

/// The two correspondingly named contact markers of an authored complete cycle.
/// Values are normalized phase, not wall time. They need not be half a cycle apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CycleMarkers {
    pub first: f32,
    pub second: f32,
}
impl CycleMarkers {
    pub fn valid(self) -> bool {
        [self.first, self.second]
            .iter()
            .all(|v| v.is_finite() && (0.0..1.0).contains(v))
            && (self.first - self.second).abs() > 0.0001
            && (self.first - self.second).abs() < 0.9999
    }

    /// Piecewise mapping preserves progress between corresponding events,
    /// including the segment that crosses the cycle boundary.
    pub fn map_to(self, target: Self, phase: f32) -> Option<f32> {
        if !self.valid() || !target.valid() || !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return None;
        }
        let positive = |v: f32| {
            if v < 0. {
                v + 1.
            } else if v >= 1. {
                v - 1.
            } else {
                v
            }
        };
        let t = positive(phase - self.first);
        let a = positive(self.second - self.first);
        let b = positive(target.second - target.first);
        let mapped = if t < a {
            t / a * b
        } else {
            b + (t - a) / (1. - a) * (1. - b)
        };
        Some(positive(target.first + mapped))
    }
}

/// State bindings belong to scene/game data. The host chooses logical state and
/// rate, while this graph resolves the authored clip and transition mechanics.
pub struct GraphState<'a> {
    pub name: &'a str,
    pub clip: &'a str,
    pub playback: Playback,
    pub fade: f32,
    pub phase: PhasePolicy,
    pub markers: Option<CycleMarkers>,
}
/// Optional explicit edge. The host still owns the conditions that request it.
#[derive(Clone, Copy, Debug)]
pub struct GraphTransition {
    pub from: StateId,
    pub to: StateId,
    pub fade: f32,
    pub phase: PhasePolicy,
}
struct BoundState {
    name: String,
    clip: usize,
    playback: Playback,
    fade: f32,
    phase: PhasePolicy,
    markers: Option<CycleMarkers>,
    landmarks: Option<CycleLandmarks>,
    variants: Vec<usize>,
    variation_cycles: u32,
    interpolation: Option<crate::Interpolation>,
}

/// Owns exactly one bank/director. Binding validates all required clips before
/// the first animation tick. State dispatch allocates nothing.
pub struct StateGraph {
    bank: DirectorBank,
    states: Vec<BoundState>,
    current: StateId,
    edges: Option<Vec<GraphTransition>>,
    variant_cursor: usize,
    cycle_count: u32,
}
impl StateGraph {
    pub fn bind(
        mut bank: DirectorBank,
        states: &[GraphState<'_>],
        initial: StateId,
    ) -> Result<Self, &'static str> {
        if states.is_empty() || states.len() > 128 || initial >= states.len() {
            return Err("invalid state graph size");
        }
        let mut bound: Vec<BoundState> = Vec::with_capacity(states.len());
        for state in states {
            if state.name.is_empty()
                || state.name.len() > 256
                || state.name.chars().any(char::is_control)
                || bound.iter().any(|s| s.name == state.name)
                || !state.fade.is_finite()
                || !(0.0..=10.0).contains(&state.fade)
                || state
                    .markers
                    .is_some_and(|m| !m.valid() || state.playback != Playback::Loop)
            {
                return Err("invalid or duplicate graph state");
            }
            let clip = bank.clip_index(state.clip).ok_or("graph clip not found")?;
            bound.push(BoundState {
                name: String::from(state.name),
                clip,
                playback: state.playback,
                fade: state.fade,
                phase: state.phase,
                markers: state.markers,
                landmarks: None,
                variants: Vec::new(),
                variation_cycles: 1,
                interpolation: None,
            });
        }
        let first = &bound[initial];
        bank.director
            .play_base(first.clip, first.playback, 1., 0., PhasePolicy::Restart)?;
        Ok(Self {
            bank,
            states: bound,
            current: initial,
            edges: None,
            variant_cursor: 0,
            cycle_count: 0,
        })
    }
    /// For authored graphs, every transition is explicitly allowed. A missing
    /// route fails before changing the active pose. Repeated state requests
    /// remain valid updates even when no self-edge exists.
    pub fn bind_with_transitions(
        bank: DirectorBank,
        states: &[GraphState<'_>],
        initial: StateId,
        edges: &[GraphTransition],
    ) -> Result<Self, &'static str> {
        if edges.len() > 4096 {
            return Err("transition limit");
        }
        let n = states.len();
        if n == 0 || n > 128 || initial >= n {
            return Err("invalid state graph size");
        }
        for (i, e) in edges.iter().enumerate() {
            if e.from >= n
                || e.to >= n
                || e.from == e.to
                || !e.fade.is_finite()
                || !(0.0..=10.0).contains(&e.fade)
                || edges[..i].iter().any(|p| p.from == e.from && p.to == e.to)
            {
                return Err("invalid or duplicate transition");
            }
        }
        let mut reached = alloc::vec![false;n];
        reached[initial] = true;
        for _ in 0..n {
            for e in edges {
                if reached[e.from] {
                    reached[e.to] = true;
                }
            }
        }
        if reached.iter().any(|v| !*v) {
            return Err("unreachable graph state");
        }
        let mut graph = Self::bind(bank, states, initial)?;
        graph.edges = Some(edges.to_vec());
        Ok(graph)
    }
    /// Deterministic loop variants declared by art, not by gameplay. The base
    /// clip is always first; alternatives are traversed in the declared order.
    /// Validate closure before accepting any alternative.
    pub fn configure_variants(
        &mut self,
        state: StateId,
        clips: &[&str],
        every: u32,
    ) -> Result<(), &'static str> {
        let spec = self.states.get(state).ok_or("unknown variant state")?;
        if spec.playback != Playback::Loop
            || clips.len() > 16
            || every == 0
            || every > 1000
            || (spec.landmarks.is_some() && !clips.is_empty())
        {
            return Err("invalid loop variants");
        }
        let mut variants = alloc::vec![spec.clip];
        for &name in clips {
            let clip = self.bank.clip_index(name).ok_or("variant clip not found")?;
            if variants.contains(&clip) {
                return Err("duplicate variant");
            }
            let report = self.bank.director.loop_report(clip)?;
            if report.translation > 0.001 || report.rotation_radians > 0.002 || report.scale > 0.001
            {
                return Err("variant loop is not closed");
            }
            variants.push(clip);
        }
        let report = self.bank.director.loop_report(spec.clip)?;
        if report.translation > 0.001 || report.rotation_radians > 0.002 || report.scale > 0.001 {
            return Err("base variant loop is not closed");
        }
        self.states[state].variants = variants;
        self.states[state].variation_cycles = every;
        if state == self.current {
            self.variant_cursor = 0;
            self.cycle_count = 0;
        }
        Ok(())
    }
    /// Configure smoothing only for explicitly linear authored states. Reject
    /// conflicting interpolation for the same clip instead of silently changing
    /// another state's look. Variants inherit the state's interpolation.
    pub fn configure_interpolation(
        &mut self,
        state: StateId,
        mode: crate::Interpolation,
    ) -> Result<(), &'static str> {
        let spec = self
            .states
            .get(state)
            .ok_or("unknown interpolation state")?;
        let clips = if spec.variants.is_empty() {
            alloc::vec![spec.clip]
        } else {
            spec.variants.clone()
        };
        for &clip in &clips {
            for (i, other) in self.states.iter().enumerate() {
                if i != state
                    && (other.clip == clip || other.variants.contains(&clip))
                    && other.interpolation.is_some_and(|m| {
                        core::mem::discriminant(&m) != core::mem::discriminant(&mode)
                    })
                {
                    return Err("conflicting clip interpolation");
                }
            }
        }
        for clip in clips {
            self.bank.director.set_clip_interpolation(clip, mode)?;
            if spec.playback == Playback::Loop && matches!(mode, crate::Interpolation::Linear) {
                let window = (1. / self.bank.fps as f32)
                    .min(self.bank.director.clip_duration(clip).ok_or("duration")? / 2.);
                let _ = self.bank.director.smooth_closed_loop(clip, window);
            }
        }
        self.states[state].interpolation = Some(mode);
        Ok(())
    }
    pub fn state_id(&self, name: &str) -> Option<StateId> {
        self.states.iter().position(|state| state.name == name)
    }
    pub fn current(&self) -> StateId {
        self.current
    }
    pub fn current_name(&self) -> &str {
        &self.states[self.current].name
    }
    /// Bind artist-declared landmarks to one loop. Variants need their own
    /// timing tracks, so this API deliberately declines multi-variant states.
    pub fn configure_cycle_landmarks(
        &mut self,
        state: StateId,
        landmarks: CycleLandmarks,
    ) -> Result<(), &'static str> {
        let spec = self.states.get(state).ok_or("unknown landmark state")?;
        if spec.playback != Playback::Loop
            || spec.variants.len() > 1
            || self.states.iter().enumerate().any(|(i, other)| {
                i != state
                    && other.clip == spec.clip
                    && other.landmarks.as_ref().is_some_and(|x| x != &landmarks)
            })
        {
            return Err("incompatible cycle landmark state");
        }
        self.states[state].landmarks = Some(landmarks);
        Ok(())
    }
    /// Returns mapped phase and the strength of the available alignment.
    /// An incompatible landmark topology falls back only to the old paired
    /// markers if both states declare them, else normalized phase.
    pub fn phase_alignment(&self, state: StateId) -> Option<(f32, AlignmentMethod)> {
        let from = self.states.get(self.current)?;
        let to = self.states.get(state)?;
        let phase = self.bank.director.base_phase();
        if state == self.current {
            return Some((phase, AlignmentMethod::Normalized));
        }
        if let (Some(a), Some(b)) = (&from.landmarks, &to.landmarks)
            && let Some(p) = a.map_to(b, phase)
        {
            return Some((p, AlignmentMethod::Landmarks));
        }
        if let (Some(a), Some(b)) = (from.markers, to.markers) {
            return Some((a.map_to(b, phase)?, AlignmentMethod::PairedMarkers));
        }
        Some((phase, AlignmentMethod::Normalized))
    }
    /// Secondary clip and phase aligned with the primary state. Presentation
    /// query only: the state and its clock remain unchanged.
    pub fn aligned_sample(&self, state: StateId) -> Option<(usize, f32)> {
        let to = self.states.get(state)?;
        let phase = self.phase_alignment(state)?.0;
        Some((
            if state == self.current {
                self.bank.director.active_base()
            } else {
                to.clip
            },
            phase,
        ))
    }
    pub fn director(&self) -> &Director {
        &self.bank.director
    }
    /// Existing masked actions are dispatched here, with no second evaluator.
    /// Base clip selection must go through request().
    pub fn director_mut(&mut self) -> &mut Director {
        &mut self.bank.director
    }

    pub fn request(&mut self, state: StateId, rate: f32) -> Result<(), &'static str> {
        let to = self.states.get(state).ok_or("unknown graph state")?;
        let (fade, policy) = if self.current != state {
            if let Some(edges) = &self.edges {
                let edge = edges
                    .iter()
                    .find(|e| e.from == self.current && e.to == state)
                    .ok_or("transition not allowed")?;
                (edge.fade, edge.phase)
            } else {
                (to.fade, to.phase)
            }
        } else {
            (to.fade, to.phase)
        };
        let phase = if policy == PhasePolicy::PreserveNormalized {
            self.phase_alignment(state).ok_or("invalid cycle sync")?.0
        } else {
            0.
        };
        let clip = if self.current == state && !to.variants.is_empty() {
            to.variants[self.variant_cursor]
        } else {
            to.clip
        };
        self.bank
            .director
            .play_base_at_phase(clip, to.playback, rate, fade, phase)?;
        if self.current != state {
            self.variant_cursor = 0;
            self.cycle_count = 0;
        }
        self.current = state;
        Ok(())
    }
    pub fn advance(&mut self, dt: f32) -> Result<(), &'static str> {
        self.advance_impl(dt, None).map(|_| ())
    }
    /// Opt-in marker publication from the actual base cursor. Auto-variants
    /// are selected at the same boundaries as ordinary advance.
    pub fn advance_marked(
        &mut self,
        dt: f32,
        events: &mut AnimationEvents,
    ) -> Result<MarkerReport, &'static str> {
        self.advance_impl(dt, Some(events))
    }
    fn advance_impl(
        &mut self,
        dt: f32,
        events: Option<&mut AnimationEvents>,
    ) -> Result<MarkerReport, &'static str> {
        let cycles = self.bank.director.completed_cycles(dt);
        let report = if let Some(events) = events {
            self.bank.director.advance_marked(dt, events)?
        } else {
            self.bank.director.advance(dt)?;
            MarkerReport::default()
        };
        let state = &self.states[self.current];
        if cycles > 0 && state.variants.len() > 1 {
            self.cycle_count = self.cycle_count.saturating_add(cycles);
            let changes = self.cycle_count / state.variation_cycles;
            self.cycle_count %= state.variation_cycles;
            if changes > 0 {
                self.variant_cursor = (self.variant_cursor
                    + (changes as usize) % state.variants.len())
                    % state.variants.len();
                let rate = self.bank.director.base_rate();
                let phase = self.bank.director.base_phase();
                self.bank.director.play_base_at_phase(
                    state.variants[self.variant_cursor],
                    state.playback,
                    rate,
                    state.fade,
                    phase,
                )?;
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn syncs_both_markers_and_wraps_segment() {
        let a = CycleMarkers {
            first: 0.8,
            second: 0.2,
        };
        let b = CycleMarkers {
            first: 0.1,
            second: 0.7,
        };
        for (p, want) in [(0.8, 0.1), (0.2, 0.7), (0.0, 0.4), (0.5, 0.9)] {
            assert!((a.map_to(b, p).unwrap() - want).abs() < 1e-5);
        }
        assert_eq!(a.map_to(b, 0.), a.map_to(b, 1.));
        assert!(a.map_to(b, f32::NAN).is_none());
        assert!(
            !CycleMarkers {
                first: 0.1,
                second: 0.1
            }
            .valid()
        );
    }
    fn bank() -> DirectorBank {
        let mut v = b"PLSDIR01".to_vec();
        for n in [1u32, 24, 2, u32::MAX] {
            v.extend(n.to_le_bytes());
        }
        for x in [0f32, 0., 0., 0., 0., 0., 1., 1., 1., 1.] {
            v.extend(x.to_le_bytes());
        }
        for (name, t) in [("idle", 0f32), ("walk", 1.)] {
            v.extend((name.len() as u32).to_le_bytes());
            v.extend(25u32.to_le_bytes());
            v.extend(name.as_bytes());
            for _ in 0..25 {
                for x in [t, 0., 0., 0., 0., 0., 1., 1., 1., 1.] {
                    v.extend(x.to_le_bytes());
                }
            }
        }
        DirectorBank::decode(&v).unwrap()
    }
    fn spec<'a>(name: &'a str, clip: &'a str, markers: Option<CycleMarkers>) -> GraphState<'a> {
        GraphState {
            name,
            clip,
            playback: Playback::Loop,
            fade: 0.2,
            phase: PhasePolicy::PreserveNormalized,
            markers,
        }
    }
    #[test]
    fn marked_graph_preserves_variant_selection_and_captures_base_events() {
        use crate::{AnimationMarker, MarkerTrack};
        use alloc::vec;
        let mut g = StateGraph::bind(bank(), &[spec("rest", "idle", None)], 0).unwrap();
        let mut plain = StateGraph::bind(bank(), &[spec("rest", "idle", None)], 0).unwrap();
        for graph in [&mut g, &mut plain] {
            graph.configure_variants(0, &["walk"], 1).unwrap();
        }
        let mut events = AnimationEvents::new(
            g.director(),
            vec![
                MarkerTrack {
                    clip: 0,
                    markers: vec![AnimationMarker { phase: 0.5, id: 11 }],
                },
                MarkerTrack {
                    clip: 1,
                    markers: vec![AnimationMarker { phase: 0.5, id: 22 }],
                },
            ],
            16,
        )
        .unwrap();
        let mut hits = vec![];
        for _ in 0..20 {
            g.request(0, 1.).unwrap();
            plain.request(0, 1.).unwrap();
            g.advance_marked(0.125, &mut events).unwrap();
            plain.advance(0.125).unwrap();
            hits.extend(events.hits().iter().map(|h| h.id));
            assert_eq!(g.director().active_base(), plain.director().active_base());
            assert_eq!(g.director().base_phase(), plain.director().base_phase());
            assert_eq!(g.director().pose(), plain.director().pose());
        }
        assert_eq!(hits, vec![11, 22, 11]);
    }
    #[test]
    fn variants_rotate_only_after_completed_cycles() {
        let mut g = StateGraph::bind(bank(), &[spec("rest", "idle", None)], 0).unwrap();
        g.configure_variants(0, &["walk"], 1).unwrap();
        assert!(g.configure_variants(0, &["missing"], 1).is_err());
        for _ in 0..10 {
            g.request(0, 1.).unwrap();
            g.advance(0.04).unwrap();
        }
        assert_eq!(g.director().active_base(), 0);
        g.advance(0.7).unwrap();
        assert_eq!(g.director().active_base(), 1);
        g.request(0, 1.).unwrap();
        assert_eq!(g.director().active_base(), 1);
        g.advance(1.).unwrap();
        assert_eq!(g.director().active_base(), 0);
        assert_eq!(g.current_name(), "rest");
    }
    #[test]
    fn binds_atomically_reuses_phase_and_transitions_at_markers() {
        let a = CycleMarkers {
            first: 0.,
            second: 0.5,
        };
        let b = CycleMarkers {
            first: 0.25,
            second: 0.75,
        };
        assert!(StateGraph::bind(bank(), &[spec("x", "missing", None)], 0).is_err());
        assert!(
            StateGraph::bind(
                bank(),
                &[spec("x", "idle", None), spec("x", "walk", None)],
                0
            )
            .is_err()
        );
        let mut g = StateGraph::bind(
            bank(),
            &[spec("a", "idle", Some(a)), spec("b", "walk", Some(b))],
            0,
        )
        .unwrap();
        g.advance(0.25).unwrap();
        assert_eq!(g.current_name(), "a");
        g.request(1, 1.).unwrap();
        assert!((g.director().base_phase() - 0.5).abs() < 1e-5);
        assert_eq!(g.director().pose()[0][3][0], 0.);
        g.advance(0.1).unwrap();
        assert!((g.director().pose()[0][3][0] - 0.5).abs() < 1e-5);
        let phase = g.director().base_phase();
        g.request(1, 2.).unwrap();
        assert_eq!(phase, g.director().base_phase());
        let pose = g.director().pose()[0];
        assert!(g.request(7, 1.).is_err());
        assert!(g.request(0, f32::NAN).is_err());
        assert_eq!(g.current(), 1);
        assert_eq!(pose, g.director().pose()[0]);
        assert_eq!(g.director().loop_report(1).unwrap().translation, 0.);
    }

    #[test]
    fn landmark_alignment_is_used_by_queries_and_transitions() {
        use crate::AnimationMarker;
        let track = |phases: [f32; 4], ids: [u32; 4]| {
            CycleLandmarks::new(
                phases
                    .into_iter()
                    .zip(ids)
                    .map(|(phase, id)| AnimationMarker { phase, id })
                    .collect(),
            )
            .unwrap()
        };
        let pair = Some(CycleMarkers {
            first: 0.,
            second: 0.5,
        });
        let mut g = StateGraph::bind(
            bank(),
            &[spec("a", "idle", pair), spec("b", "walk", pair)],
            0,
        )
        .unwrap();
        g.configure_cycle_landmarks(0, track([0., 0.25, 0.5, 0.75], [1, 2, 3, 4]))
            .unwrap();
        g.configure_cycle_landmarks(1, track([0.1, 0.4, 0.6, 0.9], [1, 2, 3, 4]))
            .unwrap();
        g.advance(0.25).unwrap();
        assert_eq!(
            g.phase_alignment(1),
            Some((0.4, AlignmentMethod::Landmarks))
        );
        assert_eq!(g.aligned_sample(1), Some((1, 0.4)));
        g.request(1, 1.).unwrap();
        assert_eq!(g.director().base_phase(), 0.4);
        g.request(1, 2.).unwrap();
        assert_eq!(g.director().base_phase(), 0.4);
        g.configure_cycle_landmarks(0, track([0., 0.25, 0.5, 0.75], [1, 3, 2, 4]))
            .unwrap();
        assert_eq!(
            g.phase_alignment(0),
            Some((0.4, AlignmentMethod::PairedMarkers))
        );
        assert!(g.configure_variants(0, &["walk"], 1).is_err());
    }

    #[test]
    fn long_cycles_and_repeat_requests_do_not_restart() {
        let mut g = StateGraph::bind(
            bank(),
            &[spec("a", "idle", None), spec("b", "walk", None)],
            1,
        )
        .unwrap();
        for _ in 0..100_000 {
            g.request(1, 1.).unwrap();
            g.advance(0.125).unwrap();
            assert!((0.0..1.).contains(&g.director().base_phase()));
        }
        assert_eq!(g.director().base_phase(), 0.);
        assert_eq!(g.current(), 1);
    }
    #[test]
    fn explicit_edges_reject_missing_routes_and_bind_reachability() {
        let states = [spec("a", "idle", None), spec("b", "walk", None)];
        let edge = GraphTransition {
            from: 0,
            to: 1,
            fade: 0.5,
            phase: PhasePolicy::Restart,
        };
        assert!(StateGraph::bind_with_transitions(bank(), &states, 0, &[]).is_err());
        assert!(StateGraph::bind_with_transitions(bank(), &states, 0, &[edge, edge]).is_err());
        let mut g = StateGraph::bind_with_transitions(bank(), &states, 0, &[edge]).unwrap();
        g.request(1, 1.).unwrap();
        g.advance(0.25).unwrap();
        assert!((g.director().pose()[0][3][0] - 0.5).abs() < 1e-5);
        let phase = g.director().base_phase();
        let pose = g.director().pose()[0];
        assert!(g.request(0, 1.).is_err());
        assert_eq!(g.current(), 1);
        assert_eq!(g.director().base_phase(), phase);
        assert_eq!(g.director().pose()[0], pose);
        g.request(1, 1.2).unwrap();
    }
}
