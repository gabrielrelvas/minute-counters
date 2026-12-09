# Minute Counters for Java

A dependency-free Java 17 implementation of the [shared aggregation semantics](../../docs/SDK_SEMANTICS.md). This SDK is a synchronous in-memory aggregation core, not an HTTP client, an OpenTelemetry SDK or an OTLP exporter.

## Build, test and package

With JDK 17+ (`javac`, `java`, `jar`) and Python 3 on PATH, run from the repository root:

```sh
python sdks/java/build.py
```

The portable script compiles with Java 17 compatibility, UTF-8 source encoding, all compiler lint checks and warnings as errors. It runs the shared TSV conformance fixtures and Java-specific tests, builds `sdks/java/build/minute-counters-0.1.0.jar` with the MIT licence, and compiles/runs the example against that jar. Tests do not require Java's optional `-ea` switch. No Maven, Gradle, downloaded dependency or runtime native library is required.

The package is distributed through this repository and its release assets; no Maven Central availability is implied. Add the downloaded/built jar to your application's classpath or your build tool's local-library configuration.

## Use

```java
import io.github.gabrielrelvas.minutecounters.Aggregator;
import io.github.gabrielrelvas.minutecounters.MinuteDelta;
import io.github.gabrielrelvas.minutecounters.Outcome;

Aggregator counters = new Aggregator();
counters.recordAt("POST /files", Outcome.SUCCESS, 0, 120);
counters.recordAt("POST /files", Outcome.SUCCESS, 1, 121);
counters.recordAt("POST /files", Outcome.FAILURE, 0, 122);
MinuteDelta result = counters.finalize(180).get(0);
// result.succeeded() == 2; result.failed() == 1; result.warnings() == 1
// Total operations == 3, not 4: warnings annotate existing outcomes.
```

The example uses synthetic Unix seconds; a real application supplies its own current UTC Unix seconds. An interval is `[start, end)`, aligned to a minute. Only completed minutes drain. Exported `MinuteDelta` records and the returned list are immutable.

Public methods:

| Method | Meaning |
| --- | --- |
| `new Aggregator()` | Default 256 buckets and count ceiling 1,000,000,000. |
| `new Aggregator(maxBuckets, maxCount)` | Configure at most 65,536 buckets and the supported count ceiling. |
| `recordAt(operation, outcome, warnings, unixSeconds)` | Record one completed operation atomically. |
| `finalize(unixSeconds)` | Drain completed deltas in deterministic minute/Unicode scalar order. |
| `pendingBuckets()` | Number of operation-minute buckets still retained. |
| `discardPending()` | Drop pending observations, excluding warning annotations from the returned count. |

Domain failures throw `CounterException`; `error().code()` returns one of `invalid_limits`, `invalid_operation`, `invalid_clock`, `finalized_minute`, `capacity` or `overflow`. Messages are fixed and do not echo caller data. A null `Outcome` is a programming argument error (`NullPointerException`). Negative warning values are rejected as `overflow`; there is no silent coercion or partial mutation.

Use allowlisted technical labels such as `GET /files/{id}`. Labels retain their exact spelling, must be valid Unicode and are bounded to 200 UTF-8 bytes with no control characters. Validation is not a PII filter: do not pass raw URLs, message/file contents, personal identifiers or credentials.

## Ownership and delivery

The caller owns synchronization, clocks, process identity, serialization, batching, credentials and delivery. The core is **not thread-safe**. Finalization preserves a nondecreasing watermark; neither backwards time nor `discardPending()` can reopen an already-finalized minute. In-memory state can be lost after a crash. Bound export snapshots and retries separately; do not promise exactly-once delivery.

The SDK exposes measurements with numeric Unix-second intervals. To send them to a receiver, implement an adapter following the repository's separate canonical counter wire contract v1. No receiver, log index or structured INFO/WARN ingestion is activated by this library.

Licensed under MIT; see the repository's [LICENSE](../../LICENSE).
