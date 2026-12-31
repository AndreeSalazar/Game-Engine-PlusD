//! Current-frame smoke behind a single glass slab: transparent HDR layer,
//! no swapchain copy or temporal accumulation. Foreground sprites retain
//! their original draw and are split only where the pane actually draws.
use super::{
    CameraData, Error, FrameImage, GlassPane, HDR, MemoryInfo, Pipeline, Present, SmokeTrail,
};
use ash::vk;

pub(super) struct SmokePaneLayer {
    pipeline: Pipeline,
    pub(super) color: FrameImage,
    extent: vk::Extent2D,
}
impl SmokePaneLayer {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        geometry: vk::ImageView,
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        let color = FrameImage::new(device, memory, extent, HDR)?;
        let pipeline = Pipeline::new_smoke_pane_bake(device, HDR, geometry, probe)?;
        eprintln!(
            "GLASS_SMOKE_LAYER ready {}x{}: current premultiplied HDR",
            extent.width, extent.height
        );
        Ok(Self {
            pipeline,
            color,
            extent,
        })
    }
}

fn packet(
    camera: &CameraData,
    trail: SmokeTrail,
    pane: Option<GlassPane>,
    bake: bool,
) -> [[f32; 4]; 8] {
    // The existing smoke branch has no shelter/tint API. Its unused shelter
    // scalars carry yaw and slab geometry; the last vec4 extends the shared
    // particle packet to the core Vulkan guaranteed 128-byte push limit.
    let [x, y, z] = trail.origin;
    let mut forward = camera[3];
    forward[3] = trail.seconds;
    let mut p = [
        camera[0],
        camera[1],
        camera[2],
        forward,
        [x, y, z, 0.],
        [0.19, 0.20, 0.23, 0.],
        [
            trail.radius,
            trail.strength,
            f32::from(trail.probe_lighting),
            -2.,
        ],
        [0.; 4],
    ];
    if let Some(g) = pane {
        p[4][3] = g.yaw;
        p[5] = [g.center[0], g.center[1], g.center[2], g.thickness];
        p[6][3] = if bake { -4. } else { -3. };
        p[7] = [g.half_size[0], g.half_size[1], g.ior, 0.];
    }
    p
}

impl<W> Present<W> {
    /// Record the background layer while geometry is sampled and before any
    /// swapchain rendering. Even an inactive descriptor gets a valid layout.
    pub(super) fn record_glass_smoke(
        &self,
        command: vk::CommandBuffer,
        camera: Option<&CameraData>,
    ) -> bool {
        let Some(t) = &self.terrain else { return false };
        let Some(layer) = &t.frame.glass_smoke else {
            return false;
        };
        let (Some(cam), Some(pane), Some(trail)) =
            (camera, self.active_glass_pane(), t.smoke_trail)
        else {
            layer.color.prepare_history(command);
            return false;
        };
        layer.color.color_transition(command, false);
        let attachments = [vk::RenderingAttachmentInfo::default()
            .image_view(layer.color.view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.; 4] },
            })];
        let render = vk::RenderingInfo::default()
            .render_area(vk::Rect2D::default().extent(layer.extent))
            .layer_count(1)
            .color_attachments(&attachments);
        // SAFETY: the independent HDR target is in color attachment layout,
        // the geometry input is sampled, and the draw has no depth attachment.
        unsafe {
            self.device.cmd_begin_rendering(command, &render);
            self.device.cmd_set_viewport(
                command,
                0,
                &[vk::Viewport::default()
                    .width(layer.extent.width as f32)
                    .height(layer.extent.height as f32)
                    .max_depth(1.)],
            );
            self.device
                .cmd_set_scissor(command, 0, &[vk::Rect2D::default().extent(layer.extent)]);
        }
        layer.pipeline.draw_smoke_particles(
            command,
            &packet(cam, trail, Some(pane), true),
            SmokeTrail::INSTANCES,
        );
        unsafe { self.device.cmd_end_rendering(command) };
        layer.color.color_transition(command, true);
        true
    }

    pub(super) fn record_smoke_trail(
        &self,
        command: vk::CommandBuffer,
        camera: &CameraData,
        baked: bool,
    ) {
        let Some(t) = &self.terrain else { return };
        let (Some(particles), Some(trail)) = (&t.frame.snow, t.smoke_trail) else {
            return;
        };
        let pane = baked.then(|| self.active_glass_pane()).flatten();
        particles.draw_smoke_particles(
            command,
            &packet(camera, trail, pane, false),
            SmokeTrail::INSTANCES,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_keeps_existing_smoke_clock_and_flags() {
        let camera = [[1., 2., 3., 4.]; 4];
        let t = SmokeTrail {
            origin: [1., 2., 3.],
            radius: 0.7,
            seconds: 1.2,
            strength: 0.8,
            probe_lighting: true,
        };
        let g = GlassPane {
            center: [0., 1.4, 2.],
            half_size: [0.5, 1.],
            yaw: 0.2,
            ior: 1.5,
            thickness: 0.12,
            absorption: [0.2; 3],
        };
        let plain = packet(&camera, t, None, false);
        let front = packet(&camera, t, Some(g), false);
        let back = packet(&camera, t, Some(g), true);
        assert_eq!(plain[6], [0.7, 0.8, 1., -2.]);
        assert_eq!(&plain[..4], &front[..4]);
        assert_eq!(front[3][3], 1.2);
        assert_eq!(&front[4][..3], &t.origin);
        assert_eq!(front[4][3], g.yaw);
        assert_eq!(front[5], [0., 1.4, 2., 0.12]);
        assert_eq!(front[7], [0.5, 1., 1.5, 0.]);
        assert_eq!(front[6][3], -3.);
        assert_eq!(back[6][3], -4.);
        assert_eq!(std::mem::size_of_val(&back), 128);
        for i in 0..8 {
            if i != 6 {
                assert_eq!(front[i], back[i]);
            }
        }
    }

    #[test]
    fn split_transmittance_preserves_opacity_during_slab_crossing() {
        for alpha in [0.003_f64, 0.12, 0.5, 0.98, 1.] {
            for i in 0..101 {
                let back = f64::from(i) / 100.;
                let split = |f: f64| {
                    if f == 0. {
                        0.
                    } else {
                        1. - (1. - alpha).powf(f)
                    }
                };
                let recombined = 1. - (1. - split(back)) * (1. - split(1. - back));
                assert!((recombined - alpha).abs() < 1e-12);
            }
        }
    }
}
