use fable_voxel::{camera::Camera, chunk::ChunkPos};
use glam::Vec3;

#[test]
fn camera_forward_matches_yaw_and_pitch() {
    let camera = Camera::new(Vec3::ZERO, 0.0, 0.0, 16.0 / 10.0);
    let forward = camera.forward();
    assert!((forward - Vec3::X).length() < 1.0e-5);
}

#[test]
fn camera_reports_negative_chunk_coordinates() {
    let camera = Camera::new(Vec3::new(-0.1, 70.0, -16.1), 0.0, 0.0, 1.0);
    assert_eq!(camera.chunk_pos(), ChunkPos::new(-1, -2));
}

#[test]
fn view_projection_is_finite() {
    let camera = Camera::new(Vec3::new(8.0, 80.0, 8.0), -1.2, -0.3, 1.6);
    assert!(camera.view_projection().is_finite());
}
