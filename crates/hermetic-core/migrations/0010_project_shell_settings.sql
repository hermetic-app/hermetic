CREATE TABLE project_shell_settings (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0),
    tool_search_paths_json TEXT NOT NULL,
    host_passthrough_names_json TEXT NOT NULL
);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (10, 'project shell settings', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
