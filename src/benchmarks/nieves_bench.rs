//! Opt-in two-sector Nieves asset-loading benchmark. It does not alter portal gameplay.
use std::{error::Error, time::Instant};

use plusd_render::Renderer;
use plusd_window::Window;
use serde_json::json;

use crate::{
    Project,
    atlas_bench::{Action, Jump, percentile},
    local_lighting::LocalLighting,
    model_asset::{PlacedProp, load_decorations},
    paged_terrain::PageWindow,
    project::Decoration,
    world_stream::PreparedSector,
};

const SETTLE_FRAMES: u8 = 20;
const LABELS: [&str; 2] = ["refugio", "torre"];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Assets {
    Resident,
    #[default]
    Streamed,
}

impl Assets {
    fn label(self) -> &'static str {
        match self {
            Self::Resident => "resident",
            Self::Streamed => "streamed",
        }
    }
}

#[derive(Default)]
struct Visits {
    first: Option<f64>,
    repeats: Vec<f64>,
    transition_gaps: Vec<f64>,
    settled_gaps: Vec<f64>,
}

#[derive(Default)]
struct UploadStats {
    models: usize,
    read_decode_ms: f64,
    model_submit_ms: f64,
}

struct Activation {
    models: UploadStats,
    terrain_buffer_ms: u128,
    terrain_host_bytes: usize,
    activation_cpu_ms: f64,
}

pub(crate) struct NievesBench {
    assets: Assets,
    cycles: u16,
    targets: [[f64; 2]; 2],
    sectors: [Vec<Decoration>; 2],
    lighting: [LocalLighting; 2],
    placed: [Vec<PlacedProp>; 2],
    visits: [Visits; 2],
    activation: Option<Activation>,
    last_present: Option<Instant>,
    last_arrival: Option<usize>,
    completed: u16,
    settled: u8,
}

impl NievesBench {
    pub(crate) fn new(
        project: &mut Project,
        cycles: u16,
        assets: Assets,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Result<Self, Box<dyn Error>> {
        let portal = project
            .atlas_portal
            .as_ref()
            .filter(|_| project.atlas_origin_m == Some([0, 0]) && project.snow_textures.is_some())
            .ok_or("--nieves-bench requires the Nieves atlas portal and snow assets")?;
        let [a, b] = portal.ends;
        let shift = [b[0] - a[0], b[1] - a[1]];
        if shift[0].hypot(shift[1]) < 960.0 {
            return Err("--nieves-bench requires two endpoints at least 960 m apart".into());
        }
        // Start midway, so neither destination is a visit yet. Aim both cameras north.
        project.spawn = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0 + 22.0];
        let targets = [a, b].map(|[x, z]| [f64::from(x), f64::from(z) + 22.0]);
        let mut sectors: [Vec<Decoration>; 2] = Default::default();
        for mut item in std::mem::take(&mut project.decorations) {
            let Some(name) = item.model.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            // Only versioned fixtures in the portal's asset directory, not local imports.
            if item.model.parent() != portal.model.parent() {
                continue;
            }
            let index = match name {
                "Rele.glb" | "AbetoViento.glb" | "AbetoJoven.glb" | "Afloramiento.glb" => 1,
                "Refugio.glb" | "AbetoDetalle.glb" | "Abeto.glb" | "Baliza.glb"
                | "Ventisquero.glb" => 0,
                _ => continue,
            };
            if index == 1 {
                item.position[0] += shift[0];
                item.position[1] += shift[1];
            }
            sectors[index].push(item);
        }
        for (index, tree) in ["Abeto.glb", "AbetoViento.glb"].into_iter().enumerate() {
            let sector = &mut sectors[index];
            let exemplar = sector
                .iter()
                .find(|item| item.model.ends_with(tree))
                .ok_or("Nieves fixture is missing its benchmark tree")?
                .model
                .clone();
            // Additional non-instanced props exercise the current per-model upload path.
            let [x, z] = portal.ends[index];
            for row in 0..4 {
                for col in 0..8 {
                    sector.push(Decoration {
                        model: exemplar.clone(),
                        position: [
                            x - 42.0 + 12.0 * col as f32 + 2.0 * (row % 2) as f32,
                            z - 37.0 - 13.0 * row as f32 + 2.0 * (col % 3) as f32,
                        ],
                        clearance: None,
                        lamps: Vec::new(),
                        contacts: Vec::new(),
                        light_blockers: Vec::new(),
                    });
                }
            }
        }
        let lighting = [
            LocalLighting::from_decorations(&sectors[0], &ground)?,
            LocalLighting::from_decorations(&sectors[1], &ground)?,
        ];
        Ok(Self {
            assets,
            cycles,
            targets,
            sectors,
            lighting,
            placed: Default::default(),
            visits: Default::default(),
            activation: None,
            last_present: None,
            last_arrival: None,
            completed: 0,
            settled: 0,
        })
    }

