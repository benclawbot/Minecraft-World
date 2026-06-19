use fable_voxel::metrics::SampleSeries;

#[test]
fn sample_series_reports_average_and_percentiles() {
    let mut samples = SampleSeries::default();
    for value in 1..=100 {
        samples.push(value as f64);
    }
    assert_eq!(samples.len(), 100);
    assert!((samples.average() - 50.5).abs() < 0.001);
    assert_eq!(samples.percentile(0.95), 95.0);
    assert_eq!(samples.max(), 100.0);
}

#[test]
fn empty_sample_series_is_safe() {
    let samples = SampleSeries::default();
    assert_eq!(samples.average(), 0.0);
    assert_eq!(samples.percentile(0.99), 0.0);
    assert_eq!(samples.max(), 0.0);
}
