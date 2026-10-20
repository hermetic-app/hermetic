CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX sessions_project_idx ON sessions(project_id);

CREATE TABLE runbooks (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    head_version_id TEXT,
    revision INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (head_version_id) REFERENCES runbook_versions(id)
        DEFERRABLE INITIALLY DEFERRED
);
CREATE INDEX runbooks_session_idx ON runbooks(session_id);

CREATE TABLE runbook_versions (
    id TEXT PRIMARY KEY,
    runbook_id TEXT NOT NULL REFERENCES runbooks(id) ON DELETE RESTRICT,
    parent_version_id TEXT REFERENCES runbook_versions(id) ON DELETE RESTRICT,
    source BLOB NOT NULL,
    source_sha256 TEXT NOT NULL,
    parser_version TEXT NOT NULL,
    author_kind TEXT NOT NULL,
    author_client_id TEXT,
    author_display_name TEXT,
    revision_explanation TEXT,
    created_at TEXT NOT NULL,
    valid INTEGER NOT NULL CHECK (valid IN (0, 1)),
    execution_eligible INTEGER NOT NULL CHECK (execution_eligible IN (0, 1))
);
CREATE INDEX versions_runbook_idx ON runbook_versions(runbook_id, created_at);

CREATE TABLE step_definitions (
    version_id TEXT NOT NULL REFERENCES runbook_versions(id) ON DELETE RESTRICT,
    ordinal INTEGER NOT NULL,
    step_id TEXT NOT NULL,
    shell_dialect TEXT NOT NULL,
    source_start INTEGER NOT NULL,
    source_end INTEGER NOT NULL,
    execution_text BLOB NOT NULL,
    execution_sha256 TEXT NOT NULL,
    PRIMARY KEY (version_id, ordinal)
);

CREATE TABLE validation_findings (
    version_id TEXT NOT NULL REFERENCES runbook_versions(id) ON DELETE RESTRICT,
    ordinal INTEGER NOT NULL,
    code TEXT NOT NULL,
    severity TEXT NOT NULL,
    source_start INTEGER,
    source_end INTEGER,
    message TEXT NOT NULL,
    PRIMARY KEY (version_id, ordinal)
);

CREATE TABLE submission_receipts (
    client_id TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    canonical_request_sha256 TEXT NOT NULL,
    response_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (client_id, idempotency_key)
);

CREATE TABLE execution_references (
    run_id TEXT PRIMARY KEY,
    version_id TEXT NOT NULL REFERENCES runbook_versions(id) ON DELETE RESTRICT,
    executed_at TEXT NOT NULL,
    executed_step_ids_json TEXT NOT NULL,
    total_step_count INTEGER NOT NULL
);
CREATE INDEX execution_version_idx ON execution_references(version_id);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (1, 'runbook core', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
