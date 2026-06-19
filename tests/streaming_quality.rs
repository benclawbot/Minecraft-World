use std::{thread, time::Duration};

use fable_voxel::{
    block::Block,
    chunk::Chunk,
    chunk::ChunkPos,
    quality::AdaptiveQuality,
    streaming::{prioritized_chunks, StreamWorkerPool},
};

#[test]
fn streaming_requests_are_deduplicated_and_bounded() {
    let pool = StreamWorkerPool::new(42, 1, 2);
    assert!(pool.request(ChunkPos::new(0, 0)));
    assert!(!pool.request(ChunkPos::new(0, 0)));
    assert!(pool.pending_len() <= 2);
}

#[test]
fn generation_runs_off_the_calling_thread() {
    let caller = thread::current().id();
    let pool = StreamWorkerPool::new(99, 1, 4);
    assert!(pool.request(ChunkPos::new(2, -3)));

    let result = (0..200)
        .find_map(|_| {
            thread::sleep(Duration::from_millis(5));
            pool.try_recv()
        })
        .expect("worker should generate a chunk");

    assert_ne!(result.worker_thread, caller);
    assert_eq!(result.pos, ChunkPos::new(2, -3));
    assert!(!result.mesh.is_empty());
}

#[test]
fn edited_chunks_can_be_remeshed_on_workers() {
    let pool = StreamWorkerPool::new(99, 1, 4);
    let mut chunk = Chunk::new(ChunkPos::new(7, 7));
    chunk.set(1, 126, 3, Block::Stone);
    assert!(pool.request_remesh(chunk));

    let result = (0..200)
        .find_map(|_| {
            thread::sleep(Duration::from_millis(5));
            pool.try_recv()
        })
        .expect("worker should remesh edited chunk");
    assert_eq!(result.mesh.opaque_quads, 6);
}

#[test]
fn chunk_priority_starts_at_player_and_biases_forward() {
    let chunks = prioritized_chunks(ChunkPos::new(4, -2), 3, [1.0, 0.0]);
    assert_eq!(chunks[0], ChunkPos::new(4, -2));
    let forward = chunks
        .iter()
        .position(|pos| *pos == ChunkPos::new(5, -2))
        .unwrap();
    let backward = chunks
        .iter()
        .position(|pos| *pos == ChunkPos::new(3, -2))
        .unwrap();
    assert!(forward < backward);
}

#[test]
fn adaptive_quality_degrades_in_visual_cost_order() {
    let mut scaler = AdaptiveQuality::default();
    let original = scaler.settings();

    for _ in 0..4 {
        scaler.update(40.0, 0.25);
    }
    let shadows_reduced = scaler.settings();
    assert!(shadows_reduced.shadow_distance < original.shadow_distance);
    assert_eq!(shadows_reduced.cloud_density, original.cloud_density);

    for _ in 0..4 {
        scaler.update(40.0, 0.25);
    }
    let clouds_reduced = scaler.settings();
    assert!(clouds_reduced.cloud_density < shadows_reduced.cloud_density);
    assert_eq!(
        clouds_reduced.foliage_motion,
        shadows_reduced.foliage_motion
    );

    for _ in 0..4 {
        scaler.update(40.0, 0.25);
    }
    let foliage_reduced = scaler.settings();
    assert!(foliage_reduced.foliage_motion < clouds_reduced.foliage_motion);
    assert_eq!(
        foliage_reduced.render_distance,
        clouds_reduced.render_distance
    );

    for _ in 0..4 {
        scaler.update(40.0, 0.25);
    }
    assert!(
        scaler.settings().render_distance < foliage_reduced.render_distance
    );
}

#[test]
fn quality_restoration_uses_long_hysteresis() {
    let mut scaler = AdaptiveQuality::default();
    for _ in 0..8 {
        scaler.update(35.0, 0.25);
    }
    let degraded = scaler.settings();

    for _ in 0..16 {
        scaler.update(60.0, 0.25);
    }
    assert_eq!(scaler.settings(), degraded);
    for _ in 0..4 {
        scaler.update(60.0, 0.25);
    }
    assert_ne!(scaler.settings(), degraded);
}
