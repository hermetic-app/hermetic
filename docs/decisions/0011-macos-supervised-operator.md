# ADR 0011: Per-user macOS operator supervision for the Tauri prototype

- Status: accepted for the macOS prototype
- Date: 26 November 2026

## Context

The Tauri read-only window can attach to the shared operator socket, but a service started by a development launcher dies with that launcher. An executing run must remain under Rust controller ownership when a frontend exits. The current AppKit release candidate still uses its stdio child, so this increment must not change its lifecycle.

## Decision

Bundle `operator-bridge` as a Tauri sidecar and install a digest-named copy in a private app-local runtime directory before registering a per-user LaunchAgent. The LaunchAgent starts the existing Rust socket transport with `RunAtLoad` and `KeepAlive`. The Tauri Rust layer attaches to an available socket or bootstraps the agent on first read; JavaScript receives only the existing typed read results. The socket credential is created and held by the service in an owner-only directory. MCP credentials remain separate.

Use a deterministic label per runtime root. Store the agent configuration at mode `0600`, and reject an existing configuration whose contents, owner, or permissions differ. Keep the installed helper path stable while an agent is loaded. Never kill or replace a running service as a side effect of opening a window. The disposable test root may explicitly enable fake secrets; normal app-local data uses the platform secure store.

This is an on-demand supervisor during the current user login session. It does not register a login-persistent agent in `~/Library/LaunchAgents` or establish a production update policy. An upgrade that changes the helper path requires a deliberate stop, migration, and restart procedure before release. Frontends must still reconnect by querying durable run state; service restart must never retry an uncertain effect.

## Consequences

- Closing the Tauri window does not terminate an active service or cancel its run. Launchd restarts the helper after a process crash.
- The existing engine and AppKit stdio behavior are unchanged. The same Rust service remains available for a future VS Code frontend.
- A stale or modified plist fails closed. Automatic service upgrade, login persistence, concurrent client fairness, bounded event replay, and clean-machine signing are later work.
- The Tauri prototype remains read-only. This decision does not establish cross-platform or release readiness.

## Validation

See SERVICE-002 in `WORKLOG.md` and [macOS supervision validation](../validation/tauri-macos-supervision.md).
