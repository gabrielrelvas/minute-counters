# Minute Counters

**Operational signals, one minute at a time.**

A bounded aggregation framework for Rust, Python, C# and Java, built by Gabriel Relvas and licensed under [MIT](LICENSE). It groups completed operations into immutable UTC-minute deltas. The cores have no external runtime dependencies, network calls, credentials, background threads or application-specific identities. Callers own scheduling, synchronization, serialization and transport. Development-only Node validators test the wire contract.

The aggregation core is backend-agnostic. Use your own exporter/receiver; the native Vestigo counter contract is a documented integration, not a runtime dependency.

## Choose your language

| Language | Implementation                      | Minimum runtime | Runtime dependencies |
| -------- | ----------------------------------- | --------------- | -------------------- |
| Rust     | [Root crate](Cargo.toml)            | Rust 1.85       | None                 |
| Python   | [Python SDK](sdks/python/README.md) | Python 3.10     | None                 |
| C#       | [C# SDK](sdks/dotnet/README.md)     | .NET 8          | None                 |
| Java     | [Java SDK](sdks/java/README.md)     | Java 17         | None                 |

These are native implementations of shared [aggregation semantics](docs/SDK_SEMANTICS.md), not foreign-function bindings. All run the same portable [conformance cases](contracts/aggregation/v1/cases.tsv), plus language-specific tests. Default capacity is 256 operation-minute buckets. Synchronization remains caller-owned, including in Python: the GIL is not a guarantee for multi-step aggregation operations.

Clone the repository or use a tagged GitHub source release. SDK READMEs explain local install, project reference and jar usage. Downloadable packages are available only when attached to a GitHub release. **Public source does not mean a package has been published to PyPI, crates.io, NuGet or Maven Central.** Do not install an unrelated package just because its name matches.

```sh
git clone https://github.com/gabrielrelvas/minute-counters.git
cd minute-counters
python -m pip install ./sdks/python
```

For Rust, a pinned source dependency can be used from your application's Cargo.toml:

```toml
[dependencies]
minute-counters = { git = "https://github.com/gabrielrelvas/minute-counters", tag = "v0.1.0" }
```

### Python example

```python
from minute_counters import Aggregator, Outcome

counters = Aggregator()
counters.record_at("POST /files", Outcome.SUCCESS, 0, 120)
counters.record_at("POST /files", Outcome.SUCCESS, 1, 121)
counters.record_at("POST /files", Outcome.FAILURE, 0, 122)
delta, = counters.finalize(180)
assert (delta.succeeded, delta.failed, delta.warnings) == (2, 1, 1)
```

Use actual whole Unix seconds in an application; these timestamps are synthetic. Examples for C# and Java live alongside their SDKs.

### Rust example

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

See [telemetry signal boundaries](docs/TELEMETRY_SIGNALS.md) and the separate [exception producer profile](contracts/exceptions/v1/README.md). Exception events go directly from the host application to the receiver; they are not stored in minute counters. INFO/WARN structured-log reception remains a disabled proposal.

Optional operation timings are available through `TimedAggregator` in all four SDKs. Supply a fixed query/endpoint name and a monotonic elapsed duration in integer microseconds. Each minute exports outcome counters plus duration count, sum, minimum and maximum; derive the mean in milliseconds. These are separate from the existing counter payload and are not yet sent to Vestigo. See [timing semantics and examples](docs/TIMING_SEMANTICS.md).

This repository is the primary source of the [versioned counter contract](contracts/counters/v1/README.md) for producers and the Vestigo receiver. Pin its schema, invariants and golden fixture by source revision. Run `npm ci --ignore-scripts` and `npm run test:contracts` to check structural and time conformance. Schema validation alone does not implement receiver authentication, quotas, deduplication or private-data removal.

The Refugio adapter sends the deltas through Vestigo's existing `/v1/ingest/counters` contract and keeps exceptions in `/v1/ingest/events`. Counters have no individual INFO/WARN log payload. Resource context, process instance identity and HTTP authentication belong to the adapter. See [counter contract](docs/COUNTERS.md), [HTTP warning policy](docs/HTTP_POLICY.md) and the [structured logs proposal](docs/STRUCTURED_LOGS_PROPOSAL.md).

The counter representation uses delta-per-window semantics inspired by OpenTelemetry metrics, but is a native Vestigo contract. The crate is not an OpenTelemetry SDK, OTLP exporter or standard HTTP request metric instrument. In particular, `succeeded` means non-5xx HTTP response in the Refugio policy, not business approval, delivered file bytes or distinct people. Read the adapter policy before interpreting a dashboard.

Run `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo run --example aggregate`. CI verifies the crate on Linux, Windows and macOS. No throughput benchmark has been established. Keeping the core dependency-free and its state bounded reduces overhead; it does not establish a performance result.

Source repository: [gabrielrelvas/minute-counters](https://github.com/gabrielrelvas/minute-counters). Refugio uses a versioned vendored snapshot with provenance for reproducible production builds. The aggregation implementations do not include its private deployment adapter or runtime state.

Contributions: [CONTRIBUTING.md](CONTRIBUTING.md). Security and scope: [SECURITY.md](SECURITY.md). Run each SDK's own tests and package smoke checks before release. A breaking shape or semantic change requires a deliberate compatibility/migration decision; contract v1 is not silently redefined by an SDK release.
