# Minecraft World

![Minecraft World · Project House](assets/project-house-game-hero.webp)


Minecraft World is a native Windows voxel sandbox focused on scenic procedural worlds, responsive creative-mode building, and unusually high performance on integrated graphics. The executable identifies itself as **Fable Voxel**, the engine and game name used throughout the source.

It was designed around an LG Gram 16-class target: Intel i7 CPU, 16 GB RAM, Intel Iris Xe graphics, and a 2560×1600 display. Instead of chasing expensive AAA techniques, the renderer concentrates its budget on atmosphere, color, silhouettes, motion, and long vistas.

> This is an independent voxel-engine project inspired by block-building sandbox games. It is not affiliated with or endorsed by Mojang Studios or Microsoft.

## Screenshots

### Coastline, river system, atmospheric clouds, and water

![Coastline and river running at 272 FPS on Intel Iris Xe](docs/images/coastline-272fps.png)

### Forested mountain terrain and deep valley

![Forested mountain terrain running at 298 FPS on Intel Iris Xe](docs/images/mountain-298fps.png)

The screenshots show live gameplay readings of **272 FPS** and **298 FPS** on Intel Iris Xe. These are observed scene-level results rather than controlled averages; the reproducible benchmark results are documented separately below.

## What it does

Minecraft World generates deterministic voxel terrain from a 64-bit seed. The generator combines broad continental forms, ridge fields, erosion, valley shaping, plateaus, warped rivers, beaches, snow lines, material strata, and deterministic tree placement. The result is intended to create memorable vistas rather than Alpha-era rolling noise.

The current build is a playable creative sandbox. You can fly through the world, mine blocks, place materials from the hotbar, save and reload changes, explore an animated day/night environment, and stream new terrain continuously without running world generation on the gameplay thread.

Visual systems include:

- Analytic sky gradients with dynamic sun and moon movement.
- Lightweight, infinitely scrolling procedural cloud layers.
- Atmospheric fog and distant mountain silhouettes.
- Animated translucent water with vertex waves and sky-reflection approximation.
- GPU-driven foliage sway with no per-leaf CPU simulation.
- Ambient skylight, directional sun lighting, emissive torches, and one bounded shadow cascade.
- Palette-based color grading designed for clarity and atmosphere instead of PBR realism.

World and engine systems include:

- 16×128×16 chunks with compact one-byte block storage.
- Boundary-aware greedy meshing with separate opaque and water geometry.
- Bounded worker queues for generation and remeshing.
- Frustum culling, distance culling, mesh caching, and per-frame upload budgets.
- Sparse block overrides, so saves store edits rather than regenerated terrain.
- Atomic, versioned save files with input validation and size limits.
- Automatic quality scaling that preserves gameplay and simulation fidelity.
- Headless CPU, persistence, streaming, and memory benchmark tooling.

## Performance

The game was built around a minimum target of 40 FPS, a preferred target of 60 FPS, a default 12-chunk render distance, and a process-memory ceiling of 4 GB.

### Observed gameplay

The attached screenshots show 272 FPS and 298 FPS during normal exploration after the nearby world had streamed in. Both captures used the Intel Iris Xe adapter with quality tier `q0`, meaning the automatic quality scaler had not reduced shadows, clouds, foliage motion, or render distance.

### Reproducible 2560×1600 benchmark

A release-mode fullscreen run on June 19, 2026 continuously moved and streamed terrain for 30 sampled seconds:

| Metric | Result |
|---|---:|
| GPU | Intel Iris Xe Graphics |
| Resolution | 2560×1600 |
| Average FPS | 100.33 |
| Average frame time | 9.97 ms |
| p95 frame time | 17.48 ms |
| p99 frame time | 22.81 ms |
| Peak process memory | 286.6 MB |
| Loaded chunks | 577 |
| Final quality tier | q0 |

The benchmark is intentionally more demanding than a still gameplay view: it runs fullscreen at the target resolution while moving continuously and forcing chunk generation, meshing, upload, culling, and eviction.

### CPU and persistence suite

The release benchmark generated and meshed 876 chunks while also running the required world, traversal, edit, save, reload, and inventory scenarios:

| Metric | Result |
|---|---:|
| Chunk generation average | 0.54 ms |
| Chunk generation p99 | 1.13 ms |
| Greedy meshing average | 4.70 ms |
| Greedy meshing p99 | 7.58 ms |
| Benchmark process peak memory | 8.2 MB |
| Seeds generated | 10 |
| Continuous traversal | 10,000 blocks |
| Block edits | 10,000 |
| Save/reload cycles | 100 |

