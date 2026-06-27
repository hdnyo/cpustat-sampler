use cpustat::{compute_deltas, parse_snapshot, read_snapshot_from_reader, DeltaError, ParseError};
use std::io::Cursor;

fn aggregate_sample() -> &'static str {
    "cpu 100 0 50 850 0 0 0 0 0 0\ncpu0 40 0 10 450 0 0 0 0 0 0\nintr 1\n"
}

#[test]
fn parses_overall_and_core_lines() {
    let snapshot = parse_snapshot(aggregate_sample()).expect("sample should parse");
    assert_eq!(snapshot.cpus.len(), 2);
    let overall = snapshot.overall().expect("overall cpu line");
    assert_eq!(overall.total(), 1000);
    assert_eq!(overall.idle_total(), 850);
    assert_eq!(overall.busy_total(), 150);
}

#[test]
fn fills_optional_counters_with_zero() {
    let snapshot = parse_snapshot("cpu 10 0 5 85\n").expect("short line should parse");
    let overall = snapshot.overall().expect("overall cpu line");
    assert_eq!(overall.total(), 100);
    assert_eq!(overall.steal, 0);
}

#[test]
fn rejects_bad_counter_text() {
    let error = parse_snapshot("cpu 1 2 nope 4\n").expect_err("bad counter should fail");
    assert!(matches!(error, ParseError::BadLine { .. }));
}

#[test]
fn reads_from_buffered_input() {
    let snapshot = read_snapshot_from_reader(Cursor::new(aggregate_sample()))
        .expect("reader should parse");
    assert_eq!(snapshot.cpus.len(), 2);
}

#[test]
fn computes_busy_delta_percent() {
    let previous = parse_snapshot("cpu 100 0 50 850 0 0 0 0 0 0\n").unwrap();
    let current = parse_snapshot("cpu 150 0 50 900 0 0 0 0 0 0\n").unwrap();
    let deltas = compute_deltas(&previous, &current).expect("delta should compute");
    assert_eq!(deltas.len(), 1);
    assert_eq!(deltas[0].total, 100);
    assert_eq!(deltas[0].busy, 50);
    assert!((deltas[0].usage_percent - 50.0).abs() < f64::EPSILON);
}

#[test]
fn rejects_missing_previous_core() {
    let previous = parse_snapshot("cpu 100 0 50 850 0 0 0 0 0 0\n").unwrap();
    let current = parse_snapshot("cpu 110 0 50 900 0 0 0 0 0 0\ncpu0 10 0 5 85 0 0 0 0 0 0\n").unwrap();
    let error = compute_deltas(&previous, &current).expect_err("new core should fail");
    assert!(matches!(error, DeltaError::MissingPrevious(name) if name == "cpu0"));
}

#[test]
fn rejects_unchanged_counters() {
    let snapshot = parse_snapshot("cpu 100 0 50 850 0 0 0 0 0 0\n").unwrap();
    let error = compute_deltas(&snapshot, &snapshot).expect_err("no elapsed time should fail");
    assert!(matches!(error, DeltaError::NoElapsedTime));
}
