CREATE TABLE result_disclosures (
    id TEXT PRIMARY KEY,
    client_id TEXT NOT NULL REFERENCES mcp_clients(id) ON DELETE RESTRICT,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    run_id TEXT NOT NULL,
    version_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('step', 'bundle')),
    payload_json TEXT,
    payload_sha256 TEXT NOT NULL,
    preview_digest TEXT NOT NULL,
    payload_bytes INTEGER NOT NULL,
    revoked_at TEXT,
    content_deleted_at TEXT,
    created_at TEXT NOT NULL,
    CHECK((payload_json IS NULL) = (content_deleted_at IS NOT NULL))
);
CREATE INDEX result_disclosures_client_run_idx
ON result_disclosures(client_id, run_id, created_at);

CREATE TABLE result_disclosure_ranges (
    disclosure_id TEXT NOT NULL REFERENCES result_disclosures(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    attempt_id TEXT NOT NULL,
    step_id TEXT NOT NULL,
    byte_start INTEGER NOT NULL CHECK(byte_start >= 0),
    byte_end INTEGER NOT NULL CHECK(byte_end >= byte_start),
    PRIMARY KEY(disclosure_id, ordinal)
);

CREATE TABLE retention_settings (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    maximum_age_days INTEGER,
    transcript_soft_limit_bytes INTEGER NOT NULL CHECK(transcript_soft_limit_bytes > 0),
    per_run_warning_bytes INTEGER NOT NULL CHECK(per_run_warning_bytes > 0),
    free_space_warning_bytes INTEGER NOT NULL CHECK(free_space_warning_bytes > 0),
    updated_at TEXT NOT NULL
);
INSERT INTO retention_settings(
    singleton, maximum_age_days, transcript_soft_limit_bytes,
    per_run_warning_bytes, free_space_warning_bytes, updated_at
) VALUES (
    1, NULL, 5368709120, 104857600, 1073741824,
    strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
);

CREATE TABLE deletion_jobs (
    id TEXT PRIMARY KEY,
    plan_digest TEXT NOT NULL UNIQUE,
    plan_json TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('confirmed', 'running', 'completed', 'partial_failure')),
    error TEXT,
    created_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE TABLE deletion_job_items (
    job_id TEXT NOT NULL REFERENCES deletion_jobs(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    run_id TEXT NOT NULL,
    mode TEXT NOT NULL CHECK(mode IN ('output_only', 'full_record')),
    delete_disclosures INTEGER NOT NULL CHECK(delete_disclosures IN (0, 1)),
    state TEXT NOT NULL CHECK(state IN ('pending', 'completed', 'failed')),
    error TEXT,
    PRIMARY KEY(job_id, ordinal)
);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (6, 'frozen disclosures and confirmed retention', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
