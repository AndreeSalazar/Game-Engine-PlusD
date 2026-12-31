//! Private graph-transition playback for the authoring UI. No GPU, game logic,
//! pose interpolation or skeleton solver is implemented here: every pose comes
//! from the same StateGraph and Director used by PlusD.
#[cfg(feature = "recipe")]
mod preview {
    use plusd_animation::{DirectorBank, GraphRecipe, Matrix, StateGraph};
    use serde::{Deserialize, Serialize};
    use std::{env, fs, io::Write, path::Path};

    const FPS: u32 = 60;
    const MAX_FRAMES: usize = 662;
    const MAX_RECIPE: u64 = 1024 * 1024;
    const MAX_BANK: u64 = 128 * 1024 * 1024;

    #[derive(Deserialize)]
    struct ClipEntry {
        name: String,
    }

    #[derive(Deserialize)]
    struct Manifest {
        format: String,
        fps: u32,
        bones: Vec<String>,
        clips: Vec<ClipEntry>,
    }

    #[derive(Serialize)]
    struct Frame {
        time: f32,
        base_phase: f32,
        clip: usize,
        xyz: Vec<f32>,
        probes: Vec<ProbeSample>,
    }

    #[derive(Serialize)]
    struct ProbeSample {
        height: f32,
        horizontal_speed: f32,
    }

    #[derive(Serialize)]
    struct Report {
        version: u32,
        from: String,
        to: String,
        fade_seconds: f32,
        source_phase: f32,
        target_phase: f32,
        fps: u32,
        bones: Vec<String>,
        parents: Vec<i32>,
        clips: Vec<String>,
        probe_joints: Vec<usize>,
        /// User-supplied model-space plane. Not an actual level collision surface.
        floor_y: f32,
        floor_reference: &'static str,
        source_xyz: Vec<f32>,
        frames: Vec<Frame>,
    }

