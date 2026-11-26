# Operator socket prototype

The macOS `operator-bridge` binary now has two transports over one Rust dispatcher. The existing AppKit release candidate continues to use JSON lines on stdio. A separately started process can instead listen on an owner-only Unix socket:

```text
operator-bridge DATABASE CAPTURE_ROOT --operator-socket SOCKET --operator-credential-file CREDENTIAL_FILE [--mcp-socket MCP_SOCKET] [--credential-root MCP_CREDENTIAL_ROOT]
```

Use a private directory owned by the current user (mode `0700`) for both operator paths. The service creates a credential file (mode `0600`) if absent and binds the socket at mode `0600`. It refuses an occupied socket or an insecure directory or credential file. Operator credentials are separate from MCP client credentials. Do not put either credential in logs, shell history, a webview, workspace settings, or a runbook.

Each socket connection carries exactly one UTF-8 JSON request terminated by a newline and receives one JSON response. The request has `protocol_version: 1`, a unique `request_id`, the operator `credential`, and one `type` plus its command fields. Responses include the same request ID, `protocol_version: 1`, `ok`, and either `data` or `error`. The request limit is 4 MiB. The stdio path accepts existing requests without a version or credential for compatibility with AppKit.

The service serializes operator actions and polls the run controller while no frontend is connected. A client disconnect does not send a run intent. Reconnecting clients should request durable run state and events to reconstruct state; they must not infer completion from a lost connection. Live output is bounded and may have a gap, so a client may need the retained masked transcript.

The socket also offers independent observation cursors:

```json
{"type":"events_page","run_id":"RUN_ID","after_sequence":0,"limit":100}
{"type":"live_output_page","run_id":"RUN_ID","stream_id":null,"after_sequence":0,"max_bytes":131072}
```

Include the standard request ID, protocol version, and operator credential with each request. `events_page` returns `run`, `events`, `next_sequence`, and `has_more`; the limit is 1–100. `live_output_page` returns `stream_id`, `first_available_sequence`, `next_sequence`, `latest_sequence`, `gap`, and numbered base64 frames. Its byte limit is 16–128 KiB. Use the returned stream ID and next sequence for subsequent reads. On a gap, `latest_sequence` allows a renderer to clear and resume from new output at the current tail. Two clients can read the same frames; the legacy `live_output` call retains its response shape. Live frames are masked best effort and retained in an 8 MiB in-memory ring only while the run is active. After a gap or service restart, refresh durable run state and use the retained masked transcript where available. Do not infer completion from a missing frame. See [ADR 0012](decisions/0012-operator-observation-cursors.md) and [ADR 0013](decisions/0013-tauri-read-only-terminal-recovery.md).

`run_snapshot` returns current run, attempt, manual-interval, and annotation records without the unbounded event list in legacy `run_detail`. Tauri uses that snapshot alongside `events_page`. Its typed Rust `live_terminal_page` adapter passes masked live frames to a read-only xterm view; the operator credential remains in Rust. No terminal input request is exposed to the webview.

The Tauri macOS prototype now bundles this helper and starts it under an on-demand per-user LaunchAgent; the disposable supervision test covers frontend exit and a forced helper crash. The current AppKit app still starts and stops its own stdio child. Before switching AppKit or shipping another frontend, complete upgrade and login lifecycle, production credential provisioning, concurrent client behavior, terminal-state recovery after output gaps, and clean-machine validation. See [ADR 0010](decisions/0010-shared-operator-service.md) and [ADR 0011](decisions/0011-macos-supervised-operator.md).
