# ADR 0024 — Tauri fault reconciliation

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

Tauri now exposes every operator authority group through one supervised Rust service. Separate windows can show the same revision or cleanup plan, and an effect can commit without its reply reaching the initiating window. Existing run-revision checks, cleanup plan digests, and idempotency receipts protect the service, but a lost cleanup-confirmation reply can leave the frontend without a deletion-job ID.

## Decision

- Keep the Rust service as the sole effect owner. Competing approvals use the current run revision; competing cleanup confirmations use a regenerated dependency-plan digest. A losing window must inspect and refresh rather than silently retry with a new key.
- Add a bounded owner-only read for deletion jobs matching an exact 64-character plan digest. It returns at most 20 job summaries and cannot create, resume, or confirm a job.
- On an unresolved Tauri cleanup confirmation, inspect current runs and policy plus matching durable jobs. Show the matching job state before the operator clears the pending identity. Keep same-key retry available; never automatically issue a new confirmation.
- Bind pending retention requests to the project in which they began, so inspecting another project cannot record the recovered job as its own.
- Validate the boundary with two packaged windows and two authenticated socket clients against a disposable fake-secret service. Simulate the committed-before-execution crash window by persisting a confirmed job while the service is stopped, then restart the service and inspect the completed job.

## Consequences

An operator can find a durable deletion job by the plan already retained in an unresolved request, even when no job ID arrived. A matching digest alone does not prove which UI attempt created a job, so the UI presents candidates and still requires explicit reconciliation. The fixture validates service competition and window refresh; it does not automate simultaneous UI button presses or a lost Tauri IPC reply. Those remain targeted release checks.