    fn read(path: &Path, max: u64) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        if fs::metadata(path)?.len() > max {
            return Err("preview input exceeds size limit".into());
        }
        Ok(fs::read(path)?)
    }

    fn xyz(pose: &[Matrix]) -> Result<Vec<f32>, &'static str> {
        let mut out = Vec::with_capacity(pose.len() * 3);
        for m in pose {
            if !m.iter().flatten().all(|v| v.is_finite()) {
                return Err("non-finite animation pose");
            }
            out.extend_from_slice(&m[3][..3]);
        }
        Ok(out)
    }

    fn route(
        count: usize,
        initial: usize,
        source: usize,
        edges: &[plusd_animation::GraphTransition],
    ) -> Result<Vec<usize>, &'static str> {
        let mut pred = vec![None; count];
        pred[initial] = Some(initial);
        let mut queue = vec![initial];
        let mut cursor = 0;
        while cursor < queue.len() {
            let n = queue[cursor];
            cursor += 1;
            for e in edges.iter().filter(|e| e.from == n) {
                if pred[e.to].is_none() {
                    pred[e.to] = Some(n);
                    queue.push(e.to);
                }
            }
        }
        let mut n = source;
        let mut path = vec![];
        while n != initial {
            path.push(n);
            n = pred[n].ok_or("source state is unreachable")?;
        }
        path.reverse();
        Ok(path)
    }

    fn pose_frame(
        g: &StateGraph,
        time: f32,
        probes: &[usize],
        floor: f32,
        previous: &[f32],
    ) -> Result<Frame, &'static str> {
        let xyz = xyz(g.director().pose())?;
        let mut samples = Vec::with_capacity(probes.len());
        for &i in probes {
            let j = 3 * i;
            let dx = xyz[j] - previous[j];
            let dz = xyz[j + 2] - previous[j + 2];
            let height = xyz[j + 1] - floor;
            let speed = (dx.hypot(dz)) * FPS as f32;
            if !height.is_finite() || !speed.is_finite() {
                return Err("non-finite probe metric");
            }
            samples.push(ProbeSample {
                height,
                horizontal_speed: speed,
            });
        }
        Ok(Frame {
            time,
            base_phase: g.director().base_phase(),
            clip: g.director().active_base(),
            xyz,
            probes: samples,
        })
    }

    pub fn main() -> Result<(), Box<dyn std::error::Error>> {
        let a: Vec<_> = env::args().collect();
        if !(7..=9).contains(&a.len()) {
            return Err(
                "usage: director_blend_preview BANK RECIPE MANIFEST FROM TO OUTPUT [SOURCE_PHASE=0.35] [FLOOR_Y]"
                    .into(),
            );
        }
        let phase: f32 = a.get(7).map_or(Ok(0.35), |s| s.parse())?;
        if !phase.is_finite() || !(0. ..=1.).contains(&phase) {
            return Err("source phase outside 0..1".into());
        }
        let explicit_floor = a.get(8).map(|s| s.parse::<f32>()).transpose()?;
        if explicit_floor.is_some_and(|v| !v.is_finite()) {
            return Err("non-finite floor reference".into());
        }
        let recipe = GraphRecipe::decode(&read(Path::new(&a[2]), MAX_RECIPE)?)?;
        let bank = DirectorBank::decode(&read(Path::new(&a[1]), MAX_BANK)?)?;
        let manifest: Manifest = serde_json::from_slice(&read(Path::new(&a[3]), MAX_RECIPE)?)?;
        let joints = bank.director.pose().len();
        if manifest.format != "PLSDIR01"
            || manifest.fps != bank.fps
            || manifest.bones.len() != joints
            || manifest.clips.len() != bank.names.len()
            || manifest
                .clips
                .iter()
                .zip(&bank.names)
                .any(|(m, n)| m.name != *n)
            || manifest
                .bones
                .iter()
                .any(|n| n.is_empty() || n.len() > 256 || n.chars().any(char::is_control))
            || manifest
                .bones
                .iter()
                .enumerate()
                .any(|(i, n)| manifest.bones[..i].contains(n))
        {
            return Err("manifest does not match animation bank".into());
        }
        let clips = bank.names.clone();
        let parents: Vec<i32> = (0..joints)
            .map(|i| {
                bank.director
                    .joint_parent(i)
                    .unwrap()
                    .map_or(-1, |p| p as i32)
            })
            .collect();
        // Foot and toe joint origin are reference probes; model-space movement
        // is explicitly not world-space foot sliding or an IK certification.
        let probes: Vec<_> = ["foot_l", "ball_l", "foot_r", "ball_r"]
            .iter()
            .filter_map(|s| manifest.bones.iter().position(|n| n == *s))
            .collect();
        let bind = xyz(&bank.director.bind_pose()?)?;
        let floor = explicit_floor.unwrap_or_else(|| {
            if probes.is_empty() {
                0.
            } else {
                probes
                    .iter()
                    .map(|&i| bind[i * 3 + 1])
                    .fold(f32::INFINITY, f32::min)
            }
        });
        let floor_reference = if explicit_floor.is_some() {
            "explicit_model_plane"
        } else if probes.is_empty() {
            "no_foot_probes"
        } else {
            "lowest_bind_foot_or_ball_origin"
        };

        let initial = recipe.initial()?;
        let from = recipe.state_id(&a[4]).ok_or("unknown source state")?;
        let to = recipe.state_id(&a[5]).ok_or("unknown target state")?;
        let edges = recipe.transitions()?;
        let selected = edges
            .iter()
            .find(|e| e.from == from && e.to == to)
            .ok_or("transition is not declared")?;
        let mut graph = recipe.bind(bank)?;
        graph.request(initial, recipe.state_rate(initial).ok_or("missing rate")?)?;
        for state in route(recipe.state_count(), initial, from, &edges)? {
            graph.request(state, recipe.state_rate(state).ok_or("missing rate")?)?;
            graph.advance(0.125)?;
        }
        graph.director_mut().seek_base_phase(phase)?;
        let source_xyz = xyz(graph.director().pose())?;
        graph.request(to, recipe.state_rate(to).ok_or("missing rate")?)?;
        let target_phase = graph.director().base_phase();
        let total = ((selected.fade + 1.) * FPS as f32).ceil() as usize + 1;
        if total > MAX_FRAMES {
            return Err("preview frame budget".into());
        }
        let mut frames = Vec::with_capacity(total);
        let mut prior = xyz(graph.director().pose())?;
        for i in 0..total {
            let f = pose_frame(&graph, i as f32 / FPS as f32, &probes, floor, &prior)?;
            prior.clone_from(&f.xyz);
            frames.push(f);
            if i + 1 < total {
                graph.advance(1. / FPS as f32)?;
            }
        }
        let report = Report {
            version: 1,
            from: a[4].clone(),
            to: a[5].clone(),
            fade_seconds: selected.fade,
            source_phase: phase,
            target_phase,
            fps: FPS,
            bones: manifest.bones,
            parents,
            clips,
            probe_joints: probes,
            floor_y: floor,
            floor_reference,
            source_xyz,
            frames,
        };
        let mut out = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&a[6])?;
        let bytes = serde_json::to_vec(&report)?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err("preview output exceeds budget".into());
        }
        out.write_all(&bytes)?;
        out.flush()?;
        println!(
            "PREVIEW | {} -> {} | {} frames, {} joints, {} model probes",
            report.from,
            report.to,
            report.frames.len(),
            report.bones.len(),
            report.probe_joints.len()
        );
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use plusd_animation::{GraphTransition, PhasePolicy};

        fn edge(from: usize, to: usize) -> GraphTransition {
            GraphTransition {
                from,
                to,
                fade: 0.1,
                phase: PhasePolicy::Restart,
            }
        }

        #[test]
        fn route_visits_real_edges_and_rejects_unreachable() {
            let e = [edge(0, 1), edge(1, 2), edge(2, 0)];
            assert_eq!(route(4, 0, 2, &e).unwrap(), [1, 2]);
            assert!(route(4, 0, 3, &e).is_err());
            assert!(route(4, 0, 0, &e).unwrap().is_empty());
        }
    }
}

#[cfg(feature = "recipe")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    preview::main()
}

#[cfg(not(feature = "recipe"))]
fn main() {
    eprintln!("Build director_blend_preview with --features recipe");
    std::process::exit(2);
}
