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
    use super::View;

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
