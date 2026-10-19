# Stage 01 — Persistent terminal and shell prototype

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Resolve terminal embedding and persistent execution with real evidence; establish the contract the production engine can rely on.

## Prerequisites and specification references

00 complete. A macOS environment is required for Ghostty rendering evidence.

Technical sections 4, 7–8 and prototype gates P1–P4; product criteria 6, 8–9, 18–19, 25–26.

## Implementation instructions

1. Build a disposable, local harness rather than production UI. Use harmless scripts in private temporary directories; never run submitted or downloaded unreviewed commands as test fixtures.

2. Evaluate Ghostty embedding against official current sources; pin the tested commit/API. Confirm one component owns the PTY, exposes capture and input hooks, and supports rendering, resize, Unicode, alternate screen, and terminal replies. Keep the terminal adapter replaceable.

3. Implement a persistent /bin/bash shell adapter with startup files disabled and a controlled environment. Test top-level sourcing as the initial option. Solve step start/readiness/completion through an explicit channel; use engineering discretion to change the mechanism if needed.

4. Run at least 20 representative blocks covering exports, cwd, functions, heredocs, quoting, pipelines, final status, return, shell options, and multiline commands. Do not wrap execution in a conditional/function/subshell that changes the tested semantics.

5. Exercise exit, exec, traps, global redirects, closed integration descriptors, fake prompts, background output, stopped jobs, signals, and lost completion. Preserve unknown outcomes and prevent automatic advancement when correlation is lost.

6. Implement manual-input gating at the serialized writer, including queued paste races. Keep protocol replies distinct from human input. Never prequeue controller text behind an interactive command.

7. Verify read/no-echo input, pager or editor, cancellation and escalation, explicit resume, and separate run shells. Do not capture raw keystrokes. Record observations of echoing applications honestly.

8. Publish docs/validation/terminal-shell-prototype.md with reproducible commands, measured results, exact dependency versions, known limits, and an ADR selecting the production approach. Promote only proven code behind stable interfaces.

## Required verification

- P1–P4 outcomes are individually recorded as passed, failed, or not run with evidence; mocked terminal behavior does not count as real PTY evidence.

- An export and cwd survive into a later step; a new run starts independently. A nonzero final status pauses advancement.

- No human bytes are written while disabled, terminal device replies still work, and closing manual mode does not erase off-script history.

- Lost completion, shell exit, and unconfirmed termination never become success or an automatic retry.

## Deliverables

Runnable terminal/shell harness, adversarial fixture set, prototype report, terminal/shell ADR, stable integration contract.

## Exit and handoff

The real shell path is dependable under tested conditions. Continue engineering iteration autonomously for implementation details; if a capability remains blocked, record exactly which dependent behavior cannot yet be shipped.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
