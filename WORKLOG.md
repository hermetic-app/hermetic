# Hermetic worklog

This is the durable implementation record. Keep objectives and plans separate from observed decisions, actual code changes, and validation. Append progress entries; retain prior outcomes and corrections.

## Baseline

- Product specification: docs/hermetic-specification.md v0.2, 18 October 2026.
- Technical specification: docs/hermetic-technical-specification.md v0.1, 18 October 2026.
- Build handoff prepared: 19 October 2026.
- Current implementation state: documentation only. No application source, scaffold, terminal integration, build, or release has been created in this handoff.
- Prior evidence: the technical specification records a narrow sourced-Bash export/cwd feasibility check. It does not establish P1–P7 completion and was not rerun while preparing this handoff.

## Stage objectives and status

| Stage | Objective | Status | Evidence / next action |
| --- | --- | --- | --- |
| 00 | Repository foundation: Establish a reproducible development workspace and documentation conventions without pretending the application already exists. | Complete | STAGE-00-001; portable checks and the macOS Swift/Rust smoke path passed. Stage 01 is next. |
| 01 | Persistent terminal and shell prototype: Resolve terminal embedding and persistent execution with real evidence; establish the contract the production engine can rely on. | Not started | Read [stage prompt](docs/stages/01-terminal-shell-prototype.md); verify prerequisites first. |
| 02 | Runbook parser, versioning, and differences: Build the portable domain foundation and immutable runbook history without connecting agent submission to execution. | Not started | Read [stage prompt](docs/stages/02-runbook-core.md); verify prerequisites first. |
| 03 | Run lifecycle, approvals, and controller integration: Connect the proven shell adapter to an explicit operator-authorized execution state machine. | Not started | Read [stage prompt](docs/stages/03-execution-engine.md); verify prerequisites first. |
| 04 | Environments, secure storage, capture, and recovery: Make real run configuration and transcript storage durable, bounded, and suitable for sensitive local use. | Not started | Read [stage prompt](docs/stages/04-secrets-capture-recovery.md); verify prerequisites first. |
| 05 | Native macOS operator application: Deliver the complete human review and execution workflow using the established service and controller. | Not started | Read [stage prompt](docs/stages/05-native-operator-ui.md); verify prerequisites first. |
| 06 | MCP bridge, pairing, and agent workflow: Allow agents to submit and inspect runbooks without acquiring execution authority or environment values. | Not started | Read [stage prompt](docs/stages/06-mcp-integration.md); verify prerequisites first. |
| 07 | Result bundles, exports, and confirmed retention: Let operators deliberately release selected results and manage history without silent deletion or overbroad access. | Not started | Read [stage prompt](docs/stages/07-disclosure-retention.md); verify prerequisites first. |
| 08 | Release validation and distribution: Produce a reproducible macOS release candidate with honest acceptance evidence and a clear handoff. | Not started | Read [stage prompt](docs/stages/08-release-validation.md); verify prerequisites first. |

## Decision register

| ID | Decision | Status | Evidence |
| --- | --- | --- | --- |
| BASE-01 | Persistent shell per run; multiple runbooks per session; no automatic cross-runbook shell reuse. | Accepted product behavior | Product specification v0.2. |
| BASE-02 | Human execution authority; manual-input gate; result disclosure per step or bundle. | Accepted product behavior | Product specification v0.2. |
| BASE-03 | macOS first; name-only agent environment discovery; OS secure-store references; confirmed retention deletion. | Accepted product behavior | Product specification v0.2. |
| PLAN-01 | SwiftUI/AppKit, portable Rust engine, replaceable Ghostty adapter, Bash, SQLite, Keychain, stdio bridge. | Proposed; validate during implementation | Technical specification section 3; not an implemented stack. |
| PLAN-02 | Shell integration/embedding mechanisms are engineering choices to resolve through working options. | Agreed engineering discretion | Technical specification section 2.1. |
| FOUND-01 | Use a portable Rust core, a separate panic-contained C ABI adapter, and a Swift native host; pass only versioned messages and opaque owned responses across FFI. | Accepted for the foundation | [ADR 0001](docs/decisions/0001-rust-swift-foundation.md) and [Stage 00 validation](docs/validation/stage-00-foundation.md). |

## Change entries

### STAGE-00-001 — 2026-10-19T04:58:36Z — Repository foundation

Objective: establish a reproducible Rust workspace and a minimal macOS Swift harness that exercise a narrow, versioned command/event boundary without parsing Markdown or executing commands.

Status: complete.

Planned scope:

- Pin and verify the locally available Rust, Swift, Xcode, and formatting toolchains.
- Add a portable Rust core, a panic-contained C ABI adapter with explicit response ownership, and a Swift harness that performs a correlated foundation probe.
- Add fixtures, formatting/build/smoke entry points, an architecture ADR, verified README commands, and Stage 00 validation evidence.
- Do not add shell execution, terminal embedding, Markdown parsing, persistence, MCP behavior, or native product UI in this stage.

Initial evidence:

- Clean worktree at stage start on commit `37c1b97`.
- Available locally: rustc/cargo 1.90.0, Swift 6.3.3, Xcode 26.6, macOS SDK 26.5, bundled `swift format` 6.3.0, and arm64 macOS 26.3.1.
- Stage 00 has no prerequisite stage; the repository contained documentation only.

