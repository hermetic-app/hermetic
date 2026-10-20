CREATE TABLE runs (
    id TEXT PRIMARY KEY,
    version_id TEXT NOT NULL REFERENCES runbook_versions(id) ON DELETE RESTRICT,
    environment_revision_id TEXT NOT NULL,
    host_id TEXT NOT NULL,
    shell_path TEXT NOT NULL,
    shell_version TEXT NOT NULL,
    shell_flags_json TEXT NOT NULL,
    initial_cwd TEXT NOT NULL,
    timeout_ms INTEGER,
    synthetic_disposable INTEGER NOT NULL CHECK (synthetic_disposable = 1),
    lifecycle TEXT NOT NULL,
    controller_readiness TEXT NOT NULL,
    advancement TEXT NOT NULL,
    capture_state TEXT NOT NULL,
    manual_enabled INTEGER NOT NULL CHECK (manual_enabled IN (0, 1)),
    next_controller_attempt_id INTEGER NOT NULL DEFAULT 1,
    revision INTEGER NOT NULL DEFAULT 0,
    started_at TEXT,
    finished_at TEXT,
    shell_exit_status INTEGER,
    shell_exit_signal INTEGER,
    created_at TEXT NOT NULL
);
CREATE INDEX runs_version_idx ON runs(version_id, created_at);

CREATE TABLE approvals (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    scope TEXT NOT NULL,
    ordered_step_ids_json TEXT NOT NULL,
    execution_hashes_json TEXT NOT NULL,
    settings_digest TEXT NOT NULL,
    operator_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX approvals_run_idx ON approvals(run_id, created_at);

CREATE TABLE step_attempts (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    step_id TEXT NOT NULL,
    attempt_number INTEGER NOT NULL,
    approval_id TEXT NOT NULL REFERENCES approvals(id) ON DELETE RESTRICT,
    controller_attempt_id INTEGER,
    lifecycle TEXT NOT NULL,
    outcome TEXT,
    reported_status INTEGER,
    cwd_at_start TEXT,
    terminal_sequence_start INTEGER,
    terminal_sequence_end INTEGER,
    initiating_reason TEXT NOT NULL,
    prepared_at TEXT NOT NULL,
    dispatched_at TEXT,
    started_at TEXT,
    ended_at TEXT,
    UNIQUE (run_id, step_id, attempt_number),
    UNIQUE (run_id, controller_attempt_id)
);
CREATE INDEX attempts_run_idx ON step_attempts(run_id, prepared_at);

CREATE TABLE run_events (
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    sequence INTEGER NOT NULL,
    kind TEXT NOT NULL,
    observed_at TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    PRIMARY KEY (run_id, sequence)
);

CREATE TABLE manual_intervals (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE RESTRICT,
    start_event_sequence INTEGER NOT NULL,
    end_event_sequence INTEGER,
    affected_attempt_id TEXT REFERENCES step_attempts(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL
);
CREATE INDEX manual_intervals_run_idx ON manual_intervals(run_id, start_event_sequence);

INSERT INTO schema_migrations(version, name, applied_at)
VALUES (2, 'execution engine', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));
