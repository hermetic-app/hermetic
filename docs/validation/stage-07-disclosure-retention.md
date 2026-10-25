# Stage 07 disclosure and retention validation

Date: 25 October 2026  
Target: arm64 macOS 26.3.1, Rust 1.90.0, Swift 6.3.3

## Automated coverage

- A production secure run prints a configured literal, a Keychain-backed synthetic secret, terminal control sequences, embedded Markdown fences, more than one MCP result page, and output from an adjacent step.
- An operator preview/release selects one exact attempt. The paired client receives the exact previewed fixed payload through bounded opaque pagination; a second paired client receives `results_withheld`, and the adjacent attempt output is absent.
- A later attempt appends more transcript output but does not change the released payload. A multi-attempt bundle contains both selected attempts and their provenance.
- Disclosure payloads include run/version/step/attempt IDs, capture completeness, optional status/manual-interval metadata, selected ranges, and the background-output observation caveat. They omit cwd, annotations, environment configuration, and unrestricted run metadata.
- Revocation returns `disclosure_revoked`. Output cleanup returns `content_deleted` while retaining snapshot identity/hash metadata.
- The real official-SDK MCP client retrieves a frozen disclosure and observes revocation through the bundled stdio bridge.

## Export coverage

- Export preview and the mode-0600 written file contain neither the configured literal, resolved secret, nor secure-store reference identifier.
- Exact-known-value masking uses the streaming masker that retains overlap across capture chunks. Active terminal controls are rendered as inert Unicode escapes.
- Controller-generated dispatch/source lines and their private temporary paths are replaced with an inert omission marker in both disclosure and export previews.
- The transcript fence is longer than the embedded backtick sequence, so captured fences remain text. Existing files are never overwritten.
- The preview warns that masking is best effort and transformed/encoded secrets may survive.

## Retention coverage

- Merely planning or cancelling cleanup changes no file, run, or disclosure.
- Active/prepared runs are marked protected and refused at confirmation.
- A run revision change invalidates the old digest and requires a regenerated preview.
- Confirmed jobs are durable before mutation. A fixture left in `confirmed` state is resumed after reopening and completes only its previously approved output-only item.
- Output-only cleanup removes encrypted chunks/key manifests, marks capture unavailable, and retains run metadata. Full-record cleanup removes run evidence while preserving the referenced immutable runbook version.
- Plans report frozen snapshot counts/bytes, secure-reference counts and preservation policy, active status, mode, version preservation, and conservative reclaimable bytes.
- Tiny configured quotas produce cleanup pressure without automatic deletion. Existing capture fault tests continue to prove that storage failure pauses further dispatch and does not claim the active command stopped.

## Native operator coverage

The unsigned app exposes `Disclose…`, `Export…`, and `Retention…`. Disclosure requires a destination client and attempt/bundle scope, then shows the exact sanitized payload and hash before release. Existing snapshots can be revoked. Export shows the complete sanitized Markdown before opening a destination panel. Retention exposes age/quota/per-run/free-space limits, output-only/full-record selection, frozen-copy selection, a dependency/space preview, and a final digest-bound confirmation with backup/Keychain limitations. The destructive confirmation is disabled when the selected run is active.

The native walkthrough used an isolated database, capture root, socket, credential directory, and in-memory fake secure store. It exercised release destination/scope preview, snapshot management, complete export preview, visible pressure without deletion, dependency/digest cleanup preview, and active-run protection. As designed, encrypted fixture capture cannot be reopened after terminating the process that owns the in-memory fake wrapping key; restart recovery of durable deletion jobs is therefore covered by the engine integration fixture, while the rebuilt native UI is covered by strict lint/build/smoke and eight Swift tests.

## Limitations

- Released output can contain secrets the masker does not recognize. The operator preview is the final authority.
- Snapshot payloads are sanitized fixed copies in the local SQLite database; they share its same-user and backup exposure. Raw transcript chunks remain separately encrypted.
- Deletion is logical cleanup, not guaranteed physical erasure from SQLite/WAL pages, SSDs, caches, or backups.
- Free-space estimates use the local capture volume at planning/status time and can change immediately.
- Signed distribution, clean-machine backup/restore validation, and release packaging remain Stage 08.
