//! CPU-only visibility diagnostic. No GPU readback or synchronization.
use crate::scene::{Mesh, VisibilitySelection};
use std::time::Duration;

#[derive(Default, Clone, Copy)]
pub(super) struct VisibilityTrace {
    passes: u64,
    mesh_draws: u64,
    hierarchical: u64,
    reused: u64,
    tests: u64,
    available: u64,
    submitted: u64,
    total: u64,
    calls: u64,
    selection_ns: u64,
}

impl VisibilityTrace {
    pub(super) fn record(
        &mut self,
        mesh: &Mesh,
        selected: Option<&VisibilitySelection>,
        elapsed: Duration,
    ) {
        self.mesh_draws += 1;
        self.selection_ns += elapsed.as_nanos().min(u64::MAX as u128) as u64;
        self.total += u64::from(mesh.index_window.map_or(mesh.count, |(_, count)| count));
        if let Some(s) = selected {
            self.tests += s.tested as u64;
            self.available += s.available as u64;
            self.hierarchical += u64::from(s.hierarchical);
            self.reused += u64::from(s.reused);
            self.calls += s.ranges.len() as u64;
            self.submitted += s
                .ranges
                .iter()
                .map(|&(_, count)| u64::from(count))
                .sum::<u64>();
        } else {
            self.calls += 1;
            self.submitted += u64::from(mesh.index_window.map_or(mesh.count, |(_, count)| count));
        }
    }

    pub(super) fn finish_pass(&mut self) {
        self.passes += 1;
        if self.passes == 120 {
            self.report();
            *self = Self::default();
        }
    }

    pub(super) fn report(self) {
        if self.passes == 0 {
            return;
        }
        eprintln!(
            "PlusD LV trace: passes={} mesh_draws={} hierarchical={} reused={} tested={} flat_candidates={} submitted_indices={} available_indices={} draw_calls={} selection_ms_per_pass={:.6}",
            self.passes,
            self.mesh_draws,
            self.hierarchical,
            self.reused,
            self.tests,
            self.available,
            self.submitted,
            self.total,
            self.calls,
            self.selection_ns as f64 / self.passes as f64 / 1e6
        );
    }
}