Initial next action (completed): implement and validate the foundation scaffold, then record concrete changes and exact results.

Decisions and rationale:

- Accepted [ADR 0001](docs/decisions/0001-rust-swift-foundation.md): keep portable protocol behavior in Rust and isolate Swift behind a small C ABI. Opaque responses and explicit release avoid cross-language object ownership.
- Use versioned JSON command/event envelopes with request correlation. Stage 00 implements only `probe`; no Markdown or process behavior can enter through this boundary.
- Create crates only for working Stage 00 behavior. The shell controller, application service, MCP bridge, Ghostty adapter, persistence, and product UI remain assigned to later stages rather than empty scaffolds.
- Keep exact Cargo requirements and `Cargo.lock`; use the installed Xcode Swift toolchain and repository-local SwiftPM caches. SwiftPM's nested sandbox is disabled because it fails inside the managed workspace sandbox and the package has no remote dependencies or build plugins.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| Workspace/toolchain files and `Makefile` | Added pinned Rust/Swift workspace inputs and portable/macOS formatting, build, test, and smoke entry points. | Make the development environment and checks reproducible. |
| `crates/hermetic-core` | Added versioned command/event envelopes, protocol validation, request correlation, and the non-executing foundation probe. | Establish the portable interface without implementing later product behavior. |
| `crates/hermetic-ffi` and `apps/macos` | Added stable status mapping, panic containment, opaque response ownership, public C declarations, and a SwiftPM harness that calls the Rust archive. | Exercise the real Swift/Rust boundary and make ownership explicit. |
| `fixtures/protocol` | Added canonical probe command/event fixtures shared by tests and the macOS smoke run. | Test serialization and correlation with stable inputs. |
| README, ADR 0001, validation report, `.gitignore` | Replaced placeholder commands, recorded architecture/toolchain decisions and evidence, and ignored generated Rust/Swift output. | Provide an honest Stage 00 handoff without application-readiness claims. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin make check` | arm64 macOS 26.3.1; Rust 1.90.0; Swift 6.3.3; Xcode 26.6 | Passed | Strict Rust/Swift formatting, Clippy with warnings denied, 8 Rust tests, SwiftPM link, and correlated Swift/Rust smoke passed. |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |
| Explicit existence checks for README and ADR relative-link targets | Repository documentation | Passed | All documented local targets existed. |

Limitations/blockers:

- The managed sandbox prevented Rustup from refreshing user-home metadata. Checks selected the already-installed stable toolchain explicitly; it exactly matched the 1.90.0 repository pin. This is a sandbox limitation, not a compiler failure.
- Only arm64 macOS 26.3.1 was exercised. No minimum deployment target, other architecture, signed app, or release claim is established.
- Markdown parsing, shell/PTY execution, Ghostty, persistence, secrets, MCP, and operator UI remain unimplemented. P1–P7 and product acceptance criteria 1–26 remain outstanding.

Next action: Stage 01 — build the persistent terminal and shell prototype, validate P1–P4 with real PTY/Ghostty evidence, and preserve the Stage 00 C ABI boundary where it remains useful.

### HANDOFF-001 — 2026-10-19 — Build handoff preparation

Objective: prepare repository guidance and ordered implementation prompts with a durable worklog contract.

Status: documentation handoff complete; stages 00–08 not started.

Decisions:

- Use one stage file per implementation increment, with objectives, prerequisites, tasks, verification, deliverables, and exit criteria.
- Include an AGENTS.md routing file because the requested CODEX.md must be explicitly loaded by the implementation workflow. Do not overwrite another checkout's existing instructions when installing.
- Bundle specifications and all instructions together so relative paths remain usable after extraction.
- Record stage objectives now; reserve code changes and validation results for work actually performed.

Actual documentation changes:

- README.md: product overview, document map, start prompts, status, and build-command placeholder.
- CODEX.md and AGENTS.md: engineering workflow, product invariants, validation, and worklog obligations.
- docs/stages/: stage index and nine ordered task files, 00–08.
- docs/decisions/0000-template.md: evidence-backed decision template.
- docs/hermetic-specification.md and docs/hermetic-technical-specification.md: unchanged baseline copies.
- WORKLOG.md: initial objectives, status table, decisions, and entry template.

Code changes: none. No application implementation was started.

Verification: relative Markdown links, unchanged specification copies, and all nine stage prompt structures passed the local handoff check; see docs/validation/handoff-validation.md. The ZIP integrity check also passed. Application builds, tests, P1–P7, and product acceptance criteria were not run for this documentation-only task.

Next action: implement stage 00 in a dedicated checkout; retain stage 01 as the first terminal/shell engineering experiment.

## Progress entry template

Copy this shape when beginning or continuing a stage. Fill it with actual evidence; do not check off future work.

### STAGE-NN-XXX — YYYY-MM-DDTHH:MM:SSZ — Concise change title

Objective: concrete stage objective and scope of this increment.

Status: in progress / blocked / partial / complete.

Decisions and rationale:

- Choice, evidence, alternatives, ADR link if material.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| Actual path | Concrete change | Connection to objective |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| Exact command | Actual environment | passed / failed / not run | Output summary or report path |

Limitations/blockers: specific unresolved concerns; distinguish missing tooling from failed behavior.

Next action: exact next task or ready stage.

Commit: optional real SHA if one exists; otherwise omit.
