# Public multi-language Minute Counters

User request: publish the framework for anyone to use and provide Rust, Python, C# and Java implementations. The Refugio deploy-test automation remains a separate active task in that repository.

## Decisions

- Preserve the existing bounded, synchronous Rust core and counter wire contract v1. No network transport, secret handling or unbounded background task enters the SDKs.
- Add Python 3.10+, .NET 8 and Java 17 cores under sdks/. Keep the Rust crate at the repository root so existing vendored consumers continue to build.
- Share aggregation conformance fixtures, including Unicode and atomic-error behavior. Native public APIs follow each language's naming conventions, with the same six domain error codes.
- Use MIT unless the owner chooses otherwise before publication. Review tracked files and complete Git history before changing GitHub visibility. Package registries require their own identities; public source and downloadable build artifacts must remain usable without registry access.
- Do not claim SDK/OTLP support or activate the structured-log proposal. Private deployment details are replaced with generic integration examples in public documentation.

## Ordered delivery

1. Write shared SDK semantics and fixtures, then implement independent SDK slices with tests first.
2. Run Rust, Python, .NET and Java tests against shared cases and package each implementation locally.
3. Update documentation, licence, contribution/security guidance, and multi-language CI.
4. Audit history and package contents; fix findings before public visibility.
5. Push, verify exact-revision CI, make the reviewed repository public and verify anonymous access.

## Verification and limits

Require Rust fmt/test/Clippy, existing wire-contract conformance, all new SDK suites and package smoke imports. No claims about throughput, exactly-once delivery, thread safety or full tracing. Resource labels remain caller-allowlisted; validators are not PII detectors. Public visibility must not expose Refugio/Vestigo credentials, private logs, user addresses or production state.
