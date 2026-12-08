use cpustat::{compute_deltas, parse_snapshot, DeltaError};

#[test]
fn reports_counter_regression() {
    let previous = parse_snapshot("cpu 100 0 50 850 0 0 0 0 0 0\n").unwrap();
    let current = parse_snapshot("cpu 90 0 50 850 0 0 0 0 0 0\n").unwrap();
    let error = compute_deltas(&previous, &current).expect_err("regression should fail");
    assert!(matches!(error, DeltaError::CounterWentBackwards(name) if name == "cpu"));
}
