use fable_voxel::{
    block::Block,
    chunk::{BlockPos, CHUNK_HEIGHT, CHUNK_SIZE, CHUNK_VOLUME, Chunk, ChunkPos},
};

#[test]
fn block_properties_are_consistent() {
    assert!(Block::Air.is_transparent());
    assert!(!Block::Stone.is_transparent());
    assert!(Block::Water.is_fluid());
    assert!(Block::Leaves.is_wind_animated());
    assert!(Block::Torch.is_emissive());
    assert!(!Block::Air.is_rendered());
}

#[test]
fn negative_world_coordinates_map_to_expected_chunks() {
    let cases = [
        (BlockPos::new(0, 10, 0), ChunkPos::new(0, 0), (0, 10, 0)),
        (BlockPos::new(15, 10, 15), ChunkPos::new(0, 0), (15, 10, 15)),
        (BlockPos::new(16, 10, 16), ChunkPos::new(1, 1), (0, 10, 0)),
        (
            BlockPos::new(-1, 10, -1),
            ChunkPos::new(-1, -1),
            (15, 10, 15),
        ),
        (
            BlockPos::new(-16, 10, -16),
            ChunkPos::new(-1, -1),
            (0, 10, 0),
        ),
        (
            BlockPos::new(-17, 10, -17),
            ChunkPos::new(-2, -2),
            (15, 10, 15),
        ),
    ];

    for (world, expected_chunk, expected_local) in cases {
        assert_eq!(world.chunk_pos(), expected_chunk);
        assert_eq!(world.local(), expected_local);
    }
}

#[test]
fn chunk_storage_round_trips_every_boundary() {
    let mut chunk = Chunk::new(ChunkPos::new(-3, 9));
    assert_eq!(chunk.blocks().len(), CHUNK_VOLUME);

    let samples = [
        (0, 0, 0),
        (CHUNK_SIZE - 1, 0, CHUNK_SIZE - 1),
        (0, CHUNK_HEIGHT - 1, 0),
        (CHUNK_SIZE - 1, CHUNK_HEIGHT - 1, CHUNK_SIZE - 1),
        (7, 63, 11),
    ];
    for (i, &(x, y, z)) in samples.iter().enumerate() {
        let block = if i % 2 == 0 {
            Block::Stone
        } else {
            Block::Water
        };
        chunk.set(x, y, z, block);
        assert_eq!(chunk.get(x, y, z), block);
    }
}

#[test]
fn block_storage_stays_compact() {
    assert_eq!(std::mem::size_of::<Block>(), 1);
    assert!(std::hint::black_box(CHUNK_VOLUME) <= 32_768);
}
