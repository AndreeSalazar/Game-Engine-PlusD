//! Host-only optional scene adapter. The shared recipe and Director own animation;
//! this adapter maps navigation signals to state IDs declared by the scene.
use plusd_animation::{DirectorBank, GraphRecipe, JointPalette, StateGraph};
use serde::Deserialize;
use std::{error::Error, fs::File, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    bank: String,
    graph: String,
    states: [String; 8], // idle,forward,back,left,right,turn_left,turn_right,run
}
pub(crate) struct Runtime {
    recipe: GraphRecipe,
    graph: StateGraph,
    palette: JointPalette,
    rows: Vec<[f32; 12]>,
    slots: [usize; 8],
    next: Vec<Vec<Option<usize>>>,
    last: usize,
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
impl Runtime {
    pub(super) fn load(config: Recipe, dir: &Path, joints: usize) -> Result<Self, Box<dyn Error>> {
        let recipe = GraphRecipe::decode(&bounded(dir, &config.graph, 1024 * 1024)?)?;
        let bank = DirectorBank::decode(&bounded(dir, &config.bank, 128 * 1024 * 1024)?)?;
        if bank.director.pose().len() != joints {
            return Err("director joint count mismatch".into());
        }
        let palette = JointPalette::from_bind_pose(&bank.director.bind_pose()?)?;
        let graph = recipe.bind(bank)?;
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
            recipe,
            graph,
            palette,
            rows: vec![[0.; 12]; joints],
            slots,
            next,
            last: 0,
        })
    }
    pub(crate) fn tick(
        &mut self,
        dt: f32,
        side: f32,
        front: f32,
        turn: f32,
        speed: f32,
        run: bool,
    ) {
        if dt <= 0. {
            return;
        }
        let slot = if speed < 0.04 {
            if turn > 0.25 {
                5
            } else if turn < -0.25 {
                6
            } else {
                0
            }
        } else if side.abs() > front.abs() {
            if side < 0. { 3 } else { 4 }
        } else if front < 0. {
            2
        } else if run && (speed >= 0.7 || (self.last == 7 && speed >= 0.55)) {
            7
        } else {
            1
        };
        let desired = self.slots[slot];
        let current = self.graph.current();
        if let Some(target) = self.next[current][desired]
            && let Some(rate) = self.recipe.state_rate(target)
            && self.graph.request(target, rate).is_ok()
            && self.graph.advance(dt).is_ok()
            && current != target
        {
            eprintln!("Director state: {}", self.graph.current_name());
        }
        self.last = slot;
    }
    pub(crate) fn palette(&mut self) -> Result<&[[f32; 12]], &'static str> {
        self.palette
            .write_rows(self.graph.director().pose(), &mut self.rows)?;
        Ok(&self.rows)
    }
}
