# Backend work after the first Tauri prototype

Status: next implementation slices; not yet completed or validated for a Tauri release. Tauri is the sole planned release frontend, with AppKit retained as a macOS reference client under [ADR 0018](../decisions/0018-tauri-release-appkit-reference.md). The macOS prototype is a React interface over the version 2 operator socket with typed review, prepare, and approval actions. It does not own the Rust engine, the PTY, or credentials in JavaScript.

## 1. Supervise the service

The prototype now bundles the helper and bootstraps a per-user LaunchAgent on first Tauri read. A disposable fake-secret test confirmed that a run completes after the frontend exits, launchd restarts a crashed helper, and an insecure agent configuration is rejected. The service owns its socket credential and keeps it separate from MCP credentials. See [ADR 0011](../decisions/0011-macos-supervised-operator.md) and [validation](../validation/tauri-macos-supervision.md).

The supervision code is now shared by AppKit and Tauri. Both use the existing AppKit root, `~/Library/Application Support/Hermetic`, and the helper serves both operator and MCP sockets. A reachable socket no longer bypasses the helper and plist compatibility check. A disposable two-frontend fixture verified AppKit exit while a run stayed active. See [ADR 0017](../decisions/0017-shared-appkit-operator-service.md) and [validation](../validation/shared-appkit-tauri-service.md).

Before a Tauri release, validate clean-install credential provisioning, the real Keychain path, service crash recovery, and supported-target packaging. There is no public AppKit installation to upgrade; a manual reset is sufficient for current development fixtures. Once beta users hold real data, define deliberate helper and storage upgrades before changing their installations. Reconnect after a service crash must report durable run state without replaying an uncertain step.

## 2. Make observations resumable and bounded

The socket now has bounded `events_page` reads over durable per-run sequence numbers and independent `live_output_page` reads over a masked 8 MiB in-memory ring. Live pages have a stream ID, frame sequences, and explicit eviction gaps; two clients no longer consume each other's live view. The legacy `live_output` response remains available for AppKit. See [ADR 0012](../decisions/0012-operator-observation-cursors.md) and [validation](../validation/operator-observation-cursors.md).

Still needed: a protocol handshake/capability response, paged project/version/run and full-detail queries, push or bounded long-poll delivery with backpressure, and terminal-state reconstruction or neutralization after reconnect. The live ring disappears on service restart or run completion; durable events and the retained masked transcript provide recovery context, not a replayable terminal stream. Raw transcript access and masked views remain distinct, and a lost observation must never imply a successful command.

The Tauri prototype consumes `run_snapshot` and paged events in a read-only run view. It polls on a per-window cursor, keeps at most 200 displayed events, and marks a disconnected view as unconfirmed. Two local Tauri processes were inspected against one supervised service; the view reloaded a durable recovery event after a forced helper restart. See [run-view validation](../validation/tauri-run-observations.md). A later read-only xterm view receives masked live bytes through a narrow typed adapter and clears its screen on an output gap. A separate 64 KiB retained tail read decrypts only intersecting capture chunks and presents neutral text on demand. Production multi-window fairness remains open.

## 3. Support concurrent frontends

The socket now serves bounded project/version/run snapshot/event-page reads through independent read-only SQLite connections, with eight connection workers and one serialized effect/controller owner. Protocol 2 requires durable idempotency keys for socket effects and a run revision for approve, retry, and lifecycle intents. A completed receipt can be replayed after a lost response; a pending receipt remains uncertain after restart. See [ADR 0015](../decisions/0015-concurrent-operator-reads-effect-receipts.md) and [validation](../validation/operator-concurrent-reads-effects.md).

AppKit now uses protocol 2 over the same helper as Tauri. It stores nonsecret effect identities and revisions before dispatch, and a disposable fixture proved a Tauri-prepared run could be approved in AppKit and observed as active in Tauri. Still needed: move bounded live-output and retained-tail reads off the owner with an explicit shared-state contract, add paged replacements for remaining large result views, and stress simultaneous competing effects, manual-input, disclosure, and cleanup races. A request timeout or disconnect must not cause a frontend to create a new effect key automatically.

## 4. Add operator actions in authority groups

The first group now includes mark-reviewed, prepare, and approve. Tauri sends the inspected immutable source hash and ordered step IDs/execution hashes to review and preparation, then echoes the prepared run's version, complete settings, and revision for approval. The Rust service rejects mismatches; the webview keeps one key per pending effect across reconnects. See [ADR 0016](../decisions/0016-tauri-reviewed-approval.md) and [validation](../validation/tauri-review-approval.md). Next add lifecycle actions, environment editing, disclosure/export, and confirmed retention in separate authority groups. Each group needs service-side validation and a focused UI failure-path test. Do not expose an arbitrary operator command tunnel to JavaScript; keep Tauri commands typed and narrow.

## 5. Add xterm.js to Tauri

The prototype now has a read-only, lazily loaded xterm.js view over bounded live pages. It disables stdin and link activation, limits scrollback, and clears then resumes from the tail with a persistent partial-view warning after a gap or changed stream. The Rust controller remains the sole PTY writer. See [ADR 0013](../decisions/0013-tauri-read-only-terminal-recovery.md) and [validation](../validation/tauri-read-only-terminal.md).

The retained view is now neutral text, and the xterm grid is explicitly 80×24, matching the controller's initial PTY. See [ADR 0014](../decisions/0014-tauri-bounded-retained-terminal.md). Before operator controls or release, continue terminal scripting isolation review, negotiate later resize/rows/columns across frontends, and validate production high-rate output/backpressure. Route human keyboard/paste, protocol replies, and resize as distinct messages. Every human write must pass the controller's manual-input generation check; closing a view must not cancel a run or resume automation.

## Port and release boundary

The Tauri window does not make the Rust shell adapter portable. Linux needs PTY, process, secure-store, IPC, packaging, and target validation. Windows needs ConPTY/job/process-tree, secure store, named-pipe, shell-contract, and packaging work. A runbook may declare a platform requirement that is checked at preparation; script translation is not required. Repeat the product acceptance and fault/performance checks on actual targets before a platform claim. The macOS Tauri prototype is unsigned and has no clean-machine validation.
