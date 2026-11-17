# Refugio HTTP classification

An observation is recorded when the HTTP response headers are returned. It does not measure streaming completion, WebSocket session duration, user admission, or a business transaction's final outcome.

| Condition                                       | succeeded | failed | warnings |
| ----------------------------------------------- | --------- | ------ | -------- |
| Non-5xx response, normal latency                | +1        | 0      | 0        |
| 408 or 429 response                             | +1        | 0      | +1       |
| Other non-5xx response taking at least 2,000 ms | +1        | 0      | +1       |
| Any 5xx response                                | 0         | +1     | 0        |

Use one warning maximum per completed HTTP operation: a slow 429 remains one warning. An expected 401/403/404 is not automatically a warning; latency can still flag it. Expected denials remain represented in totals but these native counters do not retain a status-by-status breakdown. 408 and 429 are deliberately warning annotations in this project's policy, not a universal OpenTelemetry severity rule. Keep slow failure counts in `failed`, without also annotating them as warnings.

Worker checks record success/failure without a warning annotation. Failed checks continue producing the existing fixed failure events; successful checks and recovery stay counters/local logs. Health checks are counted without exporting individual success logs. No new INFO/WARN log endpoint is called in this phase.
