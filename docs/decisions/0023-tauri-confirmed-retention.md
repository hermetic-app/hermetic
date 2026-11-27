# ADR 0023 — Tauri confirmed retention

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

The shared Rust result service already owns retention policy, pressure reporting, dependency planning, digest-bound confirmation, durable deletion jobs, active-run protection, and restart recovery. The Tauri frontend exposed result disclosure and export but could not manage retention without AppKit.

## Decision

- Add typed Tauri reads for policy, pressure, and deletion-job status, and typed effects for policy updates, cleanup planning, and confirmation. Keep all deletion decisions and storage effects in the Rust result service.
- Offer one run per cleanup plan. The operator chooses output-only or full-record cleanup and whether to remove frozen disclosed copies. Show the complete service-generated dependency preview, reclaimable-byte estimate, and plan digest. Active-protected plans cannot be confirmed.
- Require a separate explicit confirmation for the exact displayed plan. Confirmation sends the original request and digest; the service regenerates the plan and rejects changed dependencies. The UI can cancel a preview without a deletion request.
- Persist each nonsecret request and idempotency key before dispatch. Retry an ambiguous reply with the same key; require current-state inspection before clearing an unresolved request. Keep the last known job ID per project so its durable state remains inspectable after reopening.
- Make policy limits advisory and visible. No limit triggers automatic deletion. Explain that cleanup is not secure physical erasure and cannot remove backups or shared external Keychain entries.

## Consequences

Tauri now covers the Stage 07 retention authority group through the same Rust engine as AppKit. The one-run UI is narrower than the service's bounded multi-run planner, which keeps the confirmation readable. Packaged UI and disposable backend checks validate the boundary; multiwindow races, crash-window reconciliation in the webview, and clean-install platform validation remain release work.
