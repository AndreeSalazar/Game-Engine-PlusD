//! CPU-only diagnostic: does not change runtime, drivers, or process settings.
#![forbid(unsafe_code)]
#[path = "../master_cpu/adaptive.rs"]
mod adaptive;
#[path = "../master_cpu/dispatch.rs"]
mod dispatch;
#[path = "../master_cpu/exercise.rs"]
mod exercise;
#[path = "../master_cpu/profile.rs"]
mod profile;
#[path = "../master_cpu/simulation.rs"]
mod simulation;
#[path = "../master_cpu/telemetry.rs"]
mod telemetry;
use profile::*;
fn main() -> Result<(), String> {
    // Physical topology is supplied explicitly, not inferred from logical count.
    // Syntax: plusd-master-profile [physical|hybrid:N|-] [ram_total_mib] [ram_available_mib]
    // [private_mib] [discrete|shared|unknown] [heap_size_mib] [heap_budget_mib]
    // [heap_usage_mib] [standard|enthusiast|lab] [target_hz] [--exercise]
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let exercise = args.last().is_some_and(|s| s == "--exercise");
    if exercise {
        args.pop();
    }
    if args.len() > 10 {
        return Err("too many arguments".into());
    }
    let number = |i: usize| -> Result<Option<u64>, String> {
        match args.get(i).map(String::as_str) {
            None | Some("-") => Ok(None),
            Some(s) => s
                .parse()
                .map(Some)
                .map_err(|_| format!("invalid numeric argument {}", i + 1)),
        }
    };
    let narrow = |i| -> Result<Option<u32>, String> {
        number(i)?
            .map(|n| u32::try_from(n).map_err(|_| "numeric overflow".into()))
            .transpose()
    };
    let logical = std::thread::available_parallelism()
        .ok()
        .and_then(|n| u32::try_from(n.get()).ok());
    let topology = match args.first().map(String::as_str) {
        Some(s) if s.starts_with("hybrid:") => Topology::Hybrid {
            physical: s[7..]
                .parse()
                .map_err(|_| "invalid hybrid physical count")?,
        },
        _ => narrow(0)?.map_or(Topology::Unknown, |physical| Topology::Homogeneous {
            physical,
        }),
    };
    let ram = Ram {
        total_mib: number(1)?,
        available_mib: number(2)?,
        private_mib: number(3)?,
    };
    let kind = match args.get(4).map(String::as_str) {
        None | Some("unknown") | Some("-") => MemoryKind::Unknown,
        Some("discrete") => MemoryKind::Discrete,
        Some("shared") => MemoryKind::Shared,
        _ => return Err("unknown memory kind".into()),
    };
    let request = match args.get(8).map(String::as_str) {
        None | Some("standard") => Request::Standard,
        Some("enthusiast") => Request::Enthusiast,
        Some("lab") => Request::Laboratory,
        _ => return Err("unknown mode".into()),
    };
    let heap = Heap {
        kind,
        nominal_mib: number(5)?,
        budget_mib: number(6)?,
        usage_mib: number(7)?,
    };
    let plan = ram_plan(ram);
    let initial = cpu_plan(Cpu { logical, topology }, request, narrow(9)?.unwrap_or(60));
    println!(
        "process_logical={logical:?} topology={topology:?} (physical topology explicitly supplied)"
    );
    println!("CPU: {initial:?}");
    println!("RAM: {plan:?}");
    println!("GPU heap: {:?}", heap_plan(heap, plan));
    let mut controller = adaptive::Controller::new(initial);
    println!("Initial optional admission: {:?}", controller.admission());
    if exercise {
        use adaptive::{Limit, Window};
        println!("Synthetic windows only (not a benchmark):");
        for (label, limit, p95_us, pressure) in [
            ("GPU high", Limit::Gpu, 18000, false),
            ("CPU high 1", Limit::Cpu, 16000, false),
            ("CPU high 2", Limit::Cpu, 16000, false),
            ("memory pressure", Limit::Unknown, 16000, true),
            ("headroom 1", Limit::Unknown, 9000, false),
            ("headroom 2", Limit::Unknown, 9000, false),
            ("headroom 3", Limit::Unknown, 9000, false),
        ] {
            println!(
                "{label}: {:?}",
                controller.observe(Window {
                    valid_frames: 120,
                    p95_us,
                    deadline_us: 16667,
                    limit,
                    memory_pressure: pressure,
                    headroom_verified: !pressure
                })
            );
        }
    }
    if exercise {
        exercise::run(initial.initial_workers, initial.tier)?;
        let mut probe = telemetry::Probe::new(16667).ok_or("invalid deadline")?;
        for id in 1..=120 {
            let update = probe.push(telemetry::Frame {
                id,
                interval_us: 10000 + id as u32,
                cpu_critical_us: Some(4000),
                gpu_us: Some(8000),
                cause: adaptive::Limit::Unknown,
                pressure: false,
                headroom: true,
            });
            if update.accepted
                && let Some(summary) = update.summary
            {
                println!(
                    "Synthetic probe: {summary:?}, admission={:?}",
                    controller.observe(update.decision.ok_or("missing decision")?)
                );
            }
        }
    }
    println!("diagnostic only; not a reservation, runtime policy activation, or FPS benchmark");
    Ok(())
}
