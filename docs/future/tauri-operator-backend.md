# Backend work after the first Tauri prototype

Status: next implementation slices; not yet completed or validated for a Tauri release. The initial macOS prototype is a read-only React interface over the version 1 operator socket. It does not own the Rust engine, the PTY, or credentials in JavaScript.

## 1. Supervise the service

Choose and test one installed, per-user macOS service mechanism. Define startup, upgrade, shutdown, stale-socket recovery, crash recovery, and credential provisioning independently of a Tauri or AppKit window. Confirm a live run continues or transitions honestly when either frontend exits, and that the service reconnects after its own restart without replaying an uncertain step. Keep MCP and operator credentials separate. Migrate AppKit only after its existing approval and terminal tests pass over the same service.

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
