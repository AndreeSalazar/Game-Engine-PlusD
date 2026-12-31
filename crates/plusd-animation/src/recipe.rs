//! Optional shared recipe decoder. The editor and native host use the same
//! validation and state mapping, while the core remains usable without serde.
use crate::{
    AnimationMarker, CycleLandmarks, CycleMarkers, DirectorBank, GraphState, GraphTransition,
    PhasePolicy, Playback, StateGraph,
};
use alloc::{string::String, vec::Vec};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphRecipe {
    version: u32,
    initial: String,
    states: Vec<State>,
    edges: Vec<Edge>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    name: String,
    clip: String,
    playback: String,
    rate: f32,
    fade: f32,
    phase: String,
    #[serde(default)]
    markers: Option<[f32; 2]>,
    #[serde(default)]
    landmarks: Option<Vec<AnimationMarker>>,
    #[serde(default)]
    variants: Vec<String>,
    #[serde(default)]
    variation_cycles: Option<u32>,
    #[serde(default)]
    interpolation: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edge {
    from: String,
    to: String,
    fade: f32,
    phase: String,
}
fn mode(s: &str) -> Result<Playback, &'static str> {
    match s {
        "loop" => Ok(Playback::Loop),
        "once" => Ok(Playback::Once),
        _ => Err("invalid playback"),
    }
}
fn phase(s: &str) -> Result<PhasePolicy, &'static str> {
    match s {
        "restart" => Ok(PhasePolicy::Restart),
        "preserve" => Ok(PhasePolicy::PreserveNormalized),
        _ => Err("invalid phase policy"),
    }
}
impl GraphRecipe {
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() > 1024 * 1024 {
            return Err("recipe limit");
        }
        let recipe: Self =
            serde_json::from_slice(bytes).map_err(|_| "invalid graph recipe JSON")?;
        if recipe.version != 1
            || recipe.states.is_empty()
            || recipe.states.len() > 128
            || recipe.edges.len() > 4096
        {
            return Err("recipe dimensions");
        }
        for s in &recipe.states {
            if !s.rate.is_finite() || !(0.05..=4.).contains(&s.rate) {
                return Err("invalid rate");
            }
            mode(&s.playback)?;
            phase(&s.phase)?;
            if let Some(markers) = &s.landmarks {
                CycleLandmarks::new(markers.clone())?;
            }
        }
        for e in &recipe.edges {
            phase(&e.phase)?;
        }
        Ok(recipe)
    }
    pub fn state_id(&self, n: &str) -> Option<usize> {
        self.states.iter().position(|s| s.name == n)
    }
    pub fn state_rate(&self, id: usize) -> Option<f32> {
        self.states.get(id).map(|s| s.rate)
    }
    pub fn state_count(&self) -> usize {
        self.states.len()
    }
    pub fn initial(&self) -> Result<usize, &'static str> {
        self.state_id(&self.initial).ok_or("unknown initial state")
    }
    pub fn transitions(&self) -> Result<Vec<GraphTransition>, &'static str> {
        let mut edges = Vec::with_capacity(self.edges.len());
        for e in &self.edges {
            edges.push(GraphTransition {
                from: self.state_id(&e.from).ok_or("unknown from state")?,
                to: self.state_id(&e.to).ok_or("unknown to state")?,
                fade: e.fade,
                phase: phase(&e.phase)?,
            });
        }
        Ok(edges)
    }
    pub fn bind(&self, bank: DirectorBank) -> Result<StateGraph, &'static str> {
        let mut specs = Vec::with_capacity(self.states.len());
        for s in &self.states {
            specs.push(GraphState {
                name: &s.name,
                clip: &s.clip,
                playback: mode(&s.playback)?,
                fade: s.fade,
                phase: phase(&s.phase)?,
                markers: s.markers.map(|m| CycleMarkers {
                    first: m[0],
                    second: m[1],
                }),
            });
        }
        let mut graph =
            StateGraph::bind_with_transitions(bank, &specs, self.initial()?, &self.transitions()?)?;
        for (i, s) in self.states.iter().enumerate() {
            if !s.variants.is_empty() || s.variation_cycles.is_some() {
                let names: Vec<_> = s.variants.iter().map(String::as_str).collect();
                graph.configure_variants(i, &names, s.variation_cycles.unwrap_or(1))?;
            }
        }
        for (i, s) in self.states.iter().enumerate() {
            if let Some(markers) = &s.landmarks {
                graph.configure_cycle_landmarks(i, CycleLandmarks::new(markers.clone())?)?;
            }
        }
        for (i, s) in self.states.iter().enumerate() {
            let mode = match s.interpolation.as_deref().unwrap_or("step") {
                "step" => crate::Interpolation::Step,
                "linear" => crate::Interpolation::Linear,
                _ => return Err("unknown interpolation"),
            };
            graph.configure_interpolation(i, mode)?;
        }
        Ok(graph)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_landmarks_and_rejects_duplicate_ids() {
        let ok = br#"{"version":1,"initial":"walk","states":[{"name":"walk","clip":"walk","rate":1,"fade":0.2,"phase":"preserve","playback":"loop","landmarks":[{"id":1,"phase":0.1},{"id":2,"phase":0.4},{"id":3,"phase":0.6},{"id":4,"phase":0.8}]}],"edges":[]}"#;
        assert!(GraphRecipe::decode(ok).is_ok());
        let bad = br#"{"version":1,"initial":"walk","states":[{"name":"walk","clip":"walk","rate":1,"fade":0.2,"phase":"preserve","playback":"loop","landmarks":[{"id":1,"phase":0.1},{"id":1,"phase":0.4}]}],"edges":[]}"#;
        assert!(GraphRecipe::decode(bad).is_err());
    }
    #[test]
    fn rejects_unbounded_unknown_and_bad_modes() {
        assert!(
            GraphRecipe::decode(
                br#"{"version":1,"initial":"x","states":[],"edges":[],"unused":true}"#
            )
            .is_err()
        );
        assert!(GraphRecipe::decode(br#"{"version":1,"initial":"x","states":[{"name":"x","clip":"foo","playback":"bad","rate":1,"fade":0,"phase":"restart"}],"edges":[]}"#).is_err());
    }
}
