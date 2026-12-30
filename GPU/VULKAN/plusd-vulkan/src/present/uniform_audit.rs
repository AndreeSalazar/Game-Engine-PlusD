//! Diagnostic mirror of recorded scene uniform updates, not a GPU readback.
//! Tracks words across overlapping ranges; the first write is deliberately unknown.
//! Audit alone skips nothing; opt-in dedup tracks two fixed packets.
use ash::vk;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

#[derive(Default, Debug, PartialEq, Eq)]
struct Stats {
    calls: u64,
    bytes: u64,
    repeated_calls: u64,
    repeated_bytes: u64,
    equal_word_bytes: u64,
}

struct Ledger {
    mirror: Vec<Option<u32>>,
    ranges: BTreeMap<(usize, usize), Stats>,
    frames: u64,
    invalid: u64,
}
impl Ledger {
    fn new(bytes: usize) -> Self {
        Self {
            mirror: vec![None; bytes / 4],
            ranges: BTreeMap::new(),
            frames: 0,
            invalid: 0,
        }
    }
    fn observe(&mut self, offset: u64, data: &[u8]) {
        let Ok(offset) = usize::try_from(offset) else {
            self.invalid += 1;
            return;
        };
        if !offset.is_multiple_of(4)
            || data.is_empty()
            || !data.len().is_multiple_of(4)
            || offset
                .checked_add(data.len())
                .is_none_or(|end| end > self.mirror.len() * 4)
        {
            self.invalid += 1;
            self.mirror.fill(None);
            return;
        }
        let start = offset / 4;
        let words = data.as_chunks::<4>().0;
        let mut same = 0u64;
        for (slot, word) in self.mirror[start..start + words.len()]
            .iter_mut()
            .zip(words)
        {
            let bits = u32::from_ne_bytes(*word);
            if *slot == Some(bits) {
                same += 4;
            }
            *slot = Some(bits);
        }
        let stat = self.ranges.entry((offset, data.len())).or_default();
        stat.calls += 1;
        stat.bytes += data.len() as u64;
        stat.equal_word_bytes += same;
        if same == data.len() as u64 {
            stat.repeated_calls += 1;
            stat.repeated_bytes += data.len() as u64;
        }
    }
    fn end_frame(&mut self) {
        self.frames += 1;
        if !self.frames.is_multiple_of(60) {
            return;
        }
        let [
            mut calls,
            mut bytes,
            mut repeated_calls,
            mut repeated_bytes,
            mut equal_word_bytes,
        ] = [0; 5];
        for (&(offset, size), s) in &self.ranges {
            eprintln!(
                "UNIFORM_RANGE frames={} offset={} size={} calls={} bytes={} repeated_calls={} repeated_bytes={} equal_word_bytes={}",
                self.frames,
                offset,
                size,
                s.calls,
                s.bytes,
                s.repeated_calls,
                s.repeated_bytes,
                s.equal_word_bytes
            );
            calls += s.calls;
            bytes += s.bytes;
            repeated_calls += s.repeated_calls;
            repeated_bytes += s.repeated_bytes;
            equal_word_bytes += s.equal_word_bytes;
        }
        eprintln!(
            "UNIFORM_AUDIT frames={} calls={} bytes={} repeated_calls={} repeated_bytes={} equal_word_bytes={} invalid={}",
            self.frames,
            calls,
            bytes,
            repeated_calls,
            repeated_bytes,
            equal_word_bytes,
            self.invalid
        );
    }
}

// Two fixed, disjoint 48-byte packets. Keep recorded state separate
// until queue_submit2 succeeds. Subsequent recording waits the frame fence.
#[derive(Clone, Copy)]
pub(super) enum Slot {
    Pose = 0,
    Cascades = 1,
}
struct Dedup {
    committed: [Cell<Option<[u8; 48]>>; 2],
    pending: [Cell<Option<[u8; 48]>>; 2],
    report: bool,
    counts: Cell<[u64; 4]>,
    frames: Cell<u64>,
}
impl Dedup {
    fn new(report: bool) -> Self {
        Self {
            committed: Default::default(),
            pending: Default::default(),
            report,
            counts: Cell::new([0; 4]),
            frames: Cell::new(0),
        }
    }
    fn begin(&self) {
        for p in &self.pending {
            p.set(None);
        }
    }
    fn admit(&self, slot: Slot, bytes: [u8; 48]) -> bool {
        let i = slot as usize;
        let previous = self.pending[i].get().or_else(|| self.committed[i].get());
        let write = previous != Some(bytes);
        if write {
            self.pending[i].set(Some(bytes));
        }
        if self.report {
            let mut counts = self.counts.get();
            counts[i * 2 + usize::from(!write)] += 1;
            self.counts.set(counts);
        }
        write
    }
    fn commit(&self) {
        for i in 0..2 {
            if let Some(bytes) = self.pending[i].take() {
                self.committed[i].set(Some(bytes));
            }
        }
    }
    fn end_frame(&self) {
        if !self.report {
            return;
        }
        let frame = self.frames.get() + 1;
        self.frames.set(frame);
        if frame.is_multiple_of(60) {
            let [pose_write, pose_skip, cascade_write, cascade_skip] = self.counts.get();
            eprintln!(
                "UNIFORM_DEDUP frames={frame} pose_write={pose_write} pose_skip={pose_skip} cascade_write={cascade_write} cascade_skip={cascade_skip} skipped_bytes={}",
                48 * (pose_skip + cascade_skip)
            );
        }
    }
}

