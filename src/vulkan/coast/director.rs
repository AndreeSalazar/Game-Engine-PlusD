//! Host-only optional scene adapter. The shared recipe and Director own animation;
//! this adapter maps navigation signals to state IDs declared by the scene.
use plusd_animation::{
    BakedActions, DirectorBank, GraphRecipe, JointPalette, PhaseLayer, StateGraph,
};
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
    actions: Option<BakedActions>,
    names: Vec<String>,
    full_mask: Vec<f32>,
    gallery_last: Option<usize>,
    diagonal: Option<usize>,
    diagonal_weight: f32,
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
            actions,
            names,
            full_mask: vec![1.; joints],
            gallery_last: None,
            diagonal: None,
            diagonal_weight: 0.,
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
    pub(crate) fn palette(
        &mut self,
        motion: &[u32],
        action: Option<f32>,
        travel: f32,
        gallery: Option<u32>,
    ) -> Result<&[[f32; 12]], &'static str> {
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
        if gallery.is_none()
            && let (Some(bank), Some(phase)) = (&self.actions, action)
        {
            bank.apply(motion, phase, travel.clamp(0., 1.), &mut self.rows)?;
        }
        Ok(&self.rows)
    }
}
