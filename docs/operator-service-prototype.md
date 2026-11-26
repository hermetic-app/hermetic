# Operator socket prototype

The macOS `operator-bridge` binary now has two transports over one Rust dispatcher. The existing AppKit release candidate continues to use JSON lines on stdio. A separately started process can instead listen on an owner-only Unix socket:

```text
operator-bridge DATABASE CAPTURE_ROOT --operator-socket SOCKET --operator-credential-file CREDENTIAL_FILE [--mcp-socket MCP_SOCKET] [--credential-root MCP_CREDENTIAL_ROOT]
```

Use a private directory owned by the current user (mode `0700`) for both operator paths. The service creates a credential file (mode `0600`) if absent and binds the socket at mode `0600`. It refuses an occupied socket or an insecure directory or credential file. Operator credentials are separate from MCP client credentials. Do not put either credential in logs, shell history, a webview, workspace settings, or a runbook.

Each socket connection carries exactly one UTF-8 JSON request terminated by a newline and receives one JSON response. The request has `protocol_version: 1`, a unique `request_id`, the operator `credential`, and one `type` plus its command fields. Responses include the same request ID, `protocol_version: 1`, `ok`, and either `data` or `error`. The request limit is 4 MiB. The stdio path accepts existing requests without a version or credential for compatibility with AppKit.

The service serializes operator actions and polls the run controller while no frontend is connected. A client disconnect does not send a run intent. Reconnecting clients should request `live_runs` and `run_detail` to reconstruct state; they must not infer completion from a lost connection. This prototype does not yet offer event cursors or replayable live output, so a client may need the retained masked transcript after a gap.

The Tauri macOS prototype now bundles this helper and starts it under an on-demand per-user LaunchAgent; the disposable supervision test covers frontend exit and a forced helper crash. The current AppKit app still starts and stops its own stdio child. Before switching AppKit or shipping another frontend, complete upgrade and login lifecycle, production credential provisioning, concurrent client behavior, bounded replay/event cursors, and clean-machine validation. See [ADR 0010](decisions/0010-shared-operator-service.md) and [ADR 0011](decisions/0011-macos-supervised-operator.md).
