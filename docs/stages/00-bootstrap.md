# Stage 00 — Repository foundation

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Establish a reproducible development workspace and documentation conventions without pretending the application already exists.

## Prerequisites and specification references

None.

Technical specification sections 3–5, 17.

## Implementation instructions

1. Inspect the target repository, its existing AGENTS.md files, source tree, and worklog before making changes. Preserve unrelated work. This handoff is a documentation bundle, not authorization to overwrite an existing application.

2. Adopt the proposed Rust workspace plus SwiftUI/AppKit host unless local evidence justifies another arrangement. Record the initial decision in an ADR, including the cost of the Swift/Rust boundary. Choose a minimal structure for engine, shell controller, application service, MCP bridge, native host, fixtures, and build scripts; avoid empty abstractions for unimplemented features.

3. Pin the actually available Rust, Swift/Xcode, and dependency versions after checking their official documentation and local toolchains. Document prerequisite installation without silently changing global tools.

4. Create a minimal compilable portable crate and macOS host or harness target. Define the narrow event/command interface and buffer ownership conventions, but implement no command execution from Markdown.

5. Add formatting, compile, and meaningful smoke-check entry points appropriate to the files present. Configure portable checks independently of macOS-specific checks. Replace README placeholder build instructions with commands verified on this machine.

6. Create docs/validation/ and ADR conventions. Initialize WORKLOG stage status and record tools, unavailable capabilities, exact commands, and code paths created.

## Required verification

- A clean portable build succeeds using the documented command; a meaningful smoke check runs rather than a test of a constant.

- On macOS with Xcode, the minimal host/harness builds. Otherwise record not run with the concrete missing prerequisite; do not declare macOS readiness.

- README links resolve and no stage claims unimplemented functionality. Dependency lockfiles and ignores are appropriate to the chosen layout.

## Deliverables

Working scaffold, pinned toolchain/dependency declarations, initial architecture ADR, verified developer commands, worklog entry.

## Exit and handoff

Foundation compiles on available targets; missing macOS validation is recorded and carried forward as a blocker for platform claims.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
