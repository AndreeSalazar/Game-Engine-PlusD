use plusd_gpu_audit::{
    audit,
    frames::{frame_audit, has_frames},
    owners,
};
use std::{env, fs, io::Read, path::Path};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if !(2..=4).contains(&args.len())
        || args[2..]
            .iter()
            .any(|v| v != "--graph-request" && v != "--frames")
    {
        return Err("usage: plusd-gpu-audit LOG HZ [--graph-request] [--frames]".into());
    }
    let mut raw = Vec::new();
    let path = Path::new(&args[0]);
    fs::File::open(path)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut raw)?;
    if raw.len() > 32 * 1024 * 1024 {
        return Err("log too large (32 MiB maximum)".into());
    }
    let log = String::from_utf8_lossy(&raw);
    let hz = args[1].parse()?;
    let graph = args[2..].iter().any(|a| a == "--graph-request");
    if has_frames(&log) || args[2..].iter().any(|a| a == "--frames") {
        let data = frame_audit(&log, hz)?;
        if graph {
            print_graph(
                data.ranked
                    .iter()
                    .take(2)
                    .chain(data.post.iter().take(1))
                    .filter(|r| r.mean_ms > 0.)
                    .map(|r| r.stage),
            );
            return Ok(());
        }
        println!(
            "GPU AUDIT v2: {} individual completed queries; budget {:.3} ms",
            data.count, data.deadline_ms
        );
        println!(
            "GPU mean {:.4} ms / p95 {:.4} / p99 {:.4} / max {:.4} / over-budget {}/{} / worst sample {}",
            data.mean_ms,
            data.p95_ms,
            data.p99_ms,
            data.max_ms,
            data.over_budget,
            data.count,
            data.worst_seq
        );
        println!("stage | mean ms | p95 ms | p99 ms | max ms | share % | navigation seeds");
        for r in &data.ranked {
            println!(
                "{} | {:.4} | {:.4} | {:.4} | {:.4} | {:.2} | {}",
                r.stage,
                r.mean_ms,
                r.p95_ms,
                r.p99_ms,
                r.max_ms,
                r.share_percent,
                owners(r.stage).join(", ")
            );
        }
        println!(
            "POST subset: valid {}/{}; no double counting",
            data.complete_post, data.count
        );
        for r in &data.post {
            println!(
                "{} | {:.4} | {:.4} | {:.4} | {:.4} | {:.2} | {}",
                r.stage,
                r.mean_ms,
                r.p95_ms,
                r.p99_ms,
                r.max_ms,
                r.share_percent,
                owners(r.stage).join(", ")
            );
        }
        println!("GPU query latency, not presentation frame pacing, shader causal proof or VRAM.");
        return Ok(());
    }
    let data = audit(&log, hz)?;
    if graph {
        print_graph(
            data.ranked
                .iter()
                .take(2)
                .chain(data.post.iter().take(1))
                .filter(|r| r.mean_ms > 0.)
                .map(|r| r.stage),
        );
        return Ok(());
    }
    println!(
        "GPU AUDIT v1: {} batches / {} timestamp frames; budget {:.3} ms",
        data.batches, data.measured_frames, data.deadline_ms
    );
    println!(
        "GPU mean {:.4} ms / p95 of BATCH MEANS {:.4} ms / over-budget batches {}/{}",
        data.total_mean_ms, data.total_p95_batch_mean_ms, data.batches_over_budget, data.batches
    );
    println!(
        "stage | mean ms | p95 batch mean ms | max batch mean ms | share % | navigation seeds"
    );
    for r in &data.ranked {
        println!(
            "{} | {:.4} | {:.4} | {:.4} | {:.2} | {}",
            r.stage,
            r.mean_ms,
            r.p95_batch_mean_ms,
            r.max_batch_mean_ms,
            r.share_percent,
            owners(r.stage).join(", ")
        );
    }
    println!(
        "POST (subset of compose; NEVER add to overall GPU time): complete {}/{}, partial {}",
        data.complete_post_batches, data.batches, data.incomplete_post_batches
    );
    for r in &data.post {
        println!(
            "{} | {:.4} | {:.4} | {:.4} | {:.2} | {}",
            r.stage,
            r.mean_ms,
            r.p95_batch_mean_ms,
            r.max_batch_mean_ms,
            r.share_percent,
            owners(r.stage).join(", ")
        );
    }
    println!(
        "Observed cost, not utilization %, VRAM, frame p95 or per-shader causal proof. Use SUPER GRAFO impacto for dependencies; validate proposed change A/B."
    );
    Ok(())
}
fn print_graph(stages: impl Iterator<Item = &'static str>) {
    let seeds: std::collections::BTreeSet<_> =
        stages.flat_map(|s| owners(s).iter().copied()).collect();
    let paths = seeds
        .iter()
        .map(|p| format!("\"{p}\""))
        .collect::<Vec<_>>()
        .join(",");
    println!("{{\"rutas\":[{paths}],\"limite\":20}}");
}
fn main() {
    if let Err(e) = run() {
        eprintln!("GPU AUDIT: {e}");
        std::process::exit(2);
    }
}
