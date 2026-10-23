ALTER TABLE runs ADD COLUMN production_secure INTEGER NOT NULL DEFAULT 0
CHECK(production_secure IN (0, 1));

CREATE TABLE environments (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    current_revision_id TEXT,
    created_at TEXT NOT NULL,
    UNIQUE(project_id, name)
);

CREATE TABLE environment_revisions (
    id TEXT PRIMARY KEY,
    environment_id TEXT NOT NULL REFERENCES environments(id) ON DELETE RESTRICT,
    revision INTEGER NOT NULL,
    key_id TEXT NOT NULL,
    nonce BLOB NOT NULL CHECK(length(nonce) = 12),
    encrypted_payload BLOB NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(environment_id, revision)
);
CREATE INDEX environment_revisions_environment_idx
ON environment_revisions(environment_id, revision);

CREATE TABLE environment_entry_index (
    revision_id TEXT NOT NULL REFERENCES environment_revisions(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    secret_backed INTEGER NOT NULL CHECK(secret_backed IN (0, 1)),
    PRIMARY KEY(revision_id, name)
);

CREATE TABLE run_capture_keys (
    run_id TEXT PRIMARY KEY REFERENCES runs(id) ON DELETE RESTRICT,
    wrapping_key_id TEXT NOT NULL,
    nonce BLOB NOT NULL CHECK(length(nonce) = 12),
    wrapped_key BLOB NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE transcript_chunks (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    chunk_sequence INTEGER NOT NULL,
    byte_start INTEGER NOT NULL,
    byte_end INTEGER NOT NULL CHECK(byte_end >= byte_start),
    observed_start TEXT NOT NULL,
    observed_end TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    nonce BLOB NOT NULL CHECK(length(nonce) = 12),
    ciphertext_sha256 TEXT NOT NULL,
    plaintext_bytes INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(run_id, chunk_sequence),
    UNIQUE(relative_path)
);
CREATE INDEX transcript_chunks_run_idx ON transcript_chunks(run_id, chunk_sequence);

CREATE TABLE transcript_resizes (
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    sequence INTEGER NOT NULL,
    byte_offset INTEGER NOT NULL,
    rows INTEGER NOT NULL,
    columns INTEGER NOT NULL,
    observed_at TEXT NOT NULL,
    PRIMARY KEY(run_id, sequence)
);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (3, 'secure environments and encrypted capture', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
