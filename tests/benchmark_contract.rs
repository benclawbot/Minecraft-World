use fable_voxel::benchmark::{BenchmarkOptions, run_cpu_suite};

#[test]
fn quick_benchmark_covers_required_scenarios() {
    let report = run_cpu_suite(BenchmarkOptions {
        chunks_per_seed: 1,
        walk_blocks: 64,
        edit_count: 100,
        save_cycles: 3,
        inventory_cycles: 1_000,
        soak_seconds: 0,
    })
    .unwrap();

    let names: Vec<_> = report.cases.iter().map(|case| case.name.as_str()).collect();
    assert!(names.contains(&"ten_world_generation"));
    assert!(names.contains(&"continuous_walk"));
    assert!(names.contains(&"block_edits"));
    assert!(names.contains(&"save_reload"));
    assert!(names.contains(&"inventory_stress"));
    assert!(report.memory_peak_bytes < 4 * 1024 * 1024 * 1024);
}
