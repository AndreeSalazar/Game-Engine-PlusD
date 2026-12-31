//! Exports an editor-only skeleton preview from the real Director. The UI
//! consumes evaluated poses rather than duplicating interpolation or hierarchy.
use plusd_animation::{DirectorBank, PhasePolicy, Playback};
use std::{
    env, fs,
    io::{BufWriter, Write},
    path::Path,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: director_inspect BANK OUTPUT.json".into());
    }
    let bytes = fs::read(&args[1])?;
    let mut bank = DirectorBank::decode(&bytes)?;
    let nodes = bank.director.pose().len();
    let mut w = BufWriter::new(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(Path::new(&args[2]))?,
    );
    write!(
        w,
        "{{\"fps\":{},\"nodes\":{},\"parents\":[",
        bank.fps, nodes
    )?;
    for i in 0..nodes {
        if i > 0 {
            write!(w, ",")?;
        }
        match bank.director.joint_parent(i).ok_or("missing parent")? {
            Some(p) => write!(w, "{p}")?,
            None => write!(w, "-1")?,
        }
    }
    write!(w, "],\"clips\":[")?;
    let mut total = 0usize;
    for clip in 0..bank.names.len() {
        if clip > 0 {
            write!(w, ",")?;
        }
        let name = bank.names[clip].replace('\\', "\\\\").replace('"', "\\\"");
        let duration = bank.director.clip_duration(clip).ok_or("unknown clip")?;
        let frames = (duration * bank.fps as f32).round() as usize + 1;
        let seam = bank.director.loop_report(clip)?;
        write!(
            w,
            "{{\"name\":\"{}\",\"duration\":{},\"seam\":[{},{},{}],\"frames\":[",
            name, duration, seam.translation, seam.rotation_radians, seam.scale
        )?;
        bank.director
            .play_base(clip, Playback::Once, 1., 0., PhasePolicy::Restart)?;
        for f in 0..frames {
            let phase = (f as f32 / (frames - 1) as f32 + 0.000001).min(1.);
            bank.director.seek_base_phase(phase)?;
            if f > 0 {
                write!(w, ",")?;
            }
            write!(w, "[")?;
            for (i, m) in bank.director.pose().iter().enumerate() {
                if i > 0 {
                    write!(w, ",")?;
                }
                let p = m[3];
                assert!(p.iter().all(|x| x.is_finite()));
                write!(w, "{:.6},{:.6},{:.6}", p[0], p[1], p[2])?;
            }
            write!(w, "]")?;
            total += 1;
        }
        write!(w, "]}}")?;
    }
    write!(w, "]}}")?;
    w.flush()?;
    println!(
        "Inspector: {} clips, {} nodes, {} sampled frames at {} Hz",
        bank.names.len(),
        nodes,
        total,
        bank.fps
    );
    Ok(())
}
