//! Opt-in temporal source cache. Never trust camera continuity alone.
use super::{CameraData, FrameImage, Pipeline, Present};
use ash::vk;
use std::cell::Cell;

pub(super) fn compact_radiance_tiles(mask: &[u8]) -> (Vec<u8>, u32) {
    let mut list = vec![0; mask.len()];
    let mut count = 0u32;
    for (index, texel) in mask.as_chunks::<4>().0.iter().enumerate() {
        if texel[0] >= 128 {
            let start = count as usize * 4;
            list[start..start + 4].copy_from_slice(&(index as u32).to_le_bytes());
            count += 1;
        }
    }
    (list, count)
}
#[cfg(test)]
#[test]
fn radiance_tile_list_keeps_original_ids() {
    let (list, n) = compact_radiance_tiles(&[255, 0, 0, 0, 0, 0, 0, 0, 128, 0, 0, 0, 127, 0, 0, 0]);
    assert_eq!(n, 2);
    assert_eq!(&list[..8], &[0, 0, 0, 0, 2, 0, 0, 0]);
    assert_eq!(compact_radiance_tiles(&[0; 4]).1, 0);
}
pub(super) struct RadiancePointCache {
    pub(super) prepare: Pipeline,
    pub(super) image: FrameImage,
    pub(super) _hint: FrameImage,
    pub(super) compact_count: Option<u32>,
    pub(super) temporal: Option<TemporalState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Key {
    camera: [[u32; 4]; 4],
    daylight: [u32; 5],
    receiver: [[u32; 4]; 3],
    level: u32,
    exact_zero: bool,
}
impl Key {
    pub(super) fn new(
        camera: CameraData,
        daylight: [u32; 5],
        receiver: [[f32; 4]; 3],
        level: f32,
        exact_zero: bool,
    ) -> Self {
        Self {
            camera: camera.map(|v| v.map(f32::to_bits)),
            daylight,
            receiver: receiver.map(|v| v.map(f32::to_bits)),
            level: level.to_bits(),
            exact_zero,
        }
    }
}

fn reuse_once(
    previous: Option<Key>,
    current: Option<Key>,
    shadow_reused: bool,
    history_valid: bool,
) -> bool {
    history_valid && shadow_reused && current.is_some() && previous == current
}

pub(super) struct TemporalState {
    pub(super) previous_light: FrameImage,
    key: Cell<Option<Key>>,
    counts: Cell<[u64; 2]>,
}
impl TemporalState {
    pub(super) fn new(previous_light: FrameImage) -> Self {
        Self {
            previous_light,
            key: Cell::new(None),
            counts: Cell::new([0; 2]),
        }
    }
    pub(super) fn fresh(&self) -> bool {
        self.key.get().is_some()
    }
    fn choose(&self, current: Option<Key>, shadow_reused: bool, history_valid: bool) -> bool {
        let reuse = reuse_once(self.key.take(), current, shadow_reused, history_valid);
        // A reuse consumes the ticket; next frame must refresh so the
        // existing HDR and geometry history still describe the cached frame.
        if !reuse {
            self.key.set(current);
        }
        let mut counts = self.counts.get();
        counts[usize::from(reuse)] += 1;
        self.counts.set(counts);
        if (counts[0] + counts[1]).is_multiple_of(60) {
            eprintln!(
                "RADIANCE_TEMPORAL {} refreshes, {} certified frame attempts",
                counts[0], counts[1]
            );
        }
        reuse
    }
}

impl<W> Present<W> {
    pub(super) fn prepare_radiance(
        &self,
        command: vk::CommandBuffer,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
        compose_params: &mut [f32; 27],
        temporal_key: Option<Key>,
        shadow_reused: bool,
    ) {
        let Some(cache) = self
            .terrain
            .as_ref()
            .and_then(|t| t.frame.radiance_points.as_ref())
        else {
            return;
        };
        if self.material_view != 0
            || self.night_vision_amount != 0.0
            || self.compose_coverage != 0
            || self.compose_profile != 0
            || self.show_scene_motion != 0
        {
            if let Some(temporal) = &cache.temporal {
                temporal.key.set(None);
            }
            return;
        }
        if let Some(temporal) = &cache.temporal
            // A cleared previous frame may have undefined history texels.
            && temporal.choose(temporal_key, shadow_reused, compose_params[1] > 0.5)
        {
            compose_params[22] += 524288.0 + 1048576.0;
            return;
        }
        let mut packet = *compose_params;
        packet[5] = 30.0;
        if let Some(count) = cache.compact_count {
            packet[5] = 31.0;
            packet[9] = self.swapchain.extent().width as f32;
            packet[10] = self.swapchain.extent().height as f32;
            packet[11] = count as f32;
        }
        cache.image.color_transition(command, false);
        let target = [attachment
            .image_view(cache.image.view)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.0; 4] },
            })];
        let prepare_info = info.color_attachments(&target);
        unsafe {
            self.device.cmd_begin_rendering(command, &prepare_info);
        }
        cache.prepare.draw(
            command,
            self.swapchain.extent(),
            &self.actor_walk,
            &packet,
            &self.daylight,
            None,
        );
        unsafe {
            self.device.cmd_end_rendering(command);
        }
        cache.image.color_transition(command, true);
        compose_params[22] += 524288.0;
    }
}

#[cfg(test)]
#[test]
fn temporal_requires_identical_key_and_reused_shadow_and_consumes_ticket() {
    let a = Key::new([[0.; 4]; 4], [0; 5], [[0.; 4]; 3], f32::NEG_INFINITY, false);
    assert!(reuse_once(Some(a), Some(a), true, true));
    assert!(!reuse_once(Some(a), Some(a), true, false));
    assert!(!reuse_once(Some(a), Some(a), false, true));
    assert!(!reuse_once(None, Some(a), true, true));
    assert!(!reuse_once(Some(a), None, true, true));
    let mut variants = [a; 5];
    variants[0].camera[0][0] = (-0.0f32).to_bits();
    variants[1].daylight[0] = 1;
    variants[2].receiver[0][0] = 1;
    variants[3].level = 0;
    variants[4].exact_zero = true;
    for b in variants {
        assert!(!reuse_once(Some(a), Some(b), true, true));
    }
}
