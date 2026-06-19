use crate::{
    block::Block,
    chunk::{Chunk, CHUNK_HEIGHT, CHUNK_SIZE},
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub material: u32,
    pub flags: u32,
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub opaque_vertices: Vec<Vertex>,
    pub opaque_indices: Vec<u32>,
    pub water_vertices: Vec<Vertex>,
    pub water_indices: Vec<u32>,
    pub opaque_quads: usize,
    pub water_quads: usize,
}

impl MeshData {
    pub fn is_empty(&self) -> bool {
        self.opaque_indices.is_empty() && self.water_indices.is_empty()
    }

    pub fn estimated_bytes(&self) -> usize {
        (self.opaque_vertices.len() + self.water_vertices.len()) * size_of::<Vertex>()
            + (self.opaque_indices.len() + self.water_indices.len()) * size_of::<u32>()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FaceKey {
    block: Block,
    sign: i8,
}

pub fn greedy_mesh<F>(chunk: &Chunk, mut outside: F) -> MeshData
where
    F: FnMut(i32, i32, i32) -> Block,
{
    let dimensions = [CHUNK_SIZE as i32, CHUNK_HEIGHT as i32, CHUNK_SIZE as i32];
    let mut output = MeshData::default();

    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let width = dimensions[u] as usize;
        let height = dimensions[v] as usize;
        let mut mask = vec![None; width * height];

        for slice in -1..dimensions[axis] {
            for j in 0..height {
                for i in 0..width {
                    let mut point = [0_i32; 3];
                    point[axis] = slice;
                    point[u] = i as i32;
                    point[v] = j as i32;
                    let mut neighbor = point;
                    neighbor[axis] += 1;
                    let a = sample(chunk, point, &mut outside);
                    let b = sample(chunk, neighbor, &mut outside);
                    mask[j * width + i] = face_between(
                        a,
                        b,
                        slice >= 0,
                        slice + 1 < dimensions[axis],
                    );
                }
            }

            let mut j = 0;
            while j < height {
                let mut i = 0;
                while i < width {
                    let Some(key) = mask[j * width + i] else {
                        i += 1;
                        continue;
                    };

                    let mut rect_width = 1;
                    while i + rect_width < width
                        && mask[j * width + i + rect_width] == Some(key)
                    {
                        rect_width += 1;
                    }

                    let mut rect_height = 1;
                    'height_scan: while j + rect_height < height {
                        for offset in 0..rect_width {
                            if mask[(j + rect_height) * width + i + offset] != Some(key) {
                                break 'height_scan;
                            }
                        }
                        rect_height += 1;
                    }

                    emit_quad(
                        &mut output,
                        axis,
                        u,
                        v,
                        slice + 1,
                        i as i32,
                        j as i32,
                        rect_width as i32,
                        rect_height as i32,
                        key,
                    );

                    for clear_j in 0..rect_height {
                        for clear_i in 0..rect_width {
                            mask[(j + clear_j) * width + i + clear_i] = None;
                        }
                    }
                    i += rect_width;
                }
                j += 1;
            }
        }
    }

    output
}

fn sample<F>(chunk: &Chunk, point: [i32; 3], outside: &mut F) -> Block
where
    F: FnMut(i32, i32, i32) -> Block,
{
    let [x, y, z] = point;
    if (0..CHUNK_SIZE as i32).contains(&x)
        && (0..CHUNK_HEIGHT as i32).contains(&y)
        && (0..CHUNK_SIZE as i32).contains(&z)
    {
        chunk.get(x as usize, y as usize, z as usize)
    } else {
        outside(x, y, z)
    }
}

fn face_between(a: Block, b: Block, a_inside: bool, b_inside: bool) -> Option<FaceKey> {
    if a_inside && face_visible(a, b) {
        Some(FaceKey { block: a, sign: 1 })
    } else if b_inside && face_visible(b, a) {
        Some(FaceKey { block: b, sign: -1 })
    } else {
        None
    }
}

fn face_visible(block: Block, neighbor: Block) -> bool {
    if !block.is_rendered() {
        return false;
    }
    if block.is_fluid() {
        return neighbor == Block::Air;
    }
    neighbor == Block::Air
        || neighbor.is_fluid()
        || (neighbor.is_transparent() && neighbor != block)
}

#[allow(clippy::too_many_arguments)]
fn emit_quad(
    output: &mut MeshData,
    axis: usize,
    u: usize,
    v: usize,
    plane: i32,
    start_u: i32,
    start_v: i32,
    width: i32,
    height: i32,
    key: FaceKey,
) {
    let mut origin = [0.0_f32; 3];
    origin[axis] = plane as f32;
    origin[u] = start_u as f32;
    origin[v] = start_v as f32;
    let mut edge_u = [0.0_f32; 3];
    edge_u[u] = width as f32;
    let mut edge_v = [0.0_f32; 3];
    edge_v[v] = height as f32;
    let mut normal = [0.0_f32; 3];
    normal[axis] = key.sign as f32;

    let mut positions = [
        origin,
        add(origin, edge_u),
        add(add(origin, edge_u), edge_v),
        add(origin, edge_v),
    ];
    if key.sign < 0 {
        positions.swap(1, 3);
    }

    let flags = u32::from(key.block.is_wind_animated())
        | (u32::from(key.block.is_emissive()) << 1)
        | (u32::from(axis == 1 && key.sign > 0) << 2);
    let vertices = [
        Vertex {
            position: positions[0],
            normal,
            uv: [0.0, 0.0],
            material: key.block.material_id(),
            flags,
        },
        Vertex {
            position: positions[1],
            normal,
            uv: [width as f32, 0.0],
            material: key.block.material_id(),
            flags,
        },
        Vertex {
            position: positions[2],
            normal,
            uv: [width as f32, height as f32],
            material: key.block.material_id(),
            flags,
        },
        Vertex {
            position: positions[3],
            normal,
            uv: [0.0, height as f32],
            material: key.block.material_id(),
            flags,
        },
    ];

    let (vertex_buffer, index_buffer, quad_count) = if key.block.is_fluid() {
        (
            &mut output.water_vertices,
            &mut output.water_indices,
            &mut output.water_quads,
        )
    } else {
        (
            &mut output.opaque_vertices,
            &mut output.opaque_indices,
            &mut output.opaque_quads,
        )
    };
    let base = vertex_buffer.len() as u32;
    vertex_buffer.extend_from_slice(&vertices);
    index_buffer.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    *quad_count += 1;
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
