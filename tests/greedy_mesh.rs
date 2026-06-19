use fable_voxel::{
    block::Block,
    chunk::{Chunk, ChunkPos, CHUNK_SIZE},
    mesh::greedy_mesh,
};

#[test]
fn single_block_emits_six_quads() {
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(4, 5, 6, Block::Stone);
    let mesh = greedy_mesh(&chunk, |_, _, _| Block::Air);

    assert_eq!(mesh.opaque_quads, 6);
    assert_eq!(mesh.opaque_vertices.len(), 24);
    assert_eq!(mesh.opaque_indices.len(), 36);
    assert!(mesh.water_vertices.is_empty());
}

#[test]
fn solid_volume_merges_to_six_quads() {
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for y in 20..28 {
        for z in 2..14 {
            for x in 1..15 {
                chunk.set(x, y, z, Block::Stone);
            }
        }
    }
    let mesh = greedy_mesh(&chunk, |_, _, _| Block::Air);

    assert_eq!(mesh.opaque_quads, 6);
    assert_eq!(mesh.opaque_vertices.len(), 24);
}

#[test]
fn water_geometry_is_kept_in_a_separate_pass() {
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(8, 42, 8, Block::Water);
    let mesh = greedy_mesh(&chunk, |_, _, _| Block::Air);

    assert_eq!(mesh.opaque_quads, 0);
    assert_eq!(mesh.water_quads, 6);
    assert_eq!(mesh.water_vertices.len(), 24);
}

#[test]
fn neighbor_samples_hide_chunk_boundary_faces() {
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(CHUNK_SIZE - 1, 10, 3, Block::Stone);
    let mesh = greedy_mesh(&chunk, |x, y, z| {
        if x == CHUNK_SIZE as i32 && y == 10 && z == 3 {
            Block::Stone
        } else {
            Block::Air
        }
    });

    assert_eq!(mesh.opaque_quads, 5);
}

