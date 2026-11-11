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
