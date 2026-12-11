# Telemetry contracts and implementation boundaries

| Signal | Current contents | Implementation / destination |
| --- | --- | --- |
| Minute counters | service, environment, operation, version, instance, interval_start/end, succeeded, failed, warnings, optional historical | Four aggregation SDKs; native counter wire v1; `/v1/ingest/counters` |
| Query durations | count, total, minimum, maximum, derived weighted mean per completion minute | Four SDKs; separate summaries, not fields in counter wire v1; Vestigo duration export disabled |
| Exception events | event/time, service/environment, deployed commit, instance, fixed type/message, operation, real request reference, sanitized stack frames and handled state | Separate producer profile in `contracts/exceptions/v1`; capture and delivery remain in the host application; `/v1/ingest/events` |
| INFO/WARN structured logs | Proposed severity number/text, occurrence and observation timestamps, resource context, allowlisted attributes and genuine trace/span correlation | Proposal only; no log sender or receiver activated |
| AI investigation | Observation threshold/window, deployment grace, investigation request and AI report | Receiver policy; never a feature of the minute aggregator |

The shared context follows OpenTelemetry concepts where applicable. These native JSON contracts are not an OpenTelemetry SDK or OTLP. Exception severity is implicit in the existing event type; do not add a severity wire field until the receiver agrees. Support UUIDs must not be relabeled as trace IDs. See [the disabled structured logs proposal](STRUCTURED_LOGS_PROPOSAL.md) for the original severity/timestamp/correlation/retention/limit design.

The repository contains multiple contracts for alignment. The in-memory counter core does not store exceptions, capture stacks, receive private content, perform network I/O or invoke AI. Counter data must not contain event IDs, stack frames or per-user dimensions.
