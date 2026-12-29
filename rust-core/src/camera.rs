use glam::{Mat4, Vec3};
use crate::bridge::SharedInputState;

pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_y_radians: f32,
    pub aspect: f32,
    pub z_near: f32,
    pub z_far: f32,
    pub move_speed: f32,
}

impl Camera {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            position: Vec3::new(8.0, 14.5, 22.0),
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: -0.32,
            fov_y_radians: 70.0_f32.to_radians(),
            aspect: (width.max(1) as f32) / (height.max(1) as f32),
            z_near: 0.1,
            z_far: 256.0,
            move_speed: 8.5,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.aspect = (width.max(1) as f32) / (height.max(1) as f32);
    }

    pub fn update(&mut self, input: &SharedInputState, dt: f32) {
        self.yaw += input.delta_yaw;
        self.pitch = (self.pitch + input.delta_pitch).clamp(-1.52, 1.52);

        let forward_flat = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize_or_zero();
        let right_flat = Vec3::new(-forward_flat.z, 0.0, forward_flat.x);

        let mut velocity = Vec3::ZERO;
        velocity += forward_flat * input.move_forward;
        velocity += right_flat * input.move_right;
        velocity.y += input.move_up;

        if velocity.length_squared() > 1.0 {
            velocity = velocity.normalize();
        }

        self.position += velocity * self.move_speed * dt;
    }

    pub fn build_view_projection_matrix(&self) -> Mat4 {
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();

        let forward = Vec3::new(cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw).normalize();
        let view = Mat4::look_to_rh(self.position, forward, Vec3::Y);
        let proj = Mat4::perspective_rh(self.fov_y_radians, self.aspect, self.z_near, self.z_far);
        proj * view
    }
}
