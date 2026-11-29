CREATE TABLE project_result_settings (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0),
    max_attempt_output_bytes INTEGER NOT NULL CHECK (max_attempt_output_bytes BETWEEN 1048576 AND 4194304 AND max_attempt_output_bytes % 1048576 = 0)
);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (11, 'project result settings', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
