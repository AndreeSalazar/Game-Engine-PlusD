//! Authoring validation through the shared runtime recipe decoder.
use plusd_animation::{DirectorBank, GraphRecipe, JointPalette};
use std::{env, fs, path::Path};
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
    let r = GraphRecipe::decode(&read(Path::new(&a[2]), 1024 * 1024)?)?;
    let bytes = read(Path::new(&a[1]), 128 * 1024 * 1024)?;
    let initial = r.initial()?;
    let edges = r.transitions()?;
    let mut graph = r.bind(DirectorBank::decode(&bytes)?)?;
    graph.request(initial, r.state_rate(initial).ok_or("rate")?)?;
    let n = graph.director().pose().len();
    let palette = JointPalette::from_bind_pose(&graph.director().bind_pose()?)?;
    let mut rows = vec![[0.; 12]; n];
    let mut uploads = 0;
    let mut visited = 0;
    let mut ticks = 0;
    for edge in &edges {
        let mut g = r.bind(DirectorBank::decode(&bytes)?)?;
        let mut pred = vec![None; r.state_count()];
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
            g.request(target, r.state_rate(target).ok_or("rate")?)?;
            g.advance(0.125)?;
        }
        g.request(edge.to, r.state_rate(edge.to).ok_or("rate")?)?;
        for _ in 0..120 {
            g.request(edge.to, r.state_rate(edge.to).ok_or("rate")?)?;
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
            if palette.write_rows(g.director().pose(), &mut rows)? {
                uploads += 1;
            }
            if palette.write_rows(g.director().pose(), &mut rows)? {
                return Err("unchanged palette marked dirty".into());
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
        r.state_count(),
        visited,
        n,
        ticks
    );
    println!(
        "PALETTE {} bytes per pose; {} changed of {} ticks; repeat writes stable",
        n * 48,
        uploads,
        ticks
    );
    Ok(())
}
