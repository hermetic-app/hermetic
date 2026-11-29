# ADR 0031 — Project result disclosure limit

Status: superseded by [ADR 0032](0032-application-disclosure-limit.md), 29 November 2026.

## Context

Tauri now previews and releases the full captured output of each selected completed attempt. The engine's fixed one MiB per-attempt limit could reject that preview, while the UI offered no way to change or inspect the limit. This is a disclosure bound, separate from the encrypted capture store's one GiB per-run limit.

## Decision

- Store a revisioned `max_attempt_output_bytes` setting per project in schema 11. Projects without a saved row default to one MiB. The operator can select one through four MiB in whole MiB increments under **Project settings → Result settings**.
- Enforce the saved bound in the Rust result service when previewing and again when releasing. Include the bound in the preview digest so a settings change invalidates an earlier preview even when its payload bytes would otherwise match.
- Raise the complete disclosure snapshot ceiling from two to six MiB. The operator socket and Tauri response remain bounded at eight MiB. Oversized full attempts and snapshots fail explicitly; no output is silently shortened.
- Keep this project setting independent of run preparation and encrypted capture. It applies to later previews for existing and new runs. The operator service owns reads, revision-checked writes, and enforcement; the Tauri UI only displays and edits it.

## Limits

The four MiB setting is a local bound under the current six MiB snapshot and eight MiB response ceilings, not an unlimited release mechanism. A full capture may still exceed a configured project or snapshot bound. Increasing these ceilings further would require revisiting socket, webview, MCP delivery, and retained-data behavior together.
