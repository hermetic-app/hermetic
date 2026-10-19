# Stage 07 — Result bundles, exports, and confirmed retention

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Let operators deliberately release selected results and manage history without silent deletion or overbroad access.

## Prerequisites and specification references

04–06 complete.

Technical sections 12–13 and remaining P6 checks; product criteria 13–14, 23–24.

## Implementation instructions

1. Implement disclosure selection for individual attempts, finite output excerpts, status summaries, and multi-step/whole-run bundles. Include provenance, completeness, manual intervals, and observation-window caveats.

2. Preview exact sanitized content and destination client before operator release. Create immutable disclosure snapshots; later output, retries, and notes never expand them.

3. Connect paginated get_run_results to snapshot authorization, revocation, and deleted-content states. Individual step authorization must not expose adjacent transcript ranges or unrestricted status metadata.

4. Implement Markdown export with safe fences, neutralized terminal controls, no configured environment values/secure references, and best-effort transcript masking. Preview content; never guarantee that transformed secrets are absent.

5. Add configurable age/size retention limits and cleanup planning, including output-only/full-record modes, referenced versions, active runs, frozen bundle copies, shared Keychain references, and space estimates.

6. Implement final confirmation bound to a dependency/plan digest. A stale plan regenerates the preview. Resume already confirmed deletion jobs safely after restart and surface partial failures.

7. Ensure quota pressure prompts cleanup and never silently deletes or drops output. Do not delete external Keychain entries as a consequence of run deletion.

8. Update the UI and README with disclosure, revocation limits, retention behavior, backup/deletion limitations, and remaining P6 evidence.

## Required verification

- A step release and a multi-step bundle return exactly previewed content to the paired authorized client; another client or range cannot fetch it.

- Snapshots remain identical after new attempts/output; revocation denies later fetches and deletion reports content_deleted appropriately.

- Masking handles chunk-boundary sentinels; raw secret fields/references never appear in exports; embedded fences/control sequences remain inert.

- Cleanup cancel changes nothing; stale dependencies invalidate confirmation; active runs are protected; restart completes only previously confirmed deletions.

- Disk-pressure behavior records limitations and pauses dispatch without pretending to stop an active command or securely erase backups.

## Deliverables

Disclosure UI/service, immutable result snapshots, exports, retention planner/deletion jobs, full P6 validation record.

## Exit and handoff

No result or deletion exceeds operator-approved scope; withheld results and cancelled cleanup remain intact.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
