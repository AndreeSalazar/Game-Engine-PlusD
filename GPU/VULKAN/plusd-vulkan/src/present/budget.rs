//! Optional VK_EXT_memory_budget samples. Development diagnostics only.
use ash::vk::{self, Handle};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::time::Instant;

const EVERY: u64 = 8;
const MAX_SAMPLES: u64 = 100_000;
fn sampled(frame: u64) -> bool {
    frame == 1 || (frame != 0 && frame.is_multiple_of(EVERY))
}
pub(super) struct BudgetTrace {
    writer: BufWriter<File>,
    start: Instant,
    samples: u64,
    submitted: u64,
    failed: bool,
}
impl BudgetTrace {
    pub(super) fn new(enabled: bool) -> Option<Self> {
        if !enabled {
            return None;
        }
        let path = std::path::PathBuf::from(std::env::var_os("PLUSD_VK_BUDGET_TRACE")?);
        if !path.is_absolute() {
            eprintln!("PlusD budget trace: absolute new path required");
            return None;
        }
        let file = match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("PlusD budget trace: {e}");
                return None;
            }
        };
        let mut writer = BufWriter::new(file);
        if writeln!(
            writer,
            "sample,time_us,phase,frame,device,heap,flags,size,budget,usage"
        )
        .and_then(|_| writer.flush())
        .is_err()
        {
            eprintln!("PlusD budget trace: invalid header");
            return None;
        }
        Some(Self {
            writer,
            start: Instant::now(),
            samples: 0,
            submitted: 0,
            failed: false,
        })
    }
    pub(super) fn sample(
        &mut self,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
        phase: &str,
        frame: u64,
    ) {
        if self.failed || self.samples >= MAX_SAMPLES {
            return;
        }
        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let properties = {
            let mut props = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
            // SAFETY: the chosen physical device belongs to this live instance, extension
            // was advertised and enabled, and the output chain is valid for this call.
            unsafe { instance.get_physical_device_memory_properties2(physical, &mut props) };
            props.memory_properties
        };
        let count = properties.memory_heap_count as usize;
        if !(1..=vk::MAX_MEMORY_HEAPS).contains(&count) {
            self.failed = true;
            eprintln!("PlusD budget trace: invalid heap count");
            return;
        }
        if (0..count).any(|i| budget.heap_budget[i] > properties.memory_heaps[i].size) {
            self.failed = true;
            eprintln!("PlusD budget trace: driver returned budget above heap size");
            return;
        }
        self.samples += 1;
        let seq = self.samples;
        let elapsed = self.start.elapsed().as_micros();
        for i in 0..count {
            let h = properties.memory_heaps[i];
            if writeln!(
                self.writer,
                "{seq},{elapsed},{phase},{frame},{},{i},{},{},{},{}",
                device.handle().as_raw(),
                h.flags.as_raw(),
                h.size,
                budget.heap_budget[i],
                budget.heap_usage[i]
            )
            .is_err()
            {
                self.failed = true;
                eprintln!("PlusD budget trace: write failed");
                return;
            }
        }
        if self.writer.flush().is_err() {
            self.failed = true;
            eprintln!("PlusD budget trace: flush failed");
        }
    }
    pub(super) fn phase(
        &mut self,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
        phase: &str,
    ) {
        self.sample(instance, physical, device, phase, self.submitted);
    }
    pub(super) fn before(
        &mut self,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
    ) {
        let frame = self.submitted.saturating_add(1);
        if sampled(frame) {
            self.sample(instance, physical, device, "before_record", frame);
        }
    }
    pub(super) fn submitted(&mut self) {
        self.submitted = self.submitted.saturating_add(1);
    }
    pub(super) fn after(
        &mut self,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
    ) {
        let frame = self.submitted;
        if sampled(frame) {
            self.sample(instance, physical, device, "after_present", frame);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_sampling_cadence() {
        assert_eq!(
            (0..=25).filter(|&f| sampled(f)).collect::<Vec<_>>(),
            vec![1, 8, 16, 24]
        );
    }
}
