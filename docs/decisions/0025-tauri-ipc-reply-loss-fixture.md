# ADR 0025 — Tauri IPC reply-loss fixture

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

The socket receipt test proved that a lost service reply can be retried with the same key. It did not prove that the Tauri webview persists and restores its pending request when the Rust adapter receives a successful service response but the webview receives an error or the app is closed. Manual-input and disclosure authorization also needed a focused competing-client check.

## Decision

- Add a one-shot fault hook to Tauri's typed `plan_cleanup` effect adapter. It runs only when the fake-secret runtime root, explicit external operator socket and credential paths, and `HERMETIC_TAURI_FIXTURE_DROP_PLAN_REPLY_ONCE=1` are all present. After a successful service response, it creates one marker in the private fixture socket directory and returns a synthetic IPC error to the webview. Later calls return the service response normally.
- Use the read-only cleanup plan for the UI fault path. The webview must retain the original nonsecret request and effect key, show uncertainty, survive window closure, and recover the exact plan on same-key retry without confirming deletion.
- Extend the disposable two-window socket fixture to race a result release against client revocation and to race manual-gate closure against direct input. Check the frozen preview hash and destination, post-revocation denial, single gate winner, and rejection of input after the gate closes.

## Consequences

The hook is present in the packaged prototype but inactive during normal operation. It writes only within the explicitly configured fake-secret fixture directory and never injects a deletion confirmation. The UI restart path and backend races now have concrete local evidence. Simultaneous UI button presses and real Keychain behavior remain separate release checks.
