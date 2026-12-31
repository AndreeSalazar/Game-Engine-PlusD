//! Offline graph acceptance with real exported banks; state definitions are supplied,
//! never names or game logic embedded in the crate.
use plusd_animation::{DirectorBank, GraphState, PhasePolicy, Playback, StateGraph};
use std::{env, fs, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() < 4 {
        return Err("usage: verify_state_graph BANK STATE=CLIP;loop|once;RATE ...".into());
    }
    let bytes = fs::read(&args[1])?;
    let bank = DirectorBank::decode(&bytes)?;
    let mut states = Vec::new();
    let mut rates = Vec::new();
    for argument in &args[2..] {
        let (name, tail) = argument.split_once('=').ok_or("missing state name")?;
        let fields: Vec<_> = tail.split(';').collect();
        if fields.len() != 3 {
            return Err("expected clip;loop|once;rate".into());
        }
        let playback = match fields[1] {
            "loop" => Playback::Loop,
            "once" => Playback::Once,
            _ => return Err("invalid playback".into()),
        };
        let clip = bank.clip_index(fields[0]).ok_or("missing clip")?;
        let report = bank.director.loop_report(clip)?;
        println!(
            "{} | {:?} seam translation={:.6} rotation={:.6} rad scale={:.6}",
            name, playback, report.translation, report.rotation_radians, report.scale
        );
        states.push(GraphState {
            name,
            clip: fields[0],
            playback,
            fade: 0.15,
            phase: PhasePolicy::PreserveNormalized,
            markers: None,
        });
        rates.push(fields[2].parse::<f32>()?);
    }
    println!(
        "bank {} clips, {} nodes, {} Hz",
        bank.names.len(),
        bank.director.pose().len(),
        bank.fps
    );
    let mut graph = StateGraph::bind(bank, &states, 0)?;
    let start = Instant::now();
    let mut switches = 0;
    for tick in 0..24_000 {
        let index = (tick / 120) % states.len();
        if graph.current() != index {
            switches += 1;
        }
        graph.request(index, rates[index])?;
        graph.advance(1. / 120.)?;
        assert_eq!(graph.current(), index);
        assert!(
            graph
                .director()
                .pose()
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite())
        );
        assert!((0.0..=1.0).contains(&graph.director().base_phase()));
    }
    println!(
        "24000 ticks {} transitions, no invalid transforms, {:.3} s",
        switches,
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
