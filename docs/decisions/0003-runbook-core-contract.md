# ADR 0003 — Single-parse runbook snapshots and transactional heads

Date: 2026-10-20  
Status: accepted  
Related stage: 02

## Context

Hermetic must show and later dispatch the same executable text, preserve immutable historical commands across parser upgrades, and reject racing or retried submissions without silently appending versions. Invalid documents still need a reviewable history, so storage cannot discard malformed marked fences or duplicate extracted IDs.

## Evidence and options

`pulldown-cmark` 0.13.4 exposes a CommonMark-compatible offset event stream and code-block literals. One traversal can therefore build rendering nodes, classify marked fences, retain source spans, and extract the parser-normalized literal. This avoids a second regular-expression or source-slicing path whose Markdown behavior could diverge.

SQLite 3 transactions can serialize writers with `BEGIN IMMEDIATE`. Foreign keys, an immutable version table, a compare-and-swap head update, and the idempotency receipt can all share that transaction. Looking up the idempotency receipt before checking the current head also means a delayed identical retry returns its original response even after newer versions exist.

## Decision

- Pin `pulldown-cmark` 0.13.4 and identify the extraction contract as `hermetic-commonmark-1`.
- Hash and store the exact original UTF-8 source independently from the CommonMark code-block literal and its hash. The literal is LF-normalized and has Markdown fence/list indentation removed; it is the only script representation exposed for later dispatch.
- Accept exactly `bash hermetic:step id=<identifier>` for v1. Other fences remain inert unless they contain a marker-like `hermetic:` token, in which case malformed declarations become findings.
- Treat invalid UTF-8 and configured size/count limits as request failures. Store grammar errors, duplicate IDs, and executable NUL bytes as immutable invalid versions that are not execution eligible.
- Retain duplicate extracted candidates by ordinal in invalid snapshots. Step-ID uniqueness is a validation invariant rather than a database uniqueness constraint, because enforcing it in SQLite would erase the evidence needed to review the invalid document.
- Use UUID identifiers, UTC timestamps from SQLite, foreign keys on every connection, WAL for file repositories, and a transactional schema migration.
- Insert the version, extracted steps/findings, compare-and-swap head/revision update, and idempotency receipt in one immediate transaction. Identical retries return the serialized original receipt; changed requests with the same client/key conflict.
- Match command diffs by stable ID. Report relative reorder among matched IDs separately from additions/removals, preserve script whitespace, and never infer semantic equivalence. Cross-lineage comparison requires an explicit scope.
- Store last-execution references as comparison metadata only. Validate them against the immutable version and preserve the exact executed-ID subset so partial execution remains visible.

## Consequences

Historical snapshots do not depend on the current parser and cannot change when a new head is submitted. The domain can preserve an unknown/future shell label in a historical snapshot, but the Stage 02 parser only produces Bash steps and rejects other marked dialects.

Stage 02 deliberately has no process-launch surface. The technical specification's clean-process Bash syntax diagnostic is therefore not implemented here; it belongs at the later shell-adapter validation boundary and cannot be cited as Stage 02 evidence. Rendering consumers must also keep raw HTML and remote resources disabled; this stage supplies nodes and spans but no renderer.

Validation is recorded in [Stage 02 runbook core validation](../validation/stage-02-runbook-core.md).
