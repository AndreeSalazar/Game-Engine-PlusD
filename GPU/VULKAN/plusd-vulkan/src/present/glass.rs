//! Opt-in single vertical rectangular dielectric slab, not a generic mesh material.
use super::{CameraData, Present};
use crate::Error;
use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPane {
    pub center: [f32; 3],
    pub half_size: [f32; 2],
    pub yaw: f32,
    pub ior: f32,
    pub thickness: f32,
    /// Beer-Lambert absorption coefficients per metre, linear RGB.
    pub absorption: [f32; 3],
}
impl GlassPane {
    pub fn valid(self) -> bool {
        self.center
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 4096.0)
            && self.half_size.iter().all(|v| (0.05..=32.0).contains(v))
            && (-std::f32::consts::PI..=std::f32::consts::PI).contains(&self.yaw)
            && (1.0..=2.5).contains(&self.ior)
            && (0.001..=0.25).contains(&self.thickness)
            && self.absorption.iter().all(|v| (0.0..=16.0).contains(v))
    }
    fn packet(self, camera: &CameraData, delta: bool, planar: bool, smoke: bool) -> [f32; 27] {
        let mut p = [0.; 27];
        p[..3].copy_from_slice(&self.center);
        p[3..5].copy_from_slice(&self.half_size);
        p[5] = self.ior;
        p[6] = self.thickness;
        p[7..9].copy_from_slice(&self.absorption[..2]);
        p[25] = self.absorption[2];
        p[26] = self.yaw;
        for (i, row) in camera.iter().enumerate() {
            p[9 + i * 4..13 + i * 4].copy_from_slice(row);
        }
        // The glass shader does not consume camera.up.w (near plane).
        // Exact integer bits: only current-frame producers, no history.
        p[20] = f32::from(u8::from(planar) | (u8::from(smoke) << 1));
        p[24] = f32::from(delta);
        p
    }
}
impl<W> Present<W> {
    /// Select the opt-in pipeline before creating scene resources.
    pub fn configure_glass(&mut self, enabled: bool) {
        self.glass_enabled = enabled;
    }
    /// One bounded pane. Requires configure_glass(true) or PLUSD_GLASS_PANE=1 before scene upload.
    /// It uses only current-frame HDR/depth; it is never published into history.
    pub fn set_glass_pane(&mut self, value: Option<GlassPane>) -> Result<(), Error> {
        if value.is_some_and(|pane| !pane.valid()) {
            return Err(Error::Unsupported("invalid glass pane"));
        }
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("glass without scene"))?;
        if value.is_some() && terrain.frame.glass_pipeline.is_none() {
            return Err(Error::Unsupported("glass pipeline not enabled"));
        }
        terrain.glass_pane = value;
        Ok(())
    }
    pub(super) fn active_glass_pane(&self) -> Option<GlassPane> {
        if self.material_view != 0
            || self.compose_coverage != 0
            || self.compose_profile != 0
            || self.night_vision_amount != 0.0
        {
            return None;
        }
        let t = self.terrain.as_ref()?;
        t.frame.glass_pipeline.as_ref()?;
        t.glass_pane
    }
    pub(super) fn record_glass(
        &self,
        command: vk::CommandBuffer,
        camera: &CameraData,
        planar: bool,
        smoke: bool,
    ) {
        let Some(t) = &self.terrain else {
            return;
        };
        let (Some(pipe), Some(pane)) = (&t.frame.glass_pipeline, self.active_glass_pane()) else {
            return;
        };
        let packet = pane.packet(
            camera,
            t.frame.path_frame.is_some() && crate::cine_path_filter::frame_delta(),
            planar,
            smoke,
        );
        pipe.draw(
            command,
            self.swapchain.extent(),
            &[0.; 7],
            &packet,
            &self.daylight,
            None,
        );
    }
}
#[cfg(test)]
#[test]
fn slab_packet_is_bounded_and_exact() {
    let p = GlassPane {
        center: [0., 1., 2.],
        half_size: [1., 1.],
        yaw: 0.3,
        ior: 1.5,
        thickness: 0.12,
        absorption: [0.2, 0.4, 0.6],
    };
    assert!(p.valid());
    assert!(!GlassPane { thickness: 0., ..p }.valid());
    assert!(!GlassPane { ior: f32::NAN, ..p }.valid());
    assert!(
        !GlassPane {
            absorption: [-1., 0., 0.],
            ..p
        }
        .valid()
    );
    assert!(!GlassPane { yaw: 4., ..p }.valid());
    let data = p.packet(&[[1.; 4]; 4], true, true, false);
    assert_eq!(data[20], 1.);
    for (planar, smoke, expected) in [
        (false, false, 0.),
        (true, false, 1.),
        (false, true, 2.),
        (true, true, 3.),
    ] {
        let flags = p.packet(&[[1.; 4]; 4], true, planar, smoke);
        assert_eq!(flags[20], expected);
        for i in (0..27).filter(|&i| i != 20) {
            assert_eq!(data[i], flags[i]);
        }
    }
    assert_eq!(data[5], 1.5);
    assert_eq!(data[24], 1.);
    assert_eq!(data[25], 0.6);
    assert_eq!(data[26], 0.3);
}
