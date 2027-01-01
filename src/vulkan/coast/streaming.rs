//! plusd-loading owns priority and CPU staging reservations; Vulkan retains upload ownership.
use super::{Layer, inspection::Prepared, surfaces};
use plusd_loading::{
    Budget, Completion, Corridor, Rank, Ticket,
    visual_priority::{ViewHint, VisualRank, predict_forward, speculative_rank},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    mem::size_of_val,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
    time::Instant,
};
const LVC_SLOT: usize = usize::MAX;
const LIMIT_BYTES: usize = 64 * 1024 * 1024;
const LIMIT_READY: usize = 4;
const PREFETCH_METERS: f32 = 128.;
struct Job {
    ticket: Ticket,
    layer: Layer,
    file_bytes: u64,
    cancel: Arc<AtomicBool>,
}
enum ResultKind {
    Ready(Prepared),
    Cancelled,
    Failed(String),
}
type Response = (Ticket, ResultKind, u128);
pub(super) struct Cache {
    jobs: SyncSender<Job>,
    results: Receiver<Response>,
    pending: BTreeMap<usize, (Ticket, Arc<AtomicBool>)>,
    ready: BTreeMap<usize, Prepared>,
    failures: BTreeSet<usize>,
    deferred_speculation: BTreeSet<usize>,
    budget: Budget,
    connected: bool,
    cold_pipeline: bool,
    vectorial_enabled: bool,
    vectorial_grace: bool,
    view_hint: Option<ViewHint>,
    previous_forward: Option<([f32; 2], Instant)>,
    vectorial_ranked: u64,
    vectorial_deferred: u64,
    gpu_enabled: bool,
    gpu_burst: bool,
    gpu_cap: usize,
    last_gpu_denied: Option<usize>,
    gpu_stage: plusd_loading::gpu::GpuStage,
    gpu_cadence: Option<plusd_loading::gpu::OptionalCadence>,
    cadence_previous: Option<(u32, Instant)>,
    cadence_counts: [u64; 2],
}
fn bytes(mesh: &Prepared) -> usize {
    size_of_val(mesh.vertices.as_slice())
        + size_of_val(mesh.indices.as_slice())
        + mesh.uv.as_deref().map_or(0, size_of_val)
}
#[cfg(test)]
pub(super) fn distance(layer: &Layer, pos: [f32; 2]) -> f32 {
    plusd_loading::distance(layer.bounds, pos).unwrap_or(f32::INFINITY)
}
fn eligible(layer: &Layer) -> bool {
    matches!(layer.material, surfaces::AUTHORED | surfaces::EMISSIVE)
        && !super::voxels::is_volume(layer)
}
fn rank(id: usize, layer: &Layer, route: Corridor) -> Option<Rank> {
    plusd_loading::rank(
        id,
        layer.bounds,
        route,
        layer.ambient.as_ref().map_or(64., |c| c.radius),
        PREFETCH_METERS.max(layer.ambient.as_ref().map_or(64., |c| c.radius)),
    )
}
fn run(job: Job) -> Response {
    let start = Instant::now();
    let cancelled = || job.cancel.load(Ordering::Acquire);
    let result = if cancelled() {
        ResultKind::Cancelled
    } else if std::fs::metadata(&job.layer.path).map(|m| m.len()).ok() != Some(job.file_bytes) {
        ResultKind::Failed("source size changed before decode".into())
    } else {
        match job.layer.prepare() {
            Ok(mesh) if !cancelled() => ResultKind::Ready(mesh),
            Ok(_) => ResultKind::Cancelled,
            Err(e) => ResultKind::Failed(e.to_string()),
        }
    };
    (job.ticket, result, start.elapsed().as_micros())
}
fn master_worker_limit(initial: u32, requested: Option<usize>) -> usize {
    // Two is the measured Loader default. More requires explicit opt-in and
    // still cannot exceed the CPU profile or the four-slot physical pool.
    (initial as usize).min(requested.unwrap_or(2).clamp(1, 4))
}
impl Cache {
    pub(super) fn start() -> io::Result<Self> {
        let configured = std::env::var("PLUSD_LOADING_WORKERS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok());
        if std::env::var("PLUSD_LOADING_MASTER").as_deref() != Ok("1") {
            return Self::with_workers(configured.unwrap_or(2).clamp(1, 4));
        }
        use game_plusd::profile::{Cpu, Request, Topology, cpu_plan};
        let logical = thread::available_parallelism()
            .ok()
            .and_then(|n| u32::try_from(n.get()).ok());
        // Physical core count is explicit, not guessed from SMT. Unknown topology
        // remains conservative. This is an opt-in CPU-only pilot, with existing
        // static memory reservations; historical P02.4 samples are not live data.
        let topology = match std::env::var("PLUSD_LOADING_MASTER_PHYSICAL") {
            Ok(v) => Topology::Homogeneous {
                physical: v
                    .parse::<u32>()
                    .ok()
                    .filter(|v| *v > 0)
                    .ok_or_else(|| io::Error::other("invalid MASTER physical core count"))?,
            },
            Err(std::env::VarError::NotPresent) => Topology::Unknown,
            Err(_) => return Err(io::Error::other("invalid MASTER topology input")),
        };
        let plan = cpu_plan(Cpu { logical, topology }, Request::Standard, 60);
        let allowed = master_worker_limit(plan.initial_workers, configured);
        // On very small machines a single dormant channel owner preserves
        // the existing synchronous mandatory fallback without scheduling decode.
        let mut cache = Self::with_workers(allowed.max(1))?;
        let limits = cache.budget.set_admission(LIMIT_BYTES, allowed);
        eprintln!(
            "C07_MASTER_CPU logical={logical:?} topology={topology:?} physical_workers={} optional_workers={} staging_cap_bytes={} live_memory=false",
            allowed.max(1),
            limits.workers,
            limits.bytes
        );
        Ok(cache)
    }
    fn with_workers(workers: usize) -> io::Result<Self> {
        let (jobs, inbox) = mpsc::sync_channel::<Job>(workers);
        let (outbox, results) = mpsc::channel::<Response>();
        let inbox = Arc::new(Mutex::new(inbox));
        for n in 0..workers {
            let rx = inbox.clone();
            let tx = outbox.clone();
            thread::Builder::new()
                .name(format!("plusd-loading-{n}"))
                .spawn(move || {
                    loop {
                        let job = match rx.lock() {
                            Ok(lock) => lock.recv(),
                            Err(_) => break,
                        };
                        match job {
                            Ok(job) => {
                                if tx.send(run(job)).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                })?;
        }
        let gpu_cadence = match std::env::var("PLUSD_LOADING_GPU_CADENCE_HZ") {
            Ok(raw) => Some(
                raw.parse::<u16>()
                    .ok()
                    .and_then(plusd_loading::gpu::OptionalCadence::new)
                    .ok_or_else(|| io::Error::other("invalid GPU cadence Hz"))?,
            ),
            Err(std::env::VarError::NotPresent) => None,
            Err(e) => return Err(io::Error::other(e)),
        };
        Ok(Self {
            jobs,
            results,
            pending: BTreeMap::new(),
            ready: BTreeMap::new(),
            failures: BTreeSet::new(),
            deferred_speculation: BTreeSet::new(),
            budget: Budget::new(LIMIT_BYTES, LIMIT_READY, workers)
                .ok_or_else(|| io::Error::other("loading budget"))?,
            connected: true,
            cold_pipeline: std::env::var("PLUSD_LOADING_COLD_PIPELINE").as_deref() == Ok("1"),
            vectorial_enabled: std::env::var("PLUSD_LOADING_VECTORIAL").as_deref() == Ok("1"),
            vectorial_grace: true,
            view_hint: None,
            previous_forward: None,
            vectorial_ranked: 0,
            vectorial_deferred: 0,
            gpu_enabled: std::env::var("PLUSD_LOADING_GPU_STAGE").as_deref() == Ok("1"),
            gpu_burst: std::env::var("PLUSD_LOADING_GPU_BURST").as_deref() == Ok("1"),
            gpu_cap: std::env::var("PLUSD_LOADING_GPU_CAP_MIB")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .map_or(8, |v| v.min(8))
                * 1024
                * 1024,
            last_gpu_denied: None,
            gpu_stage: plusd_loading::gpu::GpuStage::new(64 * 1024 * 1024, 24, 8 * 1024 * 1024),
            gpu_cadence,
            cadence_previous: None,
            cadence_counts: [0; 2],
        })
    }
    // Host-only LVC validation using the exact existing queue/reservation/decode.
    pub(super) fn lvc_exam() -> io::Result<Self> {
        Self::with_workers(2)
    }
    pub(super) fn lvc_exam_peak(&self) -> usize {
        self.budget.peak_bytes()
    }
    pub(super) fn lvc_exam_take(
        &mut self,
        layers: &mut [Layer; 3],
        id: usize,
    ) -> io::Result<Prepared> {
        if id >= layers.len() || !self.pending.is_empty() || !self.ready.is_empty() {
            return Err(io::Error::other("LVC exam busy or invalid candidate"));
        }
        for (i, l) in layers.iter_mut().enumerate() {
            l.resident = i != id;
        }
        let b = layers[id].bounds;
        let center = [b[0] * 0.5 + b[2] * 0.5, b[1] * 0.5 + b[3] * 0.5];
        self.schedule(layers, center, center);
        let mut mesh = None;
        let start = Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(10) {
            self.poll(layers, center, center);
            if self.ready.contains_key(&id) {
                mesh = self.take(id);
                break;
            }
            if self.pending.is_empty() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(1));
        }
        mesh.ok_or_else(|| io::Error::other("LVC candidate failed or exceeded staging/deadline"))
    }

    pub(super) fn lvc_request(&mut self, layer: &Layer) -> bool {
        let id = LVC_SLOT;
        if !self.connected || self.budget.contains(id) || self.failures.contains(&id) {
            return false;
        }
        let Ok(meta) = std::fs::metadata(&layer.path) else {
            return false;
        };
        let Some(estimate) = plusd_loading::ash_reservation(meta.len()) else {
            return false;
        };
        let Some(ticket) = self.budget.reserve(id, estimate) else {
            return false;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let job = Job {
            ticket,
            layer: layer.clone(),
            file_bytes: meta.len(),
            cancel: cancel.clone(),
        };
        match self.jobs.try_send(job) {
            Ok(()) => {
                self.pending.insert(id, (ticket, cancel));
                true
            }
            Err(_) => {
                self.budget.finish(ticket, 0, false);
                false
            }
        }
    }
    pub(super) fn lvc_finished(&self) -> bool {
        self.ready.contains_key(&LVC_SLOT)
            || self.failures.contains(&LVC_SLOT)
            || !self.pending.contains_key(&LVC_SLOT)
    }
    pub(super) fn lvc_take(&mut self) -> Option<Prepared> {
        self.failures.remove(&LVC_SLOT);
        self.take(LVC_SLOT)
    }

    pub(super) fn vectorial_enabled(&self) -> bool {
        self.vectorial_enabled
    }
    pub(super) fn observe_previous_view(
        &mut self,
        pos: [f32; 2],
        view: Option<(plusd_vulkan::TerrainView, f32)>,
    ) {
        self.view_hint = None;
        let Some((view, aspect)) = view else {
            self.previous_forward = None;
            return;
        };
        // Previous-frame camera is a hint only. After teleport/reset discard it.
        if (pos[0] - view.basis[0][0]).hypot(pos[1] - view.basis[0][2]) > 8. {
            self.previous_forward = None;
            return;
        }
        let forward = [view.basis[3][0], view.basis[3][2]];
        let now = Instant::now();
        let predicted = self
            .previous_forward
            .and_then(|(old, t)| {
                predict_forward(forward, old, now.saturating_duration_since(t).as_secs_f32())
            })
            .unwrap_or(forward);
        self.view_hint = ViewHint::new(pos, forward, predicted, view.focal, aspect);
        if self.view_hint.is_some() {
            self.vectorial_grace = true;
        }
        self.previous_forward = self.view_hint.as_ref().map(|_| (forward, now));
    }
    pub(super) fn poll(&mut self, layers: &[Layer], pos: [f32; 2], forecast: [f32; 2]) {
        let route = Corridor {
            current: pos,
            forecast,
        };
        // A speculative victim is not immediately read again. Re-arm only
        // after leaving the corridor or when it becomes a predicted crossing.
        self.deferred_speculation.retain(|&id| {
            layers
                .get(id)
                .and_then(|l| rank(id, l, route))
                .is_some_and(|r| r.speculative())
        });
        let keep = |id: usize| {
            if id == LVC_SLOT {
                return true;
            }
            layers
                .get(id)
                .is_some_and(|l| !l.resident && rank(id, l, route).is_some())
        };
        let stale: Vec<_> = self.ready.keys().copied().filter(|id| !keep(*id)).collect();
        for id in stale {
            self.take(id);
        }
        for (&id, (_, cancel)) in &self.pending {
            if !keep(id) {
                cancel.store(true, Ordering::Release);
            }
        }
        loop {
            match self.results.try_recv() {
                Ok((ticket, result, micros)) => {
                    if !self
                        .pending
                        .get(&ticket.id)
                        .is_some_and(|(t, _)| *t == ticket)
                    {
                        continue;
                    }
                    let (_, cancel) = self.pending.remove(&ticket.id).unwrap();
                    match result {
                        ResultKind::Ready(mesh) => {
                            let size = bytes(&mesh);
                            match self.budget.finish(
                                ticket,
                                size,
                                keep(ticket.id) && !cancel.load(Ordering::Acquire),
                            ) {
                                Completion::Ready => {
                                    eprintln!(
                                        "PlusD loading ready {}: {size} bytes, {micros} us",
                                        ticket.id
                                    );
                                    self.ready.insert(ticket.id, mesh);
                                }
                                Completion::EstimateExceeded => {
                                    self.failures.insert(ticket.id);
                                    eprintln!("PlusD loading estimate exceeded {}", ticket.id);
                                }
                                _ => (),
                            }
                        }
                        ResultKind::Cancelled => {
                            self.budget.finish(ticket, 0, false);
                        }
                        ResultKind::Failed(e) => {
                            self.budget.finish(ticket, 0, false);
                            if !cancel.load(Ordering::Acquire) {
                                self.failures.insert(ticket.id);
                                eprintln!("PlusD loading failed {}: {e}", ticket.id);
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.connected = false;
                    for (_, (ticket, cancel)) in std::mem::take(&mut self.pending) {
                        cancel.store(true, Ordering::Release);
                        self.budget.finish(ticket, 0, false);
                    }
                    break;
                }
            }
        }
    }
    pub(super) fn observe_cadence(&mut self, frame: u32) {
        let Some(gate) = &mut self.gpu_cadence else {
            return;
        };
        let now = Instant::now();
        let interval = self
            .cadence_previous
            .replace((frame, now))
            .filter(|(id, _)| id.checked_add(1) == Some(frame))
            .and_then(|(_, old)| now.checked_duration_since(old))
            .and_then(|d| u32::try_from(d.as_micros()).ok());
        gate.observe(interval);
    }
    pub(super) fn gpu_time_admitted(&mut self) -> bool {
        let Some(gate) = &self.gpu_cadence else {
            return true;
        };
        let allowed = gate.allows();
        self.cadence_counts[usize::from(allowed)] =
            self.cadence_counts[usize::from(allowed)].saturating_add(1);
        allowed
    }
    pub(super) fn record_gpu_upload(&mut self, elapsed: std::time::Duration) {
        if let Some(gate) = &mut self.gpu_cadence {
            gate.record_upload(u32::try_from(elapsed.as_micros()).ok());
        }
    }
    pub(super) fn gpu_contains(&self, id: usize) -> bool {
        self.gpu_stage.contains(id)
    }
    pub(super) fn gpu_release(&mut self, id: usize) {
        self.gpu_stage.release(id);
    }
    pub(super) fn gpu_revoke(&mut self, id: usize) {
        self.gpu_stage.release(id);
        self.deferred_speculation.insert(id);
    }
    pub(super) fn gpu_disable(&mut self) {
        self.gpu_enabled = false;
    }
    pub(super) fn gpu_expired(
        &self,
        layers: &[Layer],
        pos: [f32; 2],
        forecast: [f32; 2],
    ) -> Vec<usize> {
        let route = Corridor {
            current: pos,
            forecast,
        };
        self.gpu_stage
            .ids()
            .filter(|&id| {
                let layer = &layers[id];
                match rank(id, layer, route) {
                    None => true,
                    Some(r) if r.speculative() => {
                        let a = plusd_loading::distance(layer.bounds, pos).unwrap_or(f32::INFINITY);
                        let b = plusd_loading::distance(layer.bounds, forecast)
                            .unwrap_or(f32::INFINITY);
                        b > a + 0.5
                    }
                    _ => false,
                }
            })
            .collect()
    }
    /// Rank without consuming CPU staging; the render owner checks driver budget first.
    pub(super) fn gpu_candidate(
        &self,
        layers: &[Layer],
        pos: [f32; 2],
        forecast: [f32; 2],
    ) -> Option<(usize, usize)> {
        if !self.gpu_enabled || self.budget.admission().bytes == 0 {
            return None;
        }
        let route = Corridor {
            current: pos,
            forecast,
        };
        let urgent_count = if self.gpu_burst {
            plusd_loading::gpu::max_deadline_cohort(
                layers
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| {
                        !l.resident && eligible(l) && l.ambient.is_none() && !l.cine_ray_group
                    })
                    .filter_map(|(id, l)| rank(id, l, route)),
            )
        } else {
            0
        };
        self.ready
            .iter()
            .filter_map(|(&id, mesh)| {
                let layer = layers.get(id)?;
                if layer.ambient.is_some() || layer.cine_ray_group || layer.resident {
                    return None;
                }
                let r = rank(id, layer, route)?;
                let n = plusd_loading::gpu::packed_geometry_bytes(
                    mesh.vertices.len(),
                    mesh.indices.len(),
                )?;
                (!r.speculative()
                    && self
                        .gpu_stage
                        .cohort_fits(id, n, urgent_count, self.gpu_burst))
                .then_some((r, n))
            })
            .min_by(|(a, _), (b, _)| a.compare(b))
            .map(|(r, n)| (r.id, n))
    }
    pub(super) fn gpu_admit(
        &mut self,
        id: usize,
        n: usize,
        headroom: Option<u64>,
    ) -> Option<Prepared> {
        let allowance = plusd_loading::gpu::guarded_payload(headroom, self.gpu_cap);
        if n > allowance {
            if self.last_gpu_denied != Some(id) {
                eprintln!(
                    "C07_GPU_DENY id={id} required={n} allowance={allowance} headroom={headroom:?}"
                );
                self.last_gpu_denied = Some(id);
            }
            return None;
        }
        self.last_gpu_denied = None;
        if !self.gpu_stage.reserve(id, n) {
            return None;
        }
        eprintln!("C07_GPU_ADMIT id={id} required={n} allowance={allowance} headroom={headroom:?}");
        match self.take(id) {
            Some(mesh) => Some(mesh),
            None => {
                self.gpu_stage.release(id);
                None
            }
        }
    }
    pub(super) fn take(&mut self, id: usize) -> Option<Prepared> {
        if let Some((_, cancel)) = self.pending.get(&id) {
            cancel.store(true, Ordering::Release);
        }
        let mesh = self.ready.remove(&id)?;
        let size = self.budget.take(id);
        debug_assert_eq!(size, Some(bytes(&mesh)));
        Some(mesh)
    }
    pub(super) fn cold_pipeline(&self) -> bool {
        self.cold_pipeline
    }
    pub(super) fn begin_stream(&mut self) -> bool {
        std::mem::take(&mut self.cold_pipeline)
    }
    pub(super) fn schedule_cold(&mut self, layers: &[Layer], pos: [f32; 2]) {
        self.schedule_ranked(layers, pos, pos, true);
    }
    pub(super) fn schedule(&mut self, layers: &[Layer], pos: [f32; 2], forecast: [f32; 2]) {
        self.schedule_ranked(layers, pos, forecast, false);
    }
    fn schedule_ranked(&mut self, layers: &[Layer], pos: [f32; 2], forecast: [f32; 2], cold: bool) {
        if !self.connected || !self.budget.worker_available() {
            return;
        }
        let route = Corridor {
            current: pos,
            forecast,
        };
        let mut candidates: Vec<_> = layers
            .iter()
            .enumerate()
            .filter(|(id, l)| {
                eligible(l)
                    && !l.resident
                    && !self.gpu_stage.contains(*id)
                    && !self.budget.contains(*id)
                    && !self.failures.contains(id)
            })
            .filter(|(_, l)| {
                !cold
                    || plusd_loading::distance(l.bounds, pos)
                        .is_some_and(|d| d < l.ambient.as_ref().map_or(64., |c| c.radius))
            })
            .filter_map(|(id, l)| rank(id, l, route))
            .filter(|r| !r.speculative() || !self.deferred_speculation.contains(&r.id))
            .map(|r| {
                let hint = if self.vectorial_enabled && r.speculative() {
                    self.view_hint.as_ref()
                } else {
                    None
                };
                let visual = speculative_rank(hint, layers[r.id].bounds);
                (r, visual)
            })
            .collect();
        if self.vectorial_enabled && self.view_hint.is_none() && self.vectorial_grace {
            // One frame to obtain the first recorded camera after reset.
            // A missing camera beyond that reverts to the original ranking.
            self.vectorial_grace = false;
            candidates.retain(|(r, _)| !r.speculative());
        }
        if self.vectorial_enabled && self.view_hint.is_some() {
            self.vectorial_ranked = self
                .vectorial_ranked
                .saturating_add(candidates.iter().filter(|(r, _)| r.speculative()).count() as u64);
            self.vectorial_deferred = self.vectorial_deferred.saturating_add(
                candidates
                    .iter()
                    .filter(|(r, v)| r.speculative() && *v == VisualRank::Deferred)
                    .count() as u64,
            );
            // Never defer an actual or forecast crossing for camera orientation.
            candidates.retain(|(r, v)| !r.speculative() || *v != VisualRank::Deferred);
        }
        candidates.sort_by(|(a, av), (b, bv)| {
            if cold {
                a.id.cmp(&b.id)
            } else if a.speculative() && b.speculative() {
                av.cmp(bv).then_with(|| a.compare(b))
            } else {
                a.compare(b)
            }
        });
        for (candidate, visual) in candidates {
            if !self.budget.worker_available() {
                break;
            }
            if !self.budget.has_capacity()
                && !self
                    .ready
                    .keys()
                    .filter_map(|&i| layers.get(i).and_then(|l| rank(i, l, route)))
                    .any(|r| candidate.more_urgent(&r))
            {
                continue;
            }
            let id = candidate.id;
            let size = std::fs::metadata(&layers[id].path).ok().map(|m| m.len());
            let Some((size, estimate)) =
                size.and_then(|n| plusd_loading::ash_reservation(n).map(|e| (n, e)))
            else {
                self.failures.insert(id);
                continue;
            };
            if estimate > LIMIT_BYTES {
                self.failures.insert(id);
                continue;
            }
            // Dynamic cap is temporary backpressure, not a decode failure.
            // Do not evict ready data if this request cannot fit the current cap.
            if estimate > self.budget.admission().bytes {
                continue;
            }
            // Cold speculative residents cannot monopolize staging when a
            // predicted crossing becomes urgent. Only strictly lower classes
            // can be evicted; in-flight reservations stay until acknowledgement.
            while !self.budget.can_reserve(id, estimate) {
                let victim = self
                    .ready
                    .keys()
                    .filter_map(|&i| layers.get(i).and_then(|l| rank(i, l, route)))
                    .filter(|r| candidate.more_urgent(r))
                    .max_by(Rank::compare);
                let Some(victim) = victim else { break };
                self.take(victim.id);
                self.deferred_speculation.insert(victim.id);
                eprintln!("PlusD loading reprioritize {} -> {id}", victim.id);
            }
            let Some(ticket) = self.budget.reserve(id, estimate) else {
                continue;
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let job = Job {
                ticket,
                layer: layers[id].clone(),
                file_bytes: size,
                cancel: cancel.clone(),
            };
            match self.jobs.try_send(job) {
                Ok(()) => {
                    self.pending.insert(id, (ticket, cancel));
                    eprintln!("PlusD loading request {id}, reserve {estimate}");
                    if self.vectorial_enabled && candidate.speculative() {
                        eprintln!("C07_LV_LOADING id={id} priority={visual:?}");
                    }
                }
                Err(TrySendError::Full(_)) => {
                    self.budget.finish(ticket, 0, false);
                    break;
                }
                Err(TrySendError::Disconnected(_)) => {
                    self.budget.finish(ticket, 0, false);
                    self.connected = false;
                    break;
                }
            }
        }
    }
}
impl Drop for Cache {
    fn drop(&mut self) {
        eprintln!(
            "C07_LOADING_BUDGET peak_estimated_bytes={} limit_bytes={LIMIT_BYTES}",
            self.budget.peak_bytes()
        );
        if self.vectorial_enabled {
            eprintln!(
                "C07_LV_LOADING_SUMMARY ranked_observations={} deferred_observations={}",
                self.vectorial_ranked, self.vectorial_deferred
            );
        }
        if self.gpu_cadence.is_some() {
            eprintln!(
                "C07_GPU_CADENCE admitted={} deferred={}",
                self.cadence_counts[1], self.cadence_counts[0]
            );
        }
        if self.gpu_stage.peak() > 0 {
            eprintln!(
                "C07_GPU_BUDGET peak_payload_bytes={}",
                self.gpu_stage.peak()
            );
        }
        for (_, cancel) in self.pending.values() {
            cancel.store(true, Ordering::Release);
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
    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/streaming-triangle.ashmesh")
    }
    fn drain(cache: &mut Cache, layers: &[Layer], pos: [f32; 2], forecast: [f32; 2]) {
        let start = Instant::now();
        while !cache.pending.is_empty() && start.elapsed() < Duration::from_secs(2) {
            cache.poll(layers, pos, forecast);
            thread::sleep(Duration::from_millis(1));
        }
        assert!(cache.pending.is_empty());
    }
    #[test]
    fn prefetches_two_real_files_on_bounded_workers() {
        let layers = [
            layer(fixture(), [80., 0., 90., 10.], surfaces::AUTHORED),
            layer(fixture(), [90., 0., 100., 10.], surfaces::AUTHORED),
        ];
        let mut c = Cache::with_workers(2).unwrap();
        c.schedule(&layers, [0., 0.], [20., 0.]);
        assert_eq!(c.pending.len(), 2);
        assert!(c.budget.usage().reserved_bytes > 0);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        for id in 0..2 {
            assert_eq!(c.take(id).unwrap().indices, [0, 1, 2]);
            assert!(c.take(id).is_none());
        }
        assert_eq!(c.budget.usage().ready_bytes, 0);
        assert_eq!(c.budget.usage().reserved_bytes, 0);
    }
    #[test]
    fn cold_pipeline_only_prepares_current_residency_in_upload_order() {
        let layers = [
            layer(fixture(), [50., 0., 51., 1.], surfaces::AUTHORED),
            layer(fixture(), [0., 0., 1., 1.], surfaces::AUTHORED),
            layer(fixture(), [64., 0., 65., 1.], surfaces::AUTHORED),
            layer(fixture(), [90., 0., 91., 1.], surfaces::AUTHORED),
        ];
        let mut c = Cache::with_workers(1).unwrap();
        c.cold_pipeline = true;
        c.schedule_cold(&layers, [0.; 2]);
        assert!(c.pending.contains_key(&0));
        drain(&mut c, &layers, [0.; 2], [0.; 2]);
        assert!(c.take(0).is_some());
        let mut layers = layers;
        layers[0].resident = true;
        c.schedule_cold(&layers, [0.; 2]);
        assert!(c.pending.contains_key(&1));
        drain(&mut c, &layers, [0.; 2], [0.; 2]);
        assert!(c.take(1).is_some());
        layers[1].resident = true;
        c.schedule_cold(&layers, [0.; 2]);
        assert!(c.pending.is_empty());
        assert!(c.begin_stream());
        assert!(!c.begin_stream());
        assert!(c.budget.peak_bytes() <= LIMIT_BYTES);
    }
    #[test]
    fn measured_loader_default_is_two_workers() {
        assert_eq!(master_worker_limit(4, None), 2);
        assert_eq!(master_worker_limit(4, Some(4)), 4);
        assert_eq!(master_worker_limit(2, Some(4)), 2);
        assert_eq!(master_worker_limit(0, Some(4)), 0);
        assert_eq!(master_worker_limit(10, Some(99)), 4);
    }
    #[test]
    fn master_admission_pauses_and_resumes_same_workers() {
        let layers = [
            layer(fixture(), [80., 0., 90., 10.], surfaces::AUTHORED),
            layer(fixture(), [95., 0., 100., 10.], surfaces::AUTHORED),
        ];
        let mut c = Cache::with_workers(2).unwrap();
        c.budget.set_admission(LIMIT_BYTES, 1);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        assert_eq!(c.pending.len(), 1);
        let reserved = c.budget.usage().reserved_bytes;
        c.budget.set_admission(0, 0);
        assert_eq!(c.budget.usage().reserved_bytes, reserved);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        assert_eq!(c.ready.len(), 1);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        assert!(c.pending.is_empty());
        c.budget.set_admission(LIMIT_BYTES, 2);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        for id in 0..2 {
            assert_eq!(c.take(id).unwrap().indices, [0, 1, 2]);
        }
        assert_eq!(c.budget.usage().reserved_bytes, 0);
    }
    #[test]
    fn temporary_byte_cap_is_not_permanent_failure() {
        let layers = [layer(fixture(), [80., 0., 90., 10.], surfaces::AUTHORED)];
        let mut c = Cache::with_workers(1).unwrap();
        c.budget.set_admission(1, 1);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        assert!(c.pending.is_empty());
        assert!(c.failures.is_empty());
        c.budget.set_admission(LIMIT_BYTES, 1);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        assert!(c.take(0).is_some());
    }
    #[test]
    fn vectorial_prepares_dominant_front_and_recovers_after_turn() {
        let layers = [
            layer(fixture(), [-1., 110., 1., 111.], surfaces::AUTHORED),
            layer(fixture(), [-1., -115., 1., -114.], surfaces::AUTHORED),
        ];
        let mut c = Cache::with_workers(1).unwrap();
        c.vectorial_enabled = true;
        c.view_hint = ViewHint::new([0.; 2], [0., -1.], [0., -1.], 1., 1.);
        c.schedule(&layers, [0.; 2], [0.; 2]);
        assert!(c.pending.contains_key(&1));
        assert!(!c.pending.contains_key(&0));
        drain(&mut c, &layers, [0.; 2], [0.; 2]);
        assert!(c.ready.contains_key(&1));
        c.schedule(&layers, [0.; 2], [0.; 2]);
        assert!(c.pending.is_empty());
        assert!(!c.failures.contains(&0));
        c.view_hint = ViewHint::new([0.; 2], [0., 1.], [0., 1.], 1., 1.);
        c.schedule(&layers, [0.; 2], [0.; 2]);
        drain(&mut c, &layers, [0.; 2], [0.; 2]);
        assert!(c.ready.contains_key(&0));
        assert!(c.ready.contains_key(&1));
    }
    #[test]
    fn vectorial_missing_camera_waits_one_opportunity_then_falls_back() {
        let layers = [layer(fixture(), [-1., 110., 1., 111.], surfaces::AUTHORED)];
        let mut c = Cache::with_workers(1).unwrap();
        c.vectorial_enabled = true;
        c.schedule(&layers, [0.; 2], [0.; 2]);
        assert!(c.pending.is_empty());
        c.schedule(&layers, [0.; 2], [0.; 2]);
        assert!(c.pending.contains_key(&0));
        drain(&mut c, &layers, [0.; 2], [0.; 2]);
    }
    #[test]
    fn vectorial_must_not_defer_predicted_crossing_behind_camera() {
        let layers = [layer(fixture(), [-1., 110., 1., 111.], surfaces::AUTHORED)];
        let mut c = Cache::with_workers(1).unwrap();
        c.vectorial_enabled = true;
        c.view_hint = ViewHint::new([0.; 2], [0., -1.], [0., -1.], 1., 1.);
        c.schedule(&layers, [0.; 2], [0., 80.]);
        assert!(c.pending.contains_key(&0));
        drain(&mut c, &layers, [0.; 2], [0., 80.]);
        assert!(c.take(0).is_some());
    }
    #[test]
    fn obsolete_route_discards_and_can_retry() {
        let layers = [layer(fixture(), [80., 0., 90., 10.], surfaces::AUTHORED)];
        let mut c = Cache::with_workers(1).unwrap();
        c.schedule(&layers, [0., 0.], [20., 0.]);
        drain(&mut c, &layers, [500., 500.], [600., 600.]);
        assert!(c.take(0).is_none());
        assert_eq!(c.budget.usage().reserved_bytes, 0);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        assert!(c.take(0).is_some());
    }
    #[test]
    fn urgent_corridor_replaces_speculative_ready_slot() {
        let mut layers = (0..4)
            .map(|i| {
                layer(
                    fixture(),
                    [80. + i as f32, 0., 81. + i as f32, 1.],
                    surfaces::AUTHORED,
                )
            })
            .collect::<Vec<_>>();
        layers.push(layer(fixture(), [-100., 0., -99., 1.], surfaces::AUTHORED));
        let mut c = Cache::with_workers(4).unwrap();
        c.schedule(&layers, [0., 0.], [0., 0.]);
        drain(&mut c, &layers, [0., 0.], [0., 0.]);
        assert_eq!(c.ready.len(), 4);
        c.schedule(&layers, [0., 0.], [-60., 0.]);
        drain(&mut c, &layers, [0., 0.], [-60., 0.]);
        assert!(c.take(4).is_some());
        layers[4].resident = true;
        assert_eq!(c.ready.len(), 3);
        let victim = *c.deferred_speculation.iter().next().unwrap();
        c.schedule(&layers, [0., 0.], [-60., 0.]);
        assert!(!c.pending.contains_key(&victim));
        c.poll(&layers, [0., 0.], [60., 0.]);
        c.schedule(&layers, [0., 0.], [60., 0.]);
        drain(&mut c, &layers, [0., 0.], [60., 0.]);
        assert!(c.take(victim).is_some());
        assert!(c.budget.peak_bytes() <= LIMIT_BYTES);
    }
    #[test]
    fn gpu_stage_does_not_request_same_sector_twice() {
        let layers = [layer(fixture(), [80., 0., 90., 10.], surfaces::AUTHORED)];
        let mut c = Cache::with_workers(1).unwrap();
        c.gpu_enabled = true;
        c.schedule(&layers, [0., 0.], [20., 0.]);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        let (id, n) = c.gpu_candidate(&layers, [0., 0.], [20., 0.]).unwrap();
        assert!(c.gpu_admit(id, n, None).is_none());
        assert!(c.ready.contains_key(&id));
        let mesh = c.gpu_admit(id, n, Some(128 * 1024 * 1024)).unwrap();
        assert_eq!(id, 0);
        assert_eq!(mesh.indices, [0, 1, 2]);
        assert!(c.gpu_contains(0));
        c.schedule(&layers, [0., 0.], [20., 0.]);
        assert!(c.pending.is_empty());
        assert_eq!(c.gpu_expired(&layers, [400., 0.], [410., 0.]), vec![0]);
        assert_eq!(c.gpu_expired(&layers, [0., 0.], [-20., 0.]), vec![0]);
        c.gpu_revoke(0);
        c.schedule(&layers, [0., 0.], [-20., 0.]);
        assert!(c.pending.is_empty());
        c.poll(&layers, [0., 0.], [20., 0.]);
        c.schedule(&layers, [0., 0.], [20., 0.]);
        drain(&mut c, &layers, [0., 0.], [20., 0.]);
        assert!(c.gpu_candidate(&layers, [0., 0.], [20., 0.]).is_some());
        assert!(!c.gpu_contains(0));
    }
    #[test]
    fn distance_and_eligibility_are_conservative() {
        let l = layer(PathBuf::new(), [-128., -128., 0., 0.], surfaces::AUTHORED);
        assert_eq!(distance(&l, [-64., -64.]), 0.);
        assert_eq!(distance(&l, [3., 4.]), 5.);
        assert!(eligible(&l));
        let mut volume = l.clone();
        volume.file = "world.vxl".into();
        assert!(!eligible(&volume));
        let mut pbr = l;
        pbr.material = surfaces::PBR;
        assert!(!eligible(&pbr));
    }
}
