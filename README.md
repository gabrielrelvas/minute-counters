# Minute Counters

Private reusable Rust aggregation framework for Gabriel Relvas projects. It groups completed operations into immutable UTC-minute deltas. Its Rust core has no external dependencies, network calls, credentials, background threads or application-specific identities. The current version is a synchronous core; callers own scheduling, synchronization, serialization and transport. Development-only Node validators test the wire contract.

```rust
use minute_counters::{Aggregator, Outcome};

let mut counters = Aggregator::default();
counters.record_at("POST /files", Outcome::Success, 0, 120)?;
counters.record_at("POST /files", Outcome::Success, 1, 121)?;
counters.record_at("POST /files", Outcome::Failure, 0, 122)?;
let completed = counters.finalize(180)?;
assert_eq!(completed[0].succeeded, 2);
assert_eq!(completed[0].failed, 1);
assert_eq!(completed[0].warnings, 1);
# Ok::<(), minute_counters::CounterError>(())
```

One operation has exactly one success/failure outcome. Warnings are additional annotations; do not calculate total requests by adding warnings. A slow successful request can increase both `succeeded` and `warnings`. A warning is not an exception. Counters are aggregated measurements and cannot reconstruct an individual request timeline.

The default capacity is 256 operation-minute buckets, each with three counters limited to 1,000,000,000. Configurable limits cannot exceed 65,536 buckets or the default count ceiling. Invalid labels, unsupported timestamps, capacity, overflow and late writes return fixed typed errors. Errors preserve existing counts. Pending old minutes count towards the same capacity. No unbounded queue is hidden behind finalization; callers must also bound exported snapshots and retries.

The host supplies Unix seconds. An interval is `[start, end)`, aligned to a UTC minute; only completed minutes are drained, in deterministic order. A monotonic watermark prevents late updates or a backwards clock from rewriting an already finalized interval. After a process restart, the exporter must use a new instance identity. `discard_pending()` returns the number of discarded operations and preserves the watermark. State is in memory: crashes and forced shutdown can lose observations. No exactly-once delivery guarantee is made.

Use fixed templates such as `GET /files/{id}`. Never use raw URLs, query strings, names, message text, email, account IDs, IP addresses, credentials, trace IDs or arbitrary log text as operation labels. Validation bounds length/control characters; it is not a PII detector. A concurrent server should use a caller-owned `try_lock`, count rejected observations, capture time inside that lock, and export on a background task. A failed collector must not block user requests.

## Integration

This repository is the primary source of the [versioned counter contract](contracts/counters/v1/README.md) for producers and the Vestigo receiver. Pin its schema, invariants and golden fixture by source revision. Run `npm ci --ignore-scripts` and `npm run test:contracts` to check structural and time conformance. Schema validation alone does not implement receiver authentication, quotas, deduplication or private-data removal.

The Refugio adapter sends the deltas through Vestigo's existing `/v1/ingest/counters` contract and keeps exceptions in `/v1/ingest/events`. Counters have no individual INFO/WARN log payload. Resource context, process instance identity and HTTP authentication belong to the adapter. See [counter contract](docs/COUNTERS.md), [HTTP warning policy](docs/HTTP_POLICY.md) and the [structured logs proposal](docs/STRUCTURED_LOGS_PROPOSAL.md).

The counter representation uses delta-per-window semantics inspired by OpenTelemetry metrics, but is a native Vestigo contract. The crate is not an OpenTelemetry SDK, OTLP exporter or standard HTTP request metric instrument. In particular, `succeeded` means non-5xx HTTP response in the Refugio policy, not business approval, delivered file bytes or distinct people. Read the adapter policy before interpreting a dashboard.

Run `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo run --example aggregate`. CI verifies the crate on Linux, Windows and macOS. No throughput benchmark has been established. Keeping the core dependency-free and its state bounded reduces overhead; it does not establish a performance result.

Source repository: [gabrielrelvas/minute-counters](https://github.com/gabrielrelvas/minute-counters), private. Registry publishing is disabled. Refugio uses a versioned vendored snapshot with provenance so production builds need no private GitHub credential.
