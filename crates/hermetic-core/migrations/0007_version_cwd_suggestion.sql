ALTER TABLE runbook_versions ADD COLUMN suggested_initial_cwd TEXT;

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (7, 'version cwd suggestion', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
