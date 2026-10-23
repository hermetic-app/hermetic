CREATE TABLE version_reviews (
    version_id TEXT PRIMARY KEY REFERENCES runbook_versions(id) ON DELETE RESTRICT,
    operator_id TEXT NOT NULL,
    reviewed_at TEXT NOT NULL
);

CREATE TABLE run_annotations (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    operator_id TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX run_annotations_run_idx ON run_annotations(run_id, created_at);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (4, 'native operator review and annotations', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
