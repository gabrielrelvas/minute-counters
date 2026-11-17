# Existing counter contract

The authoritative definition is [canonical counter contract v1](../contracts/counters/v1/README.md), its JSON Schema and golden fixture. This page explains integration; it must not define a competing version.

Status: implemented by the framework core and the existing Vestigo receiver. Contract checked against the local Vestigo `OperationCounter` model on November 17, 2026. This document does not add a receiver endpoint.

`POST /v1/ingest/counters`, HTTPS, `Authorization: Bearer` with an application-scoped ingestion key. Native JSON envelope: `schema_version: "1"`, `items: [...]`, 1–100 items, at most 1 MiB per request. Source fields:

| Field                         | Type and meaning                                               |
| ----------------------------- | -------------------------------------------------------------- |
| service                       | Fixed service label, 1–120 characters                          |
| environment                   | Fixed environment label, 1–80 characters                       |
| operation                     | Fixed operation template; framework limit 200 UTF-8 bytes      |
| version                       | Immutable source revision or an explicit adapter version       |
| instance                      | Unique process incarnation, never a user/device identity       |
| interval_start / interval_end | Timezone-aware RFC3339, exactly one completed UTC minute       |
| succeeded / failed            | Integer 0–1,000,000,000; mutually exclusive operation outcomes |
| warnings                      | Integer 0–1,000,000,000; overlapping warning annotation count  |
| historical                    | Boolean, false for live measurements                           |

The identity includes application, service, environment, operation, version, instance and interval. Repeat identical serialized items after retryable failures; never merge a changed count into an accepted interval. Vestigo rejects a changed duplicate with 409. A 202 acknowledgement confirms durable ingestion acceptance, not completed background processing. A network timeout may happen after acceptance; duplicates must remain harmless. Do not retry non-429 4xx responses indefinitely. Use bounded batches, deadlines, backoff and observable loss counters. Authentication headers and response/error bodies are never diagnostic payloads.

Example for a completed historical minute, with no secret:

```json
{
  "schema_version": "1",
  "items": [
    {
      "service": "refugio-api",
      "environment": "production",
      "operation": "POST /files",
      "version": "source-revision",
      "instance": "unique-process-incarnation",
      "interval_start": "2026-11-16T12:00:00Z",
      "interval_end": "2026-11-16T12:01:00Z",
      "succeeded": 20,
      "failed": 2,
      "warnings": 3,
      "historical": true
    }
  ]
}
```

Resource mapping proposal: `service` → `service.name`, `version` → `service.version`, `instance` → `service.instance.id`, `environment` → `deployment.environment.name`. An optional future metrics adapter must represent each outcome/warning as its own monotonic delta sum and explicitly manage empty minutes, start-time continuity and resets. The native contract does not by itself guarantee all OpenTelemetry SDK temporality rules. Neither request references nor trace/span IDs belong in aggregated dimensions.

Sources checked November 17, 2026: [OpenTelemetry metrics data model](https://opentelemetry.io/docs/specs/otel/metrics/data-model/), [OpenTelemetry resource conventions](https://opentelemetry.io/docs/specs/semconv/resource/). Resource mapping and receiver adaptation above are project design choices.
