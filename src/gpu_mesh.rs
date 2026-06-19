use crate::{
    chunk::{CHUNK_SIZE, ChunkPos},
    mesh::{MeshData, Vertex},
};
use wgpu::util::DeviceExt;

pub struct GpuMesh {
    pub opaque_vertex: Option<wgpu::Buffer>,
    pub opaque_index: Option<wgpu::Buffer>,
    pub opaque_index_count: u32,
    pub water_vertex: Option<wgpu::Buffer>,
    pub water_index: Option<wgpu::Buffer>,
    pub water_index_count: u32,
    pub triangle_count: u32,
    pub bytes: usize,
}

impl GpuMesh {
    pub fn upload(device: &wgpu::Device, pos: ChunkPos, mut mesh: MeshData) -> Self {
        let origin = [
            (pos.x * CHUNK_SIZE as i32) as f32,
            0.0,
            (pos.z * CHUNK_SIZE as i32) as f32,
        ];
        translate(&mut mesh.opaque_vertices, origin);
        translate(&mut mesh.water_vertices, origin);

        let opaque_vertex = create_buffer(
            device,
            "opaque chunk vertices",
            &mesh.opaque_vertices,
            wgpu::BufferUsages::VERTEX,
        );
        let opaque_index = create_buffer(
            device,
            "opaque chunk indices",
            &mesh.opaque_indices,
            wgpu::BufferUsages::INDEX,
        );
        let water_vertex = create_buffer(
            device,
            "water chunk vertices",
            &mesh.water_vertices,
            wgpu::BufferUsages::VERTEX,
        );
        let water_index = create_buffer(
            device,
            "water chunk indices",
            &mesh.water_indices,
            wgpu::BufferUsages::INDEX,
        );
        let opaque_index_count = mesh.opaque_indices.len() as u32;
        let water_index_count = mesh.water_indices.len() as u32;

        Self {
            opaque_vertex,
            opaque_index,
            opaque_index_count,
            water_vertex,
            water_index,
            water_index_count,
            triangle_count: (opaque_index_count + water_index_count) / 3,
            bytes: mesh.estimated_bytes(),
        }
    }
}

fn translate(vertices: &mut [Vertex], origin: [f32; 3]) {
    for vertex in vertices {
        vertex.position[0] += origin[0];
        vertex.position[1] += origin[1];
        vertex.position[2] += origin[2];
    }
}

fn create_buffer<T: bytemuck::Pod>(
    device: &wgpu::Device,
    label: &str,
    values: &[T],
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    if values.is_empty() {
        return None;
    }
    Some(
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(values),
            usage,
        }),
    )
}
