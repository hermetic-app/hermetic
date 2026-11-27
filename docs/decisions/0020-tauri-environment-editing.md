# ADR 0020 — Tauri environment editing through the shared service

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

The AppKit reference client can manage environments, but the Tauri operator could only choose existing revisions. The legacy `environments` projection includes literal value placeholders and is unsuitable for a webview list. An environment edit creates an immutable revision; the operator must know which current revision was inspected before changing or duplicating it. Secret values must not enter browser storage or effect receipt digests in a form that permits offline guessing.

## Decision

- Add a names-and-secret-flags `environment_descriptors` read to the shared Rust service. Tauri receives environment IDs, names, current revision IDs, variable names, and whether each variable is secret-backed. It never receives stored values. Keep the legacy AppKit projection compatible.
- Expose only typed create, edit, duplicate, deletion-plan, and deletion-confirmation effects in Tauri's Rust adapter. The operator credential remains in Rust. Tauri edit, duplicate, and deletion-plan requests require the observed current revision ID; the service rejects a changed revision before acting.
- Preserve existing variables by explicit `preserve_existing` entries. A replacement value exists only in the mounted form and the in-flight request. Password fields mask secret-backed replacements. The form validates shell variable names and reserved baseline variables before sending; the Rust service remains authoritative.
- Save only an effect key, label, and target in webview storage before sending. An uncertain response retains the exact request in memory for same-key retry while mounted. After reopening, require an explicit list inspection before the operator may clear the unresolved marker and issue a new effect. Values are never persisted in browser storage.
- Use the service's dependency plan and confirmation token for deletion. The UI shows the run-reference count and requires a separate checkbox. The service checks the token, current revision, and reference count at confirmation.
- Key the socket receipt command digest with the private operator credential using HMAC-SHA256. A raw SHA-256 digest of a secret-bearing request could permit offline guesses from the receipt database. This changes receipt matching for unreleased development data; existing pending receipts must be reconciled manually rather than automatically replayed.

## Consequences

The Tauri frontend now manages local environments through the same Rust implementation as AppKit, with immutable revision and reference checks. An ambiguous effect can block further environment changes until inspected. The UI does not display existing literal values, so changing one requires entering a replacement. A stored secret remains opaque when preserved or duplicated. The macOS fake-secret fixture validates the UI flow; real Keychain, clean-install packaging, and other platforms remain release work.