pub(super) struct Audit {
    ledger: Option<RefCell<Ledger>>,
    dedup: Option<Dedup>,
}
impl Audit {
    pub(super) fn new() -> Self {
        let report = std::env::var("PLUSD_UNIFORM_AUDIT").as_deref() == Ok("1");
        Self {
            ledger: report.then(|| RefCell::new(Ledger::new(crate::pipeline::SCENE_BUFFER_BYTES))),
            dedup: (std::env::var("PLUSD_UNIFORM_DEDUP").as_deref() == Ok("1"))
                .then(|| Dedup::new(report)),
        }
    }
    pub(super) fn begin_submission(&self) {
        if let Some(d) = &self.dedup {
            d.begin();
        }
    }
    pub(super) fn commit_submission(&self) {
        if let Some(d) = &self.dedup {
            d.commit();
        }
    }
    pub(super) fn needs_write(&self, slot: Slot, bytes: [u8; 48]) -> bool {
        self.dedup.as_ref().is_none_or(|d| d.admit(slot, bytes))
    }
    pub(super) unsafe fn write(
        &self,
        device: &ash::Device,
        command: vk::CommandBuffer,
        buffer: vk::Buffer,
        offset: u64,
        bytes: &[u8],
    ) {
        if let Some(state) = &self.ledger {
            state.borrow_mut().observe(offset, bytes);
        }
        // SAFETY: call sites retain original frame-fence, range and usage guarantees.
        unsafe {
            device.cmd_update_buffer(command, buffer, offset, bytes);
        }
    }
    pub(super) fn end_frame(&self) {
        if let Some(state) = &self.ledger {
            state.borrow_mut().end_frame();
        }
        if let Some(d) = &self.dedup {
            d.end_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_counts_only_known_exact_bytes() {
        let mut l = Ledger::new(32);
        let a = [1u32, 2u32, 3u32, 4u32];
        l.observe(0, bytemuck::bytes_of(&a));
        l.observe(0, bytemuck::bytes_of(&a));
        l.observe(4, bytemuck::bytes_of(&[2u32, 9u32]));
        l.observe(0, bytemuck::bytes_of(&a));
        l.observe(0, bytemuck::bytes_of(&a));
        let s = &l.ranges[&(0, 16)];
        assert_eq!(
            (
                s.calls,
                s.bytes,
                s.repeated_calls,
                s.repeated_bytes,
                s.equal_word_bytes
            ),
            (4, 64, 2, 32, 44)
        );
        let s = &l.ranges[&(4, 8)];
        assert_eq!((s.repeated_calls, s.equal_word_bytes), (0, 4));
    }
    #[test]
    fn signed_zero_and_invalid_intervals_do_not_masquerade_as_equal() {
        let mut l = Ledger::new(16);
        l.observe(0, bytemuck::bytes_of(&0f32));
        l.observe(0, bytemuck::bytes_of(&(-0f32)));
        assert_eq!(l.ranges[&(0, 4)].repeated_calls, 0);
        l.observe(0, bytemuck::bytes_of(&(-0f32)));
        assert_eq!(l.ranges[&(0, 4)].repeated_calls, 1);
        l.observe(16, &[1, 2, 3, 4]);
        assert_eq!(l.invalid, 1);
        l.observe(0, bytemuck::bytes_of(&(-0f32)));
        assert_eq!(l.ranges[&(0, 4)].repeated_calls, 1);
    }
}

#[cfg(test)]
#[test]
fn dedup_only_trusts_successfully_submitted_exact_packet_until_new_generation() {
    let d = Dedup::new(true);
    let a = [0u8; 48];
    let mut b = a;
    b[3] = 128; // signed zero / different byte
    d.begin();
    assert!(d.admit(Slot::Pose, a));
    d.begin(); // aborted recording does not publish
    assert!(d.admit(Slot::Pose, a));
    d.commit();
    d.begin();
    assert!(!d.admit(Slot::Pose, a));
    assert!(d.admit(Slot::Cascades, a));
    d.commit();
    d.begin();
    assert!(d.admit(Slot::Pose, b));
    d.begin(); // abort changed packet; original still valid
    assert!(!d.admit(Slot::Pose, a));
    assert!(!d.admit(Slot::Cascades, a));
    let fresh = Dedup::new(false);
    assert!(fresh.admit(Slot::Pose, a));
    assert!(fresh.admit(Slot::Cascades, a));
}
