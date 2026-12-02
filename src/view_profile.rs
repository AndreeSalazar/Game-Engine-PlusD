use plusd_render::{RASTER_PROJECTION, Renderer, ShadowFilter};
use plusd_scene::PhotoCamera;
use plusd_window::{Key, Window};

pub(crate) struct ViewProfile {
    photo: PhotoCamera,
    active: bool,
    changed: bool,
    filter: ShadowFilter,
}

impl Default for ViewProfile {
    fn default() -> Self {
        Self {
            photo: PhotoCamera::default(),
            active: false,
            changed: false,
            filter: ShadowFilter::Adaptive,
        }
    }
}

impl ViewProfile {
    pub(crate) fn key(&mut self, key: Key) -> bool {
        match key {
            Key::F6 => self.active = !self.active,
            Key::F7 if self.active => self.photo.next_lens(),
            Key::F8 if self.active => self.photo.adjust_exposure(-1),
            Key::F9 if self.active => self.photo.adjust_exposure(1),
            Key::F10 if self.active => {
                self.filter = match self.filter {
                    ShadowFilter::Adaptive => ShadowFilter::Reference,
                    ShadowFilter::Reference => ShadowFilter::Standard,
                    ShadowFilter::Standard => ShadowFilter::Adaptive,
                };
            }
            _ => return false,
        }
        self.changed = true;
        true
    }

    pub(crate) fn projection(&self) -> [f32; 3] {
        let mut projection = RASTER_PROJECTION;
        if self.active {
            projection[0] = self.photo.focal_scale();
        }
        projection
    }

    pub(crate) fn lod(&self, value: f32) -> f32 {
        if self.active { value * 0.67 } else { value }
    }

    pub(crate) fn apply(
        &self,
        renderer: &mut Renderer<Window>,
        has_terrain: bool,
    ) -> Result<(), &'static str> {
        if self.changed {
            renderer.set_exposure(if self.active {
                self.photo.exposure_multiplier()
            } else {
                1.0
            })?;
            if has_terrain {
                let filter = if self.active {
                    self.filter
                } else {
                    ShadowFilter::Standard
                };
                renderer.set_view_quality(self.projection()[0], filter)?;
            }
        }
        Ok(())
    }

    pub(crate) fn title(&self, base: &str) -> String {
        if self.active {
            format!(
                "{base} | Profesional {} mm · {:+.2} EV · {} | F6: modo · F7: lente · F8/F9: EV · F10: sombras",
                self.photo.focal_mm(),
                self.photo.exposure_ev(),
                self.filter_name()
            )
        } else {
            format!("{base} | F6: cámara profesional")
        }
    }

    pub(crate) fn presented(&mut self) {
        if !self.changed {
            return;
        }
        if self.active {
            eprintln!(
                "PlusD camera presented: professional {} mm {:+.2} EV, shadows {}",
                self.photo.focal_mm(),
                self.photo.exposure_ev(),
                self.filter_name()
            );
        } else {
            eprintln!("PlusD camera presented: free");
        }
        self.changed = false;
    }

    fn filter_name(&self) -> &'static str {
        match self.filter {
            ShadowFilter::Adaptive => "adaptativo",
            ShadowFilter::Reference => "referencia",
            ShadowFilter::Standard => "estándar",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_changes_only_the_filter_and_restores_free_projection() {
        let mut profile = ViewProfile::default();
        assert!(!profile.key(Key::F10));
        assert!(profile.key(Key::F6));
        assert!(profile.key(Key::F7));
        assert!(profile.key(Key::F9));
        let projection = profile.projection();
        let exposure = profile.photo.exposure_ev();
        for expected in [
            ShadowFilter::Reference,
            ShadowFilter::Standard,
            ShadowFilter::Adaptive,
        ] {
            assert!(profile.key(Key::F10));
            assert!(core::mem::discriminant(&profile.filter) == core::mem::discriminant(&expected));
            assert_eq!(profile.projection(), projection);
            assert_eq!(profile.photo.exposure_ev(), exposure);
        }
        assert!(profile.key(Key::F6));
        assert_eq!(profile.projection(), RASTER_PROJECTION);
        assert_eq!(profile.lod(1.5), 1.5);
        assert!(profile.key(Key::F6));
        assert_eq!(profile.projection(), projection);
        assert_eq!(profile.photo.exposure_ev(), exposure);
    }
}
