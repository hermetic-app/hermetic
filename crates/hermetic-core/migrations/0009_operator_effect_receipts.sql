CREATE TABLE operator_effect_receipts (
    idempotency_key TEXT PRIMARY KEY,
    command_sha256 TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending', 'completed')),
    response_json TEXT,
    created_at TEXT NOT NULL,
    completed_at TEXT,
    CHECK ((state = 'pending' AND response_json IS NULL AND completed_at IS NULL)
        OR (state = 'completed' AND response_json IS NOT NULL AND completed_at IS NOT NULL))
);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (9, 'operator effect request receipts', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
