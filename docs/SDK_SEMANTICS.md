# Aggregation SDK semantics v1

The Rust core at src/lib.rs is the existing reference. Python, C# and Java implement the same aggregation building block; these are source SDKs, not bindings to a Rust shared library. Counter wire contract v1 remains separate from this in-memory API.

Public capabilities: default/new aggregator; configurable max buckets/count; record_at(operation, outcome, warnings, unix_seconds); finalize(unix_seconds); pending_buckets(); discard_pending(). Adapt method/type names idiomatically. Immutable exported deltas contain operation, interval_start/end as Unix seconds, succeeded, failed and warnings. Outcomes are success/failure; warnings overlap outcomes. Fixed domain error codes: invalid_limits, invalid_operation, invalid_clock, finalized_minute, capacity, overflow. Never include caller input in error messages.

Defaults: 256 buckets, count ceiling 1,000,000,000; configurable buckets 1..65,536 and max_count 1..1,000,000,000. Timestamps are whole Unix seconds 0..253402300799; record rejects minutes whose end exceeds that maximum. Only completed aligned UTC minutes drain. Finalization updates a nondecreasing watermark even when no data drains. Never reopen a finalized minute after clock rollback. Pending old buckets consume capacity. Validate all count additions before mutation; any rejected observation preserves existing counts. Discard returns succeeded+failed, excluding warnings, and preserves the watermark.

An operation is a nonempty-after-Unicode-trim, valid-Unicode string of at most 200 UTF-8 bytes, with no Unicode Cc controls (U+0000..001F and U+007F..009F). No normalization: retain the original label. Reject malformed UTF-16/Unicode rather than replacing invalid surrogates when computing bytes. Label validation is not a PII filter. Fixed allowlisted templates are mandatory in integrations. Deterministic export order is minute, then Unicode scalar/UTF-8 lexicographic operation order; Java/.NET default UTF-16 order is insufficient for supplementary characters.

Record error precedence: invalid operation; invalid clock; finalized minute; warning/count overflow; capacity. Negative or noninteger warning values in dynamic/signed APIs are overflow errors. Invalid limit values are invalid_limits. Invalid dynamic timestamp types (including Python bool/float) are invalid_clock. Invalid outcome types are programming argument/type errors, not additional counter-domain errors. Rust's static enums/u64 already exclude these types.

The core is single-owner, in-memory, synchronous and performs no I/O, scheduling, credential management, retries or synchronization. Callers synchronize externally and must bound export queues. Crash loss remains possible. Do not claim automatic thread safety, PII sanitization, OpenTelemetry SDK/OTLP support or exactly-once delivery.

## Portable tests

contracts/aggregation/v1/cases.tsv is a test-only tab-separated DSL, not an ingestion format. Ignore blank lines and lines starting #. case resets an aggregator with name/max_buckets/max_count. record columns: operation, outcome, warnings, Unix seconds, expected error code or ok. finalize columns: Unix seconds, expected semicolon-separated deltas or -; each delta is operation,start,end,succeeded,failed,warnings. pending/discard expect an integer. A finalize error is written error:invalid_clock.

Test label tokens: <EMPTY> is empty, <SPACES> is two ASCII spaces, <LF> is a single newline, <LONG_ASCII> is 201 x characters, <UTF8_200> is 100 é characters and <UTF8_202> is 101 é characters. Tokens are expanded by the test harness only. Supplementary labels are real UTF-8 in the fixture. Expected errors compare stable codes, never raw exception text. SDKs must also test local type validation and packaging independently.
