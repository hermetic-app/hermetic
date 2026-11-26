# ADR 0010: Shared Rust operator service for desktop frontends

- Status: accepted for the first post-release service slice
- Date: 26 November 2026

## Context

The AppKit application starts `operator-bridge` as its child and stops it on exit. The bridge already owns the Rust execution engine, but its stdio lifetime prevents an independently running VS Code or Tauri frontend from reconnecting to the same live run. The agent-facing MCP socket has narrower authority and cannot serve operator intents.

The planned Tauri and VS Code interfaces may use different UI code. Their shared asset is the Rust runbook, approval, controller, capture, disclosure, and retention implementation. Runbooks need not execute on every platform; a future serialized platform requirement can be checked at preparation without translating shell scripts.

## Decision

Keep one serialized Rust operator dispatcher as the authority boundary. Preserve the existing stdio transport for the current AppKit release candidate. Add a separately started, owner-only Unix socket transport that keeps the engine alive across client connections and polls it when no frontend is connected. Socket requests require protocol version 1 and a distinct installation-local operator credential; the MCP credential is never accepted. The protocol carries correlated request IDs and versioned responses.

The socket transport is a service prototype, not yet an installed supervisor. Frontends must treat disconnection as loss of observation, reconnect by querying durable run state, and never infer success or cancellation. Closing a terminal view does not send a lifecycle intent. A future service increment must add supervised startup, resumable output/event cursors, stronger concurrent-client handling, and migrate AppKit to the socket before treating this as the default production path.

The service remains the sole metadata writer and PTY owner. Tauri and VS Code submit typed operator requests through distinct frontend adapters. Neither frontend receives direct database or shell access. Linux and Windows require target-specific process, PTY, secure-store, and IPC adapters with actual-platform validation.

## Consequences

- The existing macOS UI remains usable while the shared boundary is prototyped.
- A frontend can disconnect without ending the service process or automatically ending a run.
- The new socket is operator-privileged. Its credential and directory must remain private, and clients must not expose the credential to webviews or MCP.
- Request serialization is simple but one slow socket client can delay a service loop briefly; the transport limits request size and read time. This is a prototype limitation to address before multi-window production use.
- No Tauri, VS Code, Linux, or Windows release claim follows from this decision.

## Validation

See SERVICE-001 in `WORKLOG.md` for the exact checks and remaining work.
