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
| 01 | Persistent terminal and shell prototype: Resolve terminal embedding and persistent execution with real evidence; establish the contract the production engine can rely on. | Complete | STAGE-01-001; P1–P4 passed with a controller-owned PTY and replaceable SwiftTerm fallback. Stage 02 is next. |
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
| TERM-01 | Let one serialized Rust controller own the Bash PTY, explicit completion socket, gated writes, resize, and process-group signals. Never infer completion from terminal text. | Accepted for the shell contract | [ADR 0002](docs/decisions/0002-terminal-shell-prototype.md) and [Stage 01 validation](docs/validation/terminal-shell-prototype.md). |
| TERM-02 | Reject Ghostty v1.3.1 for this external-PTY embedding path; use patched SwiftTerm v1.99.0 behind a replaceable prototype adapter. | Accepted for Stage 01; renderer remains replaceable | Ghostty has no supported external-PTY byte feed; SwiftTerm rendered the controller-owned PTY and kept human input separate from protocol replies. |

## Change entries

### STAGE-01-001 — 2026-10-19T05:17:51Z — Persistent shell prototype

Objective: prove a controller-owned Bash PTY, explicit completion channel, write-time manual-input gate, and replaceable native terminal renderer contract with real adverse-case evidence.

Status: complete at 2026-10-19T05:41:39Z.

Planned scope:

- Add a disposable Rust shell-controller prototype whose single worker owns the PTY, control channel, process group signalling, resize operations, and bounded command/event queues.
- Source exact, integrity-checked step files at Bash top level; recognize completion only through a bounded control record rather than prompt text.
- Exercise at least 20 stateful blocks plus shell-loss, tampering, redirection, trap, background-output, stopped-job, signal, cancellation, escalation, and manual-gate cases.
- Add a pinned SwiftTerm renderer experiment because Ghostty v1.3.1 cannot accept an externally owned PTY byte stream; keep the adapter replaceable and record the evidence in an ADR.
- Publish P1–P4 results without treating unperformed manual checks as passes.

Initial evidence:

- Clean worktree at stage start on commit `6124498` (`STAGE 00`).
- `/bin/bash` 3.2.57, Rust 1.90.0, Swift 6.3.3, Xcode 26.6, and the macOS 26.5 SDK are locally available.
- Installed Ghostty v1.3.1 and its matching source commit `332b2aefc6e72d363aa93ab6ecfc86eeeeb5ed28` were inspected. Its surface API creates and owns the PTY and exposes no supported external-PTY/raw-output adapter.
- SwiftTerm v1.99.0 commit `2dad6a1e516f755bed77cf9bbd09455062f54758` accepts external terminal bytes. A one-line access-level patch can separate human keyboard delivery from terminal protocol replies.

Initial next action: implement and test the Rust controller contract, then connect the disposable macOS renderer harness and record validation.

Decisions and rationale:

- Accepted [ADR 0002](docs/decisions/0002-terminal-shell-prototype.md). The supported Ghostty v1.3.1 API cannot consume an externally owned PTY, so the prototype uses SwiftTerm behind a narrow, replaceable byte/input/resize adapter.
- Completion uses bounded records on inherited fd 9 with generation, attempt ID, status, and cwd. PTY bytes, prompts, and fake control text cannot complete an attempt.
- Source bytes are stored mode 0600 under a mode-0700 run directory, SHA-256 checked at dispatch, and sourced at Bash top level. Nonzero completion and manual mode close readiness until explicit resume.
- Human input carries a gate epoch checked by the serialized writer. Protocol replies use a separate command, bypass the human gate only during an active attempt, and are rejected at an idle prompt.
- Interrupt, terminate, and force-kill are explicit distinct operations. No timer automatically escalates and no shell/control loss becomes success or retry.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-shell` | Added the macOS real-PTY controller, Bash/control-channel lifecycle, bounded event contract, source integrity checks, gate/resume behavior, process signalling, JSON-lines prototype bridge, runnable fixture validator, 14 integration tests, and an integrity fault-injection test. | Establish a working shell contract before the production execution engine. |
| `fixtures/shell` | Added 26 representative exact source blocks and isolated fixtures for control loss, `exit`, `exec`, `set -e`, read/no-echo, stopped Bash, and ignored SIGINT. | Exercise state persistence and named adverse/interactive semantics with harmless reviewed text. |
| `prototypes/macos-terminal` and prototype scripts | Added the pinned SwiftTerm checkout/patch workflow, AppKit renderer harness, unsigned local app bundle, build/run scripts, and pinned transitive resolution. | Prove the controller-owned PTY can drive a native terminal without giving the renderer execution authority. |
| `Makefile`, `README.md`, Cargo workspace/lockfile, `.gitignore` | Added Stage 01 check/build/run entry points, exact Rust dependencies, instructions, and ignored generated prototype output. | Make evidence reproducible while keeping vendored/build output out of source control. |
| ADR 0002 and Stage 01 validation report | Recorded the Ghostty rejection, SwiftTerm fallback, stable controller contract, P1–P4 outcomes, exact versions, procedures, and limits. | Preserve the evidence and prevent the prototype from being mistaken for production UI. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-shell -- --test-threads=1` | arm64 macOS 26.3.1; real `/bin/bash` 3.2.57 PTYs | Passed: 14 integration tests plus 1 integrity fault-injection test | 26 exact blocks, tampering, real resize, state/isolation, gate/reply paths, shell/control loss, signals, no-echo, stopped shell, and explicit escalation. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo clippy --offline --locked --package hermetic-shell --all-targets -- -D warnings` | Rust 1.90.0 | Passed | Library, bridge, example, and tests compiled without warnings. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo run --offline --locked --package hermetic-shell --example validate` | Real Bash PTY | Passed | All 26 fixture names reported expected statuses: 23 zero; pipefail/final failure 1; top-level return 7. |
| `make setup-terminal-prototype` then `./scripts/build-terminal-prototype.sh` | SwiftTerm `2dad6a1e…`; Swift 6.3.3/Xcode 26.6 | Passed | Exact source/patch verified; unsigned AppKit app and Rust bridge built. |
| Manual AppKit Demo/Restore/Pager/Manual/Resume/Interrupt/full-screen sequence | Real Bash PTY rendered by SwiftTerm | Passed | Unicode, alternate screen, DSR reply, selection/copy action, resize, pager, disabled/enabled typing, off-script history, and explicit resume observed; details in validation report. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin make check` | Full Stage 00–01 repository | Passed | Formatting, both Stage 00 crates (8 tests), shell crate (14 integration plus 1 fault-injection test), Swift/Rust foundation build and smoke all passed. |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations/blockers:

- The renderer is SwiftTerm with a one-line access-level patch because Ghostty v1.3.1 has no supported external-PTY feed. Re-evaluate Ghostty if that public API changes; do not couple production engine code to SwiftTerm.
- The JSON-lines bridge and unsigned AppKit window are disposable. They provide no Markdown parser, approval workflow, transcript persistence/encryption, recovery, secure environment resolution, MCP behavior, or release packaging.
- Controller injection and terminal device replies can be visibly echoed by the TTY/application. Human byte contents are absent from controller events, but arbitrary terminal output is not secret.
- Only arm64 macOS 26.3.1 and Bash 3.2.57 were tested. Clipboard copy was invoked on visibly selected synthetic text without reading the user-global clipboard back. Editor behavior was not separately run because the required real pager path passed.

Next action: Stage 02 — implement the portable runbook parser, immutable version model, and differences without connecting submissions to the Stage 01 execution prototype.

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
