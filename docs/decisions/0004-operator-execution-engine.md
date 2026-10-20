# ADR 0004 — Durable operator-only execution engine

Date: 2026-10-20  
Status: accepted for Stage 03  
Related stages: 01–04

## Context

Stage 01 proved a controller-owned Bash PTY and explicit control channel. Stage 02 produced immutable versions and exact extracted execution text. Connecting them must preserve human execution authority, persist intent before process effects, keep independent state dimensions visible, and recover crashes without silently replaying commands.

Stage 04 has not yet supplied environment revisions with secure values or encrypted transcript capture. A production-looking execution API before those boundaries exist would create misleading safety and retention claims.

## Decision

- Add `hermetic-engine` as a local macOS application-service component. It is not a dependency of the agent-facing FFI and its only mutating entry point accepts explicit `OperatorIntent` values.
- Add transactional schema migration 2 for runs, approvals, step attempts, run events, and manual intervals. Keep lifecycle, readiness, advancement, and capture as separate columns with revisioned run updates.
- Prepare a run by snapshotting one immutable, execution-eligible version and settings. Run preparation performs an environment-cleared Bash syntax diagnostic and records the observed `/bin/bash` version but does not start the persistent shell.
- Bind each approval digest to version ID, ordered stable step IDs and execution hashes, environment revision identity, host, observed shell path/version/flags, initial cwd, and timeout. One, selected-in-document-order, all, and explicit retry approvals are distinct.
- Commit the approval and first `prepared` attempt before spawning or sending. Commit `dispatched` with a per-run controller correlation ID before handing exact stored execution text to the controller. Controller observations then append `running`, completion, unknown, shell-exit, and metadata events.
- Keep one live controller per run in a serialized application service. Controllers execute concurrently, but correlation IDs, input, events, and completion handling remain scoped by run ID.
- A nonzero completion pauses. Retry appends an attempt in the same shell; a new prepared run gets a fresh shell. Skip records a skipped attempt but does not itself continue. Cancellation and timeout use interrupt and remain distinct; termination/force-kill never become success.
- Manual mode persists intervals and byte counts, never raw human input. After non-empty human input, resumption requires a fresh control-channel prompt/completion observation in addition to disabling the gate and issuing an explicit Resume intent.
- On open, any formerly live run becomes interrupted/lost/paused-unknown with capture incomplete, and every non-ended attempt becomes ended/unknown. Recovery does not spawn, reconstruct shell state, or retry.
- Stage 03 accepts only `synthetic_disposable=true`, uses the fixed minimal Stage 01 environment, and stores terminal observation sequence/count metadata while marking capture `limited`. Production environments and durable encrypted terminal bytes remain blocked on Stage 04.

## Consequences

Submission still cannot execute, and a changing runbook head cannot mutate an active run. The engine has honest crash windows: a prepared attempt may never have been sent, while a dispatched/running attempt may have caused side effects; both recover as unknown.

`AttemptStarted` means the controller successfully wrote the integrity-checked source command, not that Bash or external systems attest to semantic start. PTY/control observations have no total ordering, and background output is not causally attributed to an attempt. The Stage 04 capture system must preserve these qualifications while adding encrypted transcript durability and storage backpressure.

Validation is recorded in [Stage 03 execution-engine validation](../validation/stage-03-execution-engine.md).
