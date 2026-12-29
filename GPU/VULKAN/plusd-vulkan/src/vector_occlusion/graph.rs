//! Event-indexed certified sources. Terrain owns mutation authority; the GPU
//! continues to decide visibility. Ordering is byte-for-byte compatible with
//! the previous stable top-four scan, including ties and duplicate boxes.
use super::SolidBox;
use std::{cmp::Reverse, collections::BTreeMap};

type Source = Option<usize>; // None = ground; Some = active direct layer ID.
type Rank = (Reverse<u64>, Source, usize);

fn rank(id: Source, slot: usize, b: SolidBox) -> Rank {
    // Certified finite f32 positions become f64. A positive surface measure
    // has ascending IEEE-754 bit order, including subnormal values.
    (Reverse(b.area().to_bits()), id, slot)
}

#[derive(Default)]
pub(crate) struct SourceGraph {
    sources: BTreeMap<Source, Vec<SolidBox>>,
    ranked: BTreeMap<Rank, SolidBox>,
    selected: Vec<SolidBox>,
    events: u64,
    changed: u64,
    selected_changed: u64,
    rank_edits: u64,
}

impl SourceGraph {
    pub(crate) fn update(&mut self, id: Source, next: &[SolidBox]) {
        self.events = self.events.saturating_add(1);
        let next = &next[..next.len().min(4)];
        if self.sources.get(&id).map_or(&[][..], Vec::as_slice) == next {
            return;
        }
        self.changed = self.changed.saturating_add(1);
        if let Some(old) = self.sources.remove(&id) {
            for (slot, b) in old.into_iter().enumerate() {
                self.ranked.remove(&rank(id, slot, b));
                self.rank_edits = self.rank_edits.saturating_add(1);
            }
        }
        if !next.is_empty() {
            for (slot, &b) in next.iter().enumerate() {
                self.ranked.insert(rank(id, slot, b), b);
                self.rank_edits = self.rank_edits.saturating_add(1);
            }
            self.sources.insert(id, next.to_vec());
        }
        // Only four ordered entries are read, never the full source map.
        let top = self.ranked.values().take(4);
        if !top.clone().copied().eq(self.selected.iter().copied()) {
            self.selected.clear();
            self.selected.extend(top.copied());
            self.selected_changed = self.selected_changed.saturating_add(1);
        }
    }

    pub(crate) fn selected(&self) -> &[SolidBox] {
        &self.selected
    }

    pub(crate) fn report(&self) {
        eprintln!(
            "PlusD LV-GRAPH: events={} source_changes={} top_changes={} rank_edits={} active_sources={} certified_boxes={} selected={} frame_source_scan=0",
            self.events,
            self.changed,
            self.selected_changed,
            self.rank_edits,
            self.sources.len(),
            self.ranked.len(),
            self.selected.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector_occlusion::largest;

    fn box_at(x: f64, size: f64) -> SolidBox {
        SolidBox {
            low: [x, 0., 0.],
            high: [x + size, size, size],
        }
    }

    #[test]
    fn incremental_selection_matches_scan_with_ties_and_slot_replacement() {
        let mut graph = SourceGraph::default();
        let mut oracle = BTreeMap::<Source, Vec<SolidBox>>::new();
        for step in 0..512usize {
            let id = if step % 23 == 0 {
                None
            } else {
                Some(step % 37)
            };
            let row = if step % 7 == 0 {
                Vec::new()
            } else {
                vec![box_at(step as f64, (step % 7 + 1) as f64), box_at(200., 3.)]
            };
            graph.update(id, &row);
            if row.is_empty() {
                oracle.remove(&id);
            } else {
                oracle.insert(id, row);
            }
            assert_eq!(
                graph.selected(),
                largest(oracle.values().flatten().copied())
            );
        }
    }

    /// Run explicitly with --ignored --nocapture in release. Measures source
    /// selection only, not full engine CPU utilisation or frame rate.
    #[test]
    #[ignore = "synthetic CPU microbenchmark"]
    fn source_scan_vs_index_release() {
        use std::{hint::black_box, time::Instant};
        const FRAMES: usize = 4096;
        for layers in [32, 1024, 4096] {
            let initial: BTreeMap<Source, Vec<SolidBox>> = (0..layers)
                .map(|id| {
                    (
                        Some(id),
                        if id % 8 == 0 {
                            vec![box_at(id as f64, 5.)]
                        } else {
                            Vec::new()
                        },
                    )
                })
                .collect();
            let event = |frame: usize| {
                (frame % 64 == 0).then(|| {
                    let id = Some(((frame / 64) * 8) % layers);
                    let row = box_at(10000. + frame as f64, 7.);
                    (id, row)
                })
            };
            let mut scan_times = Vec::new();
            let mut graph_times = Vec::new();
            for indexed in [false, true, true, false] {
                let mut map = initial.clone();
                let mut graph = SourceGraph::default();
                for (&id, row) in &map {
                    graph.update(id, row);
                }
                let start = Instant::now();
                for frame in 0..FRAMES {
                    if let Some((id, row)) = event(frame) {
                        if indexed {
                            graph.update(id, &[row]);
                        } else {
                            map.insert(id, vec![row]);
                        }
                    }
                    if indexed {
                        black_box(graph.selected());
                    } else {
                        black_box(largest(map.values().flatten().copied()));
                    }
                }
                let micros = start.elapsed().as_secs_f64() * 1e6 / FRAMES as f64;
                if indexed {
                    graph_times.push(micros);
                } else {
                    scan_times.push(micros);
                }
                // Compare final answers outside the timed measurement.
                if indexed {
                    for frame in 0..FRAMES {
                        if let Some((id, row)) = event(frame) {
                            map.insert(id, vec![row]);
                        }
                    }
                    assert_eq!(graph.selected(), largest(map.values().flatten().copied()));
                    println!(
                        "layers={layers} frames={FRAMES} events=64 index_rank_edits={}",
                        graph.rank_edits
                    );
                }
            }
            println!(
                "source-only layers={layers}: scan_us_per_frame={scan_times:?} graph_us_per_frame={graph_times:?}"
            );
        }
    }

    #[test]
    fn unchanged_frames_no_events_and_small_source_does_not_change_top() {
        let mut graph = SourceGraph::default();
        for id in 0..128 {
            graph.update(Some(id), &[box_at(id as f64, 10.)]);
        }
        let before = graph.selected_changed;
        let edits = graph.rank_edits;
        for id in 0..1024 {
            graph.update(Some(1000 + id), &[]);
        }
        for _ in 0..10000 {
            assert_eq!(graph.selected().len(), 4);
        }
        assert_eq!(graph.rank_edits, edits);
        assert_eq!(graph.selected_changed, before);
        graph.update(Some(127), &[box_at(0., 1.)]);
        assert_eq!(graph.rank_edits, edits + 2);
        assert_eq!(graph.selected_changed, before);
        let first = graph.selected()[0];
        graph.update(Some(0), &[]);
        assert_ne!(graph.selected()[0], first);
        graph.update(None, &[box_at(100., 20.)]);
        assert_eq!(graph.selected()[0], box_at(100., 20.));
    }
}
