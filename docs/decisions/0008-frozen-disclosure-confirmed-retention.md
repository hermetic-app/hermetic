# ADR 0008: Frozen disclosure copies and digest-confirmed deletion jobs

- Status: accepted for Stage 07
- Date: 25 October 2026

## Context

Raw transcript chunks are encrypted operator evidence, but a paired agent must never receive a live transcript handle or infer that project access grants result access. Operators also need retention limits without turning those limits into automatic deletion authority. Deletion can span capture files and relational records and may be interrupted after confirmation.

## Decision

Materialize every result release as a client-bound immutable JSON snapshot. The operator chooses completed attempts or an explicitly finite prefix, status summaries, and manual-interval metadata. Preview resolves exact raw byte ranges, applies known-secret masking, neutralizes terminal controls, records provenance/completeness/observation caveats, and hashes the canonical payload. Release rebuilds the preview and requires its digest before inserting the payload, hash, destination, and selected ranges in one transaction.

The application-owned agent service pages only that stored payload. Authorization joins the authenticated client, current project grant, requested run ID, and disclosure ID. Adjacent transcript ranges and live output are never read by the result endpoint. Revocation returns `disclosure_revoked`; confirmed deletion retains the snapshot hash/metadata but returns `content_deleted`. Full run deletion can intentionally preserve a frozen payload because the snapshot stores its own provenance rather than a raw-chunk link.

Released sanitized payloads are stored in the local SQLite database so the application service can deliver them without giving the stdio MCP process Keychain, capture-file, or engine authority. They may still contain sensitive operator-approved output and therefore remain subject to backup and same-user access limitations; masking is not a secrecy guarantee.

Markdown export is a separate operator action. It masks every configured literal, resolved secret, and secure-reference identifier; neutralizes terminal control characters; chooses a fence longer than embedded backtick sequences; refuses overwrite; and writes the selected destination with mode 0600. The preview explicitly warns that transformed or encoded secrets may remain.

Retention settings are soft prompts: disabled-by-default age expiry, transcript quota, per-run warning, and free-space warning. They never delete or truncate. Cleanup plans identify output-only versus full-record mode, active-run protection, preserved versions, frozen snapshots, secure-reference counts, and conservative bytes. External Keychain entries are always preserved.

Final confirmation must match a freshly regenerated dependency-aware plan digest. The service durably inserts a confirmed job before touching capture files. It removes files before relational manifests, treats already-missing files/records as resumable progress, retries confirmed/running/partial jobs at application startup, and records partial failures. This resumes previous authority; it does not create automatic cleanup authority.

## Consequences

- Later output, retries, notes, or status changes cannot expand a released snapshot.
- Revocation cannot retract a copy already received.
- Deleting output is not secure physical erasure from SQLite pages, WAL, SSDs, caches, or backups.
- A full-record cleanup preserves immutable runbook versions and can preserve explicitly frozen disclosure copies.
- Quota pressure remains visible and non-destructive; actual capture failure continues to pause new dispatch without claiming the active command stopped.

## Evidence

See [Stage 07 validation](../validation/stage-07-disclosure-retention.md) and the Stage 07 worklog entry.
