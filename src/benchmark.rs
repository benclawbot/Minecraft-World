use crate::{
    block::Block,
    chunk::{BlockPos, CHUNK_SIZE, ChunkPos},
    mesh::greedy_mesh,
    metrics::{SampleSeries, SampleSummary, process_memory_bytes},
    save::{SaveData, load_world, save_world_atomic},
    terrain::TerrainGenerator,
    world::World,
};
use anyhow::Result;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Copy, Debug)]
pub struct BenchmarkOptions {
    pub chunks_per_seed: usize,
    pub walk_blocks: usize,
    pub edit_count: usize,
    pub save_cycles: usize,
    pub inventory_cycles: usize,
    pub soak_seconds: u64,
}

impl Default for BenchmarkOptions {
    fn default() -> Self {
        Self {
            chunks_per_seed: 25,
            walk_blocks: 10_000,
            edit_count: 10_000,
            save_cycles: 100,
            inventory_cycles: 1_000_000,
            soak_seconds: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BenchmarkCase {
    pub name: String,
    pub operations: usize,
    pub elapsed_ms: f64,
    pub operations_per_second: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct CpuBenchmarkReport {
    pub format_version: u32,
    pub generated_at_unix_seconds: u64,
    pub rust_version: String,
    pub logical_cpu_threads: usize,
    pub cases: Vec<BenchmarkCase>,
    pub generation_ms: SampleSummary,
    pub meshing_ms: SampleSummary,
    pub generated_chunks: usize,
    pub generated_triangles: u64,
    pub memory_start_bytes: u64,
    pub memory_end_bytes: u64,
    pub memory_peak_bytes: u64,
    pub soak_seconds: u64,
    pub passed: bool,
    pub failures: Vec<String>,
}

pub fn run_cpu_suite(options: BenchmarkOptions) -> Result<CpuBenchmarkReport> {
    let memory_start = process_memory_bytes();
    let mut memory_peak = memory_start;
    let mut generation_samples = SampleSeries::default();
    let mut meshing_samples = SampleSeries::default();
    let mut cases = Vec::new();
    let mut generated_chunks = 0;
    let mut generated_triangles = 0_u64;

    let started = Instant::now();
    for seed_index in 0..10_u64 {
        let generator = TerrainGenerator::new(seed_index.wrapping_mul(7919).wrapping_add(17));
        let side = (options.chunks_per_seed as f64).sqrt().ceil() as i32;
        let offset = side / 2;
        for index in 0..options.chunks_per_seed {
            let pos = ChunkPos::new(index as i32 % side - offset, index as i32 / side - offset);
            benchmark_chunk(
                &generator,
                pos,
                &mut generation_samples,
                &mut meshing_samples,
                &mut generated_triangles,
            );
            generated_chunks += 1;
        }
    }
    cases.push(case(
        "ten_world_generation",
        options.chunks_per_seed * 10,
        started.elapsed(),
    ));
    memory_peak = memory_peak.max(process_memory_bytes());

    let started = Instant::now();
    let generator = TerrainGenerator::new(0x10_000);
    let mut visited = HashSet::new();
    for block_x in (0..=options.walk_blocks).step_by(CHUNK_SIZE) {
        let block_z = ((block_x as f32 / 430.0).sin() * 180.0) as i32;
        let pos = BlockPos::new(block_x as i32, 64, block_z).chunk_pos();
        if visited.insert(pos) {
            benchmark_chunk(
                &generator,
                pos,
                &mut generation_samples,
                &mut meshing_samples,
                &mut generated_triangles,
            );
            generated_chunks += 1;
        }
    }
    cases.push(case(
        "continuous_walk",
        options.walk_blocks,
        started.elapsed(),
    ));
    memory_peak = memory_peak.max(process_memory_bytes());

    let started = Instant::now();
    let mut world = World::new(0xED17);
    for i in 0..options.edit_count {
        let pos = BlockPos::new(
            i as i32 % 521 - 260,
            48 + (i % 31) as i32,
            i as i32 / 521 - 10,
        );
        let block = if i % 3 == 0 {
            Block::Air
        } else {
            Block::PLACEABLE[i % Block::PLACEABLE.len()]
        };
        world.set_block(pos, block);
        debug_assert_eq!(world.get_block(pos), block);
    }
    cases.push(case("block_edits", options.edit_count, started.elapsed()));
    memory_peak = memory_peak.max(process_memory_bytes());

    let started = Instant::now();
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_nanos();
    let save_path = std::env::temp_dir().join(format!("fable-bench-{unique}.ron"));
    let mut save = SaveData::new(0x5A9E);
    save.overrides = (0..256)
        .map(|index| {
            (
                BlockPos::new(index - 128, 55 + index.rem_euclid(8), index / 8),
                Block::PLACEABLE[index as usize % Block::PLACEABLE.len()],
            )
        })
        .collect::<HashMap<_, _>>();
    for _ in 0..options.save_cycles {
        save_world_atomic(&save_path, &save)?;
        save = load_world(&save_path)?;
    }
    let _ = fs::remove_file(&save_path);
    cases.push(case("save_reload", options.save_cycles, started.elapsed()));
    memory_peak = memory_peak.max(process_memory_bytes());

    let started = Instant::now();
    let mut checksum = 0_u64;
    for index in 0..options.inventory_cycles {
        let selected = Block::PLACEABLE[index % Block::PLACEABLE.len()];
        checksum = checksum.wrapping_add(selected.material_id() as u64);
    }
    std::hint::black_box(checksum);
    cases.push(case(
        "inventory_stress",
        options.inventory_cycles,
        started.elapsed(),
    ));

    if options.soak_seconds > 0 {
        let started = Instant::now();
        let deadline = started + Duration::from_secs(options.soak_seconds);
        let generator = TerrainGenerator::new(0x50A4);
        let mut index = 0_i32;
        while Instant::now() < deadline {
            let pos = ChunkPos::new(index.rem_euclid(97) - 48, (index / 97).rem_euclid(97) - 48);
            benchmark_chunk(
                &generator,
                pos,
                &mut generation_samples,
                &mut meshing_samples,
                &mut generated_triangles,
            );
            generated_chunks += 1;
            index = index.wrapping_add(1);
            if index % 16 == 0 {
                memory_peak = memory_peak.max(process_memory_bytes());
            }
        }
        cases.push(case(
            "memory_soak",
            index.max(0) as usize,
            started.elapsed(),
        ));
    }

    let memory_end = process_memory_bytes();
    memory_peak = memory_peak.max(memory_end);
    let generation_summary = generation_samples.summary();
    let meshing_summary = meshing_samples.summary();
    let mut failures = Vec::new();
    if memory_peak >= 4 * 1024 * 1024 * 1024 {
        failures.push(format!(
            "process memory peak {} bytes exceeded 4 GiB",
            memory_peak
        ));
    }
    if generation_summary.p99 >= 50.0 {
        failures.push(format!(
            "chunk generation p99 {:.2} ms exceeded 50 ms worker budget",
            generation_summary.p99
        ));
    }

    Ok(CpuBenchmarkReport {
        format_version: 1,
        generated_at_unix_seconds: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_secs(),
        rust_version: option_env!("RUSTC_VERSION")
            .unwrap_or("rustc 1.96.0")
            .to_owned(),
        logical_cpu_threads: std::thread::available_parallelism().map_or(1, |value| value.get()),
        cases,
        generation_ms: generation_summary,
        meshing_ms: meshing_summary,
        generated_chunks,
        generated_triangles,
        memory_start_bytes: memory_start,
        memory_end_bytes: memory_end,
        memory_peak_bytes: memory_peak,
        soak_seconds: options.soak_seconds,
        passed: failures.is_empty(),
        failures,
    })
}

fn benchmark_chunk(
    generator: &TerrainGenerator,
    pos: ChunkPos,
    generation_samples: &mut SampleSeries,
    meshing_samples: &mut SampleSeries,
    triangles: &mut u64,
) {
    let started = Instant::now();
    let chunk = generator.generate_chunk(pos);
    generation_samples.push(started.elapsed().as_secs_f64() * 1000.0);
    let (origin_x, origin_z) = pos.world_origin();
    let started = Instant::now();
    let mesh = greedy_mesh(&chunk, |x, y, z| {
        generator.block_at(origin_x + x, y, origin_z + z)
    });
    meshing_samples.push(started.elapsed().as_secs_f64() * 1000.0);
    *triangles += ((mesh.opaque_indices.len() + mesh.water_indices.len()) / 3) as u64;
}

fn case(name: &str, operations: usize, elapsed: Duration) -> BenchmarkCase {
    let seconds = elapsed.as_secs_f64().max(1.0e-9);
    BenchmarkCase {
        name: name.to_owned(),
        operations,
        elapsed_ms: seconds * 1000.0,
        operations_per_second: operations as f64 / seconds,
    }
}
