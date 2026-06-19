# Fable Voxel — Design Specification

## Product

Fable Voxel is a native Windows creative voxel sandbox optimized for an LG Gram 16 with an Intel i7, 16 GB RAM, Iris Xe graphics, and a 2560x1600 display. The first release is a complete playable vertical slice: deterministic terrain, exploration, mining, placement, saving, loading, stylized day/night rendering, water, foliage, clouds, and automatic quality scaling.

The visual direction is stylized beauty rather than technical realism. Strong silhouettes, sky color, fog, palette, motion, and composition carry the image. Expensive screen-space and physically based techniques are excluded.

## Architecture

The project is a single Rust workspace with one library and two binaries. The library owns deterministic game logic and is independent of the GPU. The `fable-voxel` binary owns the window, input, streaming orchestration, and wgpu renderer. The `voxel-bench` binary runs deterministic stress scenarios without requiring a window.

Chunks are 16x128x16 blocks. World storage is sparse: generated chunks are cached only inside the streaming radius, while player edits are persisted as compact per-position overrides. Generation and meshing occur on worker threads. The main thread accepts a bounded number of completed meshes per frame and never performs terrain generation.

Rendering uses a forward pipeline with opaque terrain, a separate translucent water pass, an analytic sky pass, lightweight cloud geometry, and a small UI pass. Terrain uses greedy meshing, frustum culling, distance culling, and one directional shadow map. Water and foliage motion are vertex-shader effects. Fog and color grading are folded into the terrain and water fragment shaders.

## World Generation

Terrain generation is deterministic for a 64-bit seed and combines low-frequency continental, ridge, erosion, valley, and river fields. The height function produces large valleys, plateaus, cliff bands, and mountain ranges. Rivers are derived from a warped low-frequency field and cut broad channels toward sea level.

Surface composition uses stone, dirt, grass, sand, snow, water, wood, leaves, and emissive torch blocks. Trees are placed deterministically with spacing based on a hash grid. The generator exposes pure functions so ten-seed scenic and determinism tests can run without the renderer.

## Meshing and Streaming

Greedy meshing merges coplanar faces with the same material and lighting class. Opaque and translucent geometry are emitted separately. Neighbor edge samples are included when meshing so hidden boundary faces are removed.

The streaming controller prioritizes chunks by squared horizontal distance and forward bias. Requests are deduplicated. Results move through bounded channels to prevent unbounded memory growth. A per-frame upload budget smooths GPU allocation spikes. Block edits invalidate only the owning chunk and a neighbor when the edit lies on a boundary.

## Interaction and Persistence

The player uses a flying creative controller with mouse look, collision-free movement, sprint, mining, block placement, and a numeric material palette. A voxel DDA ray cast selects blocks. Left click removes the selected block; right click places the selected material against the hit face.

World saves contain a format version, seed, player transform, time of day, selected material, and only block overrides. Writes are atomic through a temporary file and rename. Loading validates the version and bounds before accepting data.

## Visual Systems

The sky uses an analytic gradient driven by sun elevation, with distinct dawn, noon, sunset, night, moon, and horizon colors. Clouds are a wrapped field of low-poly translucent formations with several heights and shader coloration; no volumetric ray marching is used. Distant fog and mountain silhouettes hide chunk boundaries and extend perceived scale.

Water uses a dedicated material with vertex waves, a view-angle sky reflection approximation, transparency, and a bright shallow-edge tint. Grass tops and leaf blocks receive GPU wind displacement. Sun and moon direction change continuously. Ambient skylight and emissive torch contribution are evaluated in the terrain shader.

One adjustable directional shadow map covers the near field. It uses one cascade, a bounded resolution, and a bounded distance. Quality scaling can disable it before gameplay systems are affected.

## Adaptive Quality

The scaler consumes a rolling frame-time average and applies hysteresis. Below 45 FPS it reduces shadow distance first, then cloud density, foliage motion amplitude, and render distance. Above 57 FPS for a sustained interval it restores settings in reverse order. Simulation, world generation, save fidelity, and block interaction never change.

Defaults target 12 chunks, 1024-pixel shadows, full foliage motion, and full cloud density. The hard minimum render distance is 6 chunks.

## Performance Instrumentation

Frame CPU time, GPU submission categories, generated chunks, meshed faces, upload time, loaded chunks, worker queue depth, and process memory are sampled. The window title shows FPS, frame time, chunk count, and quality tier. Benchmark mode emits a machine-readable JSON report.

Budgets are terrain rendering below 6 ms, lighting updates below 2 ms, physics below 1 ms, UI below 1 ms, cloud rendering below 1 ms, memory below 4 GB, minimum 40 FPS, and target 60 FPS.

## Validation

Automated tests cover ten deterministic seeds, a simulated 10,000-block traversal, 10,000 mining and placement edits, 100 save/reload cycles, palette stress, chunk-generation latency distributions, bounded streaming queues, and adaptive-quality transitions.

The benchmark binary supports a configurable soak duration and records memory growth. The two-hour soak and exact 40 FPS target are release gates but cannot be honestly certified by short unit tests. They must be run on the stated LG Gram profile using the release binary and retained JSON report.

## Alternatives Considered

Bevy would shorten scaffolding but adds a larger dependency and scheduling surface than this tightly budgeted renderer needs. Godot would provide tooling but reduce low-level control over chunk upload and draw scheduling. A browser build would ease distribution but create less predictable memory, threading, pointer-lock, and integrated-GPU behavior. Native Rust with wgpu is selected for explicit resource control, DirectX 12 support, and portable shader code.

