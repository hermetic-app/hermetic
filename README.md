# Hermetic

Hermetic is a human-operated runbook application for shell commands supplied in Markdown. Agents submit documents through MCP; an operator reviews changes, chooses an environment, approves execution, and decides which results to return.

**Current status:** specifications and staged build instructions only. No application implementation or release is included in this handoff.

## Intended behavior

- Projects contain sessions; sessions contain multiple versioned runbooks.
- Explicit executable code blocks become steps. Ordinary Markdown/code examples remain inert.
- Each run owns a persistent shell, allowing exports, directory changes, and functions to carry across steps.
- The operator approves one step, a selected sequence, or a whole runbook.
- Interactive input requires an unchecked-by-default “Allow manual terminal input — off script” checkbox and explicit resume.
- Environments contain literal values or operating-system secure-store references. Agents discover names, never values through environment APIs.
- Version diffs, step attempts, combined terminal output, manual intervals, and uncertain outcomes remain recorded.
- Results are withheld by default and can be disclosed per step or as frozen bundles.
- Retention is configurable; deletion requires a confirmation dialog.

## Read first

| File | Purpose |
| --- | --- |
| [Product specification](docs/hermetic-specification.md) | Accepted product behavior and 26 acceptance criteria. |
| [Technical specification](docs/hermetic-technical-specification.md) | Proposed architecture, data model, contracts, and validation plan. |
| [CODEX.md](CODEX.md) | Engineering instructions and boundaries for implementation. |
| [Stage index](docs/stages/README.md) | Ordered build prompts and completion criteria. |
| [WORKLOG.md](WORKLOG.md) | Objectives, decisions, actual code changes, validation, and handoff state. |
| [Decision template](docs/decisions/0000-template.md) | Record material implementation choices with evidence. |

## Start implementation with Codex

Use this directory as the root of a dedicated implementation checkout, or merge its documents into an existing checkout after reviewing conflicts. Do not overwrite an existing AGENTS.md or unrelated code. The supplied AGENTS.md routes Codex to CODEX.md; CODEX.md should also be named explicitly in the initial task.

First task:

> Read AGENTS.md, CODEX.md, WORKLOG.md, both specifications, and docs/stages/00-bootstrap.md. Implement stage 00 only. Update WORKLOG.md with objectives, decisions, actual changes, exact verification results, and the next stage. Do not mark later stages implemented.

For later tasks:

> Read CODEX.md and WORKLOG.md, inspect the current code, then implement the next ready stage from docs/stages/README.md. Preserve prior work, verify the stage exit criteria, and update WORKLOG.md before handing back.

The stage prompts are ready for sequential execution. A future task may explicitly authorize several stages; keep separate evidence and worklog entries for each.

## Proposed implementation direction

macOS first: SwiftUI/AppKit host, portable Rust engine, replaceable Ghostty terminal adapter, Bash shell adapter, SQLite, encrypted transcript chunks, Keychain, and a local stdio MCP bridge. These are proposed engineering choices; verify APIs and toolchains during implementation and record evidence-backed changes in an ADR.

## Build and run

There are no application build commands yet. Stage 00 establishes actual targets and replaces this paragraph with verified prerequisites and commands. Do not treat illustrative directory layouts or planned checks as existing tools.

## Execution and data boundaries

Commands execute with the operator’s privileges. Hermetic does not promise a sandbox, rollback, exactly-once side effects, reconstruction of live shells after restart, causal ownership of background output, or guaranteed removal of secrets from transcripts. A missing completion is an unknown outcome, not success. A bridge disconnect must not cancel an approved run.

## Development record

Before working on a stage, record its objective and status in WORKLOG.md. After each coherent change or handoff, record concrete code paths, decisions and rationale, exact checks with outcomes, limitations, and the next action. Planned tasks and actual implementation must remain distinguishable.
