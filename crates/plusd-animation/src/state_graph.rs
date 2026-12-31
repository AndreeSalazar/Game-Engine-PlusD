//! Data-driven bridge between host decisions and the single existing Director.
//! A graph never decides game rules (speed, input, damage, contacts or camera).
use crate::{Director, DirectorBank, PhasePolicy, Playback};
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
}

/// Owns exactly one bank/director. Binding validates all required clips before
/// the first animation tick. State dispatch allocates nothing.
pub struct StateGraph {
    bank: DirectorBank,
    states: Vec<BoundState>,
    current: StateId,
    edges: Option<Vec<GraphTransition>>,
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
    pub fn state_id(&self, name: &str) -> Option<StateId> {
        self.states.iter().position(|state| state.name == name)
    }
    pub fn current(&self) -> StateId {
        self.current
    }
    pub fn current_name(&self) -> &str {
        &self.states[self.current].name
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
        let from = &self.states[self.current];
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
        let phase = match (from.markers, to.markers, policy) {
            (Some(a), Some(b), PhasePolicy::PreserveNormalized) if self.current != state => a
                .map_to(b, self.bank.director.base_phase())
                .ok_or("invalid cycle sync")?,
            (_, _, PhasePolicy::PreserveNormalized) => self.bank.director.base_phase(),
            _ => 0.,
        };
        self.bank
            .director
            .play_base_at_phase(to.clip, to.playback, rate, fade, phase)?;
        self.current = state;
        Ok(())
    }
    pub fn advance(&mut self, dt: f32) -> Result<(), &'static str> {
        self.bank.director.advance(dt)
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
