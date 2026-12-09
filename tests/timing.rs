use minute_counters::{CounterError, Outcome, TimedAggregator};

#[test]
fn query_timings_include_failures_and_keep_minutes_and_names_separate() {
    let mut a = TimedAggregator::default();
    a.record_at("db.users.find", Outcome::Success, 0, 10_000, 120)
        .unwrap();
    a.record_at("db.users.find", Outcome::Failure, 1, 30_000, 121)
        .unwrap();
    a.record_at("http.GET_/users", Outcome::Success, 0, 50_000, 122)
        .unwrap();
    a.record_at("db.users.find", Outcome::Success, 0, 90_000, 180)
        .unwrap();
    let batch = a.finalize(180).unwrap();
    assert_eq!(batch.len(), 2);
    assert_eq!(
        (
            batch[0].counters.succeeded,
            batch[0].counters.failed,
            batch[0].counters.warnings
        ),
        (1, 1, 1)
    );
    let d = &batch[0].duration;
    assert_eq!(
        (d.count, d.total_us, d.min_us, d.max_us),
        (2, 40_000, 10_000, 30_000)
    );
    assert_eq!(d.mean_ms(), 20.0);
    assert_eq!(a.pending_buckets(), 1);
    assert_eq!(a.discard_pending(), 1);
    assert_eq!(
        a.record_at("db.users.find", Outcome::Success, 0, 1, 120),
        Err(CounterError::FinalizedMinute)
    );
}

#[test]
fn rejected_measurements_do_not_change_either_timing_or_counts() {
    let mut a = TimedAggregator::with_limits(1, 1).unwrap();
    a.record_at("q", Outcome::Success, 0, 0, 120).unwrap();
    assert_eq!(
        a.record_at("q", Outcome::Failure, 0, 86_400_000_001, 120),
        Err(CounterError::Overflow)
    );
    assert_eq!(
        a.record_at("q", Outcome::Success, 0, 4, 120),
        Err(CounterError::Overflow)
    );
    assert_eq!(
        a.record_at("other", Outcome::Success, 0, 4, 120),
        Err(CounterError::Capacity)
    );
    let b = a.finalize(180).unwrap();
    assert_eq!(b[0].duration.count, 1);
    assert_eq!(b[0].duration.total_us, 0);
    assert_eq!(b[0].counters.failed, 0);
    assert!(a.finalize(-1).is_err());
}

#[test]
fn totals_reject_overflow_without_losing_completed_measurements() {
    use minute_counters::{MAX_DURATION_US, MAX_TOTAL_US};
    let mut a = TimedAggregator::default();
    let count = MAX_TOTAL_US / MAX_DURATION_US;
    for _ in 0..count {
        a.record_at("q", Outcome::Success, 0, MAX_DURATION_US, 120)
            .unwrap();
    }
    assert_eq!(
        a.record_at("q", Outcome::Failure, 0, MAX_DURATION_US, 120),
        Err(CounterError::Overflow)
    );
    let d = &a.finalize(180).unwrap()[0];
    assert_eq!(d.duration.count, count);
    assert_eq!(d.duration.total_us, count * MAX_DURATION_US);
    assert_eq!(d.counters.failed, 0);
}
