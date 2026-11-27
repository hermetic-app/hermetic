# ADR 0021 — Tauri result disclosure and export

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

The shared Rust result service already creates fixed client-bound disclosures, revokes future retrieval, and writes sanitized Markdown exports. AppKit can invoke those operations. Tauri could show retained output but could not release a result to a paired client or export it. A released result must remain a separate operator decision from reviewing or executing a run.

## Decision

- Expose narrow typed Tauri reads for paired-client summaries, existing disclosures, exact disclosure previews, and run export previews. Expose typed effects only for releasing a previewed disclosure, revoking one snapshot, and writing a previewed export. The Rust adapter retains the operator credential.
- Let the operator select completed attempts, optional relative byte ranges, status summaries, and manual-interval metadata. Display the destination client and the complete sanitized payload before release. Pass the Rust preview digest with the identical request; the service recomputes it and rejects stale content or scope.
- Store only an effect key, label, and target in browser storage before an effect. Keep the exact request in memory for same-key retry while the view remains mounted. After a reload or uncertain response, require explicit durable-state inspection before clearing the marker. Never automatically create a new release request after a lost reply.
- Show existing snapshots and require a separate selection and checkbox before revocation. Revocation prevents later retrieval but cannot retract content already received by the client.
- Show the complete portable Markdown and SHA-256 before export. The operator enters an absolute destination path for a new file; the service recomputes the preview hash, refuses overwrite, and writes with owner-only permissions. The path field is a prototype interface; a native save picker remains desirable before release.

## Consequences

The webview chooses scope and presents evidence, while Rust owns sanitization, immutable snapshots, client authorization, export hashing, and filesystem writes. A paired client must already exist; Tauri pairing was added in [ADR 0022](0022-tauri-mcp-client-management.md). The macOS fake-secret fixture validates one completed-attempt release, revocation, and export. Bundle and client-isolation behavior remain covered by the existing engine tests; competing windows, lost replies, real Keychain, and a clean install remain unverified in the packaged UI.
