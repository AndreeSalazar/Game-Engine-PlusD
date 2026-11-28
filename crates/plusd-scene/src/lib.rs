//! Camera state in world coordinates. The application maps input to camera actions.
#![no_std]

pub struct Camera {
    yaw: f32,
    elevation: f32,
    distance: f32,
}

pub struct View {
    pub eye: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
}

/// Optical settings for a shot using a 24 mm sensor height.
pub struct PhotoCamera {
    lens: usize,
    exposure_steps: i8,
}

impl Default for PhotoCamera {
    fn default() -> Self {
        Self {
            lens: 1,
            exposure_steps: 0,
        }
    }
}

impl PhotoCamera {
    const LENSES_MM: [u32; 4] = [24, 35, 50, 85];

    pub fn next_lens(&mut self) {
        self.lens = (self.lens + 1) % Self::LENSES_MM.len();
    }

    pub fn focal_mm(&self) -> u32 {
        Self::LENSES_MM[self.lens]
    }

    pub fn focal_scale(&self) -> f32 {
        2.0 * self.focal_mm() as f32 / 24.0
    }

    /// Each step changes compensation by one third stop, bounded to ±2 EV.
    pub fn adjust_exposure(&mut self, steps: i8) {
        self.exposure_steps = self.exposure_steps.saturating_add(steps).clamp(-6, 6);
    }

    pub fn exposure_ev(&self) -> f32 {
        f32::from(self.exposure_steps) / 3.0
    }

    pub fn exposure_multiplier(&self) -> f32 {
        libm::exp2f(self.exposure_ev())
    }
}

impl View {
    pub fn from_eye(eye: [f32; 3], yaw: f32, pitch: f32) -> Self {
        let (sin_yaw, cos_yaw) = libm::sincosf(yaw);
        let (sin_pitch, cos_pitch) = libm::sincosf(pitch);
        Self {
            eye,
            forward: [-sin_yaw * cos_pitch, -sin_pitch, -cos_yaw * cos_pitch],
            right: [cos_yaw, 0.0, -sin_yaw],
            up: [-sin_yaw * sin_pitch, cos_pitch, -cos_yaw * sin_pitch],
        }
    }

    /// Distance in meters to the first point in a sphere along the center of the view.
    pub fn sphere_hit(&self, center: [f32; 3], radius: f32) -> Option<f32> {
        if !radius.is_finite() || radius <= 0.0 {
            return None;
        }
        let offset = core::array::from_fn(|axis| center[axis] - self.eye[axis]);
        let length_squared = dot(self.forward, self.forward);
        if !length_squared.is_finite() || length_squared <= 0.0 {
            return None;
        }
        let along = dot(offset, self.forward) / libm::sqrtf(length_squared);
        let discriminant = along * along - dot(offset, offset) + radius * radius;
        if !discriminant.is_finite() || discriminant < 0.0 {
            return None;
        }
        let half_chord = libm::sqrtf(discriminant);
        (along + half_chord >= 0.0).then_some((along - half_chord).max(0.0))
    }
}

fn dot([ax, ay, az]: [f32; 3], [bx, by, bz]: [f32; 3]) -> f32 {
    ax * bx + ay * by + az * bz
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: -0.42,
            elevation: 0.32,
            distance: 168.0,
        }
    }
}

impl Camera {
    pub fn orbit(&mut self, yaw: f32, elevation: f32) {
        self.yaw += yaw;
        self.elevation = (self.elevation + elevation).clamp(0.18, 1.14);
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(106.0, 265.0);
    }

    pub fn view(&self) -> View {
        let mut view = View::from_eye([0.0; 3], self.yaw, self.elevation);
        let target = [0.0, 31.0, -24.0];
        view.eye = core::array::from_fn(|axis| target[axis] - view.forward[axis] * self.distance);
        view
    }
}

#[cfg(test)]
mod tests {
    use super::{PhotoCamera, View};

    #[test]
    fn photo_camera_cycles_optics_and_bounds_exposure() {
        let mut camera = PhotoCamera::default();
        assert_eq!(camera.focal_mm(), 35);
        camera.next_lens();
        assert!(camera.focal_scale() > 4.0);
        camera.next_lens();
        camera.next_lens();
        assert_eq!(camera.focal_mm(), 24);
        camera.adjust_exposure(3);
        assert_eq!(camera.exposure_multiplier(), 2.0);
        camera.adjust_exposure(-127);
        assert_eq!(camera.exposure_multiplier(), 0.25);
    }

    #[test]
    fn center_ray_hits_in_front_and_rejects_misses() {
        let view = View::from_eye([0.0; 3], 0.0, 0.0);
        assert_eq!(view.sphere_hit([0.0, 0.0, -2.0], 0.5), Some(1.5));
        assert_eq!(view.sphere_hit([0.0, 0.0, 0.0], 0.5), Some(0.0));
        assert_eq!(view.sphere_hit([0.7, 0.0, -2.0], 0.5), None);
        assert_eq!(view.sphere_hit([0.0, 0.0, 2.0], 0.5), None);
        assert_eq!(view.sphere_hit([0.0, 0.0, -2.0], f32::NAN), None);
    }
}
