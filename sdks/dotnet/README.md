# Minute Counters for .NET

A dependency-free .NET 8 implementation of the bounded Minute Counters aggregation core. MIT licensed. This SDK performs no I/O, scheduling, retries, credential handling or automatic synchronization. It is not an OpenTelemetry SDK or OTLP exporter.

## Use from source

Add a `ProjectReference` to `sdks/dotnet/src/MinuteCounters/MinuteCounters.csproj`, or build a local NuGet package as shown below. Registry availability is documented by the repository release notes; these instructions do not imply that a package has already been published to NuGet.org.

```csharp
using MinuteCounters;

var counters = new Aggregator();
counters.RecordAt("POST /files", Outcome.Success, 0, 120);
counters.RecordAt("POST /files", Outcome.Success, 1, 121);
counters.RecordAt("POST /files", Outcome.Failure, 0, 122);
var minute = counters.Finalize(180)[0];
// minute.Succeeded == 2; minute.Failed == 1; minute.Warnings == 1
```

There are three operations in that example, not four: warnings overlap outcomes. Unix timestamps are whole seconds. Intervals are `[start, end)`, aligned to UTC minutes; only completed minutes drain. A nondecreasing watermark rejects late writes even after a backwards clock or `DiscardPending()`.

`new Aggregator(maxBuckets: 256, maxCount: 1_000_000_000)` sets bounded state. The maximum supported capacity is 65,536 operation-minute buckets; pending old minutes count toward that capacity. The maximum counter ceiling is 1,000,000,000. `PendingBuckets` reports retained buckets, and `DiscardPending()` returns discarded success/failure outcomes without counting warnings again. Exported `MinuteDelta` records and their collection are immutable.

`CounterException.Error` exposes the `CounterError` enum and `Code` provides a stable lowercase machine code: `invalid_limits`, `invalid_operation`, `invalid_clock`, `finalized_minute`, `capacity` or `overflow`. Messages are fixed and do not echo input. Invalid `Outcome` enum values are programming errors and produce `ArgumentOutOfRangeException`. Rejected observations preserve existing counts.

Labels must be fixed application templates, valid Unicode, nonblank, no more than 200 UTF-8 bytes and free from control characters. Ordering follows Unicode scalar values, matching the Rust implementation rather than .NET UTF-16 ordering. Validation is not a PII detector: callers must exclude raw URLs, query strings, emails, user/device identifiers, credentials and message/file content.

The aggregator is single-owner and **not thread-safe**. Concurrent applications must synchronize externally, record without waiting for network delivery, and bound exported snapshots/queues/retries. State is in memory; crashes can lose observations. No exactly-once guarantee or throughput result is claimed.

## Test, example and package

Run from the repository root with the .NET 8 SDK or later:

```sh
dotnet run --project sdks/dotnet/tests/MinuteCounters.Tests --configuration Release -- contracts/aggregation/v1/cases.tsv
dotnet run --project sdks/dotnet/examples/MinuteCounters.Example --configuration Release
dotnet pack sdks/dotnet/src/MinuteCounters --configuration Release --output dist/dotnet
```

The console test runner has no third-party test dependencies. It runs the shared aggregation fixtures plus .NET-specific signed-input, malformed-surrogate, Unicode, atomicity and immutable-export checks. It fails with a nonzero exit code on any failed assertion; `dotnet test` is not its runner. The NuGet package includes the MIT license and this README. Installing the resulting local package is possible without publishing it to a registry.

See the root `docs/SDK_SEMANTICS.md` and `contracts/counters/v1/` for shared aggregation semantics and the separate native Vestigo wire contract. Applications own serialization/resource context and transport; this SDK does not send counters automatically or implement the proposed structured-log extension.
