# Stage 03 execution-engine validation

Date: 20 October 2026  
Target: arm64 macOS, `/bin/bash` 3.2.57, real controller-owned PTYs

## Implemented boundary

- SQLite schema v2 stores revisioned orthogonal run state, immutable settings identity, approvals/digests, attempts, append-only metadata events, and manual intervals with foreign keys.
- `ExecutionEngine` prepares immutable version snapshots, validates Bash syntax without running the script, and accepts execution/control only through local `OperatorIntent` values.
- Approval persists before shell creation. Every attempt is prepared before dispatch and marked dispatched with a per-run correlation ID before exact stored execution text reaches the Stage 01 controller.
- One/selected/all units, separate units in a retained shell, retry, skip/continue, cancellation, timeout, manual resume, escalation, finish, and independent live runs are integrated with real PTYs.
- Recovery marks abandoned prepared/dispatched/running attempts unknown and formerly live runs interrupted/lost/incomplete. It never starts a shell or retries.

## Automated checks

| Command | Outcome | Evidence |
| --- | --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo clippy --offline --locked --package hermetic-engine --all-targets -- -D warnings` | Passed | Engine, controller dependency, and integration target compiled without warnings. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-engine -- --test-threads=1` | Passed: 11 integration tests | All public operator intents and the real-PTY scenarios below passed. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin make check` | Passed | Toolchain/format checks, strict Clippy, 46 Rust tests, Swift build, and correlated macOS foundation smoke passed. |
| `git diff --check` | Passed | No whitespace errors. |

The real-adapter suite establishes:

- No attempt or shell is created before a current approval; selections must be distinct and in document order.
- Separate one-step approvals retain exports and cwd in one live shell. Selected and all-step units automatically advance only while allowed.
- A failure pauses; retry appends a new attempt using current shell state; restarting creates a fresh run whose state is not inherited. Skip and Continue are separate durable actions.
- Human bytes are rejected while disabled. Manual intervals record the affected attempt and byte counts without raw input. Disabling after an off-script foreground `read` cannot resume until a fresh prompt record arrives and Resume is explicitly issued.
- Operator cancellation, configured timeout, ordinary failure, termination/force-kill, shell exit, and clean Finish never collapse into success.
- A new submitted version does not change two already-prepared run snapshots. Two concurrently live runs accept different manual values while their overlapping controller correlation IDs, completions, and events remain run-scoped.
- Dropping after durable preparation and after dispatch/running, then reopening the service, yields exactly one unknown attempt with no automatic replay.
- Schema 1 upgrades transactionally to schema 2 with no foreign-key findings. Static dependency checks confirm the agent FFI has no execution-engine or `OperatorIntent` surface.

## Boundaries and remaining work

- Every Stage 03 run must be explicitly synthetic/disposable. The adapter uses the fixed minimal Stage 01 environment; there is no production environment selection or secure value resolution yet.
- Capture is explicitly `limited`: run events retain terminal observation sequence and byte counts, not terminal bytes. Stage 04 must add bounded encrypted capture, storage-failure pausing, replay, and crash reconciliation before production use.
- The operator API is a Rust application-service boundary and test harness, not the native Stage 05 interface. The existing FFI remains the non-executing foundation probe.
- Bash syntax checking is diagnostic only. Commands still run with operator privileges and have no sandbox, rollback, exactly-once guarantee, or causal attribution for background PTY output.
- Recovery assumes one application metadata writer. It preserves records rather than reconstructing a live shell, and conservatively labels uncertain effects unknown.
