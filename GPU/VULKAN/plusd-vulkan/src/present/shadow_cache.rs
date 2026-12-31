//! Exact reuse of the completed directional depth images. No stale pose or
//! time-dependent geometry is admitted; this is not a static/dynamic split yet.
use super::{CameraData, Terrain};

#[derive(PartialEq, Clone, Debug)]
pub(super) struct Stamp {
    cameras: [CameraData; 3],
    actor: [f32; 7],
    daylight: [u32; 5],
    casters: Vec<(u64, Option<(u32, u32)>)>,
}
impl Stamp {
    pub(super) fn for_scene(
        t: &Terrain,
        cameras: [CameraData; 3],
        actor: [f32; 7],
        daylight: [u32; 5],
    ) -> Option<Self> {
        if !t.frame.shadow_reuse
            || t.local_shadow.is_some()
            || t.winter_footprints.is_some()
            || t.fracture_poses.is_some()
            || t.fracture_rigid.is_some()
            || t.fracture_rolls.is_some()
            || t.eyes.is_some()
            || actor[4] < 0.0
            || !t.mesh.shadow_reusable
        {
            return None;
        }
        let mut casters = vec![(t.mesh.shadow_id, t.mesh.index_window)];
        for layer in t.layers.values().filter(|l| {
            l.visible && !matches!(l.lvc_role, Some(crate::scene::LvcRole::Incoming(_)))
        }) {
            if !layer.shadow_reusable {
                return None;
            }
            casters.push((layer.shadow_id, layer.index_window));
        }
        Some(Self {
            cameras,
            actor,
            daylight,
            casters,
        })
    }
}
/// Each directional image has independent projection. Common inputs must
/// still agree exactly: any geometry, pose or light change invalidates all.
pub(super) fn cascade_hits(
    previous: Option<&Stamp>,
    current: Option<&Stamp>,
    regional: bool,
) -> [bool; 3] {
    let (Some(a), Some(b)) = (previous, current) else {
        return [false; 3];
    };
    if !regional {
        return [a == b; 3];
    }
    if a.actor.map(f32::to_bits) != b.actor.map(f32::to_bits)
        || a.daylight != b.daylight
        || a.casters != b.casters
    {
        return [false; 3];
    }
    std::array::from_fn(|i| {
        a.cameras[i].map(|r| r.map(f32::to_bits)) == b.cameras[i].map(|r| r.map(f32::to_bits))
    })
}
pub(super) fn observe(previous: Option<&Stamp>, current: Option<&Stamp>) -> [bool; 3] {
    let regional = std::env::var("PLUSD_SHADOW_CASCADE_CACHE").as_deref() == Ok("1");
    let mask = cascade_hits(previous, current, regional);
    if std::env::var("PLUSD_SHADOW_CASCADE_TRACE").as_deref() == Ok("1") {
        eprintln!(
            "LVC_SHADOW_CADENCE near={} mid={} far={}",
            u8::from(mask[0]),
            u8::from(mask[1]),
            u8::from(mask[2])
        );
    }
    mask
}
#[derive(PartialEq, Clone, Debug)]
pub(super) struct StaticStamp {
    camera: CameraData,
    daylight: [u32; 5],
    casters: Vec<(u64, Option<(u32, u32)>)>,
}
// Initial admission heuristic: copying depth only pays for a meaningful static
// majority. It is a conservative eligibility rule, not a measured universal cost model.
fn worthwhile(static_indices: u64, dynamic_indices: u64) -> bool {
    static_indices >= 36_000 && static_indices >= dynamic_indices.saturating_mul(2)
}
impl StaticStamp {
    pub(super) fn for_cascade(t: &Terrain, camera: CameraData, daylight: [u32; 5]) -> Option<Self> {
        if t.frame.static_depth.is_none()
            || t.winter_footprints.is_some()
            || t.eyes.is_some()
            || t.fracture_poses.is_some()
            || t.fracture_rigid.is_some()
            || t.fracture_rolls.is_some()
        {
            return None;
        }
        let mut casters = Vec::new();
        let mut counts = [0u64; 2];
        for mesh in std::iter::once(&t.mesh).chain(t.layers.values().filter(|l| {
            l.visible && !matches!(l.lvc_role, Some(crate::scene::LvcRole::Incoming(_)))
        })) {
            counts[usize::from(mesh.shadow_static)] +=
                u64::from(mesh.index_window.map_or(mesh.count, |(_, c)| c));
            if mesh.shadow_static {
                casters.push((mesh.shadow_id, mesh.index_window));
            }
        }
        worthwhile(counts[1], counts[0]).then_some(Self {
            camera,
            daylight,
            casters,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copy_admission_requires_large_static_majority() {
        assert!(worthwhile(709_186 * 3, 90_327 * 3));
        assert!(!worthwhile(91_000 * 3, 400_494 * 3));
        assert!(!worthwhile(12, 0));
    }
    #[test]
    fn static_stamp_only_tracks_immutable_casters_and_projection() {
        let a = StaticStamp {
            camera: [[0.; 4]; 4],
            daylight: [0; 5],
            casters: vec![(1, None)],
        };
        assert_eq!(a, a.clone());
        let mut b = a.clone();
        b.camera[0][0] = 1.0;
        assert_ne!(a, b);
        let mut b = a.clone();
        b.casters.push((2, None));
        assert_ne!(a, b);
        let mut b = a.clone();
        b.casters[0].1 = Some((0, 3));
        assert_ne!(a, b);
    }
    #[test]
    fn identical_inputs_reuse_but_pose_light_and_caster_changes_invalidate() {
        let a = Stamp {
            cameras: [[[0.; 4]; 4]; 3],
            actor: [0.; 7],
            daylight: [0; 5],
            casters: vec![(1, None)],
        };
        assert_eq!(a, a.clone());
        let mut b = a.clone();
        b.actor[4] = 0.1;
        assert_ne!(a, b);
        let mut b = a.clone();
        b.daylight[0] = 1;
        assert_ne!(a, b);
        let mut b = a.clone();
        b.cameras[0][0][0] = 0.1;
        assert_ne!(a, b);
        let mut b = a.clone();
        b.casters[0].0 = 2;
        assert_ne!(a, b);
        let mut b = a.clone();
        b.casters[0].1 = Some((0, 3));
        assert_ne!(a, b);
    }
    #[test]
    fn individual_cascades_are_reused_only_with_matching_projections() {
        let a = Stamp {
            cameras: [[[0.; 4]; 4]; 3],
            actor: [0.; 7],
            daylight: [0; 5],
            casters: vec![(1, None)],
        };
        let mut b = a.clone();
        b.cameras[0][0][0] = 0.01;
        assert_eq!(cascade_hits(Some(&a), Some(&b), true), [false, true, true]);
        assert_eq!(cascade_hits(Some(&a), Some(&b), false), [false; 3]);
        b.cameras[1][2][1] = 0.2;
        assert_eq!(cascade_hits(Some(&a), Some(&b), true), [false, false, true]);
        b.daylight[1] = 1;
        assert_eq!(cascade_hits(Some(&a), Some(&b), true), [false; 3]);
        b = a.clone();
        b.casters[0].1 = Some((0, 3));
        assert_eq!(cascade_hits(Some(&a), Some(&b), true), [false; 3]);
        b = a.clone();
        b.actor[4] = 0.25;
        assert_eq!(cascade_hits(Some(&a), Some(&b), true), [false; 3]);
        assert_eq!(cascade_hits(None, Some(&a), true), [false; 3]);
    }
}
