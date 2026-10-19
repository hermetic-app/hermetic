# Stage 05 — Native macOS operator application

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Deliver the complete human review and execution workflow using the established service and controller.

## Prerequisites and specification references

02–04 complete; prototype terminal adapter selected in 01.

Product sections 5, 8, 10, 12; technical sections 4, 7–8, 11.

## Implementation instructions

1. Build project/session/runbook navigation, submission review queue, immutable version reader, and command-focused/full diff views. Use the common parser extraction model rather than a separate UI interpretation.

2. Show exact execution text, environment names and operator-visible settings, initial/current cwd where known, host, shell, selected version, and approval scope.

3. Implement revisioned environment management with Keychain references, concealed sensitive values, and accessible validation findings. Protect destructive environment changes with confirmation and dependency checks.

4. Connect single-step/selection/full-run approval, skip/continue, retry/restart, live output, cancellation/escalation, and explicit Finish to operator intents.

5. Embed the terminal with the unchecked off-script checkbox, persistent indicator, paused advancement, interval history, and explicit resume. Preserve gate checks in the controller even if the UI is buggy.

6. Display honest partial/unknown/interrupted/capture-failed states. Retain history and annotations without rewriting immutable evidence.

7. Handle app close with live runs explicitly, access-denied secrets, huge output, long scripts, and unavailable service states. Disable raw HTML/remote Markdown assets and terminal-driven privileged actions.

8. Update README with actual build/run instructions and screenshots only if deliberately captured without personal or credential data.

## Required verification

- A local end-to-end fixture can be reviewed, diffed, approved, run, manually interacted with, and inspected later.

- UI tests cover material boundaries: exact approval scope, changed version, off-script enable/disable/resume, distinct retry/restart, and app-close handling.

- Keyboard navigation, focus changes, paste races, terminal resize, large output, and accessible state labels are checked.

- No UI click or rendered content can bypass service approval, expose unapproved output, or mutate immutable versions.

## Deliverables

Runnable native application with review-to-history workflow and documented platform/toolchain requirements.

## Exit and handoff

The local operator workflow works on a real macOS target, with underlying integrity checks enforced outside the view layer.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