    fn load(
        &mut self,
        index: usize,
        renderer: &mut Renderer<Window>,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Result<UploadStats, Box<dyn Error>> {
        if !self.placed[index].is_empty() {
            return Ok(UploadStats::default());
        }
        let start = Instant::now();
        let decoded = load_decorations(&self.sectors[index], ground)?;
        let read_decode_ms = millis(start.elapsed());
        let models = decoded.len();
        let start = Instant::now();
        for model in decoded {
            self.placed[index].push(model.submit_placed(renderer)?);
        }
        Ok(UploadStats {
            models,
            read_decode_ms,
            model_submit_ms: millis(start.elapsed()),
        })
    }

    pub(crate) fn preload(
        &mut self,
        renderer: &mut Renderer<Window>,
        pages: &PageWindow,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Result<(), Box<dyn Error>> {
        if self.assets == Assets::Resident {
            for (index, sector) in LABELS.into_iter().enumerate() {
                let stats = self.load(index, renderer, &ground)?;
                self.rebase(renderer, pages)?;
                println!(
                    "{}",
                    json!({
                        "type": "nieves_preload", "sector": sector, "models_loaded": stats.models,
                        "read_decode_ms": stats.read_decode_ms, "model_submit_cpu_ms": stats.model_submit_ms,
                    })
                );
            }
        }
        Ok(())
    }

    fn rebase(
        &self,
        renderer: &mut Renderer<Window>,
        pages: &PageWindow,
    ) -> Result<(), Box<dyn Error>> {
        let origin = pages.origin().map(|v| v as f32);
        let center = pages.center_meters().map(|v| v as f32);
        for prop in self.placed.iter().flatten() {
            prop.rebase(renderer, origin, center)?;
        }
        Ok(())
    }

    pub(crate) fn activate(
        &mut self,
        renderer: &mut Renderer<Window>,
        next: &PreparedSector,
        ground: impl Fn(f32, f32) -> Option<f32>,
        start: Instant,
    ) -> Result<(), Box<dyn Error>> {
        let index = self.next_index();
        let models = self.load(index, renderer, ground)?;
        self.rebase(renderer, &next.pages)?;
        self.lighting[index].upload_at_origin(renderer, next.pages.origin().map(|v| v as f32))?;
        self.activation = Some(Activation {
            models,
            terrain_buffer_ms: next.buffer_ms,
            terrain_host_bytes: next.bytes,
            activation_cpu_ms: millis(start.elapsed()),
        });
        Ok(())
    }

    pub(crate) fn config(
        &self,
        label: &str,
        seed: u32,
        size: [u32; 2],
        adapter: &str,
        terrain: (usize, bool, f32),
    ) {
        let (worker_limit, gpu_terrain, lod) = terrain;
        println!(
            "{}",
            json!({
                "type": "nieves_config", "mode": self.assets.label(), "level": label,
                "seed": seed, "resolution": size, "adapter": adapter,
                "cycles": self.cycles, "worker_limit": worker_limit, "targets_m": self.targets,
                "terrain_lod_pixels": lod, "terrain_selector": if gpu_terrain { "gpu" } else { "cpu" },
                "models_per_sector": self.sectors.each_ref().map(Vec::len),
                "settle_frames_per_jump": SETTLE_FRAMES,
            })
        );
    }

    fn next_index(&self) -> usize {
        usize::from(self.completed.is_multiple_of(2))
    }

    pub(crate) fn jump(&self, from: [f64; 2], now: Instant) -> Jump {
        let mut jump = Jump::to(from, self.targets[self.next_index()], now);
        jump.seed_frame(now);
        jump
    }

    pub(crate) fn arrived(&mut self, jump: &Jump, at: Instant) -> Result<(), &'static str> {
        let build = jump
            .activated
            .as_ref()
            .ok_or("missing Nieves terrain timings")?;
        let phases = self
            .activation
            .take()
            .ok_or("missing Nieves model timings")?;
        let index = self.next_index();
        let run = &mut self.visits[index];
        let elapsed = millis(at - jump.requested);
        let first = run.first.is_none();
        if first {
            run.first = Some(elapsed);
        } else {
            run.repeats.push(elapsed);
        }
        let mut gaps = jump.frame_gaps().to_vec();
        run.transition_gaps.extend(&gaps);
        gaps.sort_unstable_by(f64::total_cmp);
        println!(
            "{}",
            json!({
                "type": "nieves_jump", "sector": LABELS[index], "visit": if first { "first" } else { "repeat" },
                "from_m": jump.from, "target_m": jump.target(), "request_to_present_ms": elapsed,
                "frame_gap_count": gaps.len(), "frame_gap_max_ms": gaps.last(),
                "mesh_build_ms": build.mesh_build_ms, "pages_generated": build.generated,
                "workers_used": build.workers, "terrain_buffer_prepare_cpu_ms": phases.terrain_buffer_ms,
                "terrain_host_bytes": phases.terrain_host_bytes, "activation_cpu_ms": phases.activation_cpu_ms,
                "models_loaded": phases.models.models, "read_decode_ms": phases.models.read_decode_ms,
                "model_submit_cpu_ms": phases.models.model_submit_ms,
            })
        );
        self.last_arrival = Some(index);
        self.completed += 1;
        self.settled = 0;
        Ok(())
    }

    pub(crate) fn frame(&mut self, pending: bool, arrived: bool, at: Instant) -> Action {
        let previous = self.last_present.replace(at);
        if pending || arrived {
            return Action::Wait;
        }
        if let (Some(index), Some(previous)) = (self.last_arrival, previous) {
            self.visits[index].settled_gaps.push(millis(at - previous));
        }
        self.settled += 1;
        if self.settled < SETTLE_FRAMES {
            return Action::Wait;
        }
        self.settled = 0;
        if self.completed == 2 * self.cycles {
            Action::Finish
        } else {
            Action::Jump
        }
    }

    pub(crate) fn summarize(&mut self) {
        for (sector, run) in LABELS.into_iter().zip(&mut self.visits) {
            run.repeats.sort_unstable_by(f64::total_cmp);
            run.transition_gaps.sort_unstable_by(f64::total_cmp);
            run.settled_gaps.sort_unstable_by(f64::total_cmp);
            println!(
                "{}",
                json!({
                    "type": "nieves_summary", "sector": sector, "first_visit_ms": run.first,
                    "repeat_count": run.repeats.len(),
                    "repeat_p50_ms": percentile(&run.repeats, 50), "repeat_p95_ms": percentile(&run.repeats, 95),
                    "transition_frame_count": run.transition_gaps.len(),
                    "transition_frame_p95_ms": percentile(&run.transition_gaps, 95),
                    "transition_frame_p99_ms": percentile(&run.transition_gaps, 99),
                    "transition_frame_max_ms": run.transition_gaps.last(),
                    "settled_frame_count": run.settled_gaps.len(),
                    "settled_frame_p95_ms": percentile(&run.settled_gaps, 95),
                    "settled_frame_p99_ms": percentile(&run.settled_gaps, 99),
                })
            );
        }
    }
}

fn millis(duration: std::time::Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, time::Duration};

