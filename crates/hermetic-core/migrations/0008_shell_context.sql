ALTER TABLE runs ADD COLUMN private_home INTEGER NOT NULL DEFAULT 1
    CHECK (private_home IN (0, 1));
ALTER TABLE runs ADD COLUMN tool_search_paths_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE runs ADD COLUMN host_passthrough_names_json TEXT NOT NULL DEFAULT '[]';

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (8, 'account shell context and private workspace options', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
