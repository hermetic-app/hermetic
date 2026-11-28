# ADR 0022 — Tauri MCP client pairing and grants

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

Tauri could release results only to an already paired MCP client. The AppKit reference client could pair installations and manage project grants, but Tauri is the sole planned release frontend. The shared Rust operator service already creates per-client credentials in owner-only files, updates exact grant sets, and revokes clients. Tauri also lacked the bundled `hermetic-mcp` executable required by the configuration it would display.

## Decision

- Bundle the existing `hermetic-mcp` stdio bridge beside the supervised `operator-bridge` in the Tauri app. Validate that the bundled executable is an owned regular executable file before pairing or presenting setup paths.
- Expose typed pair, exact grant-update, and revoke effects in the Tauri Rust adapter. Add an operator-only `client_configuration` read to the shared service. It checks that the client remains active and its managed credential file is an owned private regular file, then returns the MCP socket and file paths without reading credential bytes. Tauri adds its bundled executable path to that result.
- Show exact project checkboxes before pairing or saving grants. Existing-project grants are optional at pairing; a client can create a new project and receives access to it. Project access permits MCP submission and metadata inspection, while a separate client-bound disclosure remains necessary for result content. Revocation requires in-app confirmation and removes the managed credential file; it cannot retract information already received.
- Persist the nonsecret effect request and key before dispatch so an ambiguous pair or grant change can be retried with the same key after reopening. Require an explicit client-list inspection before clearing an unresolved request. Do not put credential bytes in the webview, logs, or setup JSON.

## Consequences

Tauri can now establish its own disclosure destination and maintain MCP access without AppKit. The setup JSON contains only executable, socket, and credential-file paths. The macOS packaged fixture verified pairing, zero and restored project grants through the bundled MCP bridge, and revocation with credential-file removal. Real client configuration in an external host, a clean installation, and other platforms remain release validation work.
