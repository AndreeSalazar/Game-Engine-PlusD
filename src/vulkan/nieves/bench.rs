//! Match the WGPU diagnostic's visit classes and presentation-time measurements.
use super::Arrival;
use crate::nieves_fixture::LABELS;
use serde_json::json;
use std::time::Instant;

const SETTLE: u8 = 20;

#[derive(Default)]
struct Sector {
    first: Option<f64>,
    repeats: Vec<f64>,
    gaps: Vec<f64>,
    settled: Vec<f64>,
}

pub(super) struct Run {
    pub(super) cycles: u16,
    count: u16,
    settle: u8,
    last: Option<Instant>,
    sector: Option<usize>,
    transition: Vec<f64>,
    rows: [Sector; 2],
}

pub(super) enum Action {
    Draw,
    Jump(usize),
    Finish,
}

impl Run {
    pub(super) fn new(cycles: u16) -> Self {
        Self {
            cycles,
            count: 0,
            settle: 0,
            last: None,
            sector: None,
            transition: Vec::new(),
            rows: Default::default(),
        }
    }

    pub(super) fn frame(&mut self, at: Instant, active: bool, arrived: Option<&Arrival>) -> Action {
        let gap = self
            .last
            .replace(at)
            .map(|start| (at - start).as_secs_f64() * 1000.0);
        if active || arrived.is_some() {
            if let Some(gap) = gap {
                self.transition.push(gap);
            }
            if let Some(item) = arrived {
                let elapsed = (at - item.requested).as_secs_f64() * 1000.0;
                let sector = &mut self.rows[item.index];
                let visit = if sector.first.is_none() {
                    sector.first = Some(elapsed);
                    "first"
                } else {
                    sector.repeats.push(elapsed);
                    "repeat"
                };
                let peak = self.transition.iter().copied().max_by(f64::total_cmp);
                println!(
                    "{}",
                    json!({
                        "type":"nieves_jump","sector":LABELS[item.index],"visit":visit,
                        "from_m":item.from,"target_m":item.target,"request_to_present_ms":elapsed,
                        "mesh_build_ms":item.build_ms,"terrain_payload_cpu_ms":item.payload_ms,
                        "terrain_buffer_prepare_cpu_ms":item.terrain_submit_ms,
                        "pages_generated":item.pages,"workers_used":item.workers,
                        "models_loaded":item.models,"read_decode_ms":item.read_decode_ms,
                        "model_assemble_cpu_ms":item.assemble_ms,"model_submit_cpu_ms":item.model_submit_ms,
                        "activation_cpu_ms":item.activation_ms,
                        "frame_gap_count":self.transition.len(),"frame_gap_max_ms":peak,
                    })
                );
                sector.gaps.append(&mut self.transition);
                self.sector = Some(item.index);
                self.count += 1;
                self.settle = 0;
            }
            return Action::Draw;
        }
        if let (Some(index), Some(gap)) = (self.sector, gap) {
            self.rows[index].settled.push(gap);
        }
        self.settle += 1;
        if self.settle < SETTLE {
            return Action::Draw;
        }
        self.settle = 0;
        if self.count == 2 * self.cycles {
            for (index, row) in self.rows.iter_mut().enumerate() {
                row.repeats.sort_unstable_by(f64::total_cmp);
                row.gaps.sort_unstable_by(f64::total_cmp);
                row.settled.sort_unstable_by(f64::total_cmp);
                println!(
                    "{}",
                    json!({
                        "type":"nieves_summary","sector":LABELS[index],"first_visit_ms":row.first,
                        "repeat_count":row.repeats.len(),"repeat_p50_ms":percentile(&row.repeats,50),
                        "repeat_p95_ms":percentile(&row.repeats,95),"transition_frame_count":row.gaps.len(),
                        "transition_frame_p95_ms":percentile(&row.gaps,95),
                        "transition_frame_p99_ms":percentile(&row.gaps,99),
                        "transition_frame_max_ms":row.gaps.last(),"settled_frame_count":row.settled.len(),
                        "settled_frame_p95_ms":percentile(&row.settled,95),
                        "settled_frame_p99_ms":percentile(&row.settled,99),
                    })
                );
            }
            Action::Finish
        } else {
            Action::Jump(usize::from(self.count.is_multiple_of(2)))
        }
    }
}

fn percentile(sorted: &[f64], p: usize) -> Option<f64> {
    (sorted.len() * p)
        .div_ceil(100)
        .checked_sub(1)
        .map(|i| sorted[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn starts_at_tower_then_visits_refuge_and_waits_on_each_arrival() {
        let mut run = Run::new(1);
        let start = Instant::now();
        for step in 1..=20 {
            let action = run.frame(start + Duration::from_millis(step * 16), false, None);
            assert!(if step == 20 {
                matches!(action, Action::Jump(1))
            } else {
                matches!(action, Action::Draw)
            });
        }
        let item = Arrival {
            index: 1,
            requested: start + Duration::from_millis(320),
            ..Arrival::default()
        };
        assert!(matches!(
            run.frame(start + Duration::from_millis(336), true, None),
            Action::Draw
        ));
        assert!(matches!(
            run.frame(start + Duration::from_millis(352), false, Some(&item)),
            Action::Draw
        ));
        assert_eq!(run.rows[1].first, Some(32.0));
        assert_eq!(run.rows[1].gaps, [16.0; 2]);
        for step in 1..20 {
            assert!(matches!(
                run.frame(start + Duration::from_millis(352 + step * 16), false, None),
                Action::Draw
            ));
        }
        assert!(matches!(
            run.frame(start + Duration::from_millis(672), false, None),
            Action::Jump(0)
        ));
    }
}
