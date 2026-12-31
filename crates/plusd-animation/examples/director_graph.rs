//! Authoring-file validator. The serialized scene recipe lives outside the core
//! crate; it binds the same StateGraph used by the runtime and inspector.
use plusd_animation::{
    CycleMarkers, DirectorBank, GraphState, GraphTransition, PhasePolicy, Playback, StateGraph,
};
use serde::Deserialize;
use std::{env, fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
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
fn read(path: &Path, limit: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if fs::metadata(path)?.len() > limit {
        return Err("input exceeds size limit".into());
    }
    Ok(fs::read(path)?)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 3 {
        return Err("usage: director_graph BANK RECIPE.json".into());
    }
    let r: Recipe = serde_json::from_slice(&read(Path::new(&a[2]), 1024 * 1024)?)?;
    if r.version != 1 || r.states.is_empty() || r.states.len() > 128 || r.edges.len() > 4096 {
        return Err("recipe dimensions".into());
    }
    let bank_bytes = read(Path::new(&a[1]), 128 * 1024 * 1024)?;
    let bank = DirectorBank::decode(&bank_bytes)?;
    let id = |n: &str| {
        r.states
            .iter()
            .position(|s| s.name == n)
            .ok_or("unknown state name")
    };
    let initial = id(&r.initial)?;
    let mut specs = vec![];
    for s in &r.states {
        if !s.rate.is_finite() || !(0.05..=4.).contains(&s.rate) {
            return Err("invalid rate".into());
        }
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
    let mut edges = vec![];
    for e in &r.edges {
        edges.push(GraphTransition {
            from: id(&e.from)?,
            to: id(&e.to)?,
            fade: e.fade,
            phase: phase(&e.phase)?,
        });
    }
    let mut graph = StateGraph::bind_with_transitions(bank, &specs, initial, &edges)?;
    graph.request(initial, r.states[initial].rate)?;
    let n = graph.director().pose().len();
    // Visit each edge starting at its source; BFS from initial to source uses
    // the declared transitions, never a hidden all-to-all graph.
    let mut visited = 0;
    let mut ticks = 0;
    for edge in &edges {
        let bank = DirectorBank::decode(&bank_bytes)?;
        let mut g = StateGraph::bind_with_transitions(bank, &specs, initial, &edges)?;
        let mut pred = vec![None; r.states.len()];
        pred[initial] = Some(initial);
        let mut queue = vec![initial];
        let mut cursor = 0;
        while cursor < queue.len() {
            let node = queue[cursor];
            cursor += 1;
            for e in &edges {
                if e.from == node && pred[e.to].is_none() {
                    pred[e.to] = Some(node);
                    queue.push(e.to);
                }
            }
        }
        let mut chain = vec![];
        let mut q = edge.from;
        while q != initial {
            chain.push(q);
            q = pred[q].ok_or("unreachable source")?;
        }
        chain.reverse();
        for target in chain {
            g.request(target, r.states[target].rate)?;
            g.advance(0.125)?;
        }
        g.request(edge.to, r.states[edge.to].rate)?;
        for _ in 0..120 {
            g.request(edge.to, r.states[edge.to].rate)?;
            g.advance(1. / 120.)?;
            if !g
                .director()
                .pose()
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite())
            {
                return Err("invalid pose".into());
            }
            ticks += 1;
        }
        if g.current() != edge.to {
            return Err("wrong state".into());
        }
        visited += 1;
    }
    println!(
        "VALID | {} estados | {} rutas | {} huesos | {} ticks",
        r.states.len(),
        visited,
        n,
        ticks
    );
    Ok(())
}
