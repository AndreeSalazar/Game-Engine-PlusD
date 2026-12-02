//! GPU pass timings from timestamp queries.
//!
//! The adapter must support `TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_ENCODERS`.
//! When either is missing every method is a no-op and the renderer reports no
//! timings, so the raster path never depends on this module.
//!
//! One sample is taken every `SAMPLE_INTERVAL` frames. The query results of a
//! sample are mapped and read on the next sample, which keeps the readback off
//! the frame that measured it and avoids a blocking wait.

use alloc::{sync::Arc, vec::Vec};
use core::{
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

pub(crate) const PASS_COUNT: usize = 7;
const QUERY_COUNT: u32 = (PASS_COUNT * 2) as u32;
const QUERY_BYTES: u64 = QUERY_COUNT as u64 * QUERY_RESULT_BYTES;
const QUERY_RESULT_BYTES: u64 = 8;
const SAMPLE_INTERVAL: u32 = 60;
const HISTORY: usize = 240;

/// Passes measured with one begin/end timestamp pair.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    Shadow,
    Reflection,
    Opaque,
    Water,
    Post,
    Reticle,
    Hud,
}

impl Pass {
    pub(crate) const ALL: [Self; PASS_COUNT] = [
        Self::Shadow,
        Self::Reflection,
        Self::Opaque,
        Self::Water,
        Self::Post,
        Self::Reticle,
        Self::Hud,
    ];

    const fn index(self) -> usize {
        self as usize
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Shadow => "shadow",
            Self::Reflection => "reflection",
            Self::Opaque => "opaque",
            Self::Water => "water",
            Self::Post => "post",
            Self::Reticle => "reticle",
            Self::Hud => "hud",
        }
    }
}

/// Aggregated time of one pass, in milliseconds.
#[derive(Clone, Copy)]
pub struct PassTime {
    pub name: &'static str,
    pub last_ms: f32,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub samples: u32,
}

/// Last sampled frame. Missing passes were not recorded in that frame.
#[derive(Clone, Copy)]
pub struct TimingReport {
    pub passes: [Option<PassTime>; PASS_COUNT],
    pub total_ms: f32,
}

impl fmt::Display for TimingReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "GPU timings {:.3} ms", self.total_ms)?;
        for pass in self.passes.iter().flatten() {
            write!(
                formatter,
                " | {} {:.3} (p95 {:.3})",
                pass.name, pass.last_ms, pass.p95_ms
            )?;
        }
        Ok(())
    }
}

pub(crate) struct Timing {
    query_set: Option<wgpu::QuerySet>,
    resolve: Option<wgpu::Buffer>,
    readback: Option<wgpu::Buffer>,
    period: f32,
    frame: u32,
    sampling: bool,
    pending: bool,
    mapped: Arc<AtomicBool>,
    history: [Vec<f32>; PASS_COUNT],
    last: [f32; PASS_COUNT],
    report: bool,
}

