CREATE TABLE mcp_clients (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL CHECK(length(trim(display_name)) > 0),
    credential_sha256 BLOB NOT NULL UNIQUE CHECK(length(credential_sha256) = 32),
    created_at TEXT NOT NULL,
    revoked_at TEXT
);

CREATE TABLE mcp_project_grants (
    client_id TEXT NOT NULL REFERENCES mcp_clients(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    PRIMARY KEY(client_id, project_id)
);

CREATE TABLE mcp_operation_receipts (
    client_id TEXT NOT NULL REFERENCES mcp_clients(id) ON DELETE CASCADE,
    operation TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    request_sha256 TEXT NOT NULL,
    response_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY(client_id, operation, idempotency_key)
);

CREATE INDEX mcp_project_grants_project_idx
    ON mcp_project_grants(project_id, client_id);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (5, 'paired MCP clients and project grants', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
