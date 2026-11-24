use plusd_render::{ContactShadow, PointLight, Renderer};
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

pub struct LocalLighting {
    lights: Vec<PointLight>,
    shadows: Vec<ContactShadow>,
}

impl LocalLighting {
    pub fn from_decorations(
        items: &[Decoration],
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Result<Self, &'static str> {
        let mut lights = Vec::new();
        let mut shadows = Vec::new();
        for item in items {
            if item.lamps.is_empty() && item.contacts.is_empty() {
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
        }
        Ok(Self { lights, shadows })
    }

    pub fn upload(&self, gpu: &mut Renderer<Window>) -> Result<(), &'static str> {
        if !self.lights.is_empty() || !self.shadows.is_empty() {
            gpu.set_local_lighting(&self.lights, &self.shadows)?;
            eprintln!(
                "PlusD local lighting: {} point lights, {} contact footprints",
                self.lights.len(),
                self.shadows.len(),
            );
        }
        Ok(())
    }
}
