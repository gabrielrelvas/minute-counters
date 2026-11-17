use minute_counters::{Aggregator, CounterError, Outcome::*, MAX_TIMESTAMP};

#[test]
fn completed_minutes_are_immutable_and_warnings_overlap_outcomes() {
    let mut core = Aggregator::default();
    core.record_at("GET /files/{id}", Success, 1, 120).unwrap();
    core.record_at("GET /files/{id}", Failure, 0, 179).unwrap();
    assert!(core.finalize(179).unwrap().is_empty());
    let values = core.finalize(180).unwrap();
    assert_eq!(
        (values[0].interval_start, values[0].interval_end),
        (120, 180)
    );
    assert_eq!(
        (values[0].succeeded, values[0].failed, values[0].warnings),
        (1, 1, 1)
    );
    assert_eq!(
        core.record_at("GET /files/{id}", Success, 0, 120),
        Err(CounterError::FinalizedMinute)
    );
    assert!(core.finalize(180).unwrap().is_empty());
}

#[test]
fn backwards_clock_cannot_reopen_a_finalized_minute() {
    let mut core = Aggregator::default();
    core.finalize(300).unwrap();
    core.finalize(120).unwrap();
    assert_eq!(
        core.record_at("GET /ready", Success, 0, 299),
        Err(CounterError::FinalizedMinute)
    );
    core.record_at("GET /ready", Success, 0, 300).unwrap();
}

#[test]
fn capacity_bounds_old_minutes_but_preserves_existing_buckets() {
    let mut core = Aggregator::with_limits(2, 10).unwrap();
    core.record_at("WORKER media", Success, 0, 120).unwrap();
    core.record_at("WORKER media", Success, 0, 180).unwrap();
    assert_eq!(
        core.record_at("WORKER media", Failure, 0, 240),
        Err(CounterError::Capacity)
    );
    core.record_at("WORKER media", Failure, 0, 180).unwrap();
    assert_eq!(core.pending_buckets(), 2);
    assert_eq!(core.finalize(240).unwrap().len(), 2);
    core.record_at("WORKER media", Success, 0, 240).unwrap();
}

#[test]
fn overflow_rejects_the_whole_observation_without_partial_mutation() {
    let mut core = Aggregator::with_limits(2, 2).unwrap();
    core.record_at("GET /files/{id}", Success, 2, 120).unwrap();
    assert_eq!(
        core.record_at("GET /files/{id}", Failure, 1, 120),
        Err(CounterError::Overflow)
    );
    core.record_at("GET /files/{id}", Success, 0, 120).unwrap();
    assert_eq!(
        core.record_at("GET /files/{id}", Success, 0, 120),
        Err(CounterError::Overflow)
    );
    let values = core.finalize(180).unwrap();
    assert_eq!(
        (values[0].succeeded, values[0].failed, values[0].warnings),
        (2, 0, 2)
    );
}

#[test]
fn invalid_labels_limits_and_clocks_never_allocate_a_bucket() {
    assert!(Aggregator::with_limits(0, 1).is_err());
    assert!(Aggregator::with_limits(65_537, 1).is_err());
    assert!(Aggregator::with_limits(1, 1_000_000_001).is_err());
    let mut core = Aggregator::default();
    for label in ["", "  ", "GET /files\nsecret", &"x".repeat(201)] {
        assert_eq!(
            core.record_at(label, Success, 0, 120),
            Err(CounterError::InvalidOperation)
        );
    }
    for clock in [i64::MIN, -1, MAX_TIMESTAMP, i64::MAX] {
        assert_eq!(
            core.record_at("GET /files/{id}", Success, 0, clock),
            Err(CounterError::InvalidClock)
        );
    }
    assert!(core.finalize(i64::MAX).is_err());
    assert_eq!(core.pending_buckets(), 0);
}

#[test]
fn export_order_and_discard_are_deterministic_without_resetting_watermark() {
    let mut core = Aggregator::default();
    for (label, clock) in [
        ("POST /files", 180),
        ("GET /files/{id}", 120),
        ("DELETE /files/{id}", 120),
    ] {
        core.record_at(label, Success, 0, clock).unwrap();
    }
    let values = core.finalize(180).unwrap();
    assert_eq!(
        values
            .iter()
            .map(|v| v.operation.as_str())
            .collect::<Vec<_>>(),
        ["DELETE /files/{id}", "GET /files/{id}"]
    );
    assert_eq!(core.discard_pending(), 1);
    assert_eq!(core.discard_pending(), 0);
    assert_eq!(
        core.record_at("POST /files", Success, 0, 120),
        Err(CounterError::FinalizedMinute)
    );
}

#[test]
fn epoch_boundary_and_repeated_finalize_preserve_exact_totals() {
    let mut core = Aggregator::default();
    core.record_at("GET /ready", Success, 0, 0).unwrap();
    core.record_at("GET /ready", Failure, 1, 59).unwrap();
    core.record_at("GET /ready", Success, 0, 60).unwrap();
    assert!(core.finalize(59).unwrap().is_empty());
    let first = core.finalize(60).unwrap();
    assert_eq!(first[0].succeeded + first[0].failed, 2);
    assert!(core.finalize(60).unwrap().is_empty());
    let second = core.finalize(120).unwrap();
    assert_eq!((second[0].succeeded, second[0].failed), (1, 0));
}
