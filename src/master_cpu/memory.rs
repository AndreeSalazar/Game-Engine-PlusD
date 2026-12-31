//! Memory admission contract. Observations are advisory; no allocation is performed.
#![forbid(unsafe_code)]
use super::profile::{GIB_MIB, Heap, MemoryKind, Ram, heap_plan, ram_plan};
pub const MIB: u64 = 1024 * 1024;
pub const MAX_AGE_MS: u64 = 2000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub epoch: u64,
    pub observed_ms: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct RamSample {
    pub stamp: Stamp,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub private_bytes: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct HeapSample {
    pub stamp: Stamp,
    pub kind: MemoryKind,
    pub size_bytes: u64,
    pub budget_bytes: u64,
    pub usage_bytes: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub ram_bytes: u64,
    pub heap_bytes: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Admit,
    NoRequest,
    StaleOrUnknown,
    RamPressure,
    HeapPressure,
    SharedRamPressure,
    InvalidRequest,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub verdict: Verdict,
    pub ram_margin_bytes: Option<u64>,
    pub heap_margin_bytes: Option<u64>,
    pub debit_shared_ram: bool,
}
fn fresh(s: Stamp, epoch: u64, now: u64) -> bool {
    s.epoch == epoch
        && now
            .checked_sub(s.observed_ms)
            .is_some_and(|age| age <= MAX_AGE_MS)
}
pub fn evaluate(
    epoch: u64,
    now_ms: u64,
    ram: Option<RamSample>,
    heap: Option<HeapSample>,
    request: Request,
) -> Decision {
    let mut result = Decision {
        verdict: Verdict::StaleOrUnknown,
        ram_margin_bytes: None,
        heap_margin_bytes: None,
        debit_shared_ram: false,
    };
    if request.ram_bytes == 0 && request.heap_bytes == 0 {
        result.verdict = Verdict::NoRequest;
        return result;
    }
    let Some(r) = ram.filter(|r| {
        fresh(r.stamp, epoch, now_ms) && r.total_bytes > 0 && r.available_bytes <= r.total_bytes
    }) else {
        return result;
    };
    let rp = ram_plan(Ram {
        total_mib: Some(r.total_bytes / MIB),
        available_mib: Some(r.available_bytes / MIB),
        private_mib: Some(r.private_bytes.div_ceil(MIB)),
    });
    let ram_margin = rp.incremental_mib * MIB;
    result.ram_margin_bytes = Some(ram_margin);
    // A low-memory system pauses even device-local optional work.
    if r.available_bytes <= GIB_MIB * MIB || ram_margin == 0 || request.ram_bytes > ram_margin {
        result.verdict = Verdict::RamPressure;
        return result;
    }
    if request.heap_bytes == 0 {
        result.verdict = Verdict::Admit;
        return result;
    }
    let Some(h) = heap.filter(|h| {
        fresh(h.stamp, epoch, now_ms)
            && h.kind != MemoryKind::Unknown
            && h.size_bytes > 0
            && h.budget_bytes > 0
            && h.budget_bytes <= h.size_bytes
    }) else {
        return result;
    };
    result.debit_shared_ram = h.kind == MemoryKind::Shared;
    let hp = heap_plan(
        Heap {
            kind: h.kind,
            nominal_mib: Some(h.size_bytes / MIB),
            budget_mib: Some(h.budget_bytes / MIB),
            usage_mib: Some(h.usage_bytes.div_ceil(MIB)),
        },
        rp,
    );
    // Compute the per-heap policy margin independently before shared debiting.
    // Same percentage as P01; preserve exact byte precision with u128.
    let heap_limit = (u128::from(h.budget_bytes) * u128::from(hp.percentage) / 100) as u64;
    let heap_margin = heap_limit.saturating_sub(h.usage_bytes);
    result.heap_margin_bytes = Some(heap_margin);
    if request.heap_bytes > heap_margin {
        result.verdict = Verdict::HeapPressure;
        return result;
    }
    if result.debit_shared_ram {
        let Some(combined) = request.ram_bytes.checked_add(request.heap_bytes) else {
            result.verdict = Verdict::InvalidRequest;
            return result;
        };
        if combined > ram_margin {
            result.verdict = Verdict::SharedRamPressure;
            return result;
        }
    }
    result.verdict = Verdict::Admit;
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stamp() -> Stamp {
        Stamp {
            epoch: 4,
            observed_ms: 1000,
        }
    }
    fn ram(available: u64, private: u64) -> RamSample {
        RamSample {
            stamp: stamp(),
            total_bytes: 16309 * MIB,
            available_bytes: available * MIB,
            private_bytes: private * MIB,
        }
    }
    fn heap(kind: MemoryKind, budget: u64, usage: u64) -> HeapSample {
        HeapSample {
            stamp: stamp(),
            kind,
            size_bytes: 12288 * MIB,
            budget_bytes: budget * MIB,
            usage_bytes: usage * MIB,
        }
    }
    fn req(r: u64, h: u64) -> Request {
        Request {
            ram_bytes: r * MIB,
            heap_bytes: h * MIB,
        }
    }
    fn check(r: RamSample, h: Option<HeapSample>, q: Request) -> Decision {
        evaluate(4, 1100, Some(r), h, q)
    }
    #[test]
    fn discrete_independent() {
        let d = check(
            ram(6000, 500),
            Some(heap(MemoryKind::Discrete, 10000, 1000)),
            req(64, 128),
        );
        assert_eq!(d.verdict, Verdict::Admit);
        assert_eq!(d.ram_margin_bytes, Some(3596 * MIB));
        assert_eq!(d.heap_margin_bytes, Some(7000 * MIB));
        assert!(!d.debit_shared_ram);
    }
    #[test]
    fn shared_debits_both() {
        let d = check(
            ram(1200, 500),
            Some(heap(MemoryKind::Shared, 10000, 1000)),
            req(100, 100),
        );
        assert_eq!(d.verdict, Verdict::SharedRamPressure);
        assert!(d.debit_shared_ram);
        assert_eq!(
            check(
                ram(1200, 500),
                Some(heap(MemoryKind::Shared, 10000, 1000)),
                req(80, 90)
            )
            .verdict,
            Verdict::Admit
        );
    }
    #[test]
    fn shrinking_budget_immediate() {
        assert_eq!(
            check(
                ram(6000, 500),
                Some(heap(MemoryKind::Discrete, 5000, 4000)),
                req(1, 1)
            )
            .verdict,
            Verdict::HeapPressure
        );
    }
    #[test]
    fn ram_pressure_pauses_gpu_even_if_discrete() {
        assert_eq!(
            check(
                ram(900, 500),
                Some(heap(MemoryKind::Discrete, 10000, 100)),
                req(0, 1)
            )
            .verdict,
            Verdict::RamPressure
        );
    }
    #[test]
    fn no_gpu_dependent_on_cpu_request() {
        assert_eq!(
            check(ram(6000, 500), None, req(1, 0)).verdict,
            Verdict::Admit
        );
        assert_eq!(
            check(ram(6000, 500), None, req(1, 1)).verdict,
            Verdict::StaleOrUnknown
        );
    }
    #[test]
    fn stale_and_future() {
        for time in [999, 3001] {
            assert_eq!(
                evaluate(
                    4,
                    time,
                    Some(ram(6000, 500)),
                    Some(heap(MemoryKind::Discrete, 10000, 100)),
                    req(1, 1)
                )
                .verdict,
                Verdict::StaleOrUnknown
            );
        }
        assert_eq!(
            evaluate(5, 1000, Some(ram(6000, 500)), None, req(1, 0)).verdict,
            Verdict::StaleOrUnknown
        );
    }
    #[test]
    fn stale_heap_not_cpu() {
        let mut h = heap(MemoryKind::Discrete, 10000, 100);
        h.stamp.epoch = 5;
        assert_eq!(
            check(ram(6000, 500), Some(h), req(1, 1)).verdict,
            Verdict::StaleOrUnknown
        );
    }
    #[test]
    fn malformed_sources() {
        let mut r = ram(6000, 500);
        r.available_bytes = r.total_bytes + 1;
        assert_eq!(check(r, None, req(1, 0)).verdict, Verdict::StaleOrUnknown);
        assert_eq!(
            check(
                ram(6000, 500),
                Some(heap(MemoryKind::Discrete, 13000, 100)),
                req(1, 1)
            )
            .verdict,
            Verdict::StaleOrUnknown
        );
    }
    #[test]
    fn request_zero() {
        assert_eq!(
            evaluate(4, 1000, None, None, req(0, 0)).verdict,
            Verdict::NoRequest
        );
    }
    #[test]
    fn byte_boundary() {
        let mut h = heap(MemoryKind::Discrete, 10000, 8000);
        h.usage_bytes -= 1;
        let d = check(
            ram(6000, 500),
            Some(h),
            Request {
                ram_bytes: 0,
                heap_bytes: 1,
            },
        );
        assert_eq!(d.verdict, Verdict::Admit);
        assert_eq!(d.heap_margin_bytes, Some(1));
        assert_eq!(
            check(
                ram(6000, 500),
                Some(h),
                Request {
                    ram_bytes: 0,
                    heap_bytes: 2
                }
            )
            .verdict,
            Verdict::HeapPressure
        );
    }
    #[test]
    fn invalid_unknown_heap() {
        assert_eq!(
            check(
                ram(6000, 500),
                Some(heap(MemoryKind::Unknown, 10000, 100)),
                req(1, 1)
            )
            .verdict,
            Verdict::StaleOrUnknown
        );
    }
    #[test]
    fn high_usage_no_wrap() {
        assert_eq!(
            check(
                ram(6000, 500),
                Some(HeapSample {
                    stamp: stamp(),
                    kind: MemoryKind::Discrete,
                    size_bytes: u64::MAX,
                    budget_bytes: u64::MAX,
                    usage_bytes: u64::MAX
                }),
                req(1, 1)
            )
            .verdict,
            Verdict::HeapPressure
        );
    }
}
