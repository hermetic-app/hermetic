# ADR 0032 — Application disclosure limit

Status: accepted for the Tauri beta path, 29 November 2026. Supersedes ADR 0031.

## Context

The complete output disclosure bound was first placed in Project settings. It controls the operator service's shared result-release boundary and belongs with the other application limits. No public version has shipped, and the development account has no saved project result settings.

## Decision

- Store `max_attempt_output_bytes` in the singleton retention policy, with a one MiB default and a one-to-four MiB whole-MiB range. Show it under **Management → Retention**.
- Enforce the application value for every project's disclosure preview and release. Bind it into the preview digest; changing the policy makes an earlier preview stale.
- Keep the six MiB complete-snapshot ceiling and eight MiB operator response ceiling. Reject oversized complete captures without truncation. The encrypted capture store remains independent.
- Schema 12 removes the short-lived project setting table and adds the field to the retention singleton. Existing project-specific values are not promoted to a global value because that could widen disclosure for other projects. The default applies after migration.

## Limits

This setting governs release of captured output, not how much the engine captures. Further ceiling increases require review of socket, webview, and MCP delivery bounds.
