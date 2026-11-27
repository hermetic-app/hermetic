# Operator socket prototype

The macOS `operator-bridge` binary now has two transports over one Rust dispatcher. The existing AppKit release candidate continues to use JSON lines on stdio. A separately started process can instead listen on an owner-only Unix socket:

```text
operator-bridge DATABASE CAPTURE_ROOT --operator-socket SOCKET --operator-credential-file CREDENTIAL_FILE [--mcp-socket MCP_SOCKET] [--credential-root MCP_CREDENTIAL_ROOT]
```

Use a private directory owned by the current user (mode `0700`) for both operator paths. The service creates a credential file (mode `0600`) if absent and binds the socket at mode `0600`. It refuses an occupied socket or an insecure directory or credential file. Operator credentials are separate from MCP client credentials. Do not put either credential in logs, shell history, a webview, workspace settings, or a runbook.

Each socket connection carries exactly one UTF-8 JSON request terminated by a newline and receives one JSON response. Protocol version **2** requires a unique `request_id`, the operator `credential`, and one `type` plus its command fields. Responses include the current request ID, `protocol_version: 2`, `ok`, and either `data` or `error`. The request limit is 4 MiB and the response limit is 8 MiB. The stdio path accepts existing requests without a version or credential for compatibility with AppKit. Version 1 socket requests are rejected so older frontends cannot silently use the changed effect contract.

The socket admits up to eight concurrent connection workers. Project/version/run snapshot and event-page reads use independent read-only SQLite connections, while one owner thread serializes effects, live state reads, and controller polling. Its queue holds at most 32 requests. A slow or disconnected reader cannot stop the controller loop; excess connections are closed. A client disconnect does not send a run intent. Reconnecting clients should request durable run state and events; they must not infer completion from a lost connection. Live output is bounded and may have a gap, so a client may need the retained masked transcript.

Every socket effect requires an `idempotency_key` of 1–128 ASCII letters, digits, `.`, `_`, `:`, or `-`. Generate one key for the operator action and keep it unchanged when retrying after a lost response; use a new `request_id` for each transport attempt. The service records a pending receipt before executing and the response afterward. The same key with the same command returns the recorded response; a changed command is rejected. If the receipt is pending after a crash or timeout, the outcome is **uncertain** and the command is not replayed. Inspect durable state before deciding on a new action. Socket `approve`, `retry`, and lifecycle `intent` effects also require `expected_run_revision` from a fresh run snapshot; a stale revision is rejected. These requirements do not alter AppKit's stdio requests.

For example, after reading a run at revision 4:

```json
{"protocol_version":2,"request_id":"NEW_REQUEST_ID","credential":"LOCAL_OPERATOR_CREDENTIAL","idempotency_key":"ONE_STABLE_ACTION_KEY","type":"approve","run_id":"RUN_ID","operator_id":"OPERATOR_ID","scope":{"scope":"one","step_id":"STEP_ID"},"expected_run_revision":4}
```

The socket also offers independent observation cursors:

```json
{"type":"events_page","run_id":"RUN_ID","after_sequence":0,"limit":100}
{"type":"live_output_page","run_id":"RUN_ID","stream_id":null,"after_sequence":0,"max_bytes":131072}
```

Include the standard request ID, protocol version, and operator credential with each request. `events_page` returns `run`, `events`, `next_sequence`, and `has_more`; the limit is 1–100. `live_output_page` returns `stream_id`, `first_available_sequence`, `next_sequence`, `latest_sequence`, `gap`, and numbered base64 frames. Its byte limit is 16–128 KiB. Use the returned stream ID and next sequence for subsequent reads. On a gap, `latest_sequence` allows a renderer to clear and resume from new output at the current tail. Two clients can read the same frames; the legacy `live_output` call retains its response shape. Live frames are masked best effort and retained in an 8 MiB in-memory ring only while the run is active. After a gap or service restart, refresh durable run state and use the retained masked transcript where available. Do not infer completion from a missing frame. See [ADR 0012](decisions/0012-operator-observation-cursors.md) and [ADR 0013](decisions/0013-tauri-read-only-terminal-recovery.md).

`run_snapshot` returns current run, attempt, manual-interval, and annotation records without the unbounded event list. Protocol 2 refuses legacy unbounded `run_detail` and `masked_transcript` socket reads; use `run_snapshot`, `events_page`, and `masked_transcript_tail`. AppKit stdio retains the legacy commands. Tauri uses the snapshot alongside `events_page`. Its typed Rust `live_terminal_page` adapter passes masked live frames to a read-only xterm view; the operator credential remains in Rust. No terminal input request is exposed to the webview.

Tauri also exposes a typed effect adapter limited to `mark_reviewed`, `prepare_run`, and `approve`. The first two requests may include `expected_version` with the inspected source SHA-256 and ordered `{step_id, execution_sha256}` entries; the service compares these before acting. Tauri always supplies that binding. Approval supplies `expected_run_revision`, `expected_version_id`, and the complete `expected_settings` from the run snapshot; the service checks them on the owner before applying the scope. `environment_choices` is a read-only list of environment names and current revision IDs, without secret values or automatic creation. The webview stores only the nonsecret request fields and action key for ambiguous retries; the socket credential stays in Rust. See [ADR 0016](decisions/0016-tauri-reviewed-approval.md).

The Tauri macOS prototype bundles this helper and starts it under an on-demand per-user LaunchAgent; the disposable supervision test covers frontend exit and a forced helper crash. The current AppKit app still starts and stops its own stdio child. Before switching AppKit or shipping another frontend, complete upgrade and login lifecycle, production credential provisioning, competing-client effect tests, terminal-state recovery after output gaps, and clean-machine validation. See [ADR 0010](decisions/0010-shared-operator-service.md), [ADR 0011](decisions/0011-macos-supervised-operator.md), and [ADR 0015](decisions/0015-concurrent-operator-reads-effect-receipts.md).