impl Timing {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let features = device.features();
        let supported = features.contains(
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
        );
        let period = queue.get_timestamp_period();
        let usable = supported && period.is_finite() && period > 0.0;
        let (query_set, resolve, readback) = if usable {
            let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("PlusD pass timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: QUERY_COUNT,
            });
            let resolve = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("PlusD timestamp resolve"),
                size: QUERY_BYTES,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("PlusD timestamp readback"),
                size: QUERY_BYTES,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            (Some(query_set), Some(resolve), Some(readback))
        } else {
            (None, None, None)
        };
        Self {
            query_set,
            resolve,
            readback,
            period,
            frame: 0,
            sampling: false,
            pending: false,
            mapped: Arc::new(AtomicBool::new(false)),
            history: core::array::from_fn(|_| Vec::with_capacity(HISTORY)),
            last: [0.0; PASS_COUNT],
            report: false,
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.query_set.is_some()
    }

    /// Collects the previous sample and decides whether this frame is sampled.
    pub(crate) fn begin_frame(&mut self, device: &wgpu::Device) {
        if !self.enabled() {
            return;
        }
        self.frame = self.frame.wrapping_add(1);
        self.collect(device);
        self.sampling = !self.pending && self.frame.is_multiple_of(SAMPLE_INTERVAL);
    }

    pub(crate) fn begin(&mut self, encoder: &mut wgpu::CommandEncoder, pass: Pass) {
        let Some(query_set) = &self.query_set else {
            return;
        };
        if !self.sampling {
            return;
        }
        encoder.write_timestamp(query_set, (pass.index() * 2) as u32);
    }

    pub(crate) fn end(&mut self, encoder: &mut wgpu::CommandEncoder, pass: Pass) {
        let Some(query_set) = &self.query_set else {
            return;
        };
        if !self.sampling {
            return;
        }
        encoder.write_timestamp(query_set, (pass.index() * 2 + 1) as u32);
    }

    /// Resolves the recorded timestamps into the readback buffer.
    pub(crate) fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.sampling {
            return;
        }
        let (Some(query_set), Some(resolve), Some(readback)) =
            (&self.query_set, &self.resolve, &self.readback)
        else {
            return;
        };
        encoder.resolve_query_set(query_set, 0..QUERY_COUNT, resolve, 0);
        encoder.copy_buffer_to_buffer(resolve, 0, readback, 0, QUERY_BYTES);
    }

    /// Starts mapping this frame's sample. The next sample reads it.
    pub(crate) fn submitted(&mut self) {
        if !self.sampling {
            return;
        }
        let Some(readback) = &self.readback else {
            return;
        };
        self.mapped.store(false, Ordering::Release);
        let mapped = Arc::clone(&self.mapped);
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = result;
                mapped.store(true, Ordering::Release);
            });
        self.pending = true;
    }

    fn collect(&mut self, device: &wgpu::Device) {
        if !self.pending {
            return;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        if !self.mapped.load(Ordering::Acquire) {
            return;
        }
        let Some(readback) = &self.readback else {
            return;
        };
        let mut values = [0u64; QUERY_COUNT as usize];
        if let Ok(view) = readback.slice(..).get_mapped_range() {
            let (chunks, _) = view.as_chunks::<{ QUERY_RESULT_BYTES as usize }>();
            for (value, bytes) in values.iter_mut().zip(chunks) {
                *value = u64::from_le_bytes(*bytes);
            }
        }
        readback.unmap();
        self.pending = false;
        let mut recorded = false;
        for pass in Pass::ALL {
            let index = pass.index();
            let (begin, end) = (values[index * 2], values[index * 2 + 1]);
            if end <= begin {
                continue;
            }
            let ms = (end - begin) as f32 * self.period / 1_000_000.0;
            self.last[index] = ms;
            let history = &mut self.history[index];
            if history.len() == HISTORY {
                history.remove(0);
            }
            history.push(ms);
            recorded = true;
        }
        self.report = recorded;
    }

    /// Returns one report per completed sample and then clears it.
    pub(crate) fn take_report(&mut self) -> Option<TimingReport> {
        if !self.report {
            return None;
        }
        self.report = false;
        let mut passes = [None; PASS_COUNT];
        let mut total = 0.0;
        for pass in Pass::ALL {
            let index = pass.index();
            let history = &self.history[index];
            if history.is_empty() {
                continue;
            }
            let mut sorted = history.clone();
            sorted.sort_unstable_by(f32::total_cmp);
            passes[index] = Some(PassTime {
                name: pass.label(),
                last_ms: self.last[index],
                p50_ms: nearest_rank(&sorted, 0.50),
                p95_ms: nearest_rank(&sorted, 0.95),
                samples: history.len() as u32,
            });
            total += self.last[index];
        }
        Some(TimingReport {
            passes,
            total_ms: total,
        })
    }
}

/// Nearest-rank percentile over an ascending slice.
fn nearest_rank(sorted: &[f32], fraction: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = libm::ceilf(fraction * sorted.len() as f32) as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

#[cfg(test)]
mod tests {
    use super::nearest_rank;

    #[test]
    fn nearest_rank_reads_ascending_samples() {
        let samples = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(nearest_rank(&samples, 0.0), 1.0);
        assert_eq!(nearest_rank(&samples, 0.50), 2.0);
        assert_eq!(nearest_rank(&samples, 0.95), 4.0);
        assert_eq!(nearest_rank(&samples, 1.0), 4.0);
        assert_eq!(nearest_rank(&[], 0.5), 0.0);
    }

    #[test]
    fn nearest_rank_keeps_the_tail_of_a_long_history() {
        let samples: [f32; 20] = core::array::from_fn(|index| index as f32);
        assert_eq!(nearest_rank(&samples, 0.95), 18.0);
        assert_eq!(nearest_rank(&samples, 0.50), 9.0);
    }
}
