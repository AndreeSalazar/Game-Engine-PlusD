//! Diagnostic mirror of recorded scene uniform updates, not a GPU readback.
//! Tracks words across overlapping ranges; the first write is deliberately unknown.
//! No commands or barriers are skipped; normal mode allocates no mirror.
use ash::vk;
use std::{cell::RefCell, collections::BTreeMap};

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

pub(super) struct Audit(RefCell<Option<Ledger>>);
impl Audit {
    pub(super) fn new() -> Self {
        Self(RefCell::new(
            (std::env::var("PLUSD_UNIFORM_AUDIT").as_deref() == Ok("1"))
                .then(|| Ledger::new(crate::pipeline::SCENE_BUFFER_BYTES)),
        ))
    }
    pub(super) unsafe fn write(
        &self,
        device: &ash::Device,
        command: vk::CommandBuffer,
        buffer: vk::Buffer,
        offset: u64,
        bytes: &[u8],
    ) {
        if let Some(state) = self.0.borrow_mut().as_mut() {
            state.observe(offset, bytes);
        }
        // SAFETY: call sites retain original frame-fence, range and usage guarantees.
        unsafe {
            device.cmd_update_buffer(command, buffer, offset, bytes);
        }
    }
    pub(super) fn end_frame(&self) {
        if let Some(state) = self.0.borrow_mut().as_mut() {
            state.end_frame();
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
