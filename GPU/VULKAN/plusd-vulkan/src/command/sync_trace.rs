//! Opt-in host-side observation of the one-in-flight fence and layer retirement.
use ash::vk::{self, Handle};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct Writer {
    file: BufWriter<File>,
    start: Instant,
    seq: u64,
    failed: bool,
}
static WRITER: OnceLock<Option<Mutex<Writer>>> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(1);
fn open() -> Option<Mutex<Writer>> {
    let path = std::path::PathBuf::from(std::env::var_os("PLUSD_VK_FENCE_TRACE")?);
    if !path.is_absolute() {
        eprintln!("PlusD fence trace: absolute new path required");
        return None;
    }
    let file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("PlusD fence trace: {e}");
            return None;
        }
    };
    let mut file = BufWriter::new(file);
    if writeln!(file,"seq,time_ns,event,device,sync,fence,epoch,completed,mesh,vertex,index,payload_bytes,wait_ns,site")
        .and_then(|_|file.flush()).is_err(){eprintln!("PlusD fence trace: header failed");return None;}
    Some(Mutex::new(Writer {
        file,
        start: Instant::now(),
        seq: 0,
        failed: false,
    }))
}
pub(super) struct TraceSync {
    id: u64,
    device: u64,
    fence: u64,
    submitted: AtomicU64,
    completed: AtomicU64,
    retire_only: bool,
}
impl TraceSync {
    pub(super) fn new(device: &ash::Device, fence: vk::Fence) -> Option<Self> {
        WRITER.get_or_init(open).as_ref()?;
        let t = Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            device: device.handle().as_raw(),
            fence: fence.as_raw(),
            submitted: AtomicU64::new(0),
            completed: AtomicU64::new(0),
            retire_only: std::env::var("PLUSD_FENCE_RETIRE_ONLY").as_deref() == Ok("1"),
        };
        t.record("create", 0, 0, None, "create");
        Some(t)
    }
    fn epoch(&self) -> u64 {
        self.submitted.load(Ordering::Relaxed)
    }
    fn record(
        &self,
        event: &str,
        epoch: u64,
        wait: u64,
        mesh: Option<(u64, u64, u64, usize)>,
        site: &str,
    ) {
        if self.retire_only && matches!(event, "wait" | "reset" | "submit") {
            return;
        }
        let Some(writer) = WRITER.get_or_init(open) else {
            return;
        };
        let Ok(mut w) = writer.lock() else {
            return;
        };
        if w.failed {
            return;
        }
        let (mesh, vertex, index, bytes) = mesh.unwrap_or((0, 0, 0, 0));
        let completed = self.completed.load(Ordering::Relaxed);
        w.seq += 1;
        let seq = w.seq;
        let elapsed = w.start.elapsed().as_nanos();
        let site = site.replace([',', '\r', '\n'], "_");
        if writeln!(w.file,"{seq},{elapsed},{event},{},{},{},{epoch},{completed},{mesh},{vertex},{index},{bytes},{wait},{site}",self.device,self.id,self.fence)
            .and_then(|_|w.file.flush()).is_err(){w.failed=true;eprintln!("PlusD fence trace: write failed; trace incomplete");}
    }
    pub(super) fn wait(&self, ns: u64, site: &str) {
        let epoch = self.epoch();
        self.completed.store(epoch, Ordering::Relaxed);
        self.record("wait", epoch, ns, None, site);
    }
    pub(super) fn reset(&self) {
        self.record("reset", self.epoch().saturating_add(1), 0, None, "reset");
    }
    pub(super) fn submit(&self) {
        let epoch = self.submitted.fetch_add(1, Ordering::Relaxed) + 1;
        self.record("submit", epoch, 0, None, "submit");
    }
    pub(super) fn idle(&self, ns: u64, site: &str) {
        let epoch = self.epoch();
        self.completed.store(epoch, Ordering::Relaxed);
        self.record("idle", epoch, ns, None, site);
    }
    pub(super) fn drop_sync(&self) {
        self.record("drop_sync", self.epoch(), 0, None, "drop");
    }
    #[cfg(feature = "preview")]
    pub(super) fn retire(&self, event: &str, mesh: (u64, u64, u64, usize), site: &str) {
        self.record(event, self.epoch(), 0, Some(mesh), site);
    }
}