A separate 120-second accelerated soak generated and meshed 20,228 chunks with an 8.7 MB benchmark-process peak. The two-hour release gate is available through the command below; the shorter soak is not presented as a completed two-hour test.

## Adaptive quality

The scaler watches rolling frame time and uses hysteresis to avoid visual flicker. If performance remains below 45 FPS, it reduces cost in this order:

1. Shadow distance and resolution.
2. Cloud density.
3. Foliage animation amplitude.
4. Render distance, down to a hard minimum of six chunks.

Gameplay functionality, world generation, block interaction, save fidelity, and simulation quality are never reduced.

## Controls

| Control | Action |
|---|---|
| Mouse | Look |
| W / A / S / D | Move |
| Space / Shift | Fly up / down |
| Left Control | Sprint |
| Left click | Mine block |
| Right click | Place selected block |
| 1–8 | Select stone, dirt, grass, sand, snow, wood, leaves, or torch |
| F5 | Save |
| F9 | Reload |
| Escape | Release the mouse |

The game writes its world state to `saves/world.ron`.

## Build and run

Requirements:

- Windows 10 or Windows 11 with DirectX 12 support.
- Stable Rust with the `x86_64-pc-windows-msvc` toolchain.
- Visual Studio 2022 C++ Build Tools.

Open an x64 Visual Studio developer shell, then run:

```powershell
cargo build --release --bins
.\target\release\fable-voxel.exe
```

The build embeds its WGSL shaders, so the release executable does not require a separate assets directory.

## Validation commands

Run all tests and lint checks:

```powershell
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Run the complete CPU and persistence suite:

```powershell
.\target\release\voxel-bench.exe
```

Run a fullscreen GPU and streaming benchmark:

```powershell
.\target\release\fable-voxel.exe --benchmark-seconds 60
```

Run the full two-hour memory soak:

```powershell
.\target\release\voxel-bench.exe --soak-seconds 7200
```

Reports are written to `reports/cpu-benchmark.json` and `reports/gpu-benchmark.json`.

## Architecture

The project separates deterministic game logic from graphics. Terrain generation, chunk storage, meshing, ray casting, save handling, adaptive quality, and benchmark scenarios live in the library and can be tested without opening a GPU window.

The native application uses:

- **Rust 1.96** for predictable native performance and memory control.
- **wgpu 29** with the DirectX 12 backend for rendering.
- **winit 0.30** for the Windows event loop, input, and window lifecycle.
- **glam** for camera and matrix math.
- **crossbeam-channel** for bounded worker communication.
- **serde + RON** for readable, versioned world saves.

The render sequence is explicit:

1. A single directional shadow-map pass covers the near field.
2. An analytic full-screen sky pass draws gradients, sun, moon, clouds, and silhouettes.
3. The opaque terrain pass draws culled greedy meshes with fog and stylized lighting.
4. The transparent water pass draws back-to-front with animated wave displacement.
5. A minimal UI pass draws the crosshair and material hotbar.

Generation and meshing run on a small worker pool. The gameplay thread requests prioritized chunks based on distance and camera direction, consumes at most two completed builds per frame, and uploads meshes incrementally. Bounded request/result channels prevent unbounded memory growth and keep streaming pressure away from input and rendering.

## Repository layout

```text
src/
  app.rs          Window events, input, gameplay loop, and streaming orchestration
  benchmark.rs    Automated CPU, edit, save, traversal, and soak scenarios
  block.rs        Block types and render/material properties
  camera.rs       Camera transforms and frustum checks
  chunk.rs        Chunk coordinates and compact block storage
  mesh.rs         Boundary-aware greedy mesher
  renderer.rs     DirectX 12/wgpu render passes and adaptive visual settings
  save.rs         Validated, atomic world persistence
  streaming.rs    Bounded generation and remeshing workers
  terrain.rs      Scenic deterministic world generator
  world.rs        Loaded chunks, sparse edits, dirty regions, and torch indexing
shaders/
  scene.wgsl      Sky, terrain, water, shadows, fog, foliage, and torch lighting
  ui.wgsl         Crosshair and hotbar
tests/            Behavioral and stress-oriented integration tests
```

The architectural rationale is recorded in [ADR-0001](docs/decisions/0001-native-rust-wgpu.md). The original design specification and implementation plan are under `docs/superpowers`.
