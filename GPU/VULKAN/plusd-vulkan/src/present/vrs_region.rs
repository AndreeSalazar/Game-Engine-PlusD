//! Artist-authored rate mask. Unknown/edge cells default to full rate.
use super::{CameraData, FrameImage, MemoryInfo, PlanarTarget, Pool, Terrain};
use crate::Error;
use ash::vk;
fn guarded(width: u32, height: u32, input: &[u8]) -> Option<Vec<u8>> {
    let n = (width as usize).checked_mul(height as usize)?;
    if n != input.len()
        || width == 0
        || height == 0
        || n > 1_000_000
        || input.iter().any(|v| !matches!(v, 0 | 5))
    {
        return None;
    }
    let mut out = vec![0; n];
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            // Protect at least one neighboring 16x16 tile at every boundary.
            let all = (y - 1..=y + 1)
                .all(|j| (x - 1..=x + 1).all(|i| input[(j * width + i) as usize] == 5));
            if all {
                out[(y * width + x) as usize] = 5;
            }
        }
    }
    Some(out)
}
pub(super) fn load(
    device: &ash::Device,
    memory: MemoryInfo,
    pool: &Pool,
    queue: vk::Queue,
    extent: vk::Extent2D,
) -> Result<Option<FrameImage>, Error> {
    let rate = vk::Extent2D {
        width: extent.width.div_ceil(16),
        height: extent.height.div_ceil(16),
    };
    let expected = u64::from(rate.width) * u64::from(rate.height);
    let path = std::env::var_os("PLUSD_VRS_REGION_MASK");
    let input = path.and_then(|p| {
        let p = std::path::PathBuf::from(p);
        std::fs::metadata(&p)
            .ok()
            .filter(|m| m.is_file() && m.len() == expected && expected <= 1_000_000)?;
        std::fs::read(p).ok().filter(|b| b.len() as u64 == expected)
    });
    let Some(mask) = input
        .as_deref()
        .and_then(|b| guarded(rate.width, rate.height, b))
    else {
        eprintln!("VRS_REGION fallback 1x1: absent or invalid mask");
        return Ok(None);
    };
    let coarse = mask.iter().filter(|&&x| x == 5).count();
    eprintln!(
        "VRS_REGION mask {}x{} coarse={} full={} guard=1",
        rate.width,
        rate.height,
        coarse,
        mask.len() - coarse
    );
    Ok(Some(FrameImage::upload_rate_image(
        device, memory, pool, queue, rate, &mask,
    )?))
}
#[derive(Default)]
pub(super) enum AnchorState {
    #[default]
    New,
    Pinned(CameraData, Vec<u64>, bool),
    Invalid,
}
fn static_casters(t: &Terrain) -> bool {
    t.mesh.shadow_reusable
        && t.mesh.index_window.is_none()
        && t.layers
            .values()
            .filter(|m| m.visible)
            .all(|m| m.shadow_static && m.index_window.is_none())
        && t.eyes.is_none()
        && t.fracture_poses.is_none()
        && t.fracture_rigid.is_none()
        && t.fracture_rolls.is_none()
}
impl PlanarTarget {
    pub(super) fn rate_attachment(
        &self,
        t: &Terrain,
        camera: &CameraData,
        stable: bool,
        revoked: bool,
    ) -> Option<vk::RenderingFragmentShadingRateAttachmentInfoKHR<'static>> {
        let image = self.region.as_ref()?;
        let mut state = self.region_anchor.borrow_mut();
        let ids = || {
            std::iter::once(t.mesh.shadow_id)
                .chain(t.layers.values().filter(|m| m.visible).map(|m| m.shadow_id))
        };
        if !static_casters(t) {
            if !matches!(*state, AnchorState::Invalid) {
                eprintln!("VRS_REGION rejected dynamic or unknown casters");
            }
            *state = AnchorState::Invalid;
            return None;
        }
        match &mut *state {
            AnchorState::New => {
                *state = AnchorState::Pinned(*camera, ids().collect(), false);
                eprintln!("VRS_REGION anchored; first frame 1x1");
                return None;
            }
            AnchorState::Pinned(old, old_ids, used)
                if !revoked && stable && *old == *camera && old_ids.iter().copied().eq(ids()) =>
            {
                if !*used {
                    eprintln!("VRS_REGION used guarded attachment");
                    *used = true;
                }
            }
            AnchorState::Pinned(..) => {
                *state = AnchorState::Invalid;
                eprintln!("VRS_REGION revoked by scene/light/clock/camera; fallback 1x1");
                return None;
            }
            AnchorState::Invalid => return None,
        }
        Some(
            vk::RenderingFragmentShadingRateAttachmentInfoKHR::default()
                .image_view(image.view)
                .image_layout(vk::ImageLayout::FRAGMENT_SHADING_RATE_ATTACHMENT_OPTIMAL_KHR)
                .shading_rate_attachment_texel_size(vk::Extent2D {
                    width: 16,
                    height: 16,
                }),
        )
    }
}
#[test]
fn guard_protects_edges_and_unknown() {
    let mut input = vec![5; 25];
    let m = guarded(5, 5, &input).unwrap();
    assert_eq!(m.iter().filter(|&&v| v == 5).count(), 9);
    input[12] = 0;
    assert!(guarded(5, 5, &input).unwrap().iter().all(|&v| v == 0));
    input[12] = 9;
    assert!(guarded(5, 5, &input).is_none());
    assert!(guarded(4, 5, &input).is_none());
}
