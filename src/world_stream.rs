use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::Instant,
};

use plusd_render::{PreparedTerrain, TerrainUploader};
use plusd_terrain::{Chunk, PageCoord, Terrace};

use crate::{
    atlas_workers::PageWorkers,
    paged_terrain::{HALF_EXTENT, PageWindow},
};

pub(crate) struct PreparedSector {
    pub(crate) pages: PageWindow,
    pub(crate) terrain: PreparedTerrain,
    pub(crate) chunks: Vec<Chunk>,
    pub(crate) generated: usize,
    pub(crate) workers: usize,
    pub(crate) bytes: usize,
    pub(crate) build_ms: u128,
    pub(crate) buffer_ms: u128,
}

impl PreparedSector {
    pub(crate) fn prepare(
        uploader: &TerrainUploader,
        mut pages: PageWindow,
        previous: Option<PreparedTerrain>,
        world: [f64; 2],
        seed: u32,
        terrace: Option<Terrace>,
        workers: Option<&PageWorkers>,
    ) -> Result<Self, &'static str> {
        let start = Instant::now();
        let reference = previous.as_ref().map(|_| pages.clone());
        let (mesh, build) = pages
            .update_with_workers(seed, world, terrace, workers)?
            .ok_or("sector already matches the active window")?;
        let build_ms = start.elapsed().as_millis();
        let start = Instant::now();
        let copies = reference
            .as_ref()
            .map_or_else(Vec::new, |old| pages.vertex_copies(old));
        let (terrain, bytes) = match previous.filter(|_| !copies.is_empty()) {
            Some(previous) => {
                uploader.prepare_reusing_vertices(&previous, &mesh.vertices, &copies)?
            }
            None => (
                uploader.prepare(&mesh.vertices, &mesh.indices)?,
                std::mem::size_of_val(mesh.vertices.as_slice())
                    + std::mem::size_of_val(mesh.indices.as_slice()),
            ),
        };
        Ok(Self {
            pages,
            terrain,
            chunks: mesh.chunks,
            generated: build.generated,
            workers: build.workers,
            bytes,
            build_ms,
            buffer_ms: start.elapsed().as_millis(),
        })
    }
}

type Job = (PageWindow, [f64; 2], Option<PreparedTerrain>);

pub(crate) struct WorldStream {
    jobs: SyncSender<Job>,
    results: Receiver<Result<PreparedSector, &'static str>>,
    pending: bool,
    ready: Option<PreparedSector>,
}

impl WorldStream {
    pub(crate) fn start(
        uploader: TerrainUploader,
        seed: u32,
        terrace: Option<Terrace>,
        worker_count: usize,
    ) -> io::Result<Self> {
        let workers = PageWorkers::new(worker_count)?;
        let (jobs, inbox) = mpsc::sync_channel::<Job>(1);
        let (outbox, results) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("plusd-world-stream".into())
            .spawn(move || {
                while let Ok((pages, target, previous)) = inbox.recv() {
                    let result = PreparedSector::prepare(
                        &uploader,
                        pages,
                        previous,
                        target,
                        seed,
                        terrace,
                        Some(&workers),
                    );
                    if outbox.send(result).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            jobs,
            results,
            pending: false,
            ready: None,
        })
    }

    pub(crate) fn update(
        &mut self,
        pages: &PageWindow,
        current: [f64; 2],
        forecast: [f64; 2],
        snapshot: impl FnOnce() -> Option<PreparedTerrain>,
    ) -> Result<Option<PreparedSector>, &'static str> {
        if self.pending {
            match self.results.try_recv() {
                Ok(result) => {
                    self.pending = false;
                    self.ready = Some(result?);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    return Err("terrain streaming worker disconnected");
                }
            }
        }
        let current_page = PageWindow::address(current);
        let forecast_page = PageWindow::address(forecast);
        match ready_action(
            pages.center(),
            current_page,
            forecast_page,
            self.ready.as_ref().and_then(|sector| sector.pages.center()),
        ) {
            ReadyAction::Activate => return Ok(self.ready.take()),
            ReadyAction::Hold => return Ok(None),
            ReadyAction::Request => self.ready = None,
        }
        let next = if pages.center() == Some(current_page) {
            forecast
        } else {
            current
        };
        if !self.pending && pages.center() != Some(PageWindow::address(next)) {
            self.jobs
                .try_send((pages.clone(), next, snapshot()))
                .map_err(|_| "could not enqueue terrain streaming job")?;
            self.pending = true;
        }
        Ok(None)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ReadyAction {
    Activate,
    Hold,
    Request,
}

fn ready_action(
    active: Option<PageCoord>,
    current: PageCoord,
    forecast: PageCoord,
    ready: Option<PageCoord>,
) -> ReadyAction {
    if active != Some(current) && ready == Some(current) {
        ReadyAction::Activate
    } else if active == Some(current) && active != Some(forecast) && ready == Some(forecast) {
        ReadyAction::Hold
    } else {
        ReadyAction::Request
    }
}

pub(crate) fn advance(world: [f64; 2], velocity: [f32; 2], seconds: f32) -> [f64; 2] {
    let limit = HALF_EXTENT as f64;
    core::array::from_fn(|i| {
        (world[i] + f64::from(velocity[i]) * f64::from(seconds)).clamp(-limit, limit)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_activates_the_current_page_and_drops_a_reversed_forecast() {
        let a = PageCoord::new(0, 0);
        let b = PageCoord::new(-1, 0);
        let c = PageCoord::new(1, 0);
        assert_eq!(ready_action(Some(a), a, b, Some(b)), ReadyAction::Hold);
        assert_eq!(ready_action(Some(a), b, b, Some(b)), ReadyAction::Activate);
        assert_eq!(ready_action(Some(a), a, c, Some(b)), ReadyAction::Request);
        assert_eq!(ready_action(Some(a), b, c, Some(c)), ReadyAction::Request);
        assert_eq!(
            PageWindow::address(advance([0.1, 0.0], [-8.0, 0.0], 1.5)),
            b
        );
        assert_eq!(
            advance([HALF_EXTENT as f64, 0.0], [8.0, 0.0], 1.5)[0],
            HALF_EXTENT as f64
        );
    }
}
