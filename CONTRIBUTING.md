# Contributing

Report bugs with a minimal synthetic example, expected result, SDK/runtime version and the relevant interval/operation template. Do not include production payloads, credentials, personal identifiers or private communications.

Before changing behavior, add a failing regression. Run the SDK's own tests and the shared aggregation cases; update all implementations together when semantics change. Preserve atomic rejection, immutable finalized intervals, bounded state and the distinction between outcomes and warning annotations. Do not add networking or automatic synchronization to the core without a separately reviewed design.

The canonical counter wire contract is versioned independently. Shape, accepted/rejected inputs, defaults and semantics are compatibility surfaces. A breaking wire change needs a new major contract directory and migration plan. Resource mappings and optional exporters must identify whether they are native JSON or standard OTLP; never imply unsupported protocol compatibility.

Use English identifiers, comments, tests and documentation. Keep dependencies minimal and justify each addition. Do not commit build output, local environments or credentials. Contributions are made under the project's MIT licence; keep necessary third-party notices if introducing licensed material.

Before a pull request, run Rust fmt/test/Clippy, wire-contract tests and all affected SDK suites. Include the commands and actual results. No performance claim should be made without a reproducible benchmark and a documented workload. Do not weaken checks or skip failures to make CI pass.
