# Structured logs extension — proposal, disabled

Status: design for alignment with Vestigo. No receiving endpoint, automatic producer, schema negotiation, log index or retention job is implemented by this framework. Do not send this payload to the exception endpoint. The current phase exports completed minute counters and existing exception events only. This proposal must be agreed with the receiver before activation.

The [synthetic WARN example](structured-log.example.json) illustrates the native mapping. It is a proposal fixture, not a payload already supported by Vestigo. Trace/span fields are intentionally absent because a request support reference is not distributed tracing.

## Model and correlation

Proposed native endpoint: `POST /v1/ingest/logs`, envelope `{ "schema_version": "1", "items": [...] }`. This is a native JSON mapping of OpenTelemetry LogRecord concepts, **not** OTLP/HTTP `/v1/logs`. If Vestigo instead implements standard OTLP, use its real `ExportLogsServiceRequest` model and standard success/partial-success responses; do not label the native envelope OTLP.

| Field                           | Proposed native representation                                                                                   |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| event_id                        | Producer-generated UUID v4, stable across retries; application-scoped idempotency                                |
| time_unix_nano                  | Decimal string of Unix nanoseconds when the event occurred; avoid JSON numeric precision loss                    |
| observed_time_unix_nano         | Decimal string at collection time, distinct from event occurrence; receiver records its own ingestion time       |
| severity_number / severity_text | Initial canonical values INFO=9, WARN=13, ERROR=17, FATAL=21; future finer ranges require agreement              |
| event_name                      | Fixed name from an agreed event catalog, e.g. `http.request.completed` or `worker.recovered`                     |
| body                            | Fixed English template from that catalog, at most 256 UTF-8 bytes; no interpolation of arbitrary input           |
| resource                        | `service.name`, `service.version`, `service.instance.id`, `deployment.environment.name`; fixed technical context |
| scope                           | Instrumentation name/version, e.g. `refugio.observability`, `0.1.0`                                              |
| trace_id                        | Optional 32 lowercase hexadecimal digits, nonzero; real trace identity only                                      |
| span_id                         | Optional 16 lowercase hexadecimal digits, nonzero; requires a real trace_id                                      |
| trace_flags                     | Optional integer 0–255 only with trace_id; preserve real context, never set sampled to imply trace export        |
| attributes                      | Allowlisted typed fields below; no free-form nested data                                                         |

Current Refugio support-reference UUIDs are not distributed trace IDs. Do not remove their hyphens or generate a fake span to suggest tracing exists. Until real tracing is instrumented, omit trace/span fields and optionally use `refugio.support_reference` for the existing API-generated UUID v4. Incoming request IDs, `traceparent` and baggage are untrusted: do not copy arbitrary header values or baggage into logs. Validate a real propagation context at a defined trust boundary before correlating it.

Initial allowed attributes: `http.request.method` (known method), `http.route` (registered template, never a raw URL), `http.response.status_code` (integer 100–599), `duration_ms` (nonnegative bounded integer), `error.type` (fixed application classification), `refugio.support_reference` (generated UUID v4), `refugio.worker.component` (six fixed components), `refugio.worker.consecutive_failures` (bounded integer). Route/message/code catalogs must be shared and versioned. No user, server or channel names belong in this catalog.

Logs and exceptions are different signals. INFO/WARN records must never become fake exception occurrences. For a real exception already exported through `/events`, a future log should reference its event identity or use the same genuine trace context without incrementing the receiver's exception totals again. Frames from a reporter are not the exception's original stack. Raw error messages and stack locals remain excluded by default.

## Limits, privacy and operational agreement

Proposed limits: 100 records/batch, 256 KiB uncompressed per batch, 4 KiB per record, 16 attributes, keys up to 80 bytes, strings up to 200 bytes except body. Unknown fields/attributes are rejected. Restrict resources to fixed deployment metadata, at most 120 bytes per label and 80 for environment. Require occurrence time within two minutes of receiver time for live input; delayed replay must be explicitly historical and within the agreed retention window. Receiver must define legal clock skew between occurrence, observation and ingestion.

Producer first allowlists fields and drops disallowed data; receiver independently validates and sanitizes again. Never collect message/file contents or names, email/CPF, account/device identifiers, IPs, raw URLs/queries, headers/cookies/baggage, OAuth values, SQL/parameters, environment dumps, secrets, keys, arbitrary exception strings or local variables. Regex redaction is defense in depth, not permission to upload arbitrary content. Do not hash personal identifiers into log labels as a substitute for excluding them.

Proposed transport: TLS, application-scoped `logs:write` capability distinct from dashboard access, no credential forwarding on redirects, no secret in a URL. Negotiate capability/version outside request handling before enabling the producer. No opportunistic endpoint probing or automatic fallback to `/events`.

Proposed acceptance: whole batch validation before durable enqueue; 202 means accepted, with accepted/duplicate counts. Identical application/event_id replay is idempotent; altered replay is 409. Return fixed errors for 400/401/403/413/422/429 without echoing input. Retry only explicitly retryable failures/429/5xx with identical serialized data, bounded attempts, jitter and `Retry-After`. A timeout can follow acceptance. Never retry a permanently invalid record forever.

Suggested producer budget: bounded 256-record queue and one bounded in-flight snapshot; no request-thread I/O or waiting. Reserve capacity for higher severities or use separate queues to prevent INFO bursts starving ERROR. Sample routine INFO only after an explicit agreed policy; keep counters unsampled. Successful probes remain aggregate-only. Report queue drops, failed batches and disabled/unsupported state as independent health counters. In-process queues do not cover startup failures, process death or host loss; a separate collector/probe is needed for those cases.

Proposed initial log retention: 7 days, separate from current exception/counter retention, with application-scoped quotas and owner/admin RBAC. Do not activate until Vestigo implements lifecycle deletion, access control, quotas, durable acceptance/idempotency and processing visibility. External AI/code upload remain off; any change needs its own scope and review.

Acceptance before activation: schema/example validation, malicious-field rejection, correlation integrity, duplicate/changed replay, complete-batch rejection, timeout/retry behavior, sustained queue saturation, severity isolation, storage growth and deletion, receiver processing evidence, and pilot verification using synthetic records in the separate validation application. No production fault injection is needed.

## Sources and design status

Checked November 17, 2026: [OpenTelemetry LogRecord data model](https://opentelemetry.io/docs/specs/otel/logs/data-model/), [OTLP protocol](https://opentelemetry.io/docs/specs/otlp/), [service resource conventions](https://opentelemetry.io/docs/specs/semconv/resource/), [HTTP semantic conventions](https://opentelemetry.io/docs/specs/semconv/http/http-spans/). OpenTelemetry defines the signal fields and severity ranges. Endpoint choice, envelope, catalog, allowed attributes, quotas, idempotency, queue budget and retention above are proposed project decisions and are not requirements imposed by OpenTelemetry.
