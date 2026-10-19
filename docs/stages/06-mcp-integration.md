# Stage 06 — MCP bridge, pairing, and agent workflow

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Allow agents to submit and inspect runbooks without acquiring execution authority or environment values.

## Prerequisites and specification references

02–05 complete; authorization domain can be built earlier without connecting execution.

Technical section 10; product criteria 1–3, 13–15, 17, 20.

## Implementation instructions

1. Implement the bundled stdio bridge and owner-restricted application IPC using a maintained MCP SDK verified against official current specifications. Pin tested SDK/protocol versions and document compatibility.

2. Pair installations through the native UI. Bind identity to per-client credentials and grants, not client-supplied names/IDs. Keep credential material out of stdout and logs.

3. Implement capabilities, project/session/runbook lists and creation, idempotent submission, retrieval/diff, review status, environment-schema discovery, and authorized status queries from the technical tool contracts.

4. Use bounded requests, opaque pagination, structured errors, project/session membership checks, atomic receipts, and stale-parent conflicts. Return promptly after accepted submission; never wait for a run to finish.

5. Ensure no tool exposes operator intents, execution, terminal input, generic filesystem/SQL access, environment values, disclosure grants, or deletion.

6. Keep output retrieval withheld until stage 07 disclosure snapshots are connected. The interim get_run_results may return results_withheld but must never return live raw output.

7. Decouple bridge lifetime and request cancellation from run lifetime. Document application-unavailable behavior and provide a real example client configuration with placeholders, not credentials.

8. Exercise a real MCP client round trip: submission, human review/execution, polling of authorized metadata, disconnect, reconnect, and duplicate retry.

## Required verification

- MCP stdout parses as protocol messages only. Disconnecting or cancelling a request does not cancel an operator-approved run.

- Cross-client/project guessed IDs do not disclose objects or distinguish unauthorized existence.

- Environment API fixtures contain no values, secret references, local secure-store identifiers, or application-process credentials.

- Submitting or reviewing through MCP cannot start a shell. Idempotent retry after bridge interruption cannot duplicate versions.

## Deliverables

Paired stdio bridge, permission UI, protocol integration tests, tool schemas, working agent configuration documentation.

## Exit and handoff

Agent submission and inspection work end to end while result content remains withheld by default.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
