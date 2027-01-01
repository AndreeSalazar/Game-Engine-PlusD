//! Swapchain lifecycle and coordinated extent-dependent resources.
#[cfg(feature = "preview")]
use super::{DEPTH_FORMAT, FrameImage, Pipeline, SceneFrame, post_bloom, spatial_scale};
use super::{Error, Present, Swapchain, Sync, needs_rebuild};

impl<W> Present<W> {
    /// Recrea la swapchain para un tamaño nuevo. Un tamaño cero suspende el
    /// dibujo sin destruir nada, para que restaurar la ventana sea barato.
    pub fn resize(&mut self, size: [u32; 2]) -> Result<(), Error> {
        self.reconfigure(size, false)
    }

    /// Recupera una surface invalidada incluso si su tamaño no cambió.
    /// Un tamaño cero suspende el dibujo hasta la próxima restauración.
    pub fn recover_out_of_date(&mut self, size: [u32; 2]) -> Result<(), Error> {
        self.reconfigure(size, true)
    }

    fn reconfigure(&mut self, size: [u32; 2], invalidated: bool) -> Result<(), Error> {
        let rebuild = needs_rebuild(self.size, size, invalidated);
        self.size = size;
        if rebuild { self.recreate() } else { Ok(()) }
    }

    /// Fuerza la recreación conservando el tamaño actual (por `OutOfDate`).
    pub fn recreate(&mut self) -> Result<(), Error> {
        if self.size.contains(&0) {
            return Ok(());
        }
        // SAFETY: se espera a que no quede trabajo en vuelo antes de retirar la
        // swapchain anterior.
        self.sync.device_idle()?;
        #[cfg(feature = "preview")]
        if let Some(timer) = &mut self.timer {
            timer.audit_discontinuity(self.timing_pending);
        }
        if let Some(trace) = &mut self.budget_trace {
            trace.phase(&self.instance, self.physical, &self.device, "before_resize");
        }
        let next = Swapchain::create(
            &self.instance,
            &self.device,
            self.physical,
            &self.surface,
            self.size,
            self.swapchain.raw(),
        )?;
        #[cfg(feature = "preview")]
        if let Some(terrain) = &mut self.terrain {
            let frame = SceneFrame::new(
                &self.device,
                terrain.memory,
                next.extent(),
                next.format(),
                terrain.planar_pipeline.is_some(),
                terrain.winter_footprints.is_some() || terrain.frame.snow.is_some(),
                self.glass_enabled,
                self._context.device().vrs_region(),
                post_bloom::linear_supported(&self.instance, self.physical),
                spatial_scale::ray_compatible(
                    self.scale_rt_possible
                        || terrain._ray_geometry.is_some()
                        || terrain
                            .world_light
                            .as_ref()
                            .is_some_and(|l| l.rays.is_some()),
                ) && spatial_scale::supported(&self.instance, self.physical, next.format()),
                &terrain.previous_pose,
                &self.pool,
                self.queue,
            )?;
            terrain.depth = FrameImage::new(
                &self.device,
                terrain.memory,
                frame.render_extent,
                DEPTH_FORMAT,
            )?;
            terrain.frame = frame;
        } else if self.pipeline.format != next.format() {
            let views: Vec<_> = self
                .external_images
                .iter()
                .map(|image| image.view)
                .collect();
            self.pipeline = Pipeline::new(&self.device, next.format(), None, &views, None)?;
        }
        // La swapchain anterior queda retirada cuando `next` se crea. Asignarla
        // aquí la destruye junto con sus vistas, ya sin trabajo en vuelo.
        self.swapchain = next;
        self.sync = Sync::create(&self.device, self.swapchain.image_count())?;
        if let Some(trace) = &mut self.budget_trace {
            trace.phase(&self.instance, self.physical, &self.device, "after_resize");
        }
        Ok(())
    }
}
