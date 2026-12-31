//! Pure host policy for MASTER CPU P01. No threads, allocations, or Vulkan calls.
#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Standard,
    Enthusiast,
    Laboratory,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuTier {
    Compatibility,
    Standard,
    Enthusiast,
    Laboratory,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    Unknown,
    Homogeneous { physical: u32 },
    Hybrid { physical: u32 },
}
#[derive(Debug, Clone, Copy)]
pub struct Cpu {
    // Process-visible parallelism, not the whole machine's logical count.
    pub logical: Option<u32>,
    pub topology: Topology,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuPlan {
    pub tier: CpuTier,
    pub initial_workers: u32,
    pub max_workers: u32,
    pub optional_us: u32,
    pub conservative: bool,
}
pub fn cpu_plan(cpu: Cpu, request: Request, target_hz: u32) -> CpuPlan {
    let logical = cpu.logical.unwrap_or(1).max(1);
    let physical = match cpu.topology {
        Topology::Homogeneous { physical } | Topology::Hybrid { physical }
            if physical > 0 && physical <= logical =>
        {
            Some(physical)
        }
        _ => None,
    };
    let conservative = physical.is_none()
        || matches!(cpu.topology, Topology::Hybrid { .. })
        || cpu.logical.is_none();
    let tier = if logical <= 4 || physical.is_some_and(|p| p < 6) {
        CpuTier::Compatibility
    } else if conservative {
        CpuTier::Standard
    } else {
        match request {
            Request::Laboratory if physical.is_some_and(|p| p >= 12) => CpuTier::Laboratory,
            Request::Enthusiast | Request::Laboratory if physical.is_some_and(|p| p >= 8) => {
                CpuTier::Enthusiast
            }
            _ => CpuTier::Standard,
        }
    };
    let (init, max, baseline_us) = match tier {
        CpuTier::Compatibility => (2, 3, 1000),
        CpuTier::Standard => (4, 6, 2000),
        CpuTier::Enthusiast => (6, 10, 4000),
        CpuTier::Laboratory => (6, 16, 4000),
    };
    // Reserve two logical slots outside the pool. Do not treat SMT as extra cores.
    let cap = logical.saturating_sub(2).min(physical.unwrap_or(4));
    let max_workers = max.min(cap).min(if conservative { 4 } else { u32::MAX });
    let initial_workers = init
        .min(max_workers)
        .min(if conservative { 2 } else { u32::MAX });
    // Invalid/uncapped target uses the standard target; the measured FPS is irrelevant.
    let hz = if (30..=360).contains(&target_hz) {
        target_hz
    } else {
        60
    };
    let optional_us = if logical <= 2 {
        0
    } else {
        baseline_us * 60 / hz
    };
    CpuPlan {
        tier,
        initial_workers,
        max_workers,
        optional_us,
        conservative,
    }
}

pub const GIB_MIB: u64 = 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ram {
    pub total_mib: Option<u64>,
    pub available_mib: Option<u64>,
    pub private_mib: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RamPlan {
    pub ceiling_mib: u64,
    pub incremental_mib: u64,
}
pub fn ram_plan(ram: Ram) -> RamPlan {
    // Buckets tolerate a little firmware-reserved memory; not purchase requirements.
    let ceiling_mib = match ram.total_mib {
        Some(n) if n >= 63 * GIB_MIB => 12 * GIB_MIB,
        Some(n) if n >= 31 * GIB_MIB => 8 * GIB_MIB,
        Some(n) if n >= 15 * GIB_MIB => 4 * GIB_MIB,
        Some(n) if n >= 7 * GIB_MIB => 2 * GIB_MIB,
        _ => 0,
    };
    let incremental_mib = match (ram.total_mib, ram.available_mib, ram.private_mib) {
        (Some(total), Some(avail), Some(private)) if avail <= total => ceiling_mib
            .saturating_sub(private)
            .min(avail.saturating_sub(GIB_MIB)),
        _ => 0,
    };
    RamPlan {
        ceiling_mib,
        incremental_mib,
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryKind {
    Discrete,
    Shared,
    Unknown,
}
#[derive(Debug, Clone, Copy)]
pub struct Heap {
    pub kind: MemoryKind,
    pub nominal_mib: Option<u64>,
    pub budget_mib: Option<u64>,
    pub usage_mib: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeapPlan {
    pub percentage: u8,
    pub incremental_mib: u64,
    // Allocations from this heap must debit the same system RAM quota, not a second quota.
    pub debit_system_ram: bool,
}
pub fn heap_plan(heap: Heap, ram: RamPlan) -> HeapPlan {
    let percentage = match heap.nominal_mib {
        Some(n) if n >= 12 * GIB_MIB => 80,
        Some(n) if n >= 6 * GIB_MIB => 75,
        _ => 70,
    };
    let debit_system_ram = heap.kind != MemoryKind::Discrete;
    let mut incremental_mib = match (heap.kind, heap.nominal_mib, heap.budget_mib, heap.usage_mib) {
        (MemoryKind::Discrete | MemoryKind::Shared, Some(n), Some(b), Some(u))
            if n > 0 && b > 0 && b <= n =>
        {
            // Overflow-free integer floor.
            (b / 100 * u64::from(percentage) + b % 100 * u64::from(percentage) / 100)
                .saturating_sub(u)
        }
        _ => 0,
    };
    if debit_system_ram {
        incremental_mib = incremental_mib.min(ram.incremental_mib);
    }
    HeapPlan {
        percentage,
        incremental_mib,
        debit_system_ram,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cpu(p: u32, l: u32, req: Request) -> CpuPlan {
        cpu_plan(
            Cpu {
                logical: Some(l),
                topology: Topology::Homogeneous { physical: p },
            },
            req,
            60,
        )
    }
    #[test]
    fn serial_small() {
        for l in 1..=2 {
            let p = cpu(l, l, Request::Standard);
            assert_eq!((p.max_workers, p.optional_us), (0, 0));
        }
    }
    #[test]
    fn compatibility_four() {
        assert_eq!(cpu(4, 4, Request::Standard).max_workers, 2);
    }
    #[test]
    fn compatibility_smt() {
        let p = cpu(4, 8, Request::Standard);
        assert_eq!((p.tier, p.max_workers), (CpuTier::Compatibility, 3));
    }
    #[test]
    fn ryzen() {
        let p = cpu(6, 12, Request::Standard);
        assert_eq!(
            (p.tier, p.initial_workers, p.max_workers, p.optional_us),
            (CpuTier::Standard, 4, 6, 2000)
        );
    }
    #[test]
    fn eight_without_smt() {
        assert_eq!(cpu(8, 8, Request::Standard).max_workers, 6);
    }
    #[test]
    fn enthusiast_opt_in() {
        assert_eq!(cpu(16, 32, Request::Standard).tier, CpuTier::Standard);
        assert_eq!(cpu(8, 16, Request::Enthusiast).tier, CpuTier::Enthusiast);
        assert_eq!(cpu(6, 12, Request::Enthusiast).tier, CpuTier::Standard);
    }
    #[test]
    fn lab_explicit() {
        assert_eq!(cpu(16, 32, Request::Laboratory).max_workers, 16);
        assert_eq!(cpu(12, 24, Request::Laboratory).tier, CpuTier::Laboratory);
    }
    #[test]
    fn constrained_affinity() {
        let p = cpu(16, 4, Request::Laboratory);
        assert!(p.conservative);
        assert_eq!(p.max_workers, 2);
    }
    #[test]
    fn unknown_topology() {
        let p = cpu_plan(
            Cpu {
                logical: Some(16),
                topology: Topology::Unknown,
            },
            Request::Enthusiast,
            60,
        );
        assert_eq!(
            (p.tier, p.initial_workers, p.max_workers),
            (CpuTier::Standard, 2, 4)
        );
        assert!(p.conservative);
    }
    #[test]
    fn unknown_parallelism() {
        let p = cpu_plan(
            Cpu {
                logical: None,
                topology: Topology::Unknown,
            },
            Request::Standard,
            60,
        );
        assert_eq!(p.max_workers, 0);
    }
    #[test]
    fn hybrid_no_automatic_uplift() {
        let p = cpu_plan(
            Cpu {
                logical: Some(24),
                topology: Topology::Hybrid { physical: 16 },
            },
            Request::Laboratory,
            60,
        );
        assert_eq!(
            (p.tier, p.initial_workers, p.max_workers),
            (CpuTier::Standard, 2, 4)
        );
    }
    #[test]
    fn budget_scaled() {
        let c = Cpu {
            logical: Some(12),
            topology: Topology::Homogeneous { physical: 6 },
        };
        assert_eq!(cpu_plan(c, Request::Standard, 120).optional_us, 1000);
        assert_eq!(cpu_plan(c, Request::Standard, 0).optional_us, 2000);
    }
    #[test]
    fn exhaustive_caps() {
        for logical in 0..=128 {
            for physical in 0..=128 {
                for req in [Request::Standard, Request::Enthusiast, Request::Laboratory] {
                    let p = cpu(physical, logical, req);
                    assert!(
                        p.initial_workers <= p.max_workers
                            && p.max_workers <= logical.saturating_sub(2)
                            && p.max_workers <= 16
                    );
                }
            }
        }
    }
    fn ram(total: u64, avail: u64, private: u64) -> RamPlan {
        ram_plan(Ram {
            total_mib: Some(total),
            available_mib: Some(avail),
            private_mib: Some(private),
        })
    }
    #[test]
    fn ram_buckets() {
        for (total, cap) in [
            (8192, 2048),
            (16309, 4096),
            (32768, 8192),
            (65536, 12288),
            (4096, 0),
        ] {
            assert_eq!(ram(total, total, 0).ceiling_mib, cap);
        }
    }
    #[test]
    fn ram_pressure() {
        assert_eq!(ram(16309, 512, 100).incremental_mib, 0);
        assert_eq!(ram(16309, 8192, 4000).incremental_mib, 96);
    }
    #[test]
    fn ram_missing() {
        assert_eq!(
            ram_plan(Ram {
                total_mib: Some(16309),
                available_mib: None,
                private_mib: Some(0)
            })
            .incremental_mib,
            0
        );
        assert_eq!(ram(8192, 9000, 0).incremental_mib, 0);
    }
    fn heap(kind: MemoryKind, nominal: u64, budget: u64, usage: u64) -> Heap {
        Heap {
            kind,
            nominal_mib: Some(nominal),
            budget_mib: Some(budget),
            usage_mib: Some(usage),
        }
    }
    #[test]
    fn distinct_gpu() {
        let r = ram(16309, 1200, 100);
        let p = heap_plan(heap(MemoryKind::Discrete, 12288, 10000, 1000), r);
        assert_eq!(p.incremental_mib, 7000);
        assert!(!p.debit_system_ram);
    }
    #[test]
    fn shared_gpu() {
        let r = ram(16309, 1200, 100);
        let p = heap_plan(heap(MemoryKind::Shared, 8192, 5000, 1000), r);
        assert_eq!(p.incremental_mib, 176);
        assert!(p.debit_system_ram);
    }
    #[test]
    fn shrinking_heap() {
        let r = ram(16309, 8000, 100);
        assert_eq!(
            heap_plan(heap(MemoryKind::Discrete, 8192, 4000, 3100), r).incremental_mib,
            0
        );
    }
    #[test]
    fn unknown_gpu_and_bad_budget() {
        let r = ram(16309, 8000, 100);
        assert_eq!(
            heap_plan(heap(MemoryKind::Unknown, 8192, 4000, 0), r).incremental_mib,
            0
        );
        assert_eq!(
            heap_plan(heap(MemoryKind::Discrete, 8192, 9000, 0), r).incremental_mib,
            0
        );
        let mut h = heap(MemoryKind::Discrete, 8192, 4000, 0);
        h.budget_mib = None;
        assert_eq!(heap_plan(h, r).incremental_mib, 0);
    }
    #[test]
    fn integer_overflow() {
        let r = ram(16309, 8000, 100);
        assert!(
            heap_plan(heap(MemoryKind::Discrete, u64::MAX, u64::MAX, 0), r).incremental_mib
                <= u64::MAX / 100 * 80 + 80
        );
    }
}
