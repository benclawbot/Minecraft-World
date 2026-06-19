use anyhow::{Context, Result};
use fable_voxel::benchmark::{BenchmarkOptions, run_cpu_suite};
use std::{fs, path::PathBuf};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let soak_seconds = args
        .windows(2)
        .find(|pair| pair[0] == "--soak-seconds")
        .and_then(|pair| pair[1].parse().ok())
        .unwrap_or(0);
    let quick = args.iter().any(|arg| arg == "--quick");
    let options = if quick {
        BenchmarkOptions {
            chunks_per_seed: 4,
            walk_blocks: 1_000,
            edit_count: 1_000,
            save_cycles: 10,
            inventory_cycles: 100_000,
            soak_seconds,
        }
    } else {
        BenchmarkOptions {
            soak_seconds,
            ..Default::default()
        }
    };
    let report = run_cpu_suite(options)?;
    let path = PathBuf::from("reports").join("cpu-benchmark.json");
    fs::create_dir_all("reports").context("create reports directory")?;
    fs::write(&path, serde_json::to_vec_pretty(&report)?).context("write benchmark report")?;
    println!("{}", path.display());
    println!(
        "passed={} chunks={} generation_p99_ms={:.3} meshing_p99_ms={:.3} memory_peak_mb={:.1}",
        report.passed,
        report.generated_chunks,
        report.generation_ms.p99,
        report.meshing_ms.p99,
        report.memory_peak_bytes as f64 / 1_048_576.0
    );
    if !report.passed {
        anyhow::bail!("benchmark failures: {}", report.failures.join("; "));
    }
    Ok(())
}
