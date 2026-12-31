//! Extract candidate foot landmarks from real authored poses. This is a
//! height-based offline audit, not a full contact or root-motion analysis.
use glam::{Mat4, Vec3};
use plusd_animation::{
    AlignmentMethod, AnimationMarker, ContactSettings, CycleLandmarks, CycleMarkers, DirectorBank,
    FootContacts, FootSpec, GraphRecipe, GraphState, PhasePolicy, Playback, StateGraph,
};
use std::{env, fs, io::Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = env::args().collect();
    if a.len() != 3 && a.len() != 5 {
        return Err(
            "usage: director_gait_audit BANK PATIO_RECIPE [GRAPH_IN GRAPH_CANDIDATE_OUT]".into(),
        );
    }
    let mut bank = DirectorBank::decode(&fs::read(&a[1])?)?;
    let recipe: serde_json::Value = serde_json::from_slice(&fs::read(&a[2])?)?;
    let contacts = &recipe["presentation"]["contacts"];
    let feet: [FootSpec; 2] = serde_json::from_value(contacts["feet"].clone())?;
    let enter = contacts["settings"]["enter_height"]
        .as_f64()
        .ok_or("enter threshold")? as f32;
    let exit = contacts["settings"]["exit_height"]
        .as_f64()
        .ok_or("exit threshold")? as f32;
    if !(0. ..=0.2).contains(&enter) || !(enter..=0.3).contains(&exit) {
        return Err("invalid thresholds".into());
    }
    let settings: ContactSettings = serde_json::from_value(contacts["settings"].clone())?;
    let _validated = FootContacts::new(&bank.director, feet, settings)?;
    let bind = bank.director.bind_pose()?;
    let probes = feet.map(|f| {
        f.probes.map(|p| {
            (
                p.joint,
                Mat4::from_cols_array_2d(&bind[p.joint])
                    .inverse()
                    .transform_point3(Vec3::from_array(p.rest_point)),
            )
        })
    });
    let names = [
        "M46 | Marcha corregida",
        "M34 | Carrera",
        "M29 | Atras",
        "M29 | Lateral izquierda",
        "M29 | Lateral derecha",
    ];
    let mut candidates = Vec::new();
    for name in names {
        let clip = bank.clip_index(name).ok_or("gait missing")?;
        let duration = bank.director.clip_duration(clip).ok_or("duration")?;
        let n = (duration * bank.fps as f32).round() as usize;
        bank.director
            .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
        let mut heights = Vec::with_capacity(n);
        for i in 0..n {
            bank.director.seek_base_phase(i as f32 / n as f32)?;
            heights.push(probes.map(|f| {
                f.into_iter()
                    .map(|(j, p)| {
                        Mat4::from_cols_array_2d(&bank.director.pose()[j])
                            .transform_point3(p)
                            .y
                    })
                    .fold(f32::INFINITY, f32::min)
            }));
        }
        let mut markers = Vec::new();
        for foot in 0..2 {
            let mut on = false;
            let mut events = Vec::new();
            for i in 0..2 * n {
                let h = heights[i % n][foot];
                let next = if on { h <= exit } else { h <= enter };
                if i >= n && next != on {
                    events.push(AnimationMarker {
                        phase: (i % n) as f32 / n as f32,
                        id: (foot * 2 + usize::from(!next)) as u32,
                    });
                }
                on = next;
            }
            let low = heights
                .iter()
                .map(|h| h[foot])
                .fold(f32::INFINITY, f32::min);
            let high = heights
                .iter()
                .map(|h| h[foot])
                .fold(f32::NEG_INFINITY, f32::max);
            println!("  {name} foot={foot} height=[{low:.4},{high:.4}] events={events:?}");
            markers.extend(events);
        }
        let pair = if markers.iter().filter(|m| m.id == 0).count() == 1
            && markers.iter().filter(|m| m.id == 2).count() == 1
        {
            let first = markers.iter().find(|m| m.id == 0).unwrap().phase;
            let second = markers.iter().find(|m| m.id == 2).unwrap().phase;
            let p = CycleMarkers { first, second };
            p.valid().then_some(p)
        } else {
            None
        };
        let full = if markers.len() == 4 {
            CycleLandmarks::new(markers).ok()
        } else {
            None
        };
        candidates.push((pair, full));
    }
    if a.len() == 5 {
        let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&a[3])?)?;
        let states = json["states"]
            .as_array_mut()
            .ok_or("graph states missing")?;
        let mut configured = 0;
        for state in states {
            if let Some(i) = names.iter().position(|n| state["clip"].as_str() == Some(n))
                && let Some(track) = &candidates[i].1
            {
                if !state["landmarks"].is_null() {
                    return Err("will not replace author landmarks".into());
                }
                state["landmarks"] = serde_json::Value::Array(
                    track
                        .markers()
                        .iter()
                        .map(|m| serde_json::json!({"id":m.id,"phase":m.phase}))
                        .collect(),
                );
                if state["markers"].is_null()
                    && let Some(pair) = candidates[i].0
                {
                    state["markers"] = serde_json::json!([pair.first, pair.second]);
                }
                configured += 1;
            }
        }
        let bytes = serde_json::to_vec_pretty(&json)?;
        let recipe = GraphRecipe::decode(&bytes)?;
        let _ = recipe.bind(DirectorBank::decode(&fs::read(&a[1])?)?)?;
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&a[4])?;
        out.write_all(&bytes)?;
        println!("CANDIDATE validated states={configured} output={}", a[4]);
    }
    let specs: Vec<_> = names
        .iter()
        .zip(&candidates)
        .map(|(&name, (pair, _))| GraphState {
            name,
            clip: name,
            playback: Playback::Loop,
            fade: 0.15,
            phase: PhasePolicy::PreserveNormalized,
            markers: *pair,
        })
        .collect();
    let mut graph = StateGraph::bind(bank, &specs, 0)?;
    for (i, (_, full)) in candidates.iter().enumerate() {
        if let Some(full) = full {
            graph.configure_cycle_landmarks(i, full.clone())?;
        }
    }
    let mut routes = [0usize; 3];
    let mut exact = 0usize;
    let mut max_phase_delta = 0_f32;
    let mut confirmed_events = 0;
    let mut continuous_entries = 0;
    let mut blend_ticks = 0;
    for from in 0..names.len() {
        for to in 0..names.len() {
            if from == to {
                continue;
            }
            graph.request(from, 1.)?;
            if let (Some(a), Some(b)) = (&candidates[from].1, &candidates[to].1) {
                for m in a.markers() {
                    if let Some(p) = a.map_to(b, m.phase) {
                        if p != b
                            .markers()
                            .iter()
                            .find(|x| x.id == m.id)
                            .ok_or("missing landmark")?
                            .phase
                        {
                            return Err("landmark did not map exactly".into());
                        }
                        confirmed_events += 1;
                    }
                }
            }
            for step in 0..120 {
                graph.request(from, 1.)?;
                graph.director_mut().seek_base_phase(step as f32 / 120.)?;
                let before = graph.director().base_phase();
                let old_pose = graph.director().pose().to_vec();
                let (expected, method) = graph.phase_alignment(to).ok_or("alignment missing")?;
                routes[match method {
                    AlignmentMethod::Landmarks => 0,
                    AlignmentMethod::PairedMarkers => 1,
                    AlignmentMethod::Normalized => 2,
                }] += 1;
                max_phase_delta = max_phase_delta.max(
                    (expected - before)
                        .abs()
                        .min(1. - (expected - before).abs()),
                );
                graph.request(to, 1.25)?;
                if graph.director().pose() != old_pose {
                    return Err("transition entry jumped pose".into());
                }
                continuous_entries += 1;
                if (graph.director().base_phase() - expected).abs() > 2e-6 {
                    return Err("actual transition did not use mapped phase".into());
                }
                if graph
                    .director()
                    .pose()
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|x| !x.is_finite())
                {
                    return Err("nonfinite pose".into());
                }
                for _ in 0..10 {
                    graph.advance(1. / 60.)?;
                    if graph
                        .director()
                        .pose()
                        .iter()
                        .flatten()
                        .flatten()
                        .any(|x| !x.is_finite())
                    {
                        return Err("nonfinite blend pose".into());
                    }
                    blend_ticks += 1;
                }
                exact += 1;
            }
        }
    }
    println!(
        "PASS actual_transitions={exact} continuous_entries={continuous_entries} blend_ticks={blend_ticks} landmark={} paired={} normalized={} exact_landmark_hits={confirmed_events} max_phase_delta={max_phase_delta:.6} full_candidates={} paired_candidates={}",
        routes[0],
        routes[1],
        routes[2],
        candidates.iter().filter(|x| x.1.is_some()).count(),
        candidates.iter().filter(|x| x.0.is_some()).count()
    );
    Ok(())
}
