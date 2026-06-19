use crate::chunk::{BlockPos, ChunkPos};
use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Debug)]
pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub aspect: f32,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub fn new(position: Vec3, yaw: f32, pitch: f32, aspect: f32) -> Self {
        Self {
            position,
            yaw,
            pitch,
            aspect: aspect.max(0.1),
            fov_y: 68.0_f32.to_radians(),
            near: 0.1,
            far: 384.0,
        }
    }

    pub fn forward(&self) -> Vec3 {
        let horizontal = self.pitch.cos();
        Vec3::new(
            horizontal * self.yaw.cos(),
            self.pitch.sin(),
            horizontal * self.yaw.sin(),
        )
        .normalize()
    }

    pub fn horizontal_forward(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize()
    }

    pub fn right(&self) -> Vec3 {
        self.horizontal_forward().cross(Vec3::Y).normalize()
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.position, self.forward(), Vec3::Y)
    }

    pub fn projection(&self) -> Mat4 {
        Mat4::perspective_rh(self.fov_y, self.aspect, self.near, self.far)
    }

    pub fn view_projection(&self) -> Mat4 {
        self.projection() * self.view()
    }

    pub fn chunk_pos(&self) -> ChunkPos {
        BlockPos::new(
            self.position.x.floor() as i32,
            self.position.y.floor() as i32,
            self.position.z.floor() as i32,
        )
        .chunk_pos()
    }

    pub fn rotate(&mut self, delta_x: f32, delta_y: f32) {
        self.yaw += delta_x;
        self.pitch = (self.pitch + delta_y).clamp(-1.54, 1.54);
    }

    pub fn sphere_visible(&self, center: Vec3, radius: f32) -> bool {
        let clip = self.view_projection() * Vec4::new(center.x, center.y, center.z, 1.0);
        if clip.w <= 0.0 {
            return false;
        }
        let margin = radius / clip.w.max(0.001);
        let ndc = clip.truncate() / clip.w;
        ndc.x >= -1.0 - margin
            && ndc.x <= 1.0 + margin
            && ndc.y >= -1.0 - margin
            && ndc.y <= 1.0 + margin
            && ndc.z >= -margin
            && ndc.z <= 1.0 + margin
    }
}
