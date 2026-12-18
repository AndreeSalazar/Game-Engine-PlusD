use plusd_render::{ContactShadow, LightBlocker, PointLight, Renderer};
use plusd_window::Window;
use serde::Deserialize;

use crate::project::Decoration;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    offset: [f32; 3],
    color: [f32; 3],
    intensity: f32,
    radius: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Footprint {
    offset: [f32; 3],
    radii: [f32; 2],
    height_fade: f32,
    strength: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blocker {
    min: [f32; 3],
    max: [f32; 3],
}

pub struct LocalLighting {
    lights: Vec<PointLight>,
    shadows: Vec<ContactShadow>,
    blockers: Vec<LightBlocker>,
}

impl LocalLighting {
    pub fn upload_rebased(
        &self,
        gpu: &mut Renderer<Window>,
        [x, z]: [f32; 2],
        [cx, cz]: [f32; 2],
    ) -> Result<(), &'static str> {
        if cx.abs().max(cz.abs()) > 300.0 {
            return gpu.set_local_lighting(&[], &[], &[]);
        }
        self.upload_at_origin(gpu, [x, z])
    }

    pub(crate) fn upload_at_origin(
        &self,
        gpu: &mut Renderer<Window>,
        [x, z]: [f32; 2],
    ) -> Result<(), &'static str> {
        let offset = |[px, y, pz]: [f32; 3]| [px - x, y, pz - z];
        let lights: Vec<_> = self
            .lights
            .iter()
            .map(|light| PointLight {
                position: offset(light.position),
                ..*light
            })
            .collect();
        let shadows: Vec<_> = self
            .shadows
            .iter()
            .map(|shadow| ContactShadow {
                position: offset(shadow.position),
                ..*shadow
            })
            .collect();
        let blockers: Vec<_> = self
            .blockers
            .iter()
            .map(|blocker| LightBlocker {
                min: offset(blocker.min),
                max: offset(blocker.max),
            })
            .collect();
        gpu.set_local_lighting(&lights, &shadows, &blockers)
    }
    pub fn from_decorations(
        items: &[Decoration],
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Result<Self, &'static str> {
        let mut lights = Vec::new();
        let mut shadows = Vec::new();
        let mut blockers = Vec::new();
        for item in items {
            if item.lamps.is_empty() && item.contacts.is_empty() && item.light_blockers.is_empty() {
                continue;
            }
            let [x, z] = item.position;
            let y = ground(x, z).ok_or("local light anchor is outside terrain")?;
            let position = |[dx, dy, dz]: [f32; 3]| [x + dx, y + dy, z + dz];
            lights.extend(item.lamps.iter().map(|lamp| PointLight {
                position: position(lamp.offset),
                color: lamp.color,
                intensity: lamp.intensity,
                radius: lamp.radius,
            }));
            shadows.extend(item.contacts.iter().map(|footprint| ContactShadow {
                position: position(footprint.offset),
                radii: footprint.radii,
                height_fade: footprint.height_fade,
                strength: footprint.strength,
            }));
            blockers.extend(item.light_blockers.iter().map(|blocker| LightBlocker {
                min: position(blocker.min),
                max: position(blocker.max),
            }));
        }
        Ok(Self {
            lights,
            shadows,
            blockers,
        })
    }

    pub fn upload(&self, gpu: &mut Renderer<Window>) -> Result<(), &'static str> {
        if !self.lights.is_empty() || !self.shadows.is_empty() || !self.blockers.is_empty() {
            gpu.set_local_lighting(&self.lights, &self.shadows, &self.blockers)?;
            eprintln!(
                "PlusD local lighting: {} point lights, {} contact footprints, {} blockers",
                self.lights.len(),
                self.shadows.len(),
                self.blockers.len(),
            );
        }
        Ok(())
    }
}
