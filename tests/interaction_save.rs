use std::{collections::HashMap, fs, time::SystemTime};

use fable_voxel::{
    block::Block,
    chunk::{BlockPos, CHUNK_SIZE, ChunkPos},
    raycast::raycast,
    save::{SAVE_VERSION, SaveData, load_world, save_world_atomic},
    world::World,
};
use glam::Vec3;

#[test]
fn voxel_dda_returns_hit_and_adjacent_position() {
    let target = BlockPos::new(3, 5, 7);
    let hit = raycast(Vec3::new(0.2, 5.5, 7.5), Vec3::X, 8.0, |pos| {
        if pos == target {
            Block::Stone
        } else {
            Block::Air
        }
    })
    .expect("ray should hit target");

    assert_eq!(hit.block, target);
    assert_eq!(hit.adjacent, BlockPos::new(2, 5, 7));
    assert_eq!(hit.normal, [-1, 0, 0]);
}

#[test]
fn boundary_edit_invalidates_only_affected_neighbors() {
    let mut world = World::new(7);
    let pos = BlockPos::new(CHUNK_SIZE as i32 - 1, 40, 4);
    world.set_block(pos, Block::Stone);
    let dirty = world.take_dirty_chunks();

    assert!(dirty.contains(&ChunkPos::new(0, 0)));
    assert!(dirty.contains(&ChunkPos::new(1, 0)));
    assert_eq!(dirty.len(), 2);
}

#[test]
fn ten_thousand_edits_remain_sparse_and_correct() {
    let mut world = World::new(88);
    for i in 0..10_000 {
        let pos = BlockPos::new(i % 257 - 128, 55 + (i % 7), i / 257 - 20);
        let block = if i % 2 == 0 { Block::Stone } else { Block::Air };
        world.set_block(pos, block);
        assert_eq!(world.get_block(pos), block);
    }
    assert_eq!(world.override_count(), 10_000);
}

#[test]
fn torch_index_tracks_placement_and_removal() {
    let mut world = World::new(5);
    let near = BlockPos::new(1, 60, 1);
    let far = BlockPos::new(80, 60, 80);
    world.set_block(far, Block::Torch);
    world.set_block(near, Block::Torch);

    let torches = world.nearest_torches(glam::Vec3::new(0.0, 60.0, 0.0), 1);
    assert_eq!(torches, vec![near]);
    world.set_block(near, Block::Air);
    assert_eq!(
        world.nearest_torches(glam::Vec3::new(0.0, 60.0, 0.0), 1),
        vec![far]
    );
}

#[test]
fn save_round_trips_one_hundred_times() {
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("fable-voxel-save-{unique}.ron"));
    let overrides = HashMap::from([
        (BlockPos::new(-1, 42, 5), Block::Torch),
        (BlockPos::new(16, 43, -17), Block::Water),
    ]);
    let mut data = SaveData::new(0xCAFE_BABE);
    data.player_position = [12.5, 80.0, -33.25];
    data.selected_block = Block::Leaves;
    data.overrides = overrides;

    for _ in 0..100 {
        save_world_atomic(&path, &data).unwrap();
        data = load_world(&path).unwrap();
        assert_eq!(data.version, SAVE_VERSION);
        assert_eq!(data.seed, 0xCAFE_BABE);
        assert_eq!(data.overrides.len(), 2);
        assert_eq!(data.selected_block, Block::Leaves);
    }
    fs::remove_file(path).unwrap();
}
