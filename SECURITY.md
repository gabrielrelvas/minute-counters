# Security policy

Minute Counters is an in-memory aggregation core. It does not authenticate callers, detect private information, encrypt payloads, hold credentials, synchronize concurrent access or transmit telemetry. Those responsibilities remain at the application/adapter/receiver boundaries.

Use fixed allowlisted labels and trusted host clocks. Never put identifiers, raw URLs, queries, headers, SQL, arbitrary exception strings or message/file content into operation labels or dimensions. Hashing personal data does not make it an appropriate label. Validation bounds size and controls; it cannot determine whether a technical-looking string contains a secret.

The number of pending operation-minute buckets is bounded. Exported snapshots and caller queues need their own budgets. Collection can be rejected under capacity or contention; expose those losses without turning each rejection into a fake exception. Keep telemetry off the request path. In-process counters cannot report a dead process or host; use independent availability checks.

Report vulnerabilities privately through the repository's GitHub security reporting when available. Do not publish secrets or exploit details in a public issue. Include a synthetic reproduction and affected SDK/version. There is no promise of enterprise support or a fixed response SLA. The initial 0.1.x line is the active development line.

MIT licensing provides no warranty. Package names in registries are not proof of publisher identity; use this repository's tagged source/releases and verify package provenance. Native counter JSON is not OTLP. Structured logs remain a proposal and must not be activated against an incompatible receiver.
