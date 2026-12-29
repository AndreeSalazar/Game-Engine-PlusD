//! Weather, service lighting, room and shelter snapshots.
use super::Present;

impl<W> Present<W> {
    /// Debug load scale; never affects other render backends or the default demo.
    pub fn set_winter_snow_load(&mut self, scale: u32) {
        if let Some(t) = self.terrain.as_mut() {
            t.snow_load = scale.clamp(1, 4);
        }
    }

    /// Enable GPU world-space precipitation with the scene's deterministic seed.
    pub fn set_winter_snow_seed(&mut self, seed: Option<u32>) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_snow_seed = seed;
        }
    }

    /// Lighting and display finishing are independent for same-camera comparison.
    pub fn set_winter_refuge_finish(&mut self, light: bool, display: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_refuge_finish = [light, display];
        }
    }

    pub fn set_winter_contact_look(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_contact_look = enabled && t.winter_footprints.is_some();
        }
    }

    pub fn set_winter_deep_relief(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_deep_relief = enabled && t.winter_footprints.is_some();
        }
    }

    pub fn set_winter_sole_polish(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_sole_polish = enabled && t.winter_footprints.is_some();
        }
    }

    pub fn set_winter_ground_snow(&mut self, rect: [f32; 4], grid: &[[f32; 4]; 73]) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_ground[1] = rect;
            t.winter_ground[2..].copy_from_slice(grid);
            t.winter_ground_dirty.set(true);
        }
    }

    pub fn set_winter_ground_force(&mut self, force: f32) {
        if let Some(t) = self.terrain.as_mut()
            && force.is_finite()
        {
            t.winter_ground[0][0] = force.clamp(0.0, 1.0);
        }
    }

    /// Phase, cover, and integrated displacements of the two winter cloud decks.
    pub fn set_winter_clouds(&mut self, value: [f32; 4]) {
        if let Some(t) = self.terrain.as_mut()
            && value.iter().all(|v| v.is_finite())
        {
            t.winter_clouds = value;
        }
    }

    /// Integrated travel and current speed from the same weather clock.
    pub fn set_winter_air(&mut self, travel_m: f32, speed_mps: f32) {
        if let Some(t) = self.terrain.as_mut()
            && travel_m.is_finite()
            && speed_mps.is_finite()
        {
            t.winter_air = [travel_m.max(0.0), speed_mps.max(0.0)];
        }
    }

    /// Weather snapshot: snowfall, fresh snow in mm, wetness, animation seconds.
    pub fn set_winter_weather(&mut self, value: [f32; 4]) {
        if let Some(t) = self.terrain.as_mut()
            && t.winter_footprints.is_some()
            && value.iter().all(|v| v.is_finite())
        {
            let [storm, snow, wet, time] = value;
            t.winter_weather = [
                storm.clamp(0.0, 1.0),
                snow.clamp(0.0, 40.0),
                wet.clamp(0.0, 1.0),
                time.max(0.0),
            ];
        }
    }

    /// Snapshot of boot marks and rubble contacts, submitted with the synchronized frame.
    pub fn set_winter_footprints(
        &mut self,
        marks: &[[[f32; 4]; 2]; super::super::winter::FOOT_COUNT],
        filled: &[f32; super::super::winter::FOOT_COUNT],
    ) {
        if let Some(t) = &mut self.terrain
            && let Some(target) = &mut t.winter_footprints
        {
            *target = *marks;
            t.winter_foot_fill = *filled;
        }
    }

    pub fn set_refuge_draft(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_draft = enabled;
        }
    }

    /// A small, independent packet for slush on the refuge boards, not a decal draw.
    pub fn set_refuge_wet(&mut self, packet: [[f32; 4]; crate::pipeline::WET_FOOT_MARKS * 2 + 1]) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_wet = Some(packet);
        }
    }

    pub fn set_service_lights(&mut self, packet: [[f32; 4]; crate::pipeline::SERVICE_LIGHTS + 1]) {
        if let Some(t) = self.terrain.as_mut() {
            t.service_lights = packet;
        }
    }

    pub fn set_winter_night(&mut self, packet: [[f32; 4]; 2]) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_night = Some(packet);
        }
    }

    pub fn set_refuge_route(&mut self, packet: [[f32; 4]; 2]) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_route = packet;
        }
    }

    pub fn set_refuge_room(&mut self, packet: [[f32; 4]; 4]) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_room = Some(packet);
        }
    }

    pub fn set_eye_torch(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.eye_torch[3] = f32::from(enabled);
        }
    }
}
