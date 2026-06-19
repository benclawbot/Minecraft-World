use crate::{block::Block, chunk::BlockPos};
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RayHit {
    pub block: BlockPos,
    pub adjacent: BlockPos,
    pub normal: [i32; 3],
}

pub fn raycast<F>(origin: Vec3, direction: Vec3, max_distance: f32, mut sample: F) -> Option<RayHit>
where
    F: FnMut(BlockPos) -> Block,
{
    let direction = direction.normalize_or_zero();
    if direction == Vec3::ZERO {
        return None;
    }

    let mut voxel = BlockPos::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );
    let step = [
        direction.x.signum() as i32,
        direction.y.signum() as i32,
        direction.z.signum() as i32,
    ];
    let delta = [
        reciprocal_abs(direction.x),
        reciprocal_abs(direction.y),
        reciprocal_abs(direction.z),
    ];
    let mut boundary = [
        initial_boundary(origin.x, voxel.x, step[0], delta[0]),
        initial_boundary(origin.y, voxel.y, step[1], delta[1]),
        initial_boundary(origin.z, voxel.z, step[2], delta[2]),
    ];
    let mut normal = [0_i32; 3];
    let mut distance = 0.0;

    if sample(voxel).is_rendered() {
        return Some(RayHit {
            block: voxel,
            adjacent: voxel,
            normal,
        });
    }

    while distance <= max_distance {
        let axis = if boundary[0] <= boundary[1] && boundary[0] <= boundary[2] {
            0
        } else if boundary[1] <= boundary[2] {
            1
        } else {
            2
        };
        distance = boundary[axis];
        if distance > max_distance {
            break;
        }
        boundary[axis] += delta[axis];
        normal = [0, 0, 0];
        normal[axis] = -step[axis];
        match axis {
            0 => voxel.x += step[0],
            1 => voxel.y += step[1],
            _ => voxel.z += step[2],
        }

        if sample(voxel).is_rendered() && sample(voxel) != Block::Water {
            return Some(RayHit {
                block: voxel,
                adjacent: BlockPos::new(
                    voxel.x + normal[0],
                    voxel.y + normal[1],
                    voxel.z + normal[2],
                ),
                normal,
            });
        }
    }
    None
}

fn reciprocal_abs(value: f32) -> f32 {
    if value.abs() < 1.0e-7 {
        f32::INFINITY
    } else {
        value.abs().recip()
    }
}

fn initial_boundary(origin: f32, voxel: i32, step: i32, delta: f32) -> f32 {
    if step > 0 {
        (voxel as f32 + 1.0 - origin) * delta
    } else if step < 0 {
        (origin - voxel as f32) * delta
    } else {
        f32::INFINITY
    }
}

