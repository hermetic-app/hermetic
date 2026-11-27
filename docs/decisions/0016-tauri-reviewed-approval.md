# ADR 0016 — Typed Tauri review and approval

Status: accepted for the macOS prototype, 27 November 2026.

## Context

The Tauri frontend could inspect immutable versions and run observations but could not authorize execution. Protocol 2 now has one serialized effect owner, durable request receipts, and run-revision preconditions. The webview must not receive the operator credential or a general command tunnel, and a lost effect reply must not silently become a new action.

## Decision

- Expose a Tauri Rust effect enum limited to mark-reviewed, prepare-run, and approve. Rust adds the local operator label and socket credential. Keep environment creation, terminal input, lifecycle, disclosure, and retention outside this authority group.
- For review and preparation, send the inspected immutable version ID, source SHA-256, and ordered step IDs/execution hashes. The service compares the binding immediately before applying the effect. Existing AppKit stdio requests may omit it. Preparation also carries the environment revision and visible cwd, timeout, private-home, tool-path, and host-passthrough settings.
- For approval, show the prepared run's complete settings and selected ordered step scope. Send its version ID, settings snapshot, and current run revision. The service verifies them on the effect owner before recording approval. A stale revision requires a fresh run snapshot and a new deliberate action.
- The Tauri panel omits steps with any prior attempt from fresh approval choices and disables whole-runbook approval after an attempt exists. A retry or rerun needs its own later authority flow.
- Store each pending Tauri effect request and idempotency key under its own local webview-storage entry before dispatch. A retry sends the identical command with the same key and a new transport request ID. An uncertain response stays visible; clearing it requires an explicit inspection acknowledgment. No socket credential or resolved secret is stored there.
- List existing environment names and current revision IDs through a read-only service command. If none exists, the prototype directs the operator to create one in the native app rather than creating it as a side effect of a read.

## Consequences

The first Tauri operator path is review → prepare → approve, with execution still owned by Rust. The binding prevents a stale or changed UI payload from authorizing different source, steps, or run settings. Durable receipts cover lost replies, while a pending receipt after a crash remains uncertain. A prepared run survived a Tauri-window handoff in the packaged fixture. AppKit still launches its own stdio helper, so cross-process AppKit/Tauri effect races are not yet a supported shared-owner workflow. Simultaneous multi-window approval and uncertain-outcome UI stress need additional validation before beta.
