ALTER TABLE retention_settings
ADD COLUMN max_attempt_output_bytes INTEGER NOT NULL DEFAULT 1048576
CHECK (max_attempt_output_bytes BETWEEN 1048576 AND 4194304 AND max_attempt_output_bytes % 1048576 = 0);

DROP TABLE project_result_settings;

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (12, 'global disclosure limit', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
