// Camera FPS: posizione, yaw/pitch, matrice VP

use glam::{Vec3, Mat4, Vec2};

pub struct Camera {
    pub position: Vec3,
    pub yaw: f32, // horizontal rotation (degrees)
    pub pitch: f32, // vertical rotation (degrees, clamped -89..89)
    pub fov: f32, // field of view in degrees
}

impl Camera {
    pub fn new() -> Self {
        Self {
            position: Vec3::new(8.0, 10.0, 8.0), // above ground
            yaw: 0.0,
            pitch: 0.0,
            fov: 70.0,
        }
    }

    pub fn view_matrix(&self) -> Mat4 {
        let direction = self.direction();
        let target = self.position + direction;
        Mat4::look_at_rh(self.position, target, Vec3::Y)
    }

    pub fn projection_matrix(&self, width: u32, height: u32) -> Mat4 {
        let aspect = width as f32 / height as f32;
        Mat4::perspective_rh_gl(self.fov.to_radians(), aspect, 0.1, 1000.0)
    }

    pub fn vp_matrix(&self, width: u32, height: u32) -> Mat4 {
        self.projection_matrix(width, height) * self.view_matrix()
    }

    pub fn direction(&self) -> Vec3 {
        let yaw_rad = self.yaw.to_radians();
        let pitch_rad = self.pitch.to_radians();

        Vec3::new(
            yaw_rad.cos() * pitch_rad.cos(),
            pitch_rad.sin(),
            yaw_rad.sin() * pitch_rad.cos(),
        )
    }

    pub fn move_forward(&mut self, distance: f32) {
        let forward = self.direction().normalize();
        self.position += forward * distance;
    }

    pub fn move_backward(&mut self, distance: f32) {
        let forward = self.direction().normalize();
        self.position -= forward * distance;
    }

    pub fn move_left(&mut self, distance: f32) {
        let left = self.direction().cross(Vec3::Y).normalize();
        self.position += left * distance;
    }

    pub fn move_right(&mut self, distance: f32) {
        let right = self.direction().cross(Vec3::Y).normalize();
        self.position -= right * distance;
    }

    pub fn yaw_delta(&mut self, delta: f32) {
        self.yaw += delta;
    }

    pub fn pitch_delta(&mut self, delta: f32) {
        self.pitch += delta;
        self.pitch = self.pitch.clamp(-89.0, 89.0);
    }
}