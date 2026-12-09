# Operation timing extension

This additive in-memory extension does not change Aggregator, MinuteDelta or counter wire contract v1. It does not enable a new Vestigo payload. Receiver agreement and a separate versioned ingestion contract are required before export.

TimedAggregator records exactly one completed outcome plus its elapsed duration per observation. Its record_at arguments are operation, outcome, warnings, duration_us and completion Unix seconds. Use fixed names such as db.users.find_by_id, db.access_requests.approve or http.POST_/v1/access/request. Never derive labels from SQL text, parameters, IDs or raw URLs. Queries and HTTP requests are distinct series: a request may execute several queries. Do not add their timings together as request latency.

Use a monotonic clock for elapsed duration; wall-clock Unix seconds only select the completion minute. Capture elapsed time before recording metrics. Each SDK is synchronous, single-owner and has no database hooks, I/O or automatic query instrumentation. Database timing scope (pool wait, execution and/or row decoding) must be defined consistently by the host. Failed operations and completed timeouts count too; cancelled/dropped futures require host instrumentation.

Durations are integer microseconds, from zero through 86,400,000,000 (24 hours). Total per operation-minute cannot exceed 9,007,199,254,740,991 microseconds. Reject invalid duration types, negative values and duration/sum overflow using the existing overflow error, before touching the outcome counters. Remaining validation and count/capacity/watermark rules are those of Aggregator. Errors never partly record a measurement. Every timed outcome has exactly one sample.

Finalized deltas contain the original counters and immutable duration statistics: count, total_us, min_us and max_us. mean_ms = total_us / count / 1000. Only nonempty buckets are exported. Combine periods by adding counts and totals, then dividing: never average their averages. Minima and maxima combine with min/max. These summaries do not provide percentiles or latency distributions; a mean can hide slow outliers. No percentile may be inferred from a mean/min/max summary.

Timed and untimed instances are independent. No samples are retained, only bounded per-minute summaries. Finalize/discard preserve the existing watermark and deterministic ordering. Discard removes both timing and outcome state and returns the outcome count. This extension is available in Rust, Python, C# and Java, with idiomatic method names.

## Usage

Follow the [database operation naming convention](OPERATION_NAMES.md) when timing SQL calls.

Rust:

```rust
use minute_counters::{Outcome, TimedAggregator};
let mut metrics = TimedAggregator::default();
metrics.record_at("db.users.find_by_id", Outcome::Success, 0, 10_000, 120)?;
metrics.record_at("db.users.find_by_id", Outcome::Failure, 1, 30_000, 121)?;
let batch = metrics.finalize(180)?;
assert_eq!(batch[0].duration.mean_ms(), 20.0);
# Ok::<(), minute_counters::CounterError>(())
```

Python:

```python
from minute_counters import TimedAggregator, Outcome
metrics = TimedAggregator()
metrics.record_at("db.users.find_by_id", Outcome.SUCCESS, 0, 10_000, 120)
assert metrics.finalize(180)[0].duration.mean_ms == 10.0
```

C# uses `new TimedAggregator()`, `RecordAt(name, Outcome.Success, warnings, durationUs, unixSeconds)`, and `Finalize(unixSeconds)[0].Duration.MeanMs`. Java uses the same constructor with `recordAt(name, Outcome.SUCCESS, warnings, durationUs, unixSeconds)` and `finalize(unixSeconds).get(0).duration().meanMs()`.

The numbers above are synthetic inputs, not measured database performance. Real hosts measure with Rust Instant, Python perf_counter_ns, C# Stopwatch or Java System.nanoTime and convert elapsed units to whole microseconds. Do not use a wall-clock subtraction for duration. A metric rejection must not change the original query result or raise an instrumentation failure into a user request. Record a bounded diagnostic/drop counter instead.

For a dashboard, show operation name, execution count, successes, failures, warnings and mean/min/max in milliseconds. To combine two completed minutes with 2 samples totalling 20 ms and 1 sample totalling 100 ms, use (20 + 100) / (2 + 1) = 40 ms, not (10 + 100) / 2 = 55 ms.
