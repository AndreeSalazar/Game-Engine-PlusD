use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
};

use plusd_render::TerrainUploader;
use plusd_terrain::Terrace;

use crate::{paged_terrain::PageWindow, world_stream::PreparedSector};

type ResultMessage = (usize, Result<PreparedSector, &'static str>);

pub(crate) struct PortalStream {
    request: Option<SyncSender<usize>>,
    receiver: Receiver<ResultMessage>,
    ends: [[f32; 2]; 2],
    radius: f64,
    sectors: [Option<PreparedSector>; 2],
    finished: [bool; 2],
}

impl PortalStream {
    pub(crate) fn start(
        uploader: TerrainUploader,
        ends: [[f32; 2]; 2],
        radius: f32,
        seed: u32,
        terrace: Option<Terrace>,
    ) -> io::Result<Self> {
        let (request, inbox) = mpsc::sync_channel::<usize>(1);
        let (sender, receiver) = mpsc::sync_channel(2);
        thread::Builder::new()
            .name("plusd-portal-stream".into())
            .spawn(move || {
                if let Ok(source) = inbox.recv() {
                    for index in [1 - source, source] {
                        let sector = prepare(&uploader, arrival(ends[index]), index, seed, terrace);
                        if sender.send((index, sector)).is_err() {
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            request: Some(request),
            receiver,
            ends,
            radius: f64::from(radius),
            sectors: [None, None],
            finished: [false, false],
        })
    }

    pub(crate) fn update(
        &mut self,
        world: [f64; 2],
        eye_height: f32,
        ground_at: impl Fn(f64, f64) -> Option<f32>,
    ) {
        if self.request.is_some()
            && let Some(source) =
                sensor_portal(self.ends, self.radius, world, eye_height, ground_at)
            && let Some(channel) = self.request.take()
        {
            if channel.try_send(source).is_ok() {
                eprintln!(
                    "PlusD portal trigger: {} → {} at {:?}, radius {} m",
                    source + 1,
                    2 - source,
                    world,
                    self.radius
                );
            } else {
                self.finished.fill(true);
                eprintln!("PlusD portal preload: worker unavailable");
            }
        }
        if self.finished == [true, true] {
            return;
        }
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
                    self.request = None;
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

fn sensor_portal(
    ends: [[f32; 2]; 2],
    radius: f64,
    world: [f64; 2],
    eye_height: f32,
    ground_at: impl Fn(f64, f64) -> Option<f32>,
) -> Option<usize> {
    ends.iter()
        .enumerate()
        .filter_map(|(index, end)| {
            let [x, z] = end.map(f64::from);
            let distance = (world[0] - x).hypot(world[1] - z);
            (distance <= radius
                && ground_at(x, z)
                    .is_some_and(|floor| (-2.0..=8.0).contains(&(eye_height - floor))))
            .then_some((index, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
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
    let sector = PreparedSector::prepare(
        uploader,
        PageWindow::default(),
        None,
        world,
        seed,
        terrace,
        None,
    )?;
    eprintln!(
        "PlusD portal standby {}: {} pages, {} geometry bytes, {} ms build, {} ms buffer preparation",
        index + 1,
        sector.generated,
        sector.bytes,
        sector.build_ms,
        sector.buffer_ms,
    );
    Ok(sector)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensor_preloads_before_activation_and_ignores_overflight() {
        let ends = [[0.0, 0.0], [12.0, 0.0]];
        let ground = |_, _| Some(10.0);
        assert_eq!(
            sensor_portal(ends, 24.0, [-20.0, 0.0], 11.75, ground),
            Some(0)
        );
        assert_eq!(
            sensor_portal(ends, 24.0, [10.0, 0.0], 11.75, ground),
            Some(1)
        );
        assert_eq!(sensor_portal(ends, 24.0, [-25.0, 0.0], 11.75, ground), None);
        assert_eq!(sensor_portal(ends, 24.0, [0.0, 0.0], 19.0, ground), None);
    }
}
