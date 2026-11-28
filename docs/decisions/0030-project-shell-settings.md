# ADR 0030 — Project Shell settings for new runs

Status: accepted for the Tauri operator frontend, 28 November 2026.

## Context

Tool search paths and host passthrough names were entered anew in every run preparation. They normally express project-wide shell access on this host. Keeping their editors in Steps made the common preparation path crowded, while those values still need to be reviewed before execution.

## Decision

- Store the two lists in a project-scoped, revisioned SQLite record. Projects without a record read as empty lists at revision zero. The editor is **Shell settings** under Project settings; its examples are placeholders only.
- The Tauri preparation request carries the expected Shell settings revision. The operator service derives the project from the immutable version, rejects a changed revision, and copies the saved lists into the prepared run settings. The existing request fields remain available to other operator frontends.
- Steps displays the saved lists before preparation and the exact run snapshot before approval. Editing project settings changes future preparations, not prepared or active runs.
- The operator service validates unique existing absolute tool directories and unique safe passthrough names. It rejects shell baseline control names. Values for passthrough names are never stored in the project setting; the service resolves available values at run startup and masks known values on a best-effort basis.
- Settings updates are operator-only idempotent effects with an expected revision. A stale edit or preparation requires refresh.

## Consequences

Migration 0010 creates the project settings table and updates the shared schema version to 10. Existing projects default to empty lists. The unsigned local app bundle and helper must be rebuilt together; older development binaries expect schema version 9. This does not establish cross-platform portability of local paths or host variables.
