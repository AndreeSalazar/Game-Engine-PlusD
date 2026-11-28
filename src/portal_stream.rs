use std::{
    io,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Instant,
};

use plusd_render::{PreparedTerrain, TerrainUploader};
use plusd_terrain::{Chunk, Terrace};

use crate::paged_terrain::PageWindow;

pub(crate) struct PreparedSector {
    pub(crate) pages: PageWindow,
    pub(crate) terrain: PreparedTerrain,
    pub(crate) chunks: Vec<Chunk>,
}

type ResultMessage = (usize, Result<PreparedSector, &'static str>);

pub(crate) struct PortalStream {
    receiver: Receiver<ResultMessage>,
    sectors: [Option<PreparedSector>; 2],
    finished: [bool; 2],
}

impl PortalStream {
    pub(crate) fn start(
        uploader: TerrainUploader,
        ends: [[f32; 2]; 2],
        world: [f64; 2],
        seed: u32,
        terrace: Option<Terrace>,
    ) -> io::Result<Self> {
        let [a, b] = ends.map(|[x, z]| (world[0] - f64::from(x)).hypot(world[1] - f64::from(z)));
        let first = usize::from(a <= b);
        let (sender, receiver) = mpsc::sync_channel(2);
        thread::Builder::new()
            .name("plusd-portal-stream".into())
            .spawn(move || {
                for index in [first, 1 - first] {
                    let sector = prepare(&uploader, arrival(ends[index]), index, seed, terrace);
                    if sender.send((index, sector)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            receiver,
            sectors: [None, None],
            finished: [false, false],
        })
    }

    pub(crate) fn poll(&mut self) {
        loop {
            match self.receiver.try_recv() {
                Ok((index, sector)) => {
                    self.finished[index] = true;
                    match sector {
                        Ok(sector) => self.sectors[index] = Some(sector),
                        Err(error) => eprintln!("PlusD portal preload {}: {error}", index + 1),
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.finished.fill(true);
                    return;
                }
            }
        }
    }

    /// None means the targeted sector is still being prepared.
    pub(crate) fn target(&self, index: usize) -> Option<Option<&PreparedSector>> {
        self.finished[index].then(|| self.sectors[index].as_ref())
    }
}

pub(crate) fn arrival([x, z]: [f32; 2]) -> [f64; 2] {
    [f64::from(x), f64::from(z) + 4.0]
}

fn prepare(
    uploader: &TerrainUploader,
    world: [f64; 2],
    index: usize,
    seed: u32,
    terrace: Option<Terrace>,
) -> Result<PreparedSector, &'static str> {
    let mut pages = PageWindow::default();
    let start = Instant::now();
    let (mesh, generated) = pages
        .update(seed, world, terrace)?
        .ok_or("portal sector has no terrain")?;
    let build_ms = start.elapsed().as_millis();
    let start = Instant::now();
    let terrain = uploader.prepare(&mesh.vertices, &mesh.indices)?;
    let bytes = std::mem::size_of_val(mesh.vertices.as_slice())
        + std::mem::size_of_val(mesh.indices.as_slice());
    eprintln!(
        "PlusD portal standby {}: {generated} pages, {bytes} geometry bytes, {build_ms} ms build, {} ms buffer preparation",
        index + 1,
        start.elapsed().as_millis()
    );
    Ok(PreparedSector {
        pages,
        terrain,
        chunks: mesh.chunks,
    })
}
