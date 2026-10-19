# Stage 08 — Release validation and distribution

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Produce a reproducible macOS release candidate with honest acceptance evidence and a clear handoff.

## Prerequisites and specification references

00–07 complete, or explicitly documented unresolved blockers prevent a release candidate.

Technical sections 15–17, P7; all 26 product acceptance criteria.

## Implementation instructions

1. Review every product criterion against actual code and test evidence. Create docs/validation/acceptance-matrix.md with pass/fail/not-run, commands, target versions, code references, and known gaps.

2. Run the representative end-to-end flow: agent submits and revises runbook, human diffs and chooses environment, approves units, exports a variable, interacts off script, resumes, retries, releases a bundle, and confirms cleanup.

3. Run crash/capture/storage/authorization regressions plus proposed performance workloads as measurements rather than promised throughput. Check four independent runs for routing and resource isolation.

4. Verify macOS process behavior in a packaged build, pinned renderer dependencies, architecture/minimum-OS support, native resources, library loading, bridge paths, IPC permissions, and Keychain behavior.

5. Provide local packaging plus signing/notarization scripts and documented credential requirements. Use authorized credentials only. Missing signing access produces an explicitly unsigned candidate and a recorded distribution blocker, never a claim of successful signing.

6. Test the available artifact on a clean target environment; record P7 evidence and which targets were not tested. Do not publish or upload a release unless that action is separately authorized.

7. Update README installation/build/use/troubleshooting/status with verified commands and actual capabilities. Complete WORKLOG entries with decisions, code changes, checks, risks, and final next action.

8. Document future Linux/Windows adapters and outstanding portability risks without claiming those ports exist.

## Required verification

- Every criterion has evidence or a visible blocker; no unrun prototype is marked passed.

- Clean checkout build instructions work on an available target, or exact unmet prerequisites are documented.

- Packaged app/bridge run the end-to-end workflow outside development tools; signing status and tested target matrix are accurate.

- Final worklog matches code changes, ADRs, test reports, and README. No embedded secrets, fake successful runs, or misleading reproducibility claims remain.

## Deliverables

Local release candidate, packaging scripts, acceptance matrix, performance/fault reports, updated operator/developer docs and worklog.

## Exit and handoff

Release readiness is stated only for tested capabilities and targets. Blocked signing or validation remains explicit without preventing other authorized work.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
