# Stage 02 — Runbook parser, versioning, and differences

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Build the portable domain foundation and immutable runbook history without connecting agent submission to execution.

## Prerequisites and specification references

00 complete; use 01 interface findings where relevant.

Technical sections 5–6, 10.3, 11; product criteria 1–3, 10–12, 15, 17.

## Implementation instructions

1. Implement one CommonMark-compatible parsing path for source rendering data and executable extraction. Validate the marked-fence grammar, stable step IDs, supported dialects, UTF-8, NUL rejection, and input limits.

2. Preserve original source separately from extracted LF-normalized execution text and store their hashes plus parser version and source spans. The operator-visible script must be exactly the bytes later dispatched.

3. Add projects, sessions, multiple runbooks per session, immutable versions, extracted step definitions, findings, and author metadata to a transactional SQLite repository with migrations and foreign keys.

4. Implement compare-and-swap head updates and request idempotency in one transaction. Identical retries return the original receipt; changed content with the same key conflicts; stale parents do not append a version.

5. Store invalid documents with findings for review while preventing execution. Separate invalid stored content from submission errors such as a stale parent.

6. Implement full-source and command-focused diffs matched by stable ID, including additions, removals, modifications, reorder, shell changes, and source-only/prose-only edits. Never claim semantic equivalence.

7. Make default-prior-version and last-executed-version lookup explicit, preserving partial-execution context. Keep cross-session comparisons separate from lineage.

## Required verification

- Fixtures cover inert unmarked fences, nested/list-indented fences, CRLF, literal backticks, duplicate/missing IDs, malformed marker-like fences, invalid UTF-8/NUL, and limits.

- Concurrent updates from one parent produce one head advance and a conflict; idempotent retries never duplicate versions.

- Source and execution hashes behave correctly for prose-only, Markdown-indentation-only, script-whitespace, and reorder changes.

- Parser/submission/diff operations cannot launch a process; active-version snapshots cannot change on new submission.

## Deliverables

Portable parser/domain modules, migrations, repository and diff APIs, fixtures and tests, worklog evidence.

## Exit and handoff

Core parsing/history/diff checks pass, and the exact execution-text contract is stable.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
