# Database operation names

Integrations should use `db.<entity>.<operation>` for query measurements. Example: `db.users.find_by_id`, `db.access_requests.approve`, `db.invitations.redeem`. Both suffix components start with a lowercase ASCII letter and contain lowercase letters, digits or underscores. Retain the existing 200 UTF-8 byte core limit. This is the database adapter convention, not a restriction on other framework operation types such as HTTP route templates.

Declare each name as a constant or literal next to the query's execution code. The name is an explicit application contract, not derived from SQL, ORM method reflection, arguments or a user-supplied table name at runtime. Use a logical entity, not necessarily a physical table. Multi-table queries use their main purpose, for example db.servers.list_with_members. Health probes and database locks can use infrastructure entities such as db.health.check_connection.

Distinct query execution sites should have distinct names when their meanings differ. Repeated calls to the same reusable query keep the same name across requests and users. Avoid accidental collisions between modules. Rename deliberately if the meaning changes. Never append an account ID, email, SQL parameter, raw URL or request/trace ID. Query names are aggregation dimensions and must have bounded cardinality. Correlation IDs belong in separate diagnostic events, not metric names.

Adapters should keep a versioned name inventory and validate it in CI. Refugio applies this convention to its SQLx await sites and preserves the original SQL, arguments and results. The core itself performs no automatic query capture or PII detection.
