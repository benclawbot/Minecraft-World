# Fable Voxel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a native, playable, stylized voxel sandbox with asynchronous chunk streaming and measurable LG Gram/Iris Xe performance.

**Architecture:** Pure deterministic world logic lives in the library. Worker threads generate and mesh chunks through bounded channels. A wgpu renderer consumes meshes under an upload budget and renders sky, clouds, shadows, opaque terrain, water, and UI in explicit passes.

**Tech Stack:** Rust 1.96, wgpu 29.0.3, winit 0.30.13, glam, bytemuck, crossbeam-channel, serde, ron, tracing.

## Global Constraints

Minimum 40 FPS and target 60 FPS at 2560x1600 on Iris Xe.
Default render distance is 12 chunks and process memory must remain below 4 GB.
Chunk generation and meshing never run on the gameplay thread.
No ray tracing, global illumination, SSR, volumetric lighting, expensive shadow cascades, or PBR.
All gameplay logic uses test-first development.

---

### Task 1: Project and world contracts

**Files:** `Cargo.toml`, `src/lib.rs`, `src/block.rs`, `src/chunk.rs`, `tests/world_contract.rs`

**Produces:** `Block`, `ChunkPos`, `BlockPos`, `Chunk`, coordinate conversion, compact block storage.

- [ ] Write tests for block properties, negative coordinate conversion, chunk indexing, and memory size.
- [ ] Run tests and confirm missing-module failures.
- [ ] Implement the contracts.
- [ ] Run tests, formatting, and clippy.

### Task 2: Scenic deterministic terrain

**Files:** `src/terrain.rs`, `tests/terrain_generation.rs`

**Consumes:** `Chunk`, `ChunkPos`, `Block`.
**Produces:** `TerrainGenerator::generate_chunk`, `TerrainGenerator::height_at`.

- [ ] Write determinism and ten-seed scenic-range tests.
- [ ] Confirm failures.
- [ ] Implement warped multi-field terrain, rivers, strata, water, snow, and deterministic trees.
- [ ] Verify tests and benchmark generation latency.

### Task 3: Greedy meshing

**Files:** `src/mesh.rs`, `tests/greedy_mesh.rs`

**Consumes:** chunk block samples.
**Produces:** compact `Vertex`, `MeshData`, and `greedy_mesh`.

- [ ] Write tests for one block, solid volume face merging, transparent separation, and boundary sampling.
- [ ] Confirm failures.
- [ ] Implement six-axis greedy meshing and material flags.
- [ ] Verify face-count reductions and tests.

### Task 4: Streaming and adaptive quality

**Files:** `src/streaming.rs`, `src/quality.rs`, `tests/streaming_quality.rs`

**Produces:** bounded worker pool, prioritized requests, upload budget, and hysteretic quality scaler.

- [ ] Write tests for deduplication, bounded queues, priority order, and quality transition order.
- [ ] Confirm failures.
- [ ] Implement workers and scaler.
- [ ] Verify no generation executes on the caller thread.

### Task 5: Editing, ray casting, and persistence

**Files:** `src/raycast.rs`, `src/world.rs`, `src/save.rs`, `tests/interaction_save.rs`

**Produces:** voxel DDA, sparse overrides, atomic versioned saves.

- [ ] Write ray-hit, edit, boundary invalidation, and 100-cycle round-trip tests.
- [ ] Confirm failures.
- [ ] Implement the interaction and save contracts.
- [ ] Run the 10,000-edit stress test.

### Task 6: Native renderer and controls

**Files:** `src/main.rs`, `src/app.rs`, `src/camera.rs`, `src/renderer.rs`, `src/gpu_mesh.rs`, `shaders/*.wgsl`

**Consumes:** streamed `MeshData`.
**Produces:** Windows application with fly controls, mining, placement, sky, fog, sun/moon, clouds, water, foliage wind, one shadow cascade, and crosshair.

- [ ] Compile a window and adapter smoke test.
- [ ] Add terrain and sky rendering.
- [ ] Add water, clouds, foliage motion, shadows, and UI.
- [ ] Integrate input, streaming, editing, and persistence.
- [ ] Run a timed release-mode smoke test and inspect telemetry.

### Task 7: Benchmarks and release documentation

**Files:** `src/bin/voxel-bench.rs`, `src/metrics.rs`, `README.md`, `docs/decisions/0001-native-rust-wgpu.md`

**Produces:** JSON benchmark report, stress scenarios, soak mode, and exact build/run controls.

- [ ] Implement the required deterministic stress scenarios.
- [ ] Run unit tests, clippy, release build, and benchmark suite.
- [ ] Record measured results without claiming unrun hardware gates.
- [ ] Document controls, architecture, tuning, and the two-hour LG Gram release procedure.

