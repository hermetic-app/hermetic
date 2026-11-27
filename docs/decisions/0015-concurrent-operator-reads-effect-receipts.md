# ADR 0015 — Concurrent operator reads and durable effect receipts

Status: accepted for the macOS operator socket prototype, 27 November 2026.

## Context

The v1 operator socket previously accepted, read, dispatched, and wrote each connection on the thread that owns the Rust execution engine. A slow client or a large SQLite read could postpone controller polling and another frontend's requests. Socket effect requests had a correlation ID but no durable way to distinguish a lost response from an effect that never ran.

## Decision

- Accept at most eight concurrent socket workers. A worker reads one bounded request and writes one response, with timeouts and an 8 MiB response limit. It closes excess connections. Up to 32 owner-bound requests can wait in a bounded channel. The engine thread drains that channel and continues polling. It alone applies socket effects and touches live controller state.
- Route project/session/runbook/version/compare, run-list, run-snapshot, and event-page reads to independent read-only SQLite connections. Snapshot and event-page queries use a single SQLite read transaction each. Live-output pages and other reads still use the owner because they depend on in-memory engine or service state; move them only with an explicit shared-state design.
- Move the socket to protocol version 2 and add schema 9 `operator_effect_receipts`. Every socket effect requires a client-generated `idempotency_key` separate from `request_id`. Hash the canonical command fields, including any revision precondition, after removing transport fields. Commit a `pending` receipt before applying the effect. Commit its success or error body afterward. A repeated matching key returns a completed body with the current request ID; a changed command is rejected. A pending key after timeout or crash returns an uncertain outcome and is never executed automatically. The stdio bridge retains its existing request shape.
- Require `expected_run_revision` for socket approve, retry, and lifecycle intent requests. The owner checks it immediately before applying a new effect. A completed receipt is replayed before any fresh revision check, so a successful lost reply remains recoverable even after the run advances.
- Refuse the legacy unbounded `run_detail` and `masked_transcript` commands on the socket. Clients use `run_snapshot`, `events_page`, and `masked_transcript_tail`; the AppKit stdio bridge remains compatible.

## Consequences

Read workers can proceed while the owner polls or handles another request, and a slow socket reader does not stop controller progress. Effects retain one owner order. A crash between the pending receipt and completion may leave an operation that did not run or ran but whose outcome is unknown; the operator must inspect durable state before choosing a new request. Receipts are retained without silent pruning. An 8 MiB response cap prevents an oversized socket write but serialization may still allocate the complete result first, so remaining unbounded owner reads need paged replacements. The live ring and expensive retained-tail reads still use the owner, and the service has not been validated with AppKit and multiple Tauri windows applying competing effects.
