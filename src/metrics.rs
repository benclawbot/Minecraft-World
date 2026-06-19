use serde::Serialize;
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Clone, Debug, Default)]
pub struct SampleSeries {
    values: Vec<f64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct SampleSummary {
    pub count: usize,
    pub average: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

impl SampleSeries {
    pub fn push(&mut self, value: f64) {
        if value.is_finite() {
            self.values.push(value);
        }
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn average(&self) -> f64 {
        if self.values.is_empty() {
            0.0
        } else {
            self.values.iter().sum::<f64>() / self.values.len() as f64
        }
    }

    pub fn percentile(&self, percentile: f64) -> f64 {
        if self.values.is_empty() {
            return 0.0;
        }
        let mut values = self.values.clone();
        values.sort_by(f64::total_cmp);
        let rank = (percentile.clamp(0.0, 1.0) * values.len() as f64).ceil() as usize;
        values[rank.saturating_sub(1).min(values.len() - 1)]
    }

    pub fn max(&self) -> f64 {
        self.values.iter().copied().reduce(f64::max).unwrap_or(0.0)
    }

    pub fn summary(&self) -> SampleSummary {
        SampleSummary {
            count: self.len(),
            average: self.average(),
            p95: self.percentile(0.95),
            p99: self.percentile(0.99),
            max: self.max(),
        }
    }
}

pub fn process_memory_bytes() -> u64 {
    let pid = Pid::from_u32(std::process::id());
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map_or(0, |process| process.memory())
}
