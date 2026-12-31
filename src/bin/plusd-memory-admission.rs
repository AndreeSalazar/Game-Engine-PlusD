//! Offline per-heap admission diagnostic. Inputs use bytes and a common epoch/time base.
#![forbid(unsafe_code)]
use game_plusd::{
    memory::{HeapSample, RamSample, Request, Stamp, evaluate},
    profile::MemoryKind,
};
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 15 {
        return Err("expected epoch now_ms ram_epoch ram_ms total avail private heap_epoch heap_ms kind size budget usage request_ram request_heap (bytes)".into());
    }
    let n = |i: usize| {
        args[i]
            .parse::<u64>()
            .map_err(|_| format!("invalid numeric field {}", i + 1))
    };
    let kind = match args[9].as_str() {
        "discrete" => MemoryKind::Discrete,
        "shared" => MemoryKind::Shared,
        "unknown" => MemoryKind::Unknown,
        _ => return Err("invalid heap kind".into()),
    };
    let r = RamSample {
        stamp: Stamp {
            epoch: n(2)?,
            observed_ms: n(3)?,
        },
        total_bytes: n(4)?,
        available_bytes: n(5)?,
        private_bytes: n(6)?,
    };
    let h = HeapSample {
        stamp: Stamp {
            epoch: n(7)?,
            observed_ms: n(8)?,
        },
        kind,
        size_bytes: n(10)?,
        budget_bytes: n(11)?,
        usage_bytes: n(12)?,
    };
    let result = evaluate(
        n(0)?,
        n(1)?,
        Some(r),
        Some(h),
        Request {
            ram_bytes: n(13)?,
            heap_bytes: n(14)?,
        },
    );
    println!("{result:?}");
    Ok(())
}
