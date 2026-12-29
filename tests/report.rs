//! What a report looks like.
use evenbench::Report;

#[test]
fn a_report_can_be_stored_and_printed() {
    let times = |t: f64| (0..40).map(|i| t + f64::from(i % 4)).collect::<Vec<_>>();
    let arms = vec![("old".into(), times(1000.0)), ("new".into(), times(400.0))];
    let mut report = Report::from_samples("checkout", arms, times(1000.0));
    report.environment.system = "linux x86_64".into();
    report.environment.threads = 4;
    assert_eq!(
        report.to_string(),
        "\
checkout: time
ARM   MEDIAN  CHANGE          INTERVAL  VERDICT
old  1.00 µs                            baseline
new   402 ns  -59.9%  -59.9% to -59.9%  faster
noise ±0.0%, 40 rounds of 1 operations, seed 0, linux x86_64, 4 threads"
    );
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["arms"][1]["verdict"], "Faster");
    assert_eq!(json["rounds"], 40);
}

#[test]
#[should_panic(expected = "at least 20 rounds")]
fn too_few_rounds() {
    let _ = Report::from_samples("x", vec![("a".into(), vec![1.0; 5])], vec![1.0; 5]);
}
