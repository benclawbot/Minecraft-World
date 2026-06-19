use fable_voxel::{
    block::Block,
    chunk::{CHUNK_HEIGHT, ChunkPos},
    terrain::TerrainGenerator,
};

#[test]
fn terrain_is_deterministic_for_seed_and_position() {
    let generator = TerrainGenerator::new(0x000F_AB1E_5005);
    let a = generator.generate_chunk(ChunkPos::new(-7, 11));
    let b = generator.generate_chunk(ChunkPos::new(-7, 11));
    assert_eq!(a.blocks(), b.blocks());
}

#[test]
fn ten_seeds_produce_large_relief_and_valid_heights() {
    for seed in 0..10_u64 {
        let generator = TerrainGenerator::new(seed.wrapping_mul(7919).wrapping_add(17));
        let mut min_height = i32::MAX;
        let mut max_height = i32::MIN;

        for z in (-384..=384).step_by(16) {
            for x in (-384..=384).step_by(16) {
                let height = generator.height_at(x, z);
                min_height = min_height.min(height);
                max_height = max_height.max(height);
                assert!((2..CHUNK_HEIGHT as i32 - 2).contains(&height));
            }
        }

        assert!(
            max_height - min_height >= 34,
            "seed {seed} relief was only {} blocks",
            max_height - min_height
        );
    }
}

#[test]
fn generated_chunk_contains_strata_and_surface_materials() {
    let generator = TerrainGenerator::new(12345);
    let chunk = generator.generate_chunk(ChunkPos::new(0, 0));

    assert!(chunk.blocks().contains(&Block::Stone));
    assert!(
        chunk
            .blocks()
            .iter()
            .any(|block| matches!(block, Block::Grass | Block::Sand | Block::Snow))
    );
    assert!(chunk.non_air_count() > 4_000);
}

#[test]
fn rivers_create_water_below_sea_level() {
    let generator = TerrainGenerator::new(8080);
    let water_columns = (-512..=512)
        .step_by(8)
        .flat_map(|z| (-512..=512).step_by(8).map(move |x| (x, z)))
        .filter(|&(x, z)| generator.is_river(x, z))
        .filter(|&(x, z)| generator.height_at(x, z) < TerrainGenerator::SEA_LEVEL)
        .count();

    assert!(
        water_columns > 8,
        "expected river water columns, got {water_columns}"
    );
}
