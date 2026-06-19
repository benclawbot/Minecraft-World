# ADR-0001: Native Rust and wgpu voxel engine

## Status

Accepted on June 19, 2026.

## Context

The target is a 2560x1600 LG Gram 16 with an Intel i7, 16 GB RAM, and integrated Iris Xe graphics. The game requires a 12-chunk default render distance, a 40 FPS minimum, a 60 FPS target, memory below 4 GB, and chunk generation that never blocks gameplay. The visual goal is atmospheric stylization rather than modern AAA rendering.

## Decision

Use a native Rust application with winit for the Windows event loop and wgpu on DirectX 12 for rendering. Keep deterministic world state, terrain generation, meshing, ray casting, saves, adaptive quality, and benchmarks in a GPU-independent library. Use bounded worker threads for generation and greedy meshing, while the main thread controls a strict per-frame GPU upload budget.

Render with a small forward pipeline: one directional shadow map, an analytic sky and lightweight cloud layer, opaque terrain, transparent animated water, and a minimal UI pass. Encode foliage and water movement in vertex shaders. Use fog, palette lighting, and distant silhouettes to extend perceived scale without expensive screen-space effects.

## Alternatives considered

Bevy would reduce initial scaffolding but introduces a larger dependency and scheduling surface than the tightly budgeted renderer needs. Godot would provide editor tooling but give less direct control over chunk upload scheduling and draw submission. A browser build would be easier to distribute but would make memory limits, worker behavior, pointer lock, and integrated-GPU performance less predictable.

## Consequences

The project owns more low-level rendering code, but every allocation, worker queue, mesh upload, pass, and quality reduction is explicit and measurable. The executable is self-contained because WGSL shaders are embedded at compile time. DirectX 12 avoids unrelated Vulkan layer failures on the target Windows installation. Rendering and simulation remain separable, so headless stress tests can run quickly and deterministically.

