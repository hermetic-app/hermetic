# Stage 03 — Run lifecycle, approvals, and controller integration

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Connect the proven shell adapter to an explicit operator-authorized execution state machine.

## Prerequisites and specification references

01 and 02 complete for the actual execution path.

Technical sections 4, 7–8; product criteria 5–9, 12, 16–19, 22, 25.

## Implementation instructions

1. Implement run, approval, step attempt, event, and manual interval records. Separate lifecycle, readiness, advancement, and capture states rather than flattening every condition into one status.

2. Snapshot a version and initial settings; bind approvals to exact ordered step IDs, execution hashes, initial environment revision, shell/flags, cwd, and timeout policy. Persist prepared attempts before dispatch.

3. Support approval of one step, selected steps in document order, or the whole runbook. Keep the shell alive at the end of a unit until Finish or a new approval. Retrying appends an attempt in current shell state; restarting creates a new run.

4. Use a local operator-only intent API or development harness. Do not expose execution through MCP. Before secure capture is integrated, keep synthetic harness runs explicitly disposable and prevent production use.

5. Integrate completion correlation, nonzero pause, skip/continue, manual-mode intervals, explicit resumption, cancellation, timeout, finish, and independent concurrent runs.

6. Record terminal observation boundaries without promising causal ownership of background output. Distinguish reported status from independently observed shell exit.

7. Recover uncertain prepared/dispatched/running attempts conservatively after restart. Never reconstruct live shell state, claim exactly-once side effects, or automatically retry.

## Required verification

- State-transition tests cover every public operator intent and prohibit dispatch without current valid approval.

- Actual PTY integration covers multi-unit approvals, retry versus restart, failure pause, cancellation, shell exit, and manual resume.

- Fault injection around persist-before-send and send-before-completion yields unknown/interrupted outcomes without replay.

- Submitting another version cannot mutate an active run. Concurrent runs cannot cross-route input, completions, or events.

## Deliverables

Run controller, approval API, durable attempt/events model, real-adapter integration checks, documented recovery behavior.

## Exit and handoff

Execution is authorized and accurately tracked; synthetic-only limitations remain explicit until secure capture lands.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
