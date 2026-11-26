# Backend work after the first Tauri prototype

Status: next implementation slices; not yet completed or validated for a Tauri release. The macOS prototype is a read-only React interface over the version 1 operator socket. It does not own the Rust engine, the PTY, or credentials in JavaScript.

## 1. Supervise the service

The prototype now bundles the helper and bootstraps a per-user LaunchAgent on first Tauri read. A disposable fake-secret test confirmed that a run completes after the frontend exits, launchd restarts a crashed helper, and an insecure agent configuration is rejected. The service owns its socket credential and keeps it separate from MCP credentials. See [ADR 0011](../decisions/0011-macos-supervised-operator.md) and [validation](../validation/tauri-macos-supervision.md).

Before production use, define a deliberate helper upgrade and shutdown procedure, login persistence if desired, stale-socket recovery, and clean-install credential provisioning. Validate the real app-local data and Keychain path on a clean signed installation. Migrate AppKit only after its approval and terminal tests pass over the same service; verify its exit during a live run. Reconnect after a service crash must report durable run state without replaying an uncertain step.

## 2. Make observations resumable and bounded

Add a protocol handshake/capability response and a snapshot with a durable event cursor. Provide paged project, version, run, and event queries; a bounded live-output stream with sequence numbers, explicit gaps, and backpressure; and a way to reconstruct or neutralize terminal state after a view reconnects. Today `live_output` consumes a service queue, so two windows could compete for bytes. Raw transcript access and masked retained views must remain distinct, and a lost subscription must never imply a successful command.

## 3. Support concurrent frontends

Move socket reads off the serialized controller loop while keeping exactly one metadata writer and per-run intent order. Authenticate each connection, bound requests and queued responses, reject stale revisions, and use idempotency keys for effects. Test two Tauri windows and AppKit together against approval, manual-input, disclosure, and cleanup races. A request timeout or disconnect must not cause a frontend to retry an unknown effect automatically.

## 4. Add operator actions in authority groups

Start with mark-reviewed and prepare/approve requests bound to the same immutable version, environment revision, cwd, shell settings, and ordered step IDs displayed by the UI. Then add lifecycle actions, environment editing, disclosure/export, and confirmed retention. Each group needs service-side validation and a focused UI failure-path test. Do not expose an arbitrary operator command tunnel to JavaScript; keep Tauri commands typed and narrow.

## 5. Add xterm.js to Tauri

Connect xterm.js to the bounded live stream only after sequence/reconnect semantics exist. The Rust controller remains the sole PTY writer. Treat terminal bytes as untrusted, disable or mediate links and host integrations, and isolate the terminal scripting context. Route human keyboard/paste, protocol replies, and resize as distinct messages. Every human write must pass the controller's manual-input generation check; closing a view must not cancel a run or resume automation. Historical output should use a neutralized read-only presentation rather than replaying arbitrary saved control sequences into a live emulator.

## Port and release boundary

The Tauri window does not make the Rust shell adapter portable. Linux needs PTY, process, secure-store, IPC, packaging, and target validation. Windows needs ConPTY/job/process-tree, secure store, named-pipe, shell-contract, and packaging work. A runbook may declare a platform requirement that is checked at preparation; script translation is not required. Repeat the product acceptance and fault/performance checks on actual targets before a platform claim. The macOS Tauri prototype is unsigned and has no clean-machine validation.
