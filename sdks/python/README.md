# Minute Counters for Python

A Python 3.10+ implementation of the shared aggregation semantics. No runtime dependencies, I/O, background threads, credential handling or automatic synchronization. Python's GIL is not a thread-safety guarantee for multi-step aggregator operations; synchronize at the caller.

Install from a local checkout until a registry release is explicitly published:

```sh
python -m pip install ./sdks/python
```

```python
from minute_counters import Aggregator, Outcome

counters = Aggregator()
counters.record_at("POST /files", Outcome.SUCCESS, 0, 120)
counters.record_at("POST /files", Outcome.SUCCESS, 1, 121)
counters.record_at("POST /files", Outcome.FAILURE, 0, 122)
delta, = counters.finalize(180)
assert (delta.succeeded, delta.failed, delta.warnings) == (2, 1, 1)
```

Use actual Unix seconds in your application. Warnings annotate existing outcomes; total operations are succeeded + failed. Exported deltas and the returned tuple are immutable. The host owns serialization, UTC RFC3339 conversion, synchronization, bounded export and network transport. Crashes can lose pending observations. No exactly-once delivery or OpenTelemetry SDK/OTLP support is implied.

Default capacity is 256 operation-minute buckets, including old unflushed minutes. Fixed allowlisted labels are limited to 200 UTF-8 bytes and no control characters; validation is not a PII filter. The same finalization, overflow, watermark and ordering rules apply to all SDKs. Catch CounterError and inspect its ErrorCode-valued code. Invalid outcome types raise TypeError; booleans/floats are not accepted as integer timestamps, counts or limits.

From the repository root:

```sh
python -m unittest discover -s sdks/python/tests -v
python -m pip wheel --no-deps --no-build-isolation sdks/python -w dist
```

See docs/SDK_SEMANTICS.md and the canonical counter contract v1 for integration requirements. This package aggregates only; it is not a Vestigo HTTP client. Licensed under MIT.