    fn fixture(cycles: u16) -> (Project, NievesBench) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let mut project = Project::load(&path).unwrap();
        let seed = project.seed;
        let terrace =
            crate::ground_layout::prepare(seed, project.grading.as_ref().unwrap()).unwrap();
        let bench = NievesBench::new(&mut project, cycles, Assets::Streamed, |x, z| {
            terrace.atlas_ground_at(x.into(), z.into())
        })
        .unwrap();
        (project, bench)
    }

    #[test]
    fn two_sectors_have_distinct_files_and_load_at_their_world_heights() {
        let (project, bench) = fixture(1);
        let seed = project.seed;
        let terrace =
            crate::ground_layout::prepare(seed, project.grading.as_ref().unwrap()).unwrap();
        assert!(project.decorations.is_empty());
        for (index, sector) in bench.sectors.iter().enumerate() {
            assert!(sector.len() >= 40);
            assert!(sector.iter().all(|item| {
                (f64::from(item.position[0]) - bench.targets[index][0]).abs() < 80.0
                    && bench.sectors[1 - index]
                        .iter()
                        .all(|other| other.model != item.model)
            }));
            let decoded =
                load_decorations(sector, |x, z| terrace.atlas_ground_at(x.into(), z.into()))
                    .unwrap();
            assert_eq!(decoded.len(), sector.len());
        }
        assert!(project.atlas_portal.is_some());
    }

    #[test]
    fn itinerary_records_first_visits_and_waits_after_final_arrival() {
        let (project, mut bench) = fixture(2);
        let mut from = project.spawn.map(f64::from);
        let mut now = Instant::now();
        assert!(
            bench
                .targets
                .iter()
                .all(|pos| PageWindow::address(*pos) != PageWindow::address(from))
        );
        for jump_index in 0..4 {
            for _ in 1..SETTLE_FRAMES {
                now += Duration::from_millis(16);
                assert_eq!(bench.frame(false, false, now), Action::Wait);
            }
            now += Duration::from_millis(16);
            assert_eq!(bench.frame(false, false, now), Action::Jump);
            let dest = 1 - jump_index % 2;
            let mut jump = bench.jump(from, now);
            assert_eq!(jump.target(), bench.targets[dest]);
            now += Duration::from_millis(180);
            assert_eq!(bench.frame(true, false, now), Action::Wait);
            jump.submitted_frame(now);
            assert_eq!(jump.frame_gaps(), [180.0]);
            jump.activated = Some(crate::atlas_bench::JumpBuild {
                workers: 5,
                generated: 169,
                mesh_build_ms: 34,
            });
            bench.activation = Some(Activation {
                models: UploadStats::default(),
                terrain_buffer_ms: 2,
                terrain_host_bytes: 1,
                activation_cpu_ms: 1.0,
            });
            bench.arrived(&jump, now).unwrap();
            assert_eq!(bench.frame(false, true, now), Action::Wait);
            from = jump.target();
        }
        for _ in 1..SETTLE_FRAMES {
            now += Duration::from_millis(16);
            assert_eq!(bench.frame(false, false, now), Action::Wait);
        }
        now += Duration::from_millis(16);
        assert_eq!(bench.frame(false, false, now), Action::Finish);
        for run in bench.visits {
            assert_eq!(run.first, Some(180.0));
            assert_eq!(run.repeats, [180.0]);
            assert_eq!(run.settled_gaps, [16.0; 40]);
        }
    }
}
