use plusd_gpu_audit::{audit, owners};
use std::{env, fs, io::Read, path::Path};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) || (args.len() == 3 && args[2] != "--graph-request") {
        return Err("usage: plusd-gpu-audit LOG HZ [--graph-request]".into());
    }
    let mut raw = Vec::new();
    let path = Path::new(&args[0]);
    fs::File::open(path)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut raw)?;
    if raw.len() > 32 * 1024 * 1024 {
        return Err("log too large (32 MiB maximum)".into());
    }
    let data = audit(&String::from_utf8_lossy(&raw), args[1].parse()?)?;
    if args.len() == 3 {
        let mut seeds = std::collections::BTreeSet::<&str>::new();
        for stage in data.ranked.iter().take(2).chain(data.post.iter().take(1)) {
            if stage.mean_ms > 0.0 {
                seeds.extend(owners(stage.stage).iter().copied());
            }
        }
        let paths = seeds
            .iter()
            .map(|p| format!("\"{p}\""))
            .collect::<Vec<_>>()
            .join(",");
        println!("{{\"rutas\":[{paths}],\"limite\":20}}");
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
fn main() {
    if let Err(e) = run() {
        eprintln!("GPU AUDIT: {e}");
        std::process::exit(2);
    }
}
