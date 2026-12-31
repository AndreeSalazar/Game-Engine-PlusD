//! Accelerated, bounded animation-clock endurance, not a wall-clock GPU soak.
#[cfg(feature = "recipe")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use plusd_animation::{BakedActions, DirectorBank, GraphRecipe, JointPalette};
    use std::{env, fs, time::Instant};
    let args: Vec<_> = env::args().collect();
    if args.len() != 5 {
        return Err("usage: director_endurance BANK GRAPH MOTION MINUTES(1..60)".into());
    }
    let minutes: u32 = args[4].parse()?;
    if !(1..=60).contains(&minutes) {
        return Err("minutes limit".into());
    }
    let bank = DirectorBank::decode(&fs::read(&args[1])?)?;
    let recipe = GraphRecipe::decode(&fs::read(&args[2])?)?;
    let edges = recipe.transitions()?;
    let mut graph = recipe.bind(bank)?;
    let joints = graph.director().pose().len();
    let palette = JointPalette::from_bind_pose(&graph.director().bind_pose()?)?;
    let bytes = fs::read(&args[3])?;
    let (words, tail) = bytes.as_chunks::<4>();
    if !tail.is_empty() {
        return Err("invalid baked motion".into());
    }
    let words: Vec<_> = words.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let actions = BakedActions::from_motion(&words)?.ok_or("no action bank")?;
    let mut rows = vec![[0.; 12]; joints];
    let capacity = rows.capacity();
    let initial = recipe.initial()?;
    let mut next = initial;
    let mut changes = 0;
    let mut variants = 0;
    let mut seen = vec![false; recipe.state_count()];
    let mut hash = 0xcbf29ce484222325u64;
    let start = Instant::now();
    for tick in 0..minutes * 3600 {
        if tick.is_multiple_of(1800) && tick > 0 {
            let options: Vec<_> = edges
                .iter()
                .filter(|e| e.from == graph.current() && e.to != e.from)
                .map(|e| e.to)
                .collect();
            if !options.is_empty() {
                next = options[(tick / 1800) as usize % options.len()];
            }
        }
        let previous = graph.current();
        let clip = graph.director().active_base();
        graph.request(next, recipe.state_rate(next).ok_or("missing rate")?)?;
        graph.advance(1. / 60.)?;
        seen[graph.current()] = true;
        if previous != graph.current() {
            changes += 1;
        } else if clip != graph.director().active_base() {
            variants += 1;
        }
        palette.write_rows(graph.director().pose(), &mut rows)?;
        if tick.is_multiple_of(8) {
            let phase = (tick % 800) as f32 / 800.;
            actions.apply(&words, phase, 0.75, &mut rows)?;
        }
        if rows.capacity() != capacity || rows.iter().flatten().any(|x| !x.is_finite()) {
            return Err("endurance palette failure".into());
        }
        for v in &rows[tick as usize % joints] {
            hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100000001b3);
        }
        if (tick + 1).is_multiple_of(108_000) {
            println!(
                "SIMULATED {}min ticks={} transitions={changes} variants={variants} hash={hash:016x}",
                (tick + 1) / 3600,
                tick + 1
            );
        }
    }
    println!(
        "PASS simulated_minutes={minutes} ticks={} joint_count={joints} state_coverage={}/{} variation_switches={variants} transitions={changes} palette_capacity={capacity} hash={hash:016x} wall_seconds={:.3}",
        minutes * 3600,
        seen.iter().filter(|x| **x).count(),
        seen.len(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
#[cfg(not(feature = "recipe"))]
fn main() {
    eprintln!("Enable recipe feature");
    std::process::exit(2);
}
