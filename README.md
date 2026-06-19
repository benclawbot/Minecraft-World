# Fable Voxel

Fable Voxel is a native Windows creative voxel sandbox built specifically for an LG Gram 16-class machine with an Intel i7, 16 GB RAM, Intel Iris Xe graphics, and a 2560x1600 display. It favors stylized atmosphere, scenic terrain, and consistent frame pacing over expensive realism.

The game includes deterministic mountains, valleys, plateaus, cliffs, rivers, trees, water, editable blocks, atomic saves, a dynamic sun and moon, atmospheric fog, layered procedural clouds, distant silhouettes, GPU foliage wind, animated water, ambient and directional lighting, emissive torches, one bounded shadow cascade, frustum and distance culling, greedy meshing, worker-thread chunk generation, mesh caching, and automatic quality scaling.

## Quick start

Run `FableVoxel.exe`. Click the window to capture the mouse. The game saves to `saves/world.ron` next to the executable.

| Control | Action |
|---|---|
| Mouse | Look |
| W A S D | Move |
| Space / Shift | Fly up / down |
| Left Control | Sprint |
| Left click | Mine block |
| Right click | Place selected block |
| 1–8 | Select stone, dirt, grass, sand, snow, wood, leaves, or torch |
| F5 | Save |
| F9 | Reload |
| Escape | Release mouse |

## Build

Install stable Rust with the x86_64-pc-windows-msvc toolchain and Visual Studio 2022 C++ Build Tools. From a Visual Studio x64 developer shell, run `cargo build --release --bins`. The game is produced at `target/release/fable-voxel.exe`, and the headless benchmark is produced at `target/release/voxel-bench.exe`.

The renderer uses wgpu 29.0.3 on DirectX 12 and winit 0.30.13. DirectX 12 is selected deliberately to avoid unrelated Vulkan layer configuration on the target Windows laptop.

## Performance validation

Run `voxel-bench.exe` for the complete CPU and persistence suite. It generates ten seeded worlds, simulates a 10,000-block traversal, performs 10,000 edits, saves and reloads 100 times, stresses block selection one million times, measures generation and meshing spikes, and writes `reports/cpu-benchmark.json`.

Run `FableVoxel.exe --benchmark-seconds 60` for a fullscreen 2560x1600 GPU and streaming benchmark. It warms up for five seconds, moves continuously through the world, samples frame times and memory, then writes `reports/gpu-benchmark.json` and exits.

Run `voxel-bench.exe --soak-seconds 7200` for the required two-hour memory soak. This intentionally takes two hours and writes its result into the CPU benchmark report. A release candidate should retain both JSON files with its build.

## Measured target result

The June 19, 2026 release-mode run on Intel Iris Xe at 2560x1600 sampled 3,010 frames over 30 seconds while moving and streaming continuously. It measured 100.33 average FPS, 9.97 ms average frame time, 17.48 ms p95, 22.81 ms p99, 286.6 MB peak process memory, 577 loaded chunks, and quality step zero. The separate CPU suite generated and meshed 876 chunks with 1.13 ms generation p99 and 7.58 ms meshing p99.

These results exceed the 40 FPS minimum, 60 FPS target, 12-chunk default render distance, and 4 GB memory ceiling on the tested machine. The two-hour soak command is supplied as a release gate; the included short run is not represented as a completed two-hour test.

## Architecture

Pure world logic lives in the library and does not depend on the GPU. Chunk generation and greedy meshing run through bounded worker channels. The gameplay thread accepts at most two completed chunk uploads per frame, which prevents generation bursts from freezing interaction. Player changes are sparse overrides, so saving does not serialize generated terrain.

The renderer uses explicit passes for the shadow map, analytic sky and clouds, opaque terrain, transparent water, and crosshair. Visual quality comes from palette, sky gradients, atmospheric perspective, silhouettes, motion, and composition rather than PBR, SSR, ray tracing, global illumination, or volumetric ray marching.

Architectural rationale is recorded in [ADR-0001](docs/decisions/0001-native-rust-wgpu.md). The complete design and implementation plan are under `docs/superpowers`.
