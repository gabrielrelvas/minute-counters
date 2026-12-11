# Native exception producer profile v1

This is a separate producer profile, not a minute-counter record or an exception implementation in the aggregation core. It documents the existing native Vestigo event envelope (`POST /v1/ingest/events`, `{ "items": [...] }`) with stricter requirements for source-aware producers. Receiver adoption and live processing must be verified separately. No receiving service, network sender or AI invocation is implemented here. Counter wire v1 is unchanged.

Use the schema, reference fixture and checker together. The version is an application release label (for example `1.2.3`); commit independently identifies the deployed source with a full Git SHA. Refugio currently uses that SHA in both fields as its own mapping. Older producers may not meet this stricter source-aware profile. Do not add this profile's version to the existing wire envelope without receiver agreement. A 202 acknowledges ingestion only; it does not prove processing, investigation or an AI report. Allowing semantic versions is an additive relaxation; all earlier profile payloads remain valid.

## Evidence and privacy

Frames are at most 24 application functions, repository-relative paths and positive source lines. No absolute paths, locals, SQL, parameters, URLs, request bodies, credentials, raw dependency messages or user identifiers. Trusted producer templates supply messages and operation names. Structural validation cannot detect every secret or personal datum; it is not a sanitizer.

Describe capture provenance in the fixed message: original throw capture, handled error boundary, or reporting-location fallback. Rust Result errors have no automatic original throw stack. A native stack captured during conversion may omit async parents and dependency internals. Never invent missing frames, infer a certain root cause from a report site, or report a fallback as a complete stack. Builds must preserve symbols/line tables and test real symbol resolution.

Use a producer-generated UUID v4 request_id for support correlation. It is not an OpenTelemetry trace/span ID. Trace/span fields and individual structured-log severity fields require the separately proposed receiver extension; do not fabricate them or send unsupported fields to events.

Label controlled tests explicitly in exception_type, operation and message. Do not disrupt a real database, crash a server or manufacture repeated incidents. At most one controlled diagnostic per minute per Refugio process across platform owners; enforcement and role checks belong to the application. Vestigo investigation thresholds and deployment grace are receiver policies, not aggregation semantics.

## Counters and delivery

An application can record separate `EXCEPTION database observed` / `EXCEPTION worker observed` minute series with failed=1 per handled failure. Controlled diagnostics use `DIAGNOSTIC exception observed` with succeeded=1 and do not inflate real exception totals. These describe observed events, not accepted or processed deliveries. HTTP/query/exception series describe overlapping observations and must not be summed as distinct user failures.

Refugio bounds its event queue to 128 records plus one bounded in-flight snapshot and sends batches of at most 100. Collection is best effort, queues are not durable, and capacity/transport losses remain visible separately. Retry the identical event_id/body; a timeout can occur after acceptance. Preserve independent counters, exception transport and receiver investigation stages.
