//! Bounded CPU-side authored-layer prefetch. GPU uploads remain on the render owner.
use super::{Layer, inspection::Prepared, surfaces};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    mem::size_of_val,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::Instant,
};
const LIMIT_BYTES: usize = 64 * 1024 * 1024;
const LIMIT_READY: usize = 4;
const PREFETCH_METERS: f32 = 128.0;

type Response = (usize, Result<Prepared, String>, u128);

pub(super) struct Cache {
    jobs: SyncSender<(usize, Layer)>,
    results: Receiver<Response>,
    pending: Option<usize>,
    ready: BTreeMap<usize, Prepared>,
    failures: BTreeSet<usize>,
    bytes: usize,
}

fn bytes(mesh: &Prepared) -> usize {
    size_of_val(mesh.vertices.as_slice())
        + size_of_val(mesh.indices.as_slice())
        + mesh.uv.as_deref().map_or(0, size_of_val)
}
pub(super) fn distance(layer: &Layer, pos: [f32; 2]) -> f32 {
    let [x, z, xx, zz] = layer.bounds;
    (pos[0] - pos[0].clamp(x, xx)).hypot(pos[1] - pos[1].clamp(z, zz))
}
fn eligible(layer: &Layer) -> bool {
    matches!(layer.material, surfaces::AUTHORED | surfaces::EMISSIVE)
        && !super::voxels::is_volume(layer)
}
impl Cache {
    pub(super) fn start() -> io::Result<Self> {
        let (jobs, inbox) = mpsc::sync_channel::<(usize, Layer)>(1);
        let (outbox, results) = mpsc::channel::<Response>();
        thread::Builder::new()
            .name("plusd-authored-prefetch".into())
            .spawn(move || {
                while let Ok((id, layer)) = inbox.recv() {
                    let start = Instant::now();
                    let result = layer.prepare().map_err(|error| error.to_string());
                    if outbox
                        .send((id, result, start.elapsed().as_micros()))
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            jobs,
            results,
            pending: None,
            ready: BTreeMap::new(),
            failures: BTreeSet::new(),
            bytes: 0,
        })
    }
    pub(super) fn poll(&mut self, layers: &[Layer], pos: [f32; 2], forecast: [f32; 2]) {
        let stale: Vec<_> = self
            .ready
            .keys()
            .copied()
            .filter(|&id| {
                layers[id].resident
                    || distance(&layers[id], pos).min(distance(&layers[id], forecast))
                        > PREFETCH_METERS
            })
            .collect();
        for id in stale {
            self.take(id);
        }
        match self.results.try_recv() {
            Ok((id, result, micros)) => {
                self.pending = None;
                match result {
                    Ok(mesh) => {
                        let size = bytes(&mesh);
                        if layers[id].resident {
                            return;
                        }
                        if size > LIMIT_BYTES
                            || self.ready.len() == LIMIT_READY
                            || self.bytes.saturating_add(size) > LIMIT_BYTES
                        {
                            self.failures.insert(id);
                            eprintln!("PlusD prefetch budget skip {id}: {size}");
                        } else if distance(&layers[id], pos).min(distance(&layers[id], forecast))
                            <= PREFETCH_METERS
                        {
                            self.bytes += size;
                            self.ready.insert(id, mesh);
                            eprintln!("PlusD prefetch ready {id}: {size} bytes, {micros} us");
                        }
                    }
                    Err(error) => {
                        self.failures.insert(id);
                        eprintln!("PlusD prefetch failed {id}: {error}");
                    }
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.failures.extend(0..layers.len());
            }
        }
    }
    pub(super) fn take(&mut self, id: usize) -> Option<Prepared> {
        let mesh = self.ready.remove(&id)?;
        self.bytes -= bytes(&mesh);
        Some(mesh)
    }
    pub(super) fn schedule(&mut self, layers: &[Layer], pos: [f32; 2], forecast: [f32; 2]) {
        if self.pending.is_some() || self.ready.len() >= LIMIT_READY || self.bytes >= LIMIT_BYTES {
            return;
        }
        let candidate = layers
            .iter()
            .enumerate()
            .filter(|(id, l)| {
                eligible(l)
                    && !l.resident
                    && !self.ready.contains_key(id)
                    && !self.failures.contains(id)
            })
            .map(|(id, l)| (id, distance(l, pos).min(distance(l, forecast))))
            .filter(|&(_, d)| d <= PREFETCH_METERS)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        if let Some((id, _)) = candidate {
            if self.jobs.try_send((id, layers[id].clone())).is_ok() {
                self.pending = Some(id);
                eprintln!("PlusD prefetch request {id}");
            } else {
                self.failures.insert(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, time::Duration};
    fn layer(path: PathBuf, bounds: [f32; 4], material: u16) -> Layer {
        Layer {
            file: "test.ashmesh".into(),
            path,
            bounds,
            material,
            resident: false,
            irradiance_from_mesh: false,
            ambient: None,
            cine_ray_group: false,
        }
    }
    #[test]
    fn prefetches_real_file_on_worker_and_consumes_once() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/streaming-triangle.ashmesh");
        let layers = [layer(
            path.clone(),
            [80.0, 0.0, 90.0, 10.0],
            surfaces::AUTHORED,
        )];
        let mut cache = Cache::start().unwrap();
        cache.schedule(&layers, [0.0, 0.0], [20.0, 0.0]);
        let start = Instant::now();
        while cache.pending.is_some() && start.elapsed() < Duration::from_secs(2) {
            cache.poll(&layers, [0.0, 0.0], [20.0, 0.0]);
            thread::sleep(Duration::from_millis(1));
        }
        let mesh = cache.take(0).expect("worker did not prepare real ASH2");
        assert_eq!(mesh.indices, [0, 1, 2]);
        assert_eq!(cache.bytes, 0);
        assert!(cache.take(0).is_none());
        drop(cache);
    }
    #[test]
    fn distance_and_eligibility_are_conservative() {
        let l = layer(
            PathBuf::new(),
            [-128.0, -128.0, 0.0, 0.0],
            surfaces::AUTHORED,
        );
        assert_eq!(distance(&l, [-64.0, -64.0]), 0.0);
        assert_eq!(distance(&l, [3.0, 4.0]), 5.0);
        assert!(eligible(&l));
        let mut volume = l.clone();
        volume.file = "world.vxl".into();
        assert!(!eligible(&volume));
        let mut pbr = l;
        pbr.material = surfaces::PBR;
        assert!(!eligible(&pbr));
    }
}
