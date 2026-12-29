//! Opt-in diagnostic only. CPU-side successful allocation lifecycle, not GPU completion.
use ash::vk::{self, Handle};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::sync::{Mutex, OnceLock};

struct Trace {
    file: BufWriter<File>,
    seq: u64,
    failed: bool,
}
static TRACE: OnceLock<Option<Mutex<Trace>>> = OnceLock::new();

fn open() -> Option<Mutex<Trace>> {
    let path = std::env::var_os("PLUSD_VK_MEMORY_TRACE")?;
    let path = std::path::PathBuf::from(path);
    if !path.is_absolute() {
        eprintln!("PlusD memory trace: absolute new path required");
        return None;
    }
    let file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("PlusD memory trace: cannot create diagnostic: {e}");
            return None;
        }
    };
    let mut file = BufWriter::new(file);
    if writeln!(
        file,
        "seq,event,device,memory,resource_kind,resource,bytes,type,heap,flags"
    )
    .and_then(|_| file.flush())
    .is_err()
    {
        eprintln!("PlusD memory trace: cannot write header");
        return None;
    }
    Some(Mutex::new(Trace {
        file,
        seq: 0,
        failed: false,
    }))
}
pub(super) fn event(
    name: &str,
    device: &ash::Device,
    memory: vk::DeviceMemory,
    resource: Option<(&str, u64)>,
    bytes: u64,
    placement: Option<(u32, u32, u32)>,
) {
    if memory == vk::DeviceMemory::null() {
        return;
    }
    let Some(trace) = TRACE.get_or_init(open) else {
        return;
    };
    let Ok(mut trace) = trace.lock() else {
        return;
    };
    if trace.failed {
        return;
    }
    let (kind, resource) = resource.unwrap_or(("-", 0));
    let (ty, heap, flags) = placement.unwrap_or((0, 0, 0));
    trace.seq += 1;
    let seq = trace.seq;
    if writeln!(
        trace.file,
        "{seq},{name},{},{},{kind},{resource},{bytes},{ty},{heap},{flags}",
        device.handle().as_raw(),
        memory.as_raw()
    )
    .and_then(|_| trace.file.flush())
    .is_err()
    {
        trace.failed = true;
        eprintln!("PlusD memory trace: write failed; trace incomplete");
    }
}
