//! Dedicated CPU workers for missing terrain pages; no renderer or shared mesh.
use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};

use plusd_terrain::{PageCoord, Terrace, TerrainPage};

pub(crate) const MAX_WORKERS: usize = 32;
const MIN_PARALLEL_PAGES: usize = 16;
const DEFAULT_MAX_WORKERS: usize = 5;

fn default_count(logical_cpus: usize) -> usize {
    logical_cpus.saturating_sub(1).clamp(1, DEFAULT_MAX_WORKERS)
}

pub(crate) fn configured_count() -> Result<usize, &'static str> {
    match std::env::var("PLUSD_ATLAS_WORKERS") {
        Ok(value) => value
            .parse()
            .ok()
            .filter(|count| (1..=MAX_WORKERS).contains(count))
            .ok_or("PLUSD_ATLAS_WORKERS must be an integer from 1 to 32"),
        Err(std::env::VarError::NotPresent) => Ok(default_count(
            thread::available_parallelism().map_or(1, |count| count.get()),
        )),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err("PLUSD_ATLAS_WORKERS must be an integer from 1 to 32")
        }
    }
}

pub(crate) struct PageWorkers {
    workers: Vec<Worker>,
}

struct Worker {
    requests: SyncSender<Batch>,
    results: Receiver<Result<Vec<TerrainPage>, &'static str>>,
}

struct Batch {
    coords: Vec<PageCoord>,
    seed: u32,
    terrace: Option<Terrace>,
}

impl PageWorkers {
    pub(crate) fn new(count: usize) -> io::Result<Self> {
        let mut workers = Vec::new();
        if count > 1 {
            for id in 0..count {
                let (requests, inbox) = mpsc::sync_channel::<Batch>(1);
                let (outbox, results) = mpsc::sync_channel(1);
                thread::Builder::new()
                    .name(format!("plusd-atlas-{id}"))
                    .spawn(move || {
                        while let Ok(batch) = inbox.recv() {
                            let result = generate(&batch.coords, batch.seed, batch.terrace);
                            if outbox.send(result).is_err() {
                                break;
                            }
                        }
                    })?;
                workers.push(Worker { requests, results });
            }
        }
        Ok(Self { workers })
    }
}

/// Collect in coordinate order, not completion order. Take all assigned replies
/// even on failure so a later batch cannot receive stale results.
pub(crate) fn build(
    workers: Option<&PageWorkers>,
    coords: &[PageCoord],
    seed: u32,
    terrace: Option<Terrace>,
) -> Result<(Vec<TerrainPage>, usize), &'static str> {
    if coords.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let pool = workers.map_or(&[][..], |pool| &pool.workers[..]);
    if pool.is_empty() || coords.len() < MIN_PARALLEL_PAGES {
        return generate(coords, seed, terrace).map(|pages| (pages, 1));
    }
    let count = pool.len().min(coords.len());
    let base = coords.len() / count;
    let larger = coords.len() % count;
    let mut offset = 0;
    let mut assigned = 0;
    for (index, worker) in pool[..count].iter().enumerate() {
        let size = base + usize::from(index < larger);
        if worker
            .requests
            .send(Batch {
                coords: coords[offset..offset + size].to_vec(),
                seed,
                terrace,
            })
            .is_err()
        {
            break;
        }
        assigned += 1;
        offset += size;
    }
    let mut pages = Vec::with_capacity(coords.len());
    let mut failure = (assigned != count).then_some("Atlas page worker disconnected");
    for worker in &pool[..assigned] {
        match worker.results.recv() {
            Ok(Ok(batch)) => pages.extend(batch),
            Ok(Err(error)) => {
                failure.get_or_insert(error);
            }
            Err(_) => {
                failure.get_or_insert("Atlas page worker disconnected");
            }
        }
    }
    failure.map_or(Ok((pages, count)), Err)
}

fn generate(
    coords: &[PageCoord],
    seed: u32,
    terrace: Option<Terrace>,
) -> Result<Vec<TerrainPage>, &'static str> {
    coords
        .iter()
        .map(|&coord| match terrace {
            Some(site) => site.atlas_page(coord),
            None => plusd_terrain::generate_page(seed, coord),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_five_on_ryzen_and_scales_down_on_small_cpus() {
        assert_eq!(default_count(12), 5);
        assert_eq!(default_count(32), 5);
        assert_eq!(default_count(4), 3);
        assert_eq!(default_count(2), 1);
        assert_eq!(default_count(1), 1);
    }
}
