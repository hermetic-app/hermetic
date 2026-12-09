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
| 02 | Runbook parser, versioning, and differences: Build the portable domain foundation and immutable runbook history without connecting agent submission to execution. | Complete | STAGE-02-001; parser/history/diff checks and the full repository regression pass. Stage 03 is next. |
| 03 | Run lifecycle, approvals, and controller integration: Connect the proven shell adapter to an explicit operator-authorized execution state machine. | Complete | STAGE-03-001; all operator-intent, recovery, real-PTY, and full repository checks pass. Stage 04 is next. |
| 04 | Environments, secure storage, capture, and recovery: Make real run configuration and transcript storage durable, bounded, and suitable for sensitive local use. | Complete | STAGE-04-001; P5 and the secret/capture portions of P6 pass. Stage 05 is next. |
| 05 | Native macOS operator application: Deliver the complete human review and execution workflow using the established service and controller. | Complete | STAGE-05-001; native fixture and all automated checks pass. Stage 06 is next. |
| 06 | MCP bridge, pairing, and agent workflow: Allow agents to submit and inspect runbooks without acquiring execution authority or environment values. | Complete | STAGE-06-001; authenticated SDK round trips, native pairing, isolation, reconnect, and full regression checks pass. Stage 07 is next. |
| 07 | Result bundles, exports, and confirmed retention: Let operators deliberately release selected results and manage history without silent deletion or overbroad access. | Complete | STAGE-07-001; fixed client-bound snapshots, safe exports, and digest-confirmed resumable cleanup pass the full repository gate. Stage 08 is next. |
| 08 | Release validation and distribution: Produce a reproducible macOS release candidate with honest acceptance evidence and a clear handoff. | Complete for local unsigned RC; P7 partial | STAGE-08-001; 26/26 criteria pass on tested arm64 host. Signing, notarization, clean-target, x86_64/older-runtime, legal review, and publication remain explicit gates. |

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
| TERM-02 | Reject Ghostty v1.3.1's full rendered-surface API for this external-PTY embedding path; use patched SwiftTerm v1.99.0 behind a replaceable prototype adapter. | Accepted for Stage 01; renderer remains replaceable | The evaluated rendered-surface API had no supported external-PTY byte feed; SwiftTerm rendered the controller-owned PTY and kept human input separate from protocol replies. |
| EXEC-01 | Keep the execution engine behind a local operator-only API; bind approvals to immutable versions/settings and persist prepared/dispatched transitions before controller effects. | Accepted for Stage 03 | [ADR 0004](docs/decisions/0004-operator-execution-engine.md) and [Stage 03 validation](docs/validation/stage-03-execution-engine.md). |
| EXEC-02 | Until Stage 04 secure environments/capture exist, permit only explicitly synthetic disposable runs and mark capture limited while retaining observation metadata rather than terminal bytes. | Accepted Stage 03 safety boundary | Production settings are rejected; the agent FFI has no engine dependency or operator intent surface. |
| SEC-01 | Encrypt environment revision payloads and per-run transcript chunks with `ring` AES-256-GCM; protect the versioned wrapping key in macOS Keychain and use a separate wrapped data key per run. | Accepted for Stage 04 | [ADR 0005](docs/decisions/0005-secure-environments-capture.md) and [Stage 04 validation](docs/validation/stage-04-secrets-capture-recovery.md). |
| SEC-02 | Construct the Bash environment from a fixed reviewed baseline plus one resolved immutable revision; reject startup controls/reserved names and never inherit the application environment. | Accepted for Stage 04 | Real-PTY parent-sentinel test and explicit `execve` environment construction. |
| UI-01 | Keep the native view behind a local app-owned operator bridge; authorization, manual-input gates, capture, and immutable evidence remain in Rust services rather than Swift UI state. | Accepted for Stage 05 | [ADR 0006](docs/decisions/0006-native-operator-boundary.md) and [Stage 05 validation](docs/validation/stage-05-native-operator-ui.md). |
| MCP-01 | Use the official `rmcp` SDK over stdio and authenticate every bounded request to the app-owned owner-only socket with a per-installation credential file; the MCP process has no direct storage or engine authority. | Accepted for Stage 06 | [ADR 0007](docs/decisions/0007-paired-mcp-boundary.md) and [Stage 06 validation](docs/validation/stage-06-mcp-integration.md). |
| RET-01 | Freeze every release as a client-bound sanitized payload; keep retention limits non-destructive and execute only digest-confirmed durable deletion jobs. | Accepted for Stage 07 | [ADR 0008](docs/decisions/0008-frozen-disclosure-confirmed-retention.md) and [Stage 07 validation](docs/validation/stage-07-disclosure-retention.md). |
| RELEASE-01 | Produce a self-describing unsigned local candidate and keep signing, notarization, clean-target validation, and publication as separate explicit gates. | Accepted for Stage 08 | [ADR 0009](docs/decisions/0009-local-unsigned-release-candidate.md) and [Stage 08 release report](docs/validation/stage-08-release-candidate.md). |
| FUTURE-01 | After the AppKit-first release, build `hermetic-tui` as a separate terminal-only frontend over the shared operator service; parse child-terminal state instead of forwarding raw PTY bytes by default. | AppKit-first release assumption superseded by RELEASE-02; TUI remains exploratory | [Hermetic TUI future direction](docs/future/hermetic-tui.md). |
| FUTURE-02 | Investigate a desktop-local VS Code operator frontend over a separately supervised Hermetic service; do not place durable execution authority in the extension host. | Feasible with prerequisites; operator socket prototype begun | [Hermetic VS Code extension direction](docs/future/hermetic-vscode-extension.md) and [ADR 0010](docs/decisions/0010-shared-operator-service.md). |
| SERVICE-01 | Share the Rust operator dispatcher across frontend transports; preserve the existing AppKit bridge and add a versioned, authenticated local service prototype. | Accepted for first post-release slice | [ADR 0010](docs/decisions/0010-shared-operator-service.md) and SERVICE-001. |
| TAURI-01 | Prototype a macOS read-only React/Tauri frontend over the shared operator socket; keep credentials and an explicit read-request allowlist in Rust. | Accepted for first Tauri slice | TAURI-001 and [Tauri prototype validation](docs/validation/tauri-macos-prototype.md). |
| SERVICE-02 | Bundle the shared Rust helper with Tauri and supervise it with an on-demand per-user macOS LaunchAgent. | Accepted for macOS prototype | [ADR 0011](docs/decisions/0011-macos-supervised-operator.md), SERVICE-002, and [supervision validation](docs/validation/tauri-macos-supervision.md). |
| SERVICE-03 | Give operator clients independent durable event and bounded live-output cursors. | Accepted for service prototype | [ADR 0012](docs/decisions/0012-operator-observation-cursors.md), SERVICE-003, and [cursor validation](docs/validation/operator-observation-cursors.md). |
| TAURI-02 | Show a reconnecting read-only run view with paged events, current attempts, and an explicit live-output gap state. | Accepted for macOS prototype | TAURI-002 and [run-view validation](docs/validation/tauri-run-observations.md). |
| TAURI-03 | Render bounded masked live frames in a read-only xterm view and reset to a visibly partial state after an output gap. | Accepted for macOS prototype | [ADR 0013](docs/decisions/0013-tauri-read-only-terminal-recovery.md), TAURI-003, and [terminal validation](docs/validation/tauri-read-only-terminal.md). |
| TAURI-04 | Bound retained transcript reads and render them as neutral text; make the live terminal grid match the controller's initial size and exercise adverse output in the real UI. | Accepted for macOS prototype | [ADR 0014](docs/decisions/0014-tauri-bounded-retained-terminal.md), TAURI-004, and [validation](docs/validation/tauri-retained-terminal-hardening.md). |
| SERVICE-04 | Serve bounded operator reads concurrently with one effect/controller owner, and journal effect request identities so ambiguous retries never execute again. | Accepted for macOS service prototype | [ADR 0015](docs/decisions/0015-concurrent-operator-reads-effect-receipts.md), SERVICE-004, and [validation](docs/validation/operator-concurrent-reads-effects.md). |
| TAURI-05 | Add typed review, prepare, and approval controls bound to the inspected immutable version and run revision. | Complete for first Tauri authority group | [ADR 0016](docs/decisions/0016-tauri-reviewed-approval.md), TAURI-005, and [validation](docs/validation/tauri-review-approval.md). |
| SERVICE-05 | Move AppKit onto the supervised protocol 2 operator service so AppKit and Tauri share one effect/controller owner. | Complete for the disposable macOS prototype | [ADR 0017](docs/decisions/0017-shared-appkit-operator-service.md), SERVICE-005, and [validation](docs/validation/shared-appkit-tauri-service.md). |
| RELEASE-02 | Plan Tauri as the sole released desktop frontend on supported platforms; retain AppKit as an internal macOS reference client. | Superseded by RELEASE-03 | [ADR 0018](docs/decisions/0018-tauri-release-appkit-reference.md) and APPKIT-001. |
| RELEASE-03 | Use Tauri as the only operator desktop app on every supported platform; deprecate and freeze the Swift/AppKit app. | Accepted product direction | [ADR 0034](docs/decisions/0034-tauri-only-operator-app.md); RELEASE-003. |
| RELEASE-04 | Plan unsigned open-source packages; keep clean-target installation and two-build helper/Keychain continuity as release gates. | Accepted release direction | [ADR 0035](docs/decisions/0035-unsigned-open-source-release.md); RELEASE-UNSIGNED-022. |
| RELEASE-05 | Prepare version 0.9.0 as an unsigned beta built by GitHub Actions, with draft prerelease artifacts for review and open validation disclosed as beta limitations. | Accepted beta plan; not tagged or published | RELEASE-BETA-023 and [release workflow](.github/workflows/release.yml). |
| TAURI-06 | Route direct keyboard/paste through the Rust human-input gate, keep lifecycle effects typed and revision-bound, and leave protocol replies separate. | Complete for macOS prototype | [ADR 0019](docs/decisions/0019-tauri-manual-input-lifecycle.md), TAURI-006, and [validation](docs/validation/tauri-manual-lifecycle.md). |
| TAURI-07 | Manage local environments through narrow shared-service reads and effects, keeping stored values concealed and binding mutations to the inspected revision. | Complete for macOS prototype | [ADR 0020](docs/decisions/0020-tauri-environment-editing.md), TAURI-007, and [validation](docs/validation/tauri-environment-editing.md). |
| TAURI-08 | Preview and release client-bound result snapshots, revoke future retrieval, and write hash-bound Markdown exports through typed Tauri requests. | Complete for macOS prototype | [ADR 0021](docs/decisions/0021-tauri-result-disclosure-export.md), TAURI-008, and [validation](docs/validation/tauri-result-disclosure-export.md). |
| TAURI-09 | Pair MCP installations, manage exact project grants, and revoke access in Tauri while credential bytes stay in owner-only files. | Complete for macOS prototype | [ADR 0022](docs/decisions/0022-tauri-mcp-client-management.md), TAURI-009, and [validation](docs/validation/tauri-mcp-client-management.md). |
| TAURI-10 | Expose retention policy, pressure, exact dependency plans, and digest-confirmed cleanup in Tauri while Rust remains the deletion authority. | Complete for macOS prototype | [ADR 0023](docs/decisions/0023-tauri-confirmed-retention.md), TAURI-010, and [validation](docs/validation/tauri-confirmed-retention.md). |
| TAURI-11 | Reconcile competing and crash-window Tauri actions through shared-service preconditions, durable receipts, and exact-plan job lookup. | Complete for macOS prototype | [ADR 0024](docs/decisions/0024-tauri-fault-reconciliation.md), TAURI-011, and [validation](docs/validation/tauri-concurrent-faults.md). |
| TAURI-12 | Verify packaged Tauri pending-effect recovery after an adapter reply loss and probe manual-gate and disclosure races. | Complete for macOS prototype | [ADR 0025](docs/decisions/0025-tauri-ipc-reply-loss-fixture.md), TAURI-012, and [validation](docs/validation/tauri-ipc-manual-disclosure-faults.md). |
| TAURI-13 | Validate a fresh isolated packaged macOS helper with the real Keychain and restart decryption. | Complete for one development host | [ADR 0026](docs/decisions/0026-isolated-real-keychain-fixture.md), TAURI-013, and [validation](docs/validation/tauri-real-keychain-install.md). |
| TAURI-14 | Bind packaged UI inspection to the disposable real-Keychain fixture and recheck retained-output polling. | Complete for one development host | TAURI-014, [ADR 0026](docs/decisions/0026-isolated-real-keychain-fixture.md), and [validation](docs/validation/tauri-real-keychain-install.md). |
| TAURI-15 | Package the unsigned Tauri macOS app as a verified local ZIP for a clean-account installation test. | Complete for local arm64 artifact | [ADR 0027](docs/decisions/0027-unsigned-tauri-zip-candidate.md), TAURI-015, and [validation](docs/validation/tauri-unsigned-zip.md). |
| SERVICE-06 | Diagnose and explicitly switch an unreleased development LaunchAgent to the ZIP's bundled helper without resetting retained data. | Complete for development account | [ADR 0028](docs/decisions/0028-unreleased-macos-service-switch.md), SERVICE-006, and [validation](docs/validation/tauri-same-account-service-switch.md). |
| SERVICE-07 | Let the Tauri app manage a guarded, backed-up helper upgrade on startup while preserving active or uncertain work. | Complete for disposable macOS fixtures | SERVICE-007, [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md), and [validation](docs/validation/tauri-app-managed-upgrade.md). |
| TAURI-16 | Give the Tauri macOS bundle the same application icon as the AppKit reference app. | Complete for local macOS bundle | TAURI-016. |
| TAURI-17 | Add syntax highlighting to the immutable Tauri Source view. | Complete for local macOS bundle | TAURI-017. |
| TAURI-18 | Anchor MCP clients and Retention below a sidebar divider while the project navigation scrolls independently. | Complete for local macOS bundle | TAURI-018. |
| TAURI-19 | Display Retention sizes in decimal MB and edit policy sizes with 1 MB steppers. | Complete for local macOS bundle | TAURI-019. |
| TAURI-20 | Show whole MB values in Retention without changing stored bytes until a field is edited. | Complete for local macOS bundle | TAURI-020. |
| TAURI-21 | Increase select control text size slightly throughout the Tauri reader. | Complete for local macOS bundle | TAURI-021. |
| TAURI-22 | Add a pinned TS/TSX formatter and a repeatable pre-handoff format check for the Tauri frontend. | Complete for the frontend source | TAURI-022. |
| TAURI-23 | Keep runbook version selection valid when returning from management views. | Complete for local macOS bundle | TAURI-023. |
| TAURI-24 | Make Management app-wide and move run cleanup into the runbook tabs. | Complete for local bundle; UI inspection pending | TAURI-024. |
| TAURI-25 | Scroll to MCP configuration after pairing or showing it, and confirm revocation in a dialog. | Complete in local bundle; UI inspection pending | TAURI-025. |
| TAURI-26 | Repair MCP client revocation confirmation in the Tauri UI. | Complete in local bundle; UI inspection pending | TAURI-026. |
| TAURI-27 | Allow MCP pairing without grants to existing projects. | Complete in local bundle; UI inspection pending | TAURI-027. |
| TAURI-28 | Replace the sidebar H brandmark with the app icon at the same size. | Complete in local bundle; UI inspection pending | TAURI-028. |
| TAURI-29 | Remove the obsolete Operator prototype footer from the right inspector. | Complete in local bundle | TAURI-029. |
| TAURI-30 | Move Environments into a Project settings sidebar section below Runbooks. | Complete in local bundle; UI inspection pending | TAURI-030. |
| TAURI-31 | Distinguish the current sidebar view from selected project and session context. | Complete in local bundle; UI inspection pending | TAURI-031. |
| TAURI-32 | Let the right inspector review-state badge mark the inspected version reviewed. | Complete in local bundle and disposable UI | TAURI-032 and [review validation](docs/validation/tauri-review-approval.md). |
| TAURI-33 | Put Steps first and support step selection, approval, run status, and completed-run disclosure there. | Complete in local bundle and disposable UI | TAURI-033 and [Steps validation](docs/validation/tauri-steps-workflow.md). |
| TAURI-34 | Default the Steps tab to all available steps selected. | Complete in local bundle and disposable UI | TAURI-034 and [Steps validation](docs/validation/tauri-steps-workflow.md). |
| TAURI-35 | Default Private home to off in Tauri run preparation. | Complete in local bundle and disposable UI | TAURI-035 and [Steps validation](docs/validation/tauri-steps-workflow.md). |
| TAURI-36 | Consolidate review and approval into Steps and route Restart there. | Complete in local bundle and disposable UI | TAURI-036 and [Steps validation](docs/validation/tauri-steps-workflow.md). |
| TAURI-37 | Move tool search paths and host passthrough names into project Shell settings. | Complete in local bundle and disposable UI | TAURI-037, [ADR 0030](docs/decisions/0030-project-shell-settings.md), and [validation](docs/validation/tauri-project-shell-settings.md). |
| TAURI-38 | Explain and safely reconcile managed service update blockers across the schema 10 upgrade. | Complete on the development account and disposable fixture | TAURI-038 and [managed-upgrade validation](docs/validation/tauri-app-managed-upgrade.md). |
| TAURI-39 | Show the supervised live terminal and controls directly in Steps. | Complete in local bundle and disposable UI | TAURI-039 and [Steps validation](docs/validation/tauri-steps-workflow.md). |
| TAURI-40 | Disclose the full capture for each selected step attempt without byte-range inputs. | Complete in local bundle and disposable UI | TAURI-040 and [result validation](docs/validation/tauri-result-disclosure-export.md). |
| TAURI-41 | Allow a prepared, unapproved run to survive a managed helper update. | Complete on development account and disposable fixture | TAURI-041, [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md), and [validation](docs/validation/tauri-app-managed-upgrade.md). |
| TAURI-42 | Configure per-attempt disclosure output limit in Project settings. | Superseded by TAURI-043 | TAURI-042 and [ADR 0031](docs/decisions/0031-project-result-disclosure-limit.md). |
| TAURI-43 | Move the disclosure output limit to application-wide Retention settings. | Complete; development account updated during TAURI-044 | TAURI-043, TAURI-044, [ADR 0032](docs/decisions/0032-application-disclosure-limit.md), and [result validation](docs/validation/tauri-result-disclosure-export.md). |
| TAURI-44 | Resolve the apparent blank startup view and helper readiness timeout. | Complete on development account and disposable fixture | TAURI-044 and [managed-upgrade validation](docs/validation/tauri-app-managed-upgrade.md). |
| TAURI-45 | Record stable helper Keychain access and prompt handling as a public-release gate. | Complete as documentation; release gate open | TAURI-045 and [backend roadmap](docs/future/tauri-operator-backend.md#public-release-gate-helper-keychain-identity-and-prompts). |
| TAURI-46 | Add bounded MiB steppers to the application disclosure limit. | Complete in packaged disposable UI | TAURI-046. |
| TAURI-47 | Make the selected environment lighter than unselected environments. | Complete in local bundle and UI | TAURI-047. |
| TAURI-48 | Explain exhausted Steps approval and expose a new-run path after completion. | Complete in local bundle and disposable UI | TAURI-048 and [Steps validation](docs/validation/tauri-steps-workflow.md#attempted-steps-and-a-new-run--29-november-2026). |
| TAURI-49 | Make Steps the direct run-again entry point and show the current version run on return. | Complete in local bundle and disposable UI | TAURI-049 and [Steps validation](docs/validation/tauri-steps-workflow.md#run-again-from-steps--29-november-2026). |
| TAURI-50 | Scroll Run history within a five-row list when a runbook has more than five runs. | Complete in local bundle and disposable UI | TAURI-050 and [Run history validation](docs/validation/tauri-run-history-scroll.md). |
| TAURI-51 | Select the first Run history row on tab entry and show its details. | Complete in local bundle and disposable UI | TAURI-051 and [Run history validation](docs/validation/tauri-run-history-scroll.md#first-row-selection--29-november-2026). |
| TAURI-52 | Remove active Operator controls from Run history while preserving them in Steps. | Complete in local bundle and disposable UI | TAURI-052 and [Run history validation](docs/validation/tauri-run-history-scroll.md#operator-controls-on-steps--29-november-2026). |
| TAURI-53 | Keep nonterminal runs on Steps and make Run history terminal-run inspection. | Complete in local bundle and disposable UI | TAURI-053 and [Run history validation](docs/validation/tauri-run-history-scroll.md#terminal-runs-only-in-history--29-november-2026). |
| TAURI-54 | Limit Cleanup run rows to a five-row scroll area and select the first run on entry. | Complete in local bundle and disposable UI | TAURI-054 and [retention validation](docs/validation/tauri-confirmed-retention.md#cleanup-run-list--29-november-2026). |
| TAURI-55 | Start the shared run event timeline collapsed, with a summary that can expand it. | Complete in local bundle and disposable UI | TAURI-055 and [timeline validation](docs/validation/tauri-event-timeline.md). |
| TAURI-56 | Browse a historical run's complete retained output with Show/Hide controls. | Complete in local bundle and disposable UI | TAURI-056, [ADR 0033](docs/decisions/0033-paged-historical-retained-output.md), and [validation](docs/validation/tauri-historical-retained-output.md). |
| TAURI-57 | Present historical retained output as a closed disclosure like Event timeline. | Complete in local bundle and disposable UI | TAURI-057 and [historical output validation](docs/validation/tauri-historical-retained-output.md#disclosure-container--tauri-057). |
| TAURI-58 | Put result disclosure, revocation, and Markdown export in Run history while retaining Steps controls. | Complete in local bundle and disposable UI | TAURI-058 and [result validation](docs/validation/tauri-result-disclosure-export.md#result-actions-in-run-history--29-november-2026). |
| TAURI-59 | Keep retained output and event timeline adjacent ahead of result actions. | Complete in local bundle and disposable UI | TAURI-059 and [result validation](docs/validation/tauri-result-disclosure-export.md#adjacent-observations-above-result-actions--29-november-2026). |
| TAURI-60 | Place result release and export in a distinct section below run observations. | Complete in local bundle and disposable UI | TAURI-060 and [result validation](docs/validation/tauri-result-disclosure-export.md#separate-results-section--29-november-2026). |
| TAURI-61 | Add Select all and compact grouping for completed-attempt disclosure choices. | Complete in local bundle and disposable UI | TAURI-061 and [result validation](docs/validation/tauri-result-disclosure-export.md#compact-attempt-selection--29-november-2026). |
| TAURI-62 | Confirm exact snapshot revocation in an in-app dialog. | Complete in local bundle and disposable UI | TAURI-062 and [result validation](docs/validation/tauri-result-disclosure-export.md#snapshot-revocation-confirmation--29-november-2026). |
| TAURI-63 | Remove the separate-run shortcut while the selected run is active. | Complete in local bundle and disposable UI | TAURI-063 and [Steps validation](docs/validation/tauri-steps-workflow.md#active-run-summary-shortcut--29-november-2026). |
| TAURI-64 | Show paged retained output in Steps only after a run finishes. | Complete in local bundle and disposable UI | TAURI-064 and [Steps validation](docs/validation/tauri-steps-workflow.md#finished-run-retained-output-in-steps--29-november-2026). |
| TAURI-65 | Keep the Existing snapshots section in Run History, not Steps. | Complete in local bundle and disposable UI | TAURI-065 and [result validation](docs/validation/tauri-result-disclosure-export.md#existing-snapshots-in-run-history--29-november-2026). |
| TAURI-66 | Align run-ending controls with active-attempt and idle-shell semantics. | Complete in local bundle and disposable UI | TAURI-066 and [Steps validation](docs/validation/tauri-steps-workflow.md#run-ending-controls--2-december-2026). |
| TAURI-67 | Make a deferred same-account helper update recoverable when idle active runs remain. | Complete in local bundle; account update pending operator run decisions | TAURI-067, [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md#2-december-2026-amendment), and [upgrade validation](docs/validation/tauri-app-managed-upgrade.md#recovery-access-during-a-deferred-update--2-december-2026). |
| TAURI-68 | Put the active run on a tab after Steps and navigate there after approval. | Complete in local bundle and disposable UI | TAURI-068 and [Steps validation](docs/validation/tauri-steps-workflow.md#active-tab-after-approval--2-december-2026). |
| TAURI-69 | Move a completed Active run to Run History with that run selected. | Complete in local bundle and disposable UI | TAURI-069 and [Steps validation](docs/validation/tauri-steps-workflow.md#completed-run-handoff-to-run-history--2-december-2026). |
| TAURI-70 | Place Run History immediately after Active in the runbook tabs. | Complete in local bundle | TAURI-070. |
| TAURI-71 | Update Rust to current stable and restore the Tauri window size across launches. | Rust update complete; window registration corrected by TAURI-072 | TAURI-071 and TAURI-072. |
| TAURI-72 | Register window state before Tauri creates the main window. | Complete in local bundle and disposable GUI | TAURI-072 and [window-state validation](docs/validation/tauri-window-state.md). |
| TAURI-73 | Put Steps review, preparation, selection, and approval in task order with visible action requirements. | Complete in local bundle and disposable UI | TAURI-073 and [Steps validation](docs/validation/tauri-steps-workflow.md#review-prepare-select-approve-layout--2-december-2026). |
| TAURI-74 | Put Source first, combine current source and parent changes in one tab, and place version review in its toolbar. | Complete in local bundle and disposable UI | TAURI-074 and [Source validation](docs/validation/tauri-source-review.md). |
| TAURI-75 | Remove the duplicate review status from Steps while keeping review gating. | Complete in local bundle and disposable UI | TAURI-075 and [Source validation](docs/validation/tauri-source-review.md#steps-review-status-removal--2-december-2026). |
| TAURI-76 | Move the selected-step summary to the inspector and the approval action below the step list. | Complete in local bundle and disposable UI | TAURI-076 and [Steps validation](docs/validation/tauri-steps-workflow.md#selection-summary-and-approval-placement--2-december-2026). |
| TAURI-77 | Move the selected run's immutable settings into the right inspector without repeating version ID. | Complete in local bundle and disposable UI | TAURI-077 and [Steps validation](docs/validation/tauri-steps-workflow.md#selected-run-settings-in-the-inspector--2-december-2026). |
| TAURI-78 | Remove the duplicate active-run banner from Steps while retaining the run list. | Complete in local bundle and disposable UI | TAURI-078 and [Steps validation](docs/validation/tauri-steps-workflow.md#active-run-banner-removal--2-december-2026). |
| TAURI-79 | Put the manual-input gate and run actions directly below the Active terminal. | Complete in local bundle and disposable UI | TAURI-079 and [run view validation](docs/validation/tauri-run-observations.md#active-terminal-controls-placement--3-december-2026). |
| TAURI-80 | Name the Tauri macOS product and bundle Hermetic without prototype branding. | Complete in local bundle and unsigned ZIP | TAURI-080 and [ZIP validation](docs/validation/tauri-unsigned-zip.md#hermetic-bundle-identity--3-december-2026). |
| TAURI-81 | Package the Tauri macOS app in a CI-buildable DMG with a branded drag-to-Applications layout. | Complete for unsigned local arm64 DMG | TAURI-081 and [DMG validation](docs/validation/tauri-dmg-packaging.md). |
| MACOS-VERIFY-01 | Recheck the Tauri macOS build and service paths after the Linux port. | Complete on local arm64 macOS | MACOS-VERIFY-001 and [regression validation](docs/validation/tauri-macos-post-linux-regression.md). |
| TAURI-82 | Disable duplicate preparation while Steps has a selected prepared run. | Complete in local bundle and disposable UI | TAURI-082 and [Steps validation](docs/validation/tauri-steps-workflow.md#prepare-button-after-run-again--4-december-2026). |
| TAURI-83 | Open submitted immutable versions from Hermetic review links in the Tauri app. | Complete for bundled macOS; Linux delivery unverified | TAURI-083 and [review-link validation](docs/validation/tauri-review-links.md). |
| TAURI-84 | Remove routine manual-input toggle notifications from Active controls. | Complete in local bundle and disposable UI | TAURI-084 and [run-view validation](docs/validation/tauri-run-observations.md#quiet-manual-input-toggles--4-december-2026). |
| TAURI-85 | Remove routine Continue and Finish notices from Active controls. | Complete in local bundle and disposable UI | TAURI-085 and [run-view validation](docs/validation/tauri-run-observations.md#quiet-continue-and-finish--4-december-2026). |
| TAURI-86 | Refresh service-backed navigation before selecting a review link. | Complete in local bundle and disposable UI | TAURI-086 and [review-link validation](docs/validation/tauri-review-links.md#fresh-submission-in-an-already-open-app--4-december-2026). |
| SERVICE-04 | Restore an empty default environment for new projects in Tauri operator reads. | Complete in shared service and local Tauri bundle | SERVICE-004 and [environment validation](docs/validation/tauri-environment-editing.md#empty-default-environment-in-tauri--4-december-2026). |

## Change entries

### SERVICE-004 — 2026-12-04T11:47:52Z — Default environment for Tauri

Objective: make a new project usable for scripts that need no custom variables by returning a revisioned empty `default` environment in the Tauri Steps and Environments views.

Status: complete on local arm64 macOS, 2026-12-04T11:50:49Z.

Planned scope: reuse the shared Rust `ensure_default` path for the two Tauri environment-list commands, keep existing populated projects untouched, add a service-socket regression check, and verify a disposable Tauri preparation view. This is a cross-platform service follow-up to the historical Stage 04 environment workflow; no new stage is starting.

Decision and changes: `crates/hermetic-engine/src/operator_service.rs` now calls the existing `EnvironmentService::ensure_default` before serving `environment_choices` or `environment_descriptors`. That service creates an empty revisioned `default` only when the project has no environments; existing populated projects are unchanged. `crates/hermetic-engine/tests/operator_socket.rs` covers both request orders, repeated reads, zero variables, and the existing custom Demo environment. `apps/tauri/README.md` documents the user-visible behavior, and [environment validation](docs/validation/tauri-environment-editing.md#empty-default-environment-in-tauri--4-december-2026) records the checks. No frontend, schema, secure-store, or run-authority behavior changed.

Verification: `cargo test --locked -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run`, `cargo test --locked -p hermetic-engine --test secure_capture default_environment_is_empty_revisioned_and_idempotent`, `cargo fmt --all --check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, a newly created project showed `default` with zero variables and a current revision in Project settings → Environments. The fixture was stopped with exit 130 and removed its temporary runtime. The Steps request was verified by the service-socket test, not by opening a new runbook in that project.

Limits and next action: this pass used fake secrets and one macOS host. The same shared Rust handler is used on Linux, but an installed Linux UI check was not run. Continue normal beta workflow validation; a fresh project with no custom environment now has a selectable default revision.

### TAURI-086 — 2026-12-04T11:34:05Z — Fresh review-link navigation

Objective: make a review link for a newly submitted runbook or version open without first pressing the app's Refresh button.

Status: complete in local arm64 macOS bundle, 2026-12-04T11:36:33Z.

Planned scope: refresh the relevant project/session/runbook/version lists from the service before committing the link selection, preserve the linked version through normal view refresh, then build and verify with a synthetic submission while the app is open. This is a Tauri follow-up to the historical Stage 05 review workflow; no new stage is starting.

Finding and decision: the link resolver already queried the service, but it committed the selected IDs while the sidebar's cached project, session, runbook, and version lists could still be stale. The normal list effects could then replace or fail to display the linked selection. Seed those lists from the same fresh service reads used to locate the version, then trigger the regular refresh for the rest of the view. Keep the link read-only and leave review/approval authority unchanged.

Actual change: `apps/tauri/src/main.tsx` reads the target runbook's current version list in addition to its project, session, and runbook lists, verifies that the linked version appears there, updates all four navigation lists before setting IDs, clears stale detail state, and starts the regular service refresh. No Rust engine, service, or link format changed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS; `git diff --check` passed. In a packaged disposable result fixture, a synthetic version was submitted while the open app still showed three versions. Opening its URL selected new v4, showed four version buttons and v4 Source with Mark inspected version reviewed, without a not-found message or manual Refresh. The fixture was stopped with exit 130 and removed its temporary runtime. See [review-link validation](docs/validation/tauri-review-links.md#fresh-submission-in-an-already-open-app--4-december-2026).

Limits and next action: this pass used a new version in the existing fixture runbook; a new runbook under another project was not exercised. The same fresh-list path resolves its project/session/runbook IDs. Continue normal beta link validation on installed macOS and Linux packages.

### TAURI-085 — 2026-12-04T11:22:01Z — Continue and Finish notices

Objective: remove the routine accepted/waiting notices for Continue automated run and Finish run, plus the redundant Run finished notice, while retaining errors and uncertain-response guidance.

Status: complete in local arm64 macOS bundle, 2026-12-04T11:23:36Z.

Planned scope: extend the Tauri run-control quiet-action handling, format and build the app, and check the Continue/Finish UI path with a disposable run. No Rust lifecycle or operator effect changes are planned.

Actual change: `apps/tauri/src/run-controls.tsx` treats resume and finish as quiet successful intents alongside manual-on/off, hides their transient in-flight banner, and clears the redundant Run finished status when a terminal snapshot arrives. Rejected and uncertain replies still show error and retry guidance. Rust engine, effect protocol, and historical run views are unchanged.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS; `git diff --check` passed. In a packaged disposable result fixture, Continue advanced the event timeline and removed its button without a notice. Finish moved the same run to Run History as finished without a notice. The fixture was stopped with exit 130 and removed its temporary runtime. See [run-view validation](docs/validation/tauri-run-observations.md#quiet-continue-and-finish--4-december-2026).

Limits and next action: no rejected or uncertain response was injected in this UI pass; existing error and retry handling remains. Continue normal beta validation with the rebuilt app.

### TAURI-084 — 2026-12-04T11:17:27Z — Manual-input toggle notices

Objective: stop showing the routine Enable/Disable manual input progress and accepted messages in Active, while retaining the actual gate state and failure or uncertain-response guidance.

Status: complete in local arm64 macOS bundle, 2026-12-04T11:19:05Z.

Planned scope: change the Tauri run-control status handling for manual-on and manual-off only, then format, build, and verify the affected UI behavior. This is a Tauri follow-up to the historical Stage 05 manual-input workflow; no new stage is starting.

Actual change: `apps/tauri/src/run-controls.tsx` no longer shows the progress or accepted status for manual-on and manual-off intents, and hides their transient pending banner while a request is in flight. Rejected and uncertain responses still show status and durable retry guidance. Other operator actions retain their existing messages. No Rust controller or gate behavior changed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS; `git diff --check` passed. In the packaged disposable result fixture, enabling manual input checked the service-confirmed box and enabled terminal input without a notification. Disabling it unchecked the box and blocked terminal input without a notification; Continue automated run remained available. The fixture was stopped with exit 130 and removed its temporary runtime. See [run-view validation](docs/validation/tauri-run-observations.md#quiet-manual-input-toggles--4-december-2026).

Limits and next action: the uncertain-reply path was not exercised in this UI pass; its existing error and retry handling remains. Continue normal beta validation with the rebuilt app.

### TAURI-083 — 2026-12-04T11:00:34Z — Review-link app navigation

Objective: register the existing `hermetic://review/version/<version-id>` URI scheme and open the appropriate runbook version in the Tauri app on cold launch or while already running.

Status: complete for the bundled macOS path, 2026-12-04T11:08:27Z. Linux installed-package delivery remains unverified.

Planned scope: configure the Tauri desktop deep-link handler, strictly parse review links, resolve the version through existing operator reads, select its project/session/runbook and Source view, and validate a bundled macOS open-link path. Preserve review and execution as separate operator actions. This is a Tauri follow-up to the historical Stage 05 workflow; no new stage is starting.

Decision: use the pinned Tauri deep-link plugin with a bundled `hermetic` scheme and a Linux single-instance handler. Keep routing in the frontend over existing read-only service requests; a link has no operator effect authority. Accept the canonical double-slash URI already emitted by `hermetic-agent` and the single-slash form in the operator example. The [official Tauri deep-link guidance](https://v2.tauri.app/plugin/deep-linking/) documents static desktop schemes, macOS bundled-app testing, and single-instance delivery on Linux.

Actual changes: `apps/tauri/src-tauri/tauri.conf.json` registers the scheme; `Cargo.toml`, `Cargo.lock`, `package.json`, and `package-lock.json` pin the plugins. `apps/tauri/src-tauri/src/main.rs` initializes deep-link handling, focuses the existing window, and forwards Linux second-instance links. `apps/tauri/src/review-links.ts` validates the version URL. `apps/tauri/src/main.tsx` subscribes to running-app links, reads cold-start links, resolves the immutable version through existing project/session/runbook reads, selects Source, and shows an error for invalid or unavailable links. `apps/tauri/README.md` documents use and install behavior; [review-link validation](docs/validation/tauri-review-links.md) records evidence. Shared Rust engine and service contracts were unchanged.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml`, the same check with `--locked`, `cargo fmt --all --check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. The rebuilt app's `Info.plist` contains `CFBundleURLSchemes = [hermetic]`. Node assertions covered accepted and rejected URL shapes. `open -a` with a synthetic prior-version URL selected that version in a running disposable app and on a separate cold disposable app identity; the Source review action remained available. A malformed URL produced an error without navigation. Both fixture apps were closed and their temporary runtime removed. See [validation](docs/validation/tauri-review-links.md).

Limits and next action: the macOS test explicitly selected the app with `open -a`; default-handler selection after installing one signed app in `/Applications` remains a clean-account check. Linux single-instance and Debian MIME association were not exercised on Linux, nor was Windows. Validate installed Linux URL delivery on its target before claiming cross-platform link support. Custom URIs are navigation hints, not authenticated approvals.

### TAURI-082 — 2026-12-04T10:40:52Z — Prepare button after run preparation

Objective: keep Prepare run disabled after a successful preparation while the selected run awaits approval, including the Run again as new run flow.

Status: complete in local arm64 macOS bundle, 2026-12-04T10:43:07Z.

Planned scope: use the selected run state to gate preparation, retain explicit Run again as the path to another run, then format, build, and verify the Steps flow. This is a Tauri UI follow-up to the historical Stage 05 operator workflow; no Rust state transition is planned.

Actual change: `apps/tauri/src/approval-controls.tsx` disables Prepare Run whenever Steps has a selected run, including while its snapshot is loading, and guards the action handler against dispatching a duplicate preparation. The disabled reason directs a finished run to Run again and a prepared run to approval. Run again clears the selection and enables preparation. No Rust service or state-machine behavior changed. This change was made alongside existing uncommitted macOS regression work; those files were left intact.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS; `git diff --check` passed. In the disposable packaged result fixture, finishing a synthetic run exposed Run again. Clicking it enabled Prepare Run; preparing the copied settings disabled Prepare Run and enabled Approve selected steps and run. The fixture was stopped with exit 130 and removed its temporary runtime. No second run was approved or executed. Details: [Steps validation](docs/validation/tauri-steps-workflow.md#prepare-button-after-run-again--4-december-2026).

Limits and next action: this UI pass did not approve the newly prepared run. The service retains its own approval and idempotency checks; a broader execution regression was unnecessary for this UI-only gate. Continue normal beta workflow validation with the rebuilt app.

### MACOS-VERIFY-001 — 2026-12-04T10:19:06Z — macOS regression check after Linux port

Objective: inspect the Linux-port changes for macOS regressions and verify that the Tauri macOS app still builds and operates with its bundled service.

Status: complete on local arm64 macOS, 2026-12-04T10:29:43Z.

Planned scope: review platform-sensitive changes since the Linux branch point, run targeted macOS Rust/frontend checks, build and verify the macOS package, and exercise a disposable service fixture. Record exact outcomes and fix any confirmed regression. No implementation changes planned unless a regression is found.

Findings and changes: the Linux port kept the macOS Keychain, LaunchAgent, helper name, and runtime-root paths under platform gates. The shared Unix PTY and service-upgrade refactors passed macOS tests. `crates/hermetic-service-supervision/src/upgrade.rs` had an unused macOS import, which was removed. `apps/tauri/index.html`, `apps/tauri/src-tauri/capabilities/default.json`, and `apps/tauri/src-tauri/src/main.rs` had leftover prototype labels; these now name Hermetic. No execution, authorization, persistence, or protocol behavior changed. Full check details are in [regression validation](docs/validation/tauri-macos-post-linux-regression.md).

Verification: `cargo test --locked --package hermetic-shell --package hermetic-engine --package hermetic-service-supervision`, `cargo clippy --locked --package hermetic-shell --package hermetic-engine --package hermetic-service-supervision --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run format:check`, `git diff --check`, and `npm run tauri build -- --bundles app` passed on arm64 macOS. The disposable `./scripts/test-tauri-supervision.sh` and `sh ./scripts/test-tauri-managed-upgrade.sh` passed, the latter outside the sandbox for LaunchAgent access. The packaged `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-result-fixture.sh` opened a connected Source and Active view with terminal, completed attempt, and paired client, then exited cleanly. `./scripts/package-tauri-macos-dmg.sh --app apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app` passed after the final rebuild; artifact SHA-256 `e206f52594e8e46350135be60f93d3ada4c899b5a05fe46145d1c83cfaf01e7d`.

Limits and next action: the app and DMG are unsigned for distribution and unnotarized. This pass did not exercise a normal-account launch, real Keychain, clean target, or other macOS architecture/OS versions. Continue signed helper identity and clean-target release checks before public release. No additional macOS regression was found in the tested paths.

### TAURI-081 — 2026-12-03T05:58:30Z — CI macOS DMG packaging

Objective: create a repeatable CI script that builds a macOS DMG containing `Hermetic.app`, an Applications shortcut, and a Hermetic-themed drag-to-Applications background.

Status: complete for an unsigned local arm64 DMG, 2026-12-03T06:15:23Z.

Planned scope: generate and commit the background/layout assets, add headless DMG build and verification scripts, document use and release limits, then build and inspect an unsigned local DMG. Keep signing and notarization as separate release gates.

Decision: use a checked-in PNG and Finder `.DS_Store` template so the CI packaging command needs no GUI session or image-rendering dependency. Keep the SVG as editable artwork source. Package only the Tauri `Hermetic.app` with a symlink to `/Applications`; permit `--app` for a separately prepared app and `--output-dir` for CI artifacts. The script does not claim or perform signing, notarization, or publication.

Actual changes: `apps/tauri/dmg/background.svg`, `background.png`, and `layout.dsstore` provide the dark green Hermetic design and saved window layout. `scripts/package-tauri-macos-dmg.sh` installs pinned frontend dependencies, builds the Tauri app, creates the compressed HFS+ image, and writes checksum/manifest files; `scripts/verify-tauri-macos-dmg.sh` verifies image integrity and mounted contents. `README.md`, `apps/tauri/README.md`, and [DMG validation](docs/validation/tauri-dmg-packaging.md) document the CI command and evidence. No Rust engine, service, or UI workflow changed.

Verification: `sh -n scripts/package-tauri-macos-dmg.sh scripts/verify-tauri-macos-dmg.sh` and `git diff --check` passed. The packaging-only `--app` path passed. The full `./scripts/package-tauri-macos-dmg.sh` path passed on arm64 macOS, including `npm ci`, TypeScript/Vite, Rust helpers, Tauri app, DMG creation, SHA-256, `hdiutil verify`, and mounted-content checks. Finder inspection of the final read-only image showed the 720×460 branded background, Hermetic.app, Applications target, and arrow in the saved window. The image was detached. Local `hdiutil` operations required execution outside the repository sandbox; a normal macOS CI runner needs disk-image access. Artifact: `.build/tauri-release/Hermetic-0.1.0-macos-arm64-20261203T061426Z.dmg`, SHA-256 `933c0e3601b011803063b8f01dafba3d7cf413efc640d3340b11fa5224ba3111`.

Limitations and next action: the artifact is unsigned and unnotarized; no clean-account Gatekeeper test or other architecture/OS target test was run. Add signing/notarization/stapling to the release pipeline and validate the DMG on a clean supported target before public release.

### TAURI-080 — 2026-12-03T05:13:52Z — Hermetic Tauri bundle identity

Objective: build the Tauri macOS application as `Hermetic.app` with no prototype branding in its visible bundle identity.

Status: complete, 2026-12-03T05:18:36Z.

Planned scope: update Tauri product and executable naming, bundle identifier, packaging and fixture paths, ZIP verification, and current documentation. Preserve compatibility with the existing supervised helper where possible; build and inspect the macOS bundle and run targeted checks.

Decision: set the Tauri product and bundle display name to `Hermetic`, bundle ID to `com.hermetic.operator`, and desktop executable/package name to `hermetic-desktop`. Retain the existing internal LaunchAgent label format to allow the managed helper to recognize existing local development installations; its historical `prototype` segment is not part of the app bundle identity.

Actual changes: `apps/tauri/src-tauri/tauri.conf.json`, its Cargo manifest/lockfile, and the frontend package manifest/lockfile define the new name and identity. Packaging, ZIP verification, managed-upgrade, and disposable fixture scripts now locate `Hermetic.app` and `hermetic-desktop`; the ZIP verifier checks the new bundle ID and display name. `README.md` and `apps/tauri/README.md` state the exact bundle path. [ZIP validation](docs/validation/tauri-unsigned-zip.md#hermetic-bundle-identity--3-december-2026) records the new artifact. The Rust engine, service protocol, and app UI behavior did not change.

Verification: `sh -n` on the modified shell scripts, `python3 -m py_compile scripts/tauri-fault-fixture.py`, `npm run format:check`, `git diff --check`, and `npm run tauri build -- --bundles app` passed on arm64 macOS. `PlistBuddy` on the actual bundle reported name and display name `Hermetic`, executable `hermetic-desktop`, and identifier `com.hermetic.operator`. `./scripts/package-tauri-macos-zip.sh` rebuilt and verified the unsigned ZIP, including extracted bundle metadata and helper smoke. `sh ./scripts/test-tauri-managed-upgrade.sh` passed its disposable fake-secret service lifecycle checks outside the sandbox; the sandboxed attempt could not register a per-user LaunchAgent. No normal-account app launch was performed.

Limitations and next action: this artifact is unsigned and unnotarized, and clean-account testing remains pending. The changed bundle ID may affect macOS app/Keychain identity, so validate a signed two-build helper upgrade and any prompt before release. Linux and Windows remain unvalidated. The internal LaunchAgent label is intentionally unchanged for local service compatibility.

### RELEASE-003 — 2026-12-03T05:05:43Z — Tauri-only operator app direction

Objective: make Tauri the sole operator desktop app direction on every supported platform and stop development of the original Swift/AppKit app.

Status: complete, 2026-12-03T05:08:23Z.

Planned scope: supersede the AppKit-reference maintenance decision in ADR 0018, document the new direction in an ADR, update contributor and platform guidance, and keep historical validation accurate. No implementation changes.

Decision: [ADR 0034](docs/decisions/0034-tauri-only-operator-app.md) makes Tauri the only desktop operator app for every supported platform and deprecates/freezes the Swift/AppKit source as historical material. It supersedes ADR 0018's reference-client maintenance clause without changing shared Rust backend ownership or asserting unsupported ports.

Actual changes: added ADR 0034 and marked ADR 0018 superseded. `CODEX.md` and `docs/stages/README.md` now route future work away from the completed AppKit stages. `README.md` promotes Tauri build/use guidance and removes active AppKit packaging directions. `apps/tauri/README.md`, `docs/portability.md`, and `docs/future/tauri-operator-backend.md` state the sole desktop direction and platform limits. `docs/operator-guide-macos.md` is explicitly archived. No implementation changes.

Verification: `git diff --check` passed on this documentation diff. A targeted `rg -n 'AppKit remains|reference client|AppKit reference|planned release frontend|SwiftUI/AppKit host|make build-macos|make package-release-macos|run-appkit-reference' README.md CODEX.md apps/tauri/README.md docs/portability.md docs/future/tauri-operator-backend.md docs/operator-guide-macos.md` found only the historical-reference wording in the backend roadmap. No build or runtime checks were run because no code changed.

Limitations and next action: the Swift source and historical scripts remain in the repository until separately removed; they are no longer a development or release gate. The Tauri macOS candidate remains unsigned and needs clean-target/release validation. Linux and Windows still need adapters and target validation before they are supported.

### TAURI-079 — 2026-12-03T00:27:25Z — Inline Active terminal controls

Objective: remove the separate Operator controls card and place its manual-input gate and actions directly below the live terminal on Active.

Status: complete in the local bundle and disposable UI.

Planned scope: reorder the existing RunControls below TerminalView, visually attach them as a terminal footer, remove the duplicate controls heading and status text, preserve pending-effect handling, help, confirmation, and action gates, then format, build, and inspect a packaged disposable Active view.

Actual changes: `apps/tauri/src/main.tsx` places the existing RunControls directly after TerminalView inside a shared Active terminal wrapper. `run-controls.tsx` removes the redundant Operator controls heading and status line while retaining the manual-input checkbox, action buttons, pending request recovery, help, and confirmation behavior. `run-controls.css` attaches the controls as a footer to the terminal card. The Tauri README and [run view validation](docs/validation/tauri-run-observations.md#active-terminal-controls-placement--3-december-2026) describe the placement. No Rust service or control effect payload changed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In packaged disposable result fixtures, Active exposed the live terminal followed by a Live terminal controls group with the off-script keyboard checkbox and Finish run button; the Operator controls heading was absent. The first screenshot request timed out while the terminal loaded. A second fixture loaded fully, and its screenshot showed the controls attached immediately below the terminal with Event timeline beneath. Both fixtures exited cleanly. No control action was dispatched. The bundle remains unsigned; signing and clean-target validation remain release gates.

### TAURI-078 — 2026-12-02T14:25:47Z — Remove duplicate active-run banner

Objective: prevent Steps from showing both the prepared/active run list and a second active-run summary for the same run.

Status: complete in the local bundle and disposable UI.

Planned scope: limit the separate run banner to finished and interrupted runs, where its Run again action is still useful; leave the selected active run in the list and inspector. Format, build, and inspect a packaged disposable fixture.

Actual changes: `apps/tauri/src/approval-controls.tsx` renders the summary banner only for finished and interrupted runs, retaining their Run again action. Active runs remain in the prepared/active list in `main.tsx` and retain selected-run settings in the inspector. The banner copy now describes copied settings accurately. The Tauri README and [Steps validation](docs/validation/tauri-steps-workflow.md#active-run-banner-removal--2-december-2026) describe the current view. No Rust service or lifecycle transition changed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable fixture, Active → Steps showed the selected run in the list and its settings in the inspector without a second active-run banner. The fixture exited cleanly. The finished/interrupted banner was preserved by the render condition but not visually rechecked in this slice. The bundle remains unsigned; signing and clean-target validation remain separate release gates.

### TAURI-077 — 2026-12-02T14:08:16Z — Prepared run settings in inspector

Objective: show the selected run's settings in the right inspector beside Steps, without repeating the version ID already present there.

Status: complete in the local bundle and disposable UI.

Planned scope: pass the selected run snapshot from Steps to the inspector, remove the inline prepared-run details, show shell, cwd, tool paths, and the remaining settings only while Steps displays that run, and preserve approval and version binding. Format, build, and check a packaged disposable fixture.

Actual changes: `apps/tauri/src/approval-controls.tsx` publishes the selected run snapshot to its parent and removes the inline prepared-run details. `main.tsx` displays those exact settings in the right inspector only when Steps shows the matching version and run ID; the existing Version ID block supplies that identity once. `steps-workflow.css` styles the compact inspector setting rows. The Tauri README and [Steps validation](docs/validation/tauri-steps-workflow.md#selected-run-settings-in-the-inspector--2-december-2026) reflect the placement. The approval request and Rust service are unchanged.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. A packaged disposable result fixture showed shell, working directory, tool search paths, and the remaining selected-run settings in the inspector and no inline prepared-run details. Selecting a version without a run removed the settings. The final packaged build was rechecked after the run-ID guard; the fixture exited cleanly. No new approval was dispatched. The bundle remains unsigned; signing and clean-target validation remain release gates.

### TAURI-076 — 2026-12-02T14:01:08Z — Steps selection and approval placement

Objective: reduce duplicate selection information in Steps and put the approval action at the bottom right of the step list while keeping the prepared-run settings visible before approval.

Status: complete in the local bundle and disposable UI.

Planned scope: report the live selected/available count from Steps to the right inspector, remove the two inline counts, place prepared-run details ahead of the step list, and put one approval button with its disabled requirement at the bottom right of the Steps section. Preserve the exact scope and version-bound approval effect; format, build, and inspect a packaged disposable UI.

Actual changes: `apps/tauri/src/approval-controls.tsx` reports the selected/available count and whole-runbook state to its parent, moves prepared-run settings into Prepare, and leaves a single approval action below the step cards. `main.tsx` shows that live, version-matched summary only on Steps in the right inspector. `steps-workflow.css` styles the prepared settings and bottom action. The Tauri README and [Steps validation](docs/validation/tauri-steps-workflow.md#selection-summary-and-approval-placement--2-december-2026) describe the layout. The approval request, scope calculation, and Rust service are unchanged.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged disposable result fixture, an unreviewed three-step version showed 3 of 3 selected in the inspector; clearing the middle step updated it to 2 of 3 and cleared Select all. The button was visible at the bottom right below the cards, with its review requirement beneath it. An attempted-only run showed 0 of 0. The fixture exited cleanly. No approval was dispatched in this layout pass. The bundle is unsigned; signing and clean-target checks remain separate release gates.

### TAURI-075 — 2026-12-02T13:46:42Z — Simplify Steps review display

Objective: remove the duplicate review-status panel from Steps because the right inspector already shows that state.

Status: complete in the local bundle and disposable UI.

Planned scope: remove the Steps-only status and Open Source control, keep the reviewed-state checks on Prepare and Approve, update current UI documentation, format and build the app, and inspect the resulting Steps view if a disposable fixture is available.

Actual changes: `apps/tauri/src/approval-controls.tsx` removes the Steps review-status panel while retaining review checks for Prepare and Approve. `main.tsx` drops the unused Open Source callback, and `steps-workflow.css` drops the panel's styles. The Tauri README and [Source validation](docs/validation/tauri-source-review.md#steps-review-status-removal--2-december-2026) reflect the simpler Steps view. No Rust service or approval payload changed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. The packaged disposable result fixture showed Steps beginning with “1. Prepare run” and no duplicate review panel or Open Source button; its right inspector retained the reviewed state. The fixture exited cleanly. The packaged app is unsigned; signing and clean-account release checks remain outside this UI slice.

### TAURI-074 — 2026-12-02T13:32:03Z — Combined source and changes review

Objective: make the full stored runbook the first view and combine its current source and parent diff in one Source tab, with an explicit review action in the panel's top-right toolbar.

Status: complete in the local bundle and disposable UI.

Planned scope: preserve the existing source and diff renderers and exact version-bound review effect; move the primary review action to Source while retaining the right inspector shortcut; replace the separate Changes tab with a Current source / Changes from parent switch; show review status rather than a duplicate review button in Steps. Build and inspect a disposable packaged UI across versions with and without parents.

Actual changes: `apps/tauri/src/main.tsx` opens Source first for a runbook, removes the separate Changes tab, and switches its content between stored Markdown and the existing unified parent diff. The switch returns to Current source when the selected version changes. `review-state-action.tsx` presents the same exact version-bound review effect in the Source toolbar while retaining the right inspector shortcut. `approval-controls.tsx` replaces the Steps review button with a compact review state and Open Source link; its remaining sections are renumbered Prepare, Select, Approve. `runbook-tabs.css` and `steps-workflow.css` style the toolbar and state. The Tauri README and [Source validation](docs/validation/tauri-source-review.md) describe the flow.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, the runbook opened on Current source; Changes from parent showed the existing unified diff, changing versions reset the switch, and the first version displayed a no-parent message. Marking an unreviewed fixture version from the Source toolbar updated the version pill, right inspector, and Steps review status. Selecting the runbook again opened Source. The fixture runtime and temporary app home were removed. No Rust service or approval payload changed.

### TAURI-073 — 2026-12-02T13:06:28Z — Steps workflow layout

Objective: make the Steps tab follow the operator's review, prepare, select, and approve sequence, and explain why Prepare or Approve is unavailable.

Status: complete in the local bundle and disposable UI.

Planned scope: reorder the existing Steps UI without changing approval requests or run semantics; place the selection summary and approval action next to the executable step list; add concise action requirements derived from current state. Format and build the frontend, then inspect the packaged layout with disposable data.

Actual changes: `apps/tauri/src/approval-controls.tsx` renders Review, Prepare, Select, and Approve in task order. The selected count and final action share one approval row below the executable step cards. Disabled Prepare and Approve actions state the next unmet requirement, including review, environment, working directory, timeout, pending request, run preparation, and step selection. `steps-workflow.css` styles the action row and requirement text. The README explains the revised flow; [Steps validation](docs/validation/tauri-steps-workflow.md#review-prepare-select-approve-layout--2-december-2026) records the packaged UI check. Existing effect payloads and service behavior are unchanged.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. A disposable packaged result fixture showed the four sections in order; changing one of three selected steps updated both counts; review changed the Prepare explanation to the missing cwd and Approve explanation to missing preparation. The attempted-only run showed zero available steps and an explanatory disabled action. The fixture service and app home were removed. No new approval was dispatched in this layout pass; the existing approval flow remains covered by earlier Steps validation.

### TAURI-072 — 2026-12-02T08:19:07Z — Window size restore registration

Objective: correct the observed failure to restore the adjusted main-window size on relaunch.

Status: complete in the local bundle and disposable GUI.

Finding: the prior implementation added the window-state plugin from `Builder::setup`. Tauri 2.12.7 creates configured windows before calling that callback, while the plugin restores state in its `on_window_ready` hook. The plugin therefore missed the main window. Registering it on the builder installs its hook before Tauri creates the configured window.

Planned verification: compile and package the corrected app, then observe a disposable resize, quit, and relaunch where possible. Record any GUI validation limit explicitly.

Actual changes: `apps/tauri/src-tauri/src/main.rs` installs the size-only plugin on `Builder` before `.run()`, ahead of creation of configured windows. No frontend permission or service protocol changed. `docs/validation/tauri-window-state.md` records the regression and test.

Verification: Tauri Rust format and strict Clippy checks passed; `npm run tauri build -- --bundles app` passed. In an isolated temporary `HOME` with fake secrets and a disposable service root, the window opened at 1440×920, was resized to 1200×760, and quit. The state file saved `main` at 1200×760. Relaunch opened the window at 1200×760. The test LaunchAgent was booted out and temporary home removed. The normal account's state file was not modified by the test.

### TAURI-071 — 2026-12-02T07:56:10Z — Rust toolchain and window state

Objective: update this checkout's pinned Rust toolchain to the latest stable release and use Tauri's window-state support to restore the prior window size on launch.

Status: Rust update complete; the original window-state registration was corrected and visually verified in TAURI-072.

Observed starting point: the checkout pins Rust 1.90.0 in `rust-toolchain.toml`, workspace/Tauri manifest metadata, the toolchain check script, and README; the app starts a fixed 1440×920 main window with no state plugin. The official Rust release list identifies 1.100.1 as stable on 2 December 2026. Current Tauri window-state documentation requires Rust 1.94 or later and describes automatic save on exit and restore on next launch.

Planned scope: install and pin 1.100.1, update the version checks/docs, add a pinned compatible window-state plugin using the Rust side only, restore size without widening frontend permissions, then build and verify a disposable app restart.

Decision checkpoint: window-state plugin 2.5.1 requires Tauri 2.13, but the repository's npm `min-release-age` setting still excludes the recently released 2.13 packages. Plugin 2.4.1 supports the existing Tauri 2.12 runtime, so the implementation pins that version and retains the current Tauri Rust and npm package versions. The plugin is configured for the size flag only; no JavaScript plugin API or webview capability is added.

Implementation: installed Rust 1.100.1 as the local stable toolchain and pinned the checkout to it. Updated the exact toolchain check and current README. The initial Tauri integration configured the plugin to save/restore only size and kept the existing initial and minimum dimensions, but registered it too late for the configured main window; TAURI-072 corrects that startup order. The Tauri lockfile adds only the plugin and its small dependencies. Rust 1.100 introduced new strict Clippy findings in the existing workspace; these were resolved with local lint-compatible edits and narrow annotations for established long transactions/tests. The MCP cancellation test now waits for the asynchronous `Starting` to `Active` transition with a bounded timeout.

Validation at this checkpoint: `./scripts/check-toolchain.sh`, `cargo fmt --all -- --check`, `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings`, `cargo test --workspace --locked`, `npm run build`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed on arm64 macOS with Rust 1.100.1. The unsigned `.app` is at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`. Disposable GUI resize/relaunch was pending here and later passed after the TAURI-072 correction.

### TAURI-070 — 2026-12-02T07:43:20Z — Run History tab placement

Objective: place Run History immediately after Active in the runbook tab row.

Status: complete in the local bundle.

Actual changes: `apps/tauri/src/main.tsx` renders Run History immediately after Active and before Source; its click handler and run-selection behavior are unchanged. The Tauri README records the new order.

Verification: source diff confirms the order Steps, Active, Run History, Source, Changes, Cleanup. `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. This placement-only change was not reopened in a packaged UI fixture; no Rust or service behavior changed.

### TAURI-069 — 2026-12-02T05:51:51Z — completed run handoff to history

Objective: when the run shown on Active finishes, open Run History and select that exact run.

Status: complete in the local bundle and disposable UI.

Decision and actual changes: `apps/tauri/src/main.tsx` records the displayed Active run ID and watches its durable lifecycle from the existing observation poll. If that run becomes `finished` or `interrupted` while Active is open, it selects the same ID and opens Run History. Clicking Active records the displayed run ID so an existing run follows the same path. Manual Run History entry still chooses its first row. The Rust state machine is unchanged. The Tauri README and [Steps validation](docs/validation/tauri-steps-workflow.md#completed-run-handoff-to-run-history--2-december-2026) describe the handoff.

Verification: `npm run format`, `npm run build`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, choosing Finish on Active moved the UI to Run History with the finished synthetic run selected, Active count zero, Retained output closed, and historical result controls available. The fixture root was removed; no normal-account run was changed. The fixture had one historical row, so the UI pass did not compare selection among multiple terminal rows.

### TAURI-068 — 2026-12-02T05:31:14Z — Active tab after approval

Objective: add an Active tab immediately after Steps, move the live run detail and controls there, and open that tab after a successful approval.

Status: complete in the local bundle and disposable UI.

Decision and actual changes: `main.tsx` places Active after Steps, keeps `ApprovalControls` and the prepared/nonterminal selector on Steps, and mounts `RunObservations` only on Active for the selected run. An accepted approval selects that run and opens Active through a callback from `approval-controls.tsx`; an uncertain or rejected approval stays on Steps. Active can reopen an existing active run and retains the just-finished run's output and result controls until navigation. Run history remains terminal-run inspection, including existing snapshot management. The deferred service-update banner points to Active for idle-run Finish actions. The Tauri README and [Steps validation](docs/validation/tauri-steps-workflow.md#active-tab-after-approval--2-december-2026) describe the new flow.

Verification: `npm run format`, `npm run build`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. A packaged disposable `--approval` observation fixture showed Active immediately after Steps. Review and preparation remained on Steps; successful approval opened Active with the run selector, operator controls, live terminal, attempts, timeline, and result controls. Steps no longer showed the terminal or controls. Finishing the synthetic run on Active closed the terminal, showed Retained output, and added it to Run history. The fixture was stopped and its temporary root removed; no normal-account run was changed. A final tab-click adjustment aligns the version strip with the chosen active run; it was rebuilt but not reopened in the fixture.

### TAURI-067 — 2026-12-02T04:47:28Z — idle runs block helper update

Objective: diagnose the user's Service update pending state after installing the latest local build and provide a safe path to complete the upgrade without executing or discarding remaining steps automatically.

Status: complete in the local bundle; the normal account's helper switch remains pending deliberate Finish actions on two active runs.

Observed state: the normal runtime contains two `active` runs, both with controller readiness `ready` and zero running attempts: `790434c4` is `paused_unknown` with one cancelled attempt; `559a9a59` is `awaiting_approval` with five succeeded attempts. All effect receipts and cleanup jobs are completed. The disposable UI fixture used a separate root and was removed. The update guard correctly sees both runs as nonterminal, but the new app blocks every operator read and effect while the update is pending, so it offers no path to finish them.

Decision and rationale: an idle active run still owns a persistent shell, so switching helpers automatically would discard that shell state. The strict managed update remains deferred. A separate Tauri operator attach path now accepts the verified old helper while reporting the pending reason. The new app shows active runs and their controls on Steps, polls the update condition, and switches only after quiescence. The paused-unknown run requires Continue automated run before Finish; this clears the cancellation pause without dispatching the remaining step. No real run state was changed.

Actual changes: `crates/hermetic-service-supervision/src/upgrade.rs` adds an operator attach result with a pending reason, gated by the existing private helper, plist, and loaded-program checks plus an authenticated protocol probe. The strict managed CLI retains its fail-closed result. The Tauri lifecycle adapter and commands use that attach path for reads/effects and expose update status; `main.tsx` shows the persistent pending banner while loading the old service. `run-controls.tsx` hides Finish during an unresolved pause and explains the safe resume-then-finish path. The disposable upgrade script checks both strict deferral and recovery attach. ADR 0029, Tauri README, and the upgrade validation describe the boundary.

Verification: read-only SQLite and authenticated socket inspections found two active, idle runs (`790434c4` paused unknown after one cancelled attempt; `559a9a59` awaiting approval after five succeeded attempts), zero running attempts, zero unfinished receipts, and zero unfinished cleanup jobs. The prior disposable UI fixture had been removed. `cargo check -p hermetic-service-supervision`, `cargo test -p hermetic-service-supervision --locked`, `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, `cargo fmt --all -- --check`, `sh -n scripts/test-tauri-managed-upgrade.sh`, and `git diff --check` passed. The disposable managed-upgrade fixture passed outside the sandbox, including strict deferral, operator attach to the verified old helper, switch after blockers clear, rollback, and tamper refusal. The rebuilt app's read-only account CLI reported `operator service available; update pending`; packaged UI inspection showed six projects, the pending banner, and the first blocked run's Continue automated run control while connected to the old helper. No real run was resumed or finished, so the account's service update has not yet happened.

Next action: the operator decides whether to Finish the two idle active runs, leaving any remaining steps unattempted. The app will then recheck and update the helper. Do not treat this pending account switch as an implementation failure or as a disposable test-root conflict.

### TAURI-066 — 2026-12-02T04:18:08Z — clarify run termination controls

Objective: make the between-step path for stopping a run explicit and prevent the Terminate shell control from submitting an intent the engine rejects while idle.

Status: complete in local bundle and disposable UI.

The idle Terminate shell control had no visible effect in the packaged fixture. The engine requires a running attempt for termination and force kill; it previously appended request events before rejecting an idle request. Finish is the between-step path, but the controller rejected it after a failed step because failure pause clears its ordinary ready flag. Steps now offers Finish for an active, idle, ready shell (with manual input off); it closes a confirmed idle shell after a failed step too, leaving later steps unattempted. Terminate and Force kill are shown only during an active step and use in-app confirmation. Terminate is labeled for its actual SIGTERM target, the foreground job. Engine validation now precedes termination request events.

Validation: `cargo test -p hermetic-engine --test execution_engine` passed 14 tests, including idle finish after failure and rejected idle termination with no false events. `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, `cargo fmt --all -- --check`, `sh -n scripts/run-tauri-observation-fixture.sh`, and `git diff --check` passed. In disposable packaged fixtures, Finish completed an idle run, the termination dialog Cancel preserved a running attempt, confirmed SIGTERM was accepted but did not stop the waiting synthetic command, and Force kill interrupted the run and closed the live terminal. Both fixture roots were removed. Details are in [Steps validation](docs/validation/tauri-steps-workflow.md#run-ending-controls--2-december-2026).

### TAURI-065 — 2026-11-29T05:58:00Z — hide existing snapshots in Steps

Objective: remove the Existing snapshots section from Steps while retaining snapshot inspection and revocation in Run History.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: scope the shared result panel's existing-snapshot section by view, update README and validation, format and rebuild the Tauri app, and check both tabs in a disposable packaged fixture. The release and export controls will remain in Steps.

Decision and changes: `main.tsx` passes the Steps/Run history view choice to the shared `ResultControls`. `result-controls.tsx` renders the Existing snapshots list, refresh action, selector, and revocation dialog only for Run history, while disclosure preview/release and Markdown export remain in both tabs. The Tauri README and result validation describe the placement. No Rust service or result contract changed.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, Steps showed disclosure and export without Existing snapshots while active and after finishing. Run history showed Existing snapshots, Refresh result state, and Snapshot to revoke. The fixture exited with code 130 and its temporary root was removed. See [result validation](docs/validation/tauri-result-disclosure-export.md#existing-snapshots-in-run-history--29-november-2026).

Limitations and next action: no snapshot release or revocation was exercised in this placement check; prior packaged result validation covers those effects. Linux and Windows UI were not tested. Continue operator UI review.


### TAURI-064 — 2026-11-29T05:44:05Z — finished-run retained output in Steps

Objective: present Retained output in Steps with the same closed, paged disclosure as Run History after Finish run closes the live terminal.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: remove the Steps-only 64 KiB tail control, mount the existing historical disclosure for finished Steps runs, retain the Run History behavior, update README and validation, format and rebuild the app, and inspect the active-to-finished transition with a disposable fixture. No Rust protocol change is planned.

Decision and changes: `main.tsx` removes the Steps-only 64 KiB tail component and mounts `HistoricalTranscript` for Steps only when the run lifecycle is `finished` and `finished_at` is set. Run history continues to show that disclosure for terminal runs. The existing live-terminal condition closes it when `finished_at` is set. `run-observations.css` drops styles used only by the removed tail button. The Tauri README and Steps/historical-output validation describe the behavior. No Rust service or capture contract changed.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged disposable result fixture, Steps showed a live terminal without Retained output while active. After **Finish run**, the terminal was gone and a closed Retained output disclosure appeared. Opening it showed all 184 retained bytes and the known fixture line; closing it removed the output body. The fixture exited with code 130 and its temporary root was removed. See [Steps validation](docs/validation/tauri-steps-workflow.md#finished-run-retained-output-in-steps--29-november-2026).

Limitations and next action: the packaged check covered the active-to-finished transition, not an interrupted run. The final timestamp guard was rebuilt but not reopened in the fixture; the checked finished run had a timestamp. Run history behavior is unchanged. Linux and Windows UI were not tested. Continue operator UI review.


### TAURI-063 — 2026-11-29T05:23:09Z — hide active separate-run shortcut

Objective: stop presenting a shortcut to start a separate run when the selected run is active, while retaining the completed-run Run again workflow.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: change the Steps summary button and guidance for active runs, update the Tauri README and Steps validation, format and rebuild the app, and inspect an active disposable run. This is a UI-only slice; the service's concurrent-run contract is unchanged.

Decision and changes: `approval-controls.tsx` keeps the active run ID and lifecycle in the Steps summary but hides its separate-run button and copy-settings guidance. Finished and interrupted runs retain the Run again button, which still copies editable settings for review. `apps/tauri/README.md` and `docs/validation/tauri-steps-workflow.md` describe the resulting UI. No Rust or operator service behavior changed.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. The packaged disposable result fixture showed an active run on Steps without **Start separate run…**; after **Finish run**, **Run again as new run…** appeared. The fixture exited with code 130 and removed its temporary root.

Limitations and next action: this removes the active-run shortcut only. The preparation form and service still permit an explicitly prepared additional run; no one-run-per-runbook invariant was added. Continue operator UI review.


### TAURI-062 — 2026-11-29T04:56:15Z — confirm snapshot revocation

Objective: replace the exact-snapshot checkbox gate with the same explicit confirmation workflow used for MCP client revocation.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: reuse the accessible in-app confirmation dialog pattern, identify the selected snapshot and revocation effect in that dialog, keep the existing idempotent result request path, format and rebuild the Tauri app, and exercise cancel and confirm with a disposable snapshot.

Decision and changes: `result-controls.tsx` now opens a focused, keyboard-dismissable confirmation dialog with full snapshot and client IDs after the Revoke button is pressed. The old checkbox and its local state were removed. The confirm action checks that the same active snapshot remains selected, then uses the existing idempotent `revoke_disclosure` effect. `result-controls.css` gives the button the danger style, and `client-confirmation.css` keeps the shared action layout when the dialog is rendered from result controls. The Tauri README and result validation describe the operator flow. No backend contract changed.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged disposable result fixture, a synthetic run was finished and its completed attempt released as snapshot `5cd92452-944e-4e67-aeb1-8b38b152464f`. Choosing it showed the Revoke button without a checkbox. The dialog showed the full snapshot and client IDs. Cancel preserved the available snapshot; reopening and confirming changed it to revoked and reset the selection. The fixture exited with code 130 and its temporary root was removed. See [result validation](docs/validation/tauri-result-disclosure-export.md#snapshot-revocation-confirmation--29-november-2026).

Limitations and next action: the packaged UI check used Run history; Steps mounts the same result component but was not separately exercised. Linux and Windows UI were not tested. Continue operator UI review.


### TAURI-061 — 2026-11-29T04:49:27Z — compact disclosure selection

Objective: add a Select all checkbox and group completed attempts more tightly in the disclosure section.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: keep per-attempt selection and preview invalidation, add all/partial selection state, style the attempt rows as a compact group, format and rebuild, and verify in a packaged disposable result fixture.

Decision and changes: `result-controls.tsx` groups completed attempt checkboxes under Select all with a selected count. The checkbox selects or clears every completed attempt, reflects full selection, and shows an indeterminate state for partial selection. Existing individual selection and preview invalidation remain. `result-controls.css` gives the group a compact border and tighter row spacing. The README and result validation describe the UI. No Rust service or disclosure contract change.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture with one completed attempt, Select all changed 0 of 1 to 1 of 1, checked the attempt, and enabled preview; clearing it restored 0 of 1 and disabled preview. The group was visually inspected. The fixture was interrupted (exit 130) and its temporary root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: the packaged check used one completed attempt, so a multi-attempt partial state was not visually exercised. Linux and Windows UI were not tested. Continue operator UI review.

### TAURI-060 — 2026-11-29T04:44:23Z — separate result section

Objective: present Results: release and export as its own visible section below the run detail and adjacent observation disclosures.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: move the existing result panel outside the run-detail card, give it a matching standalone container, format and rebuild, and verify packaged Run history layout without changing its effects.

Decision and changes: `main.tsx` renders `ResultControls` as a sibling section below the run-detail card in both Steps and Run history. `result-controls.css` gives the outer result section its own border, background, and padding while keeping the existing inner disclosure and export controls. The README and result validation describe the visual separation. No result effect, Rust service, or data-model change.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, the finished Run history view showed Retained output and Event timeline together in the upper card, followed by a separate Results: release and export card. The fixture was interrupted (exit 130) and its temporary root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: this checked layout with the synthetic fixture; result effects were exercised in TAURI-058. Linux and Windows UI were not tested. Continue operator UI review.

### TAURI-059 — 2026-11-29T04:38:06Z — grouped run observations

Objective: keep Retained output and Event timeline together in the run detail instead of separating them with release and export controls.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: move the shared result panel below the two observation disclosures, format and rebuild the packaged app, and verify Run history layout with a disposable finished run.

Decision and changes: `main.tsx` now renders Retained output, Event timeline, then `ResultControls` in the shared run detail. The order applies to Run history and Steps; no behavior, service contract, or data model changed. The README and result validation describe the layout.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, Run history showed both closed observation summaries adjacent and above the result panel after the synthetic run was finished. The fixture was interrupted (exit 130) and its temporary root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: this was a layout check; result effects were previously exercised in TAURI-058. Linux and Windows UI were not tested. Continue operator UI review.

### TAURI-058 — 2026-11-29T04:26:56Z — result actions in Run history

Objective: let an operator release and revoke client-bound snapshots and create a Markdown export from a selected historical run, without using an Open in Steps route.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: mount the existing result controls in Run history for terminal runs, retain all Steps controls as requested, remove the redundant navigation, update documentation, format, rebuild, and verify the packaged UI with a disposable result fixture.

Decision and changes: `main.tsx` mounts the existing `ResultControls` for both Steps and Run history. Run history only lists terminal runs, so its selected record now offers the same fixed disclosure, existing snapshot revocation, and Markdown preview/write path without adding execution controls. The Open in Steps callout and its unused CSS were removed. The Tauri README and result validation describe the UI. No Rust service, schema, or authorization boundary changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS; `git diff --check` passed. In the packaged disposable result fixture, Steps still showed its result controls. After Finish, Run history showed the completed attempt and destination with no Open in Steps button. From Run history, the fixture step snapshot was previewed, released, and revoked; the record visibly changed from available to revoked. The portable Markdown was previewed and written under the fixture root; its on-disk SHA-256 matched the preview and its mode was `0600`. The fixture was interrupted (exit 130) and its root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: the UI check used the known synthetic fixture run and paired fixture client. Linux and Windows UI were not tested. Continue local operator UI review and the remaining public-release gates.

### TAURI-057 — 2026-11-29T03:45:30Z — retained output disclosure

Objective: replace Run history's Show/Hide retained-output button with a closed-by-default disclosure matching the Event timeline.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: reuse the native summary pattern and styling, load paged output only after opening, clear it on closing, format, rebuild, and verify in a packaged disposable result fixture.

Decision and changes: `main.tsx` renders Run history's retained output in a native `details` element with the same summary class and closed initial state as Event timeline. Opening the summary starts the first bounded page read; closing clears decoded text and invalidates pending reads. The component is keyed by run ID so a new historical selection starts closed. `run-observations.css` shares the disclosure arrow, border, and open-state treatment. The README, ADR 0033, and historical-output validation now describe the disclosure. The Steps tail remains as before. No Rust, protocol, or schema change.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed from `apps/tauri` on arm64 macOS. In a packaged disposable result fixture, Run history showed the retained summary closed with no output body. Opening it loaded all 184 bytes; closing removed the body and restored the closed summary. The fixture was interrupted (exit 130) and its temporary root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: the previous multi-page backend and scroll validation still applies; this slice tested the disclosure with a short synthetic capture. Linux and Windows UI were not tested. Continue local operator UI review.

### TAURI-056 — 2026-11-29T03:03:00Z — complete historical retained output

Objective: make every retained byte of a finished or interrupted run available in Run history through a scrollable Show/Hide output view.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: add a bounded masked transcript page read, incrementally load historical pages as the operator scrolls, keep the existing tail view for Steps, update UI and protocol documentation, and verify the packaged macOS flow with disposable capture.

Decision and changes: `capture.rs` reads authenticated raw ranges bounded to 192 KiB; `masking.rs` masks tokens whose raw positions belong to the requested page, using context for split secrets. `lib.rs` resolves the run's masking values and exposes fixed 32 KiB pages; `operator_service.rs` and the Tauri Rust allowlist add the operator-only `masked_transcript_page` read without opening the legacy unbounded socket read. `main.tsx` gives Run history a Show/Hide retained-output view that loads pages at the scroll bottom, incrementally decodes UTF-8, renders control characters visibly, and clears local text on hide. Steps keeps its 64 KiB tail. The result fixture gained `--long-output`; README, service protocol, ADR 0033, and validation describe the boundary. No schema change or MCP disclosure authority was added.

Verification: Rust unit, secure-capture range and multi-page, and authenticated socket tests passed as listed in [historical output validation](docs/validation/tauri-historical-retained-output.md). `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged short fixture, Run history showed all 184 captured bytes and hid them on request. In the packaged long fixture, scrolling advanced the visible loaded count from 32,768 to all 50,169 bytes. Both fixture roots were removed after exit 130. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: only synthetic fixture steps executed. The webview accumulates decoded text as the operator scrolls, so very large captures would benefit from page virtualization. Linux and Windows UI were not tested. Continue local operator UI review, then the remaining public-release gates.

### TAURI-055 — 2026-11-29T02:55:47Z — collapsible event timeline

Objective: make run event timelines in Steps and Run history expandable and closed by default.

Status: complete in the local unsigned macOS bundle and disposable UI.

Planned scope: use an accessible native disclosure container, preserve the latest event sequence in its summary and the existing bounded event list inside, rebuild, and verify the packaged UI.

Decision and changes: the shared `RunObservations` event list now sits in a native `details` disclosure with no initial `open` state. Its summary keeps the latest event sequence visible; existing bounded rows and the older-events notice appear when expanded. `run-observations.css` styles the disclosure, focus state, and event rows. The Tauri README and timeline validation describe the UI. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In a packaged disposable result fixture, Steps began with its timeline closed at event #8. Expanding showed events #1–8; collapsing hid them. Finishing the fixture run advanced the closed summary to #11. Run history then displayed the finished run with its timeline closed at #11. The fixture was interrupted (exit 130) and its temporary root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: only the fixture's known synthetic step executed. Linux and Windows UI were not tested. Continue operator UI review in the local bundle.

### TAURI-054 — 2026-11-29T02:44:28Z — bounded Cleanup run list

Objective: show at most five run rows at once in Cleanup and select the first run when entering the tab so its plan controls appear below.

Status: complete in the local unsigned macOS bundle and disposable UI.

Decision and changes: `main.tsx` gives Cleanup the same conditional five-row scroll viewport used by Run history, while retaining all run lifecycles in its list. Tab entry selects the first run; a derived cleanup run ID falls back to the first row if data arrives later or a stale selection disappears. The row highlight and `RetentionControls` use that same ID. The Cleanup heading and instruction now match the automatic selection. `runbook-tabs.css` reuses the 44-pixel row and scroll treatment. `retention-controls.tsx` shows a loading message until the selected run lookup finishes, avoiding a transient false missing-run message. The Tauri README and retention validation describe the behavior. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS after the final edit. `git diff --check` passed. In a packaged disposable seven-run result fixture, Cleanup initially showed five rows with a scrollbar and selected the first. Scrolling exposed the final two, selecting the oldest changed the cleanup panel's run ID, and leaving/reentering selected the first again. The fixture was interrupted (exit 130), and its temporary root was removed. The final loading-message edit was build-checked but not separately UI-tested. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: no cleanup plan or deletion was submitted in this layout check. Linux and Windows UI were not tested. Continue operator UI review in the local bundle.

### TAURI-053 — 2026-11-29T02:19:54Z — active runs on Steps

Objective: make Steps the place to find prepared and active runs, with Run history limited to finished and interrupted runs.

Status: complete in the local unsigned macOS bundle and disposable UI.

Decision and changes: `main.tsx` separates runbook runs by terminal lifecycle. Steps lists all created, active, and finishing runs across versions in a bounded chooser, prioritizes active/finishing runs ahead of prepared runs, and shows the preferred run for the inspected version by default. Run history counts and lists only finished and interrupted runs. Its detail no longer mounts live terminal or result actions; **Open in Steps** selects the exact historical version/run for disclosure and export. Cleanup still lists all runs because planning depends on their actual state. `runbook-tabs.css`, the Tauri README, and Run history validation describe the UI. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS after the final priority change. `git diff --check` passed. In a packaged disposable seven-run fixture, Steps listed one active and six prepared runs while Run history was empty. The active run's controls worked from Steps; finishing it added one historical row. History displayed read-only details, and **Open in Steps** reached that run's result actions. A second packaged pass confirmed the active run was first and selected by default, ahead of newer prepared runs. Both fixtures were interrupted (exit 130) and their temporary roots were removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: only the known synthetic fixture step ran; no normal-account runbook was touched. Linux and Windows UI were not tested. Continue operator UI review in the local bundle.

### TAURI-052 — 2026-11-29T02:05:53Z — move run controls out of history

Objective: remove the Operator controls section from Run history while keeping active run management on Steps.

Status: complete in the local unsigned macOS bundle and disposable UI.

Decision and changes: `main.tsx` makes shared run observations render `RunControls` only in Steps. Run history retains status, attempts, terminal output, retained output, results, and timeline; nonterminal run details provide **Open in Steps**, selecting that exact version and run. Its terminal input is disabled. `run-observations.css` styles the route. The Tauri README and Run history validation describe the new division. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS. In a disposable packaged result fixture with one active synthetic run, Run history had no Operator controls and showed **Open in Steps**; that action opened the same run on Steps with Operator controls and Finish visible. The fixture was interrupted (exit 130), and its temporary root was removed. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: Run history still displays live terminal and result actions, although its terminal input is read-only. Those remaining active/result surfaces can move to Steps in later slices. Linux and Windows UI were not tested.

### TAURI-051 — 2026-11-29T02:00:25Z — initial Run history selection

Objective: automatically select the first visible Run history row on entry so its details appear below the list.

Status: complete in the local unsigned macOS bundle and disposable UI.

Decision and changes: `main.tsx` selects the first runbook run when entering Run history. A derived history run ID falls back to the first row when the list loads after entry or the prior selection is no longer in this runbook; the row highlight and detail panel use that same ID. Explicit row selection lasts until the next entry. The Tauri README and Run history validation record this behavior. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS. In the packaged disposable seven-run fixture, entering Run history highlighted the first row and displayed its details below; selecting the second row changed the details; returning from Steps reselected the first row. The fixture was interrupted (exit 130), and its temporary root was removed. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: delayed run-list loading is handled by the derived selection but was not separately forced in UI testing. Linux and Windows UI were not tested. Continue the planned migration of active-run controls from Run history to Steps when requested.

### TAURI-050 — 2026-11-29T01:55:38Z — bounded Run history list

Objective: keep historical runs in a scrollable five-row area when the selected runbook has more than five runs, while leaving the chosen run's details below the list.

Status: complete in the local unsigned macOS bundle and disposable UI.

Decision and changes: `main.tsx` gives only the Run history list a conditional scroll class and keyboard-focusable labeled region when the count exceeds five. `runbook-tabs.css` sets consistent 44-pixel history rows and a five-row viewport; selected-run details stay outside the scroll area. The Cleanup list remains uncapped. `scripts/run-tauri-result-fixture.sh --history` creates six extra prepared run records for repeatable UI validation. The Tauri README and `docs/validation/tauri-run-history-scroll.md` describe behavior and evidence.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS. `sh -n scripts/run-tauri-result-fixture.sh` and `git diff --check` passed. A sandboxed fixture launch could not register its temporary launch agent; the approved retry succeeded. In the packaged seven-run fixture, five rows were visible at once, scrolling exposed the last two rows, and selecting an older run displayed details below the fixed-height list. The fixture was interrupted (exit 130) and its temporary root was removed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: this is a macOS layout check; Linux and Windows UI were not tested. Continue the planned migration of active-run controls from Run history to Steps when requested.

### TAURI-049 — 2026-11-29T01:41:42Z — run again from Steps

Objective: let operators find the latest run and start a separate run from Steps without going through Run history.

Status: complete in the local unsigned macOS bundle and disposable UI.

Decision and changes: `main.tsx` derives the latest run for the inspected version when no run is explicitly selected, so returning to a runbook shows its current run on Steps. A deliberate Run again selection suppresses that fallback until a new run is prepared or the runbook is selected again. `approval-controls.tsx` puts the action in a top Steps summary, restores all step selections, copies the prior cwd, timeout, and private-home settings for review, and selects the prior environment only when its revision remains current. The action scrolls to preparation and still requires separate preparation and approval. `run-controls.tsx` no longer offers restart in Run history; its other live controls remain for a later UI slice. `steps-workflow.css`, the Tauri README, and Steps validation describe the behavior. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS. In the first disposable packaged result fixture, Steps showed the synthetic active run without a Run history visit, Finish changed the top action to Run again, that action restored 1 of 1 available steps, selecting the runbook again restored the latest finished run, and Run history had no restart control. In a second packaged fixture, Start separate run copied the previous cwd, retained the matching environment, restored all steps, and scrolled to the editable preparation form. Neither fixture prepared or approved a second run. Both were interrupted (exit 130) and removed their temporary roots. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations and next action: Run history still hosts active-run controls and observations; moving those entirely to Steps remains a separate UI slice. Linux and Windows UI were not tested. Continue that migration when requested.

### TAURI-048 — 2026-11-29T01:33:50Z — repeat steps guidance

Objective: explain why Steps cannot approve an already attempted step in the same run and make a new run discoverable after completion.

Status: complete.

Decision and changes: preserve the Rust one-attempt-per-step approval boundary and failure-only retry. `approval-controls.tsx` explains exhausted selection and offers **Prepare another run from this version**, which clears the selected old run. `run-controls.tsx` exposes **Run again as new run…** after finish or interruption and shows terminal lifecycle without the stale stored advancement. `apps/tauri/README.md` describes the operator paths, and `docs/validation/tauri-steps-workflow.md` records packaged UI evidence. No service contract changed.

Verification: `npm run format` and `npm run format:check` passed. The packaged `npm run tauri build -- --bundles app` completed on arm64 macOS. In a disposable packaged result fixture, finishing the one-step synthetic run showed 0 of 0 available and the attempted-step explanation; choosing the new-run action restored 1 of 1 selected. The fixture was interrupted (exit 130) and its temporary root was removed. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: no second run was prepared or executed in this pass. The tested fixture used synthetic output only; no normal-account runbook was executed.

### TAURI-047 — 2026-11-29T01:21:28Z — environment selection contrast

Objective: make the selected environment row lighter than its peers, matching the sidebar's current-item treatment.

Status: complete in the local bundle and UI.

Planned scope: correct the CSS cascade for environment list buttons, apply a lighter selected background and text, rebuild the Tauri frontend, and inspect the packaged panel.

Finding and change: `.environment-panel button` appeared after `.environment-list button` with equal specificity, overriding the unselected row's darker background while the more-specific selected row kept its old color. `environment-controls.css` now gives list buttons a stronger selector, keeps unselected rows at `#203027`, and uses the sidebar's lighter `#416049` with brighter text for the selected row.

Verification: `npm run tauri build -- --bundles app` and `git diff --check` passed. The rebuilt macOS app showed the selected environment in the lighter treatment on the Project environments panel, visually matching the current sidebar item. No environment data was edited.

### TAURI-046 — 2026-11-29T01:14:24Z — disclosure limit stepper

Objective: give the maximum step output disclosure setting the same minus/plus control pattern as the other Retention size limits.

Status: complete in the packaged disposable UI.

Planned scope: use whole-MiB one-step controls with 1–4 MiB bounds, retain manual entry and the existing Rust validation, format/build the frontend, and inspect the packaged Retention panel.

Decision and changes: `retention-controls.tsx` reuses the existing Retention size-control layout for a dedicated disclosure limit field. Explicit minus/plus buttons move one MiB at a time and disable at 1 and 4 MiB; text entry and the Rust validation remain. The Tauri README distinguishes the disclosure limit's binary MiB step from the other policy inputs' decimal MB steps.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In the isolated packaged result fixture, the field loaded at 1 MiB with decrement disabled; plus changed it to 2 and then 4 MiB, where increment disabled. Three decrements returned it to 1 MiB and Save policy disabled again, confirming no setting had been changed. The disposable fixture root was removed. No normal-account policy value was edited.

### TAURI-045 — 2026-11-29T01:12:00Z — Keychain release gate

Objective: document the helper Keychain trust and permission-prompt work required before public distribution.

Status: complete as documentation; the public-release gate remains open.

Plan and decision: place explicit pass criteria beside the existing Tauri signing, notarization, and clean-target work. Keep Keychain as the current store. Prefer stable signed helper identity and a two-build upgrade test before considering a data-protection Keychain migration; make any required approval visible in the app without claiming control over the macOS SecurityAgent window.

Actual changes: the [Tauri backend roadmap](docs/future/tauri-operator-backend.md#public-release-gate-helper-keychain-identity-and-prompts) now lists the signing, clean-account, retained-data, prompt, and rollback checks. The [Tauri README](apps/tauri/README.md) identifies the gate in release status. No implementation or credential changes were made.

Verification: reviewed the current Keychain adapter and helper signing status; the development helper is ad hoc signed with no Team ID and uses the default file-based Keychain. The new documentation is consistent with [Apple's macOS Keychain technote](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains) and [ACL guidance](https://developer.apple.com/documentation/security/access-control-lists). `git diff --check` passed. The earlier hidden-dialog hypothesis remains unproven; signed-build and prompt tests remain not run.

### TAURI-044 — 2026-11-29T01:03:13Z — development helper startup investigation

Objective: diagnose and repair the blank development app and the schema 12 helper startup timeout without losing the prepared run or captured history.

Status: complete on the development account and disposable fixture.

Planned scope: inspect the packaged app, launch agent, new helper startup, and migration on a safe database copy; fix the identified failure, add focused regression coverage, rebuild, and verify the development account update and UI.

Observation: the initial packaged UI showed zero projects and “Local service connected” while its first projects read was pending. A later inspection showed all six projects. The development database had reached schema 12 with the new helper running; run `790434c4` remained `created/awaiting_approval`. The previous command-line upgrade had timed out after eight seconds and rolled back, but a subsequent app launch successfully upgraded. This supports a startup timing issue; Keychain access appears in startup logs, though a specific delay source is not proven.

Decision: allow 30 seconds for a freshly installed helper to become ready, and show “Connecting to operator service…” and “Loading projects…” until the first projects read settles. This avoids presenting a pending read as an empty account or a confirmed connection.

Actual changes: `hermetic-service-supervision/src/lib.rs` increases the helper readiness window from 8 to 30 seconds; `apps/tauri/src/main.tsx` tracks the first projects read and shows loading text until it settles. No data or run state was changed by the UI patch.

Verification: `cargo test -p hermetic-service-supervision --locked`, `cargo fmt --all`, `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. The disposable managed-upgrade fixture passed fresh install, defer, switch, rollback, tamper refusal, and repeat attach. The rebuilt bundle's `--ensure-service-managed` path switched the development account to helper digest `784c52ca9ee39415cd09f6fa` and returned `operator service ready`. Read-only checks found schema 12, a 1 MiB application disclosure default, six projects, and run `790434c4` still `created/awaiting_approval` at revision 0. The packaged UI visibly showed loading feedback, then all six projects and “Local service connected.” No runbook command was approved or executed.

Limit: the initial startup delay's exact source is unproven; the earlier helper reached Keychain access before the eight-second timeout. This change gives first startup more time and represents pending state honestly. It does not remove the guarded rollback if the helper fails to become ready within 30 seconds.

### TAURI-043 — 2026-11-29T00:39:13Z — application-wide disclosure limit

Objective: correct the scope of the step-output disclosure limit from per-project to application-wide and place it beside the other limits in Retention.

Status: complete in code, the packaged bundle, and disposable fixtures. The development account remains on schema 11 after a guarded helper startup timeout and successful rollback.

Planned scope: migrate the setting into the singleton retention policy, remove the project editor/API, enforce one shared value for all projects, update the Retention UI and result preview text, rebuild, and verify migration and packaged behavior.

Decision and rationale: [ADR 0032](docs/decisions/0032-application-disclosure-limit.md) places the one-to-four MiB whole-MiB value in the application retention singleton. Schema 12 defaults the global value to one MiB and drops the development-only project table; any project-specific value is deliberately not promoted globally because that would widen release for other projects. The six MiB complete-snapshot bound and encrypted capture store are unchanged.

Actual changes: the engine reads and validates the singleton field for every preview and release, and the preview digest binds it. The operator and Tauri adapters use the existing retention read/effect commands. The project result command and editor were removed. Management → Retention edits the limit; the run disclosure panel displays the shared value. Repository, engine, agent, managed-upgrade fixture, Tauri README, ADR, and validation documentation now target schema 12.

Verification: `cargo test -p hermetic-core -p hermetic-engine -p hermetic-agent --locked`, the repeated disclosure/retention integration test with zero, over-four-MiB, nonwhole-MiB, and stale-preview checks, `cargo fmt --all`, `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. The isolated managed-upgrade fixture passed fresh install, upgrade, defer, rollback, tamper refusal, and repeat attach at schema 12. The packaged result fixture loaded 1 MiB under Retention, saved 2 MiB, and displayed the same 2 MiB on its run disclosure panel; the disposable fixture root was removed.

Development-account limit: an attempted guarded update of the real helper timed out waiting for the new service socket and automatically restored the prior helper and schema 11 database. The prepared run `790434c4` remains `created/awaiting_approval`; no real disclosure value was changed. The new helper reached a Keychain lookup in launchd logs, but the exact startup blocker is not established. The application should not be considered upgraded on that account until the helper can start and schema 12 is verified.

### TAURI-042 — 2026-11-29T00:24:36Z — project disclosure output limit

Objective: replace the fixed one MiB per-attempt disclosure limit with a project setting shown in Tauri Project settings.

Status: complete in the local macOS bundle, disposable UI, and same-account migration.

Planned scope: add a revisioned project result setting and schema migration, enforce it in the Rust disclosure engine, expose typed operator reads/effects and a Tauri editor, reflect the saved limit in result disclosure, and verify migration, bounds, preview/release, and packaged UI.

Decision and rationale: [ADR 0031](docs/decisions/0031-project-result-disclosure-limit.md) makes the full-attempt disclosure bound a revisioned project setting, default 1 MiB and editable in whole MiB increments through 4 MiB. It applies to future previews for existing and new runs, independently of the encrypted capture store's 1 GiB per-run default. The complete snapshot ceiling rises to 6 MiB under the existing 8 MiB operator response limit. The preview digest binds the saved limit so a change requires a fresh preview before release.

Actual changes: schema 11 adds `project_result_settings`; repository, engine, agent, capture, environment, and receipt schema checks now expect it. `project_result_settings.rs` validates, loads, and revision-checks the project value. `disclosure.rs` enforces it, reports the configured value on rejection, and binds it into preview digests. The operator service and Tauri Rust adapter expose typed read/effect requests. `result-settings-controls.tsx` and CSS add the Project settings editor; `main.tsx` routes it, and `result-controls.tsx` displays the saved limit alongside full-attempt disclosure. The managed-upgrade fixture expects schema 11; the Tauri README and result validation describe the behavior.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and the full `cargo test -p hermetic-core -p hermetic-engine -p hermetic-agent --locked` suite passed. The first broad pass found a migration test still expecting schema 9; its expected version was corrected to 11 and the repeat pass succeeded. Engine tests covered project isolation, stale revisions, 1–4 MiB bounds, exact byte boundary checks, and stale preview rejection after a settings change. The packaged disposable result fixture loaded 1 MiB, saved/reloaded 2 MiB, and showed 2 MiB on the selected run's disclosure panel; its app and runtime root were removed. `sh scripts/test-tauri-managed-upgrade.sh` passed against schema 11 in disposable roots. The current-account service migrated from schema 10 to 11 with its private backup; helper `3fba96f84a3c596299fad7f8` loaded, and run `790434c4` remained prepared/unapproved with revision 0 and no attempts. The rebuilt current-account app showed Local service connected and the new setting at the default 1 MiB. No real project setting was changed.

Limit: a first large-output PTY fixture overran the bounded capture queue and failed closed before one MiB was durably captured; it cannot prove successful multi-MiB disclosure. Exact bound and stale-preview tests cover the new enforcement, while the packaged fixture covers editor persistence and display. Larger-than-4-MiB full attempts and larger-than-6-MiB snapshots remain withheld by design.

### TAURI-041 — 2026-11-29T00:11:46Z — prepared run blocking update

Objective: resolve the reported Service update pending state for run `790434c4` without approving, executing, or discarding the prepared run.

Status: complete on the development account and disposable fixture.

Observed state: the normal runtime database has one `created/awaiting_approval` run at revision 0 with no approvals, attempts, or active shell; receipt and cleanup blockers are zero. The current quiescence query treats all nonterminal lifecycles as unsafe to carry across a helper switch.

Planned scope: distinguish inert prepared runs from started or unresolved runs in the update guard, add a fixture proving preservation and active-run deferral, rebuild the app, and verify the normal-account update and prepared-run state.

Decision and rationale: `create_run` persists `created/awaiting_approval` before any shell starts; `create_approval` inserts the approval and first attempt and moves the run to `starting` atomically. The supervisor now permits only untouched `created` runs to cross a helper update. Started runs, anomalous `created` runs with approval or attempt rows, unfinished effect receipts, and unfinished cleanup jobs still defer it. [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md) records the amended rule.

Actual changes: `crates/hermetic-service-supervision/src/upgrade.rs` narrows both blocker count and first-blocker queries. `scripts/upgrade-tauri-macos-service.sh` uses the same predicate. `scripts/test-tauri-managed-upgrade.sh` generates an isolated prior-helper app if one is not supplied and asserts a prepared run survives a switch. The Tauri README and [managed-upgrade validation](docs/validation/tauri-app-managed-upgrade.md) explain the behavior.

Verification: the disposable managed-upgrade fixture passed active-run and pending-receipt deferral, prepared-run preservation, rollback, tamper refusal, and repeat attach. `cargo fmt --all -- --check`, `cargo check -p hermetic-service-supervision -p hermetic-engine`, `sh -n scripts/test-tauri-managed-upgrade.sh scripts/upgrade-tauri-macos-service.sh`, and `npm run tauri build -- --bundles app` passed. The rebuilt app's managed path switched the normal account to helper `d240c95d9ffbb7cfdcbdfc51` and retained its private backup. Read-only SQLite inspection confirmed run `790434c4` remains `created/awaiting_approval`, revision 0, with zero approvals and attempts. In the already open packaged app, Retry cleared the pending banner and showed Local service connected with the existing projects. The first direct CLI invocation omitted its required explicit runtime root and exited without changing state; the corrected invocation succeeded. No runbook step was approved or executed. `git diff --check` passed.

### TAURI-040 — 2026-11-29T00:05:17Z — full-attempt disclosure selection

Objective: remove start/end byte choices from Tauri result disclosure and preview/release each selected attempt's complete captured output.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: keep the backend's bounded disclosure contract, send null range offsets for selected attempts, remove obsolete input state and styling, update the operator documentation, then format, build, and validate the packaged flow with a disposable fixture.

Decision and rationale: Tauri always requests the full available transcript for each selected completed attempt by sending null start/end offsets. The backend retains explicit ranges for other clients and keeps its one MiB per-selection and two MiB snapshot limits; an oversized full capture is rejected rather than silently shortened.

Actual changes: `apps/tauri/src/result-controls.tsx` removes byte-input state, validation, and fields and explains full-attempt selection and the size limit; `result-controls.css` removes the unused range grid. `crates/hermetic-engine/src/disclosure.rs` changes the oversize message to describe selected attempt output. `scripts/run-tauri-result-fixture.sh` gives the disposable app its own bundle identity so UI inspection cannot attach to the normal account app. The Tauri README and [result validation](docs/validation/tauri-result-disclosure-export.md) describe the behavior.

Verification: `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, `cargo test -p hermetic-engine --test disclosure_retention --locked` (2 passed), and `sh -n scripts/run-tauri-result-fixture.sh` passed. In the packaged isolated result fixture, selecting the completed attempt exposed no range inputs. Its preview showed `complete: true` with selected and available raw ranges both `18..164`; releasing created an available client-bound snapshot. The fixture app and runtime root were removed after verification. The final backend error-wording change was rebuilt but the packaged UI was not reopened after that text-only change.

Limit: captures over one MiB per attempt or two MiB per snapshot cannot be disclosed whole under current service limits; the Tauri UI now has no excerpt fallback. This is a conscious size boundary for this slice.

### TAURI-039 — 2026-11-28T09:11:56Z — live run in Steps

Objective: show the live terminal and all run controls in the Steps tab as soon as an approved run starts, without sending the operator to Run history for control.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: reuse the existing run observation, terminal, and run-control components in Steps, remove duplicate Steps controls and the Run history link, build the macOS app, and verify live output and control visibility in a disposable run.

Actual changes: Steps mounts the existing `RunObservations` for its selected active or completed run, keeping the live xterm view, manual-input gate, run actions, attempts, retained output, result controls, and event timeline together. The Steps-only Finish request and Open Run history link were removed. An active run scrolls the Steps view to its run details. The observation fixture now copies the packaged app under a unique temporary bundle identity to separate it from the normal-account app during UI inspection. The README and [Steps validation](docs/validation/tauri-steps-workflow.md) describe the flow.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. In the packaged, isolated `--approval` fixture, review, preparation, and approval stayed in Steps. The active run showed the manual-input gate, Finish, Restart, Terminate, Force kill, attempt outcome, and live terminal. The terminal displayed the synthetic `started` and `finished` output. Finish completed the run in Steps; the terminal ended while retained output and disclosure/export remained there. The disposable fixture and app copy were removed on interruption. `sh -n scripts/run-tauri-observation-fixture.sh` and `git diff --check` passed. No normal-account run was changed.

### TAURI-038 — 2026-11-28T08:59:56Z — blocked managed update

Objective: diagnose the current-account Service update pending state and make the update path actionable without changing an unresolved user run without approval.

Status: complete on the development account and disposable fixture.

Observed state: the normal account remains on schema 9 with one active run in `paused_unknown` after a cancelled first attempt; all effect receipts and cleanup jobs are completed. The old helper is running. The quiescence guard intentionally defers the switch, and Retry only reruns that check. A separate schema-10 migration rollback gap also needs correction before a real account update.

Planned scope: provide precise blocker diagnostics, preserve the old database on a failed schema-changing helper update, validate those paths with disposable fixtures, and reconcile the real run only if the user authorizes that operator action.

Decision and rationale: the active run contained an ended cancelled first attempt and an unattempted second approved step. The user explicitly authorized finishing it. The old service's `resume` intent moves this `paused_unknown` ready run to `awaiting_approval` without dispatching the remaining step; a separate `finish` intent then closes the shell. The upgrade continues only after quiescence is confirmed. The schema-10 migration adds a rollback need, so the supervisor now restores the database backup before reattaching the previous helper after a failed update; [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md) records the amendment.

Actual changes: `crates/hermetic-service-supervision/src/upgrade.rs` reports blocker counts and the first run's short ID/state, and restores the database from the private SQLite backup on failed helper startup after ensuring the new helper is stopped. `scripts/test-tauri-managed-upgrade.sh` simulates a bad helper that changes fixture schema before failing and asserts rollback removes that change. `apps/tauri/README.md`, the ADR, and [validation](docs/validation/tauri-app-managed-upgrade.md) explain Retry and the schema-changing upgrade path. No runbook source or user data was edited.

Verification: read-only inspection of the normal schema-9 database found one `active/paused_unknown` run, zero unfinished receipts, and zero unfinished cleanup jobs. Authenticated socket inspection confirmed run revision 4, ready controller, and one ended attempt. With user approval, `resume` succeeded and the database showed revision 5, `awaiting_approval`, and still one attempt; `finish` succeeded and the database showed `finished`, revision 7, still one attempt, and quiescence counts `0/0/0`. `cargo fmt --all -- --check`, `cargo check -p hermetic-service-supervision -p hermetic-engine`, and `npm run tauri build -- --bundles app` passed. `sh scripts/test-tauri-managed-upgrade.sh` passed outside the sandbox (the sandboxed first attempt could not register with launchd), including deferred, successful, schema-changing failed, rollback, tamper, and repeat-attach cases. The normal service then upgraded to schema 10, loaded the new helper, retained a private backup, and the packaged app displayed Local service connected with existing projects. An initial direct CLI invocation lacked the required explicit runtime-root variable and made no state change; the corrected invocation succeeded. `git diff --check` passed.

Limitations: this validates one same-account macOS migration and the disposable rollback fixture. It does not establish clean-account installation, signing, notarization, or future schema compatibility. The completed run retains its cancelled first attempt; its second approved step was not run.

Next action: continue normal Tauri UI validation and release preparation on the new schema; future helper schema changes need corresponding rollback fixtures.

### TAURI-037 — 2026-11-28T08:32:20Z — project Shell settings

Objective: save tool search paths and host passthrough names as project settings, remove their editors from run preparation, and add examples to the settings fields.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: add durable project-scoped settings through the operator-only service, load them for each new run, keep the immutable prepared-run summary visible, add the sidebar editor with placeholders, format and build, and verify persistence and run snapshot behavior with a disposable fixture.

Decision and rationale: [ADR 0030](docs/decisions/0030-project-shell-settings.md) makes these lists project-scoped, revisioned defaults for new runs. The service derives the project from the immutable version at preparation, checks the revision, and copies saved lists into the existing immutable run settings. Legacy operator requests may still supply lists directly; the Tauri form uses the project revision. The editor includes examples as placeholders only.

Actual changes: migration `0010_project_shell_settings.sql` and the shared schema checks add durable project settings. `operator_service.rs` reads, validates, updates, and resolves those settings for version-bound preparation; its focused test covers persistence, project isolation, stale updates, and reserved names. The Tauri Rust command allowlists expose only the operator read and effect. `shell-settings-controls.tsx` and CSS add the project sidebar editor, example placeholders, idempotent save/retry, and refresh. `main.tsx` routes to it. `approval-controls.tsx` removes the two editors from preparation, displays saved defaults, sends the expected revision, and continues to show the exact prepared run settings. `operator-effects.ts` updates the typed request. `apps/tauri/README.md` and [validation](docs/validation/tauri-project-shell-settings.md) document the flow.

Verification: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo check -p hermetic-engine -p hermetic-agent`, `cargo test -p hermetic-engine project_shell_settings_tests --lib` (1 passed), `cargo test -p hermetic-engine --test operator_socket` (2 passed), and `cargo test -p hermetic-core` (16 passed) passed on the macOS development host. `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri`. The packaged disposable approval fixture showed the new sidebar item and both example placeholders; saving one existing fixture directory and `SDKROOT` persisted, Steps displayed them, and a newly prepared run's exact settings matched. The fixture was interrupted (exit 130), its temporary root was removed, and `git diff --check` passed.

Limitations: the packaged UI did not race a concurrent settings edit against preparation; the service checks the expected revision and the Rust test rejects stale updates. The migration advances local schema version 9 to 10, so older development binaries need rebuilding. No real host variable values or personal paths were used in validation.

Next action: continue user-directed project settings refinements; signing, notarization, and clean-target release validation remain separate gates.

### TAURI-036 — 2026-11-28T08:20:00Z — single Steps approval flow

Objective: remove the redundant Review & approve tab after preserving its whole-runbook scope and routing Restart to Steps.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: verify the Rust scope semantics, make a full initial Steps selection send whole-runbook approval, remove the old tab and stale navigation copy, build the macOS app, and validate the resulting UI in a disposable fixture.

Decision and rationale: Rust expands `StepSelection::All` to the version's ordered step IDs. Steps now sends `all` only when every version step is selected and none has an attempt. After attempts, it sends the selected remaining IDs, preserving the earlier whole-runbook guard and keeping attempted steps out of another approval.

Actual changes: `apps/tauri/src/approval-controls.tsx` uses one Steps preparation and approval form, displays the whole-runbook meaning of full initial selection, and removes the unused standard-mode radio controls. `apps/tauri/src/main.tsx` removes the Review & approve tab and routes Restart to Steps with the prior run deselected so a fresh run can be prepared. `apps/tauri/src/review-state-action.tsx` and `apps/tauri/src/run-controls.tsx` route unresolved review and restart guidance to Steps. `apps/tauri/README.md` and `docs/validation/tauri-steps-workflow.md` document the resulting flow.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` after the final source change; the build included TypeScript and Vite. In the first packaged `./scripts/run-tauri-observation-fixture.sh --approval`, the tab list omitted Review & approve; all three steps of a prior version were selected and approved, and the disposable SQLite approval recorded `scope=all` with `["inspect","state","verify"]` in order. An initial Restart UI check exposed the prior run selection, which was fixed. In a second freshly built packaged fixture, Restart opened Steps with Select all checked, 1 of 1 available, and no prior run selected. Both fixture roots were removed after deliberate interruption (exit 130). `git diff --check` passed.

Limitations: restart was verified as a fresh preparation form; the second run was not prepared. All actions used disposable synthetic fixture data.

Next action: no further work required for the tab consolidation.

### TAURI-035 — 2026-11-28T08:14:03Z — Private home default off

Objective: leave Private home unchecked when opening Tauri run preparation.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: change the shared preparation form's initial value, format and build the macOS app, and verify a disposable prepared run records `private_home: false` unless explicitly enabled.

Decision and changes: `apps/tauri/src/approval-controls.tsx` initializes the shared Private home checkbox to `false`. The form is used by both Steps and Review & approve, and its existing `prepare_run` request sends the checkbox value. `docs/validation/tauri-steps-workflow.md` records the observation.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri`; the build included TypeScript and Vite. In a packaged `./scripts/run-tauri-observation-fixture.sh --approval`, Private home opened unchecked. After reviewing the disposable version and preparing a run with the fixture cwd, the exact run settings displayed `private home false`. The fixture was interrupted after observation (exit 130), its temporary root was removed, and `git diff --check` passed.

Limitations: this check prepared but did not approve or execute the disposable run. Enabling Private home remains an explicit operator choice.

Next action: no further work required for this default.

### TAURI-034 — 2026-11-28T08:09:13Z — default Steps selection

Objective: open the Steps tab with Select all available steps checked whenever the selected version has unattempted steps.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: initialize Steps selection from the version's ordered steps, keep attempted steps filtered from approval, format and rebuild the macOS app, and verify the initial state in a disposable multi-step fixture.

Decision and changes: `apps/tauri/src/approval-controls.tsx` initializes Steps mode with every ordered step ID selected. The existing available-step filter still excludes prior attempts from the selected approval scope, and a version with no available steps shows an unchecked disabled Select all control. The separate Review & approve tab retains its existing first-step default. `apps/tauri/README.md` and `docs/validation/tauri-steps-workflow.md` record the new default and UI evidence.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host; the Tauri build ran `npm run build` successfully. A disposable packaged `./scripts/run-tauri-observation-fixture.sh --approval` opened with Select all checked and 1 of 1 selected; choosing its three-step prior version showed Select all checked and 3 of 3 selected. The approval button remained disabled without review and preparation. The fixture was intentionally interrupted after observation (exit 130), and its temporary root was removed. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: this increment changed only the initial selection; no run was executed in the new fixture check. The preceding TAURI-033 fixture already exercised approval, execution, finish, and disclosure visibility from Steps.

Next action: no further work required for the default selection; continue user-directed runbook-view refinements.

### TAURI-033 — 2026-11-28T07:53:33Z — steps-first operator workflow

Objective: make Steps the first runbook tab and let operators select steps, prepare and approve a run, then disclose completed results from that tab.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: reuse the existing version-bound review, prepare, approval, and fixed disclosure paths; add Select all and individual step controls to the execution-text cards; show run status and a Run history route; keep review, preparation, approval, and disclosure distinct; format, build, and test the packaged UI with a disposable fixture.

Decision and changes: `apps/tauri/src/main.tsx` puts Steps first and opens it when a runbook is selected. `approval-controls.tsx` reuses the existing operator effect path in a Steps mode: Select all and per-card checkboxes choose only unattempted steps in document order; review and run preparation remain explicit; the bottom approval action dispatches the selected scope and shows live run state. An explicit Finish run action uses the same durable idempotency protocol after execution returns to awaiting approval. Only a finished run reveals the existing fixed disclosure/export component on Steps; Run history remains available for richer lifecycle and terminal controls. `steps-workflow.css` styles selection and run actions. `apps/tauri/README.md` documents the workflow, and `docs/validation/tauri-steps-workflow.md` records the packaged UI checks. No Rust service contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host; the Tauri build ran `npm run build` successfully. `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run` passed (1 test). In disposable packaged `./scripts/run-tauri-observation-fixture.sh --approval` windows, the one-step version opened on Steps, selection toggled correctly, review and preparation succeeded, approval started the step, Finish run completed it, and exact disclosure/export controls appeared with the succeeded attempt. On a three-step fixture version, Select all checked 3 of 3 and clearing one card left 2 of 3. Fixture processes were intentionally interrupted after observation (exit 130), and their temporary roots were removed. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: the fixture had no paired eligible MCP client, so no snapshot was previewed or released from Steps in this pass; the reused result component's client-bound release path has separate validation. Linux and Windows UI were not tested. Selection is local to the current Steps tab instance and resets when that tab is left.

Next action: consider per-step outcome badges and persistence of unapproved step selection across tab switches if operator testing shows a need; continue user-directed runbook-view refinements.

### TAURI-032 — 2026-11-28T07:31:37Z — clickable review state

Objective: let an operator mark the selected immutable runbook version reviewed by clicking its review-state badge in the right inspector.

Status: complete in the local macOS bundle and disposable UI.

Planned scope: use the existing version-bound `mark_reviewed` operator effect and durable pending-key protocol, show clear pending and error states, preserve review/approval separation, format and build the Tauri app, and validate the new interaction where UI access permits.

Decision and changes: `apps/tauri/src/review-state-action.tsx` makes the right-inspector badge an accessible action for an unreviewed, fully loaded selected version. It sends the same `mark_reviewed` request shape as Review & approve, including source and ordered execution hashes; it persists the exact request and idempotency key before dispatch, refuses a new request while one is unresolved, and links to the existing reconciliation controls if needed. A successful reply immediately shows the reviewed state and refreshes the durable version list. `review-state-action.css` adds button, hover, disabled, and status styles. `main.tsx` binds the action to the matching selected version and retains separate approval controls. `apps/tauri/README.md` documents the badge action, and `docs/validation/tauri-review-approval.md` records the packaged UI check.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run` passed (1 test) with stale binding rejection and valid review. In a packaged `./scripts/run-tauri-observation-fixture.sh --approval` window, the unreviewed badge was an actionable button; after inspecting Source and Steps, clicking it changed to disabled Reviewed, and Refresh retained that state and added the version-pill checkmark. The fixture was intentionally interrupted after observation (exit 130); its temporary root was removed. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: the new badge's lost-reply path was not fault-injected in the packaged UI; unresolved requests use the existing durable retry/inspection controls. No real user runbook was reviewed during verification.

Next action: no further work required for this review-state interaction; continue with the next runbook-view change.

### TAURI-031 — 2026-11-28T07:11:22Z — current sidebar item highlight

Objective: subtly lighten the current sidebar item while retaining the selected project, session, and runbook context.

Status: complete in the local macOS bundle; interactive UI inspection pending.

Planned scope: identify the current navigation item from the visible view, style it separately from selected ancestors, format TSX, build the macOS app, and record verification. Preserve existing in-progress sidebar changes.

Decision and changes: `apps/tauri/src/main.tsx` derives one current sidebar item from the management tab, Environments tab, or deepest selected project/session/runbook. Existing `selected` classes still show the navigation ancestry; only the current row also receives `current` and `aria-current="page"`. `apps/tauri/src/sidebar.css` makes the current selected row subtly lighter (`#416049` versus the existing selected `#324a3b`) with slightly brighter text. Existing uncommitted Project settings navigation and README changes were preserved.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: Computer Use still returned `Sky Computer Use native pipe startup failed`, so the exact visual contrast was not inspected in the live app.

Next action: inspect the rebuilt app with a runbook selected, then open Environments; the runbook/session/project ancestry should retain the darker selection while Environments becomes the lighter current row.

### TAURI-030 — 2026-11-28T07:06:42Z — project settings sidebar section

Objective: give the selected project's Environments view its own Project settings section below Runbooks in the scrollable sidebar.

Status: complete in the local macOS bundle; interactive UI inspection pending.

Planned scope: move the existing navigation button without changing its route or project scope, update the Tauri README, format TSX, build the macOS app, and record validation.

Decision and changes: `apps/tauri/src/main.tsx` places the existing Environments button under a new PROJECT SETTINGS heading after Runbooks, inside the independently scrollable project navigation. It remains available only when a project is selected and opens the same project-scoped view. The navigation's accessible label is now Project navigation. `apps/tauri/README.md` records the section order.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: live sidebar inspection was unavailable because Computer Use still reported `Sky Computer Use native pipe startup failed` and browser access unavailable.

Next action: inspect the rebuilt sidebar and confirm Project settings appears below Runbooks and scrolls with the upper navigation while Management stays anchored.

### TAURI-029 — 2026-11-28T06:47:59Z — remove inspector prototype footer

Objective: remove the obsolete Operator prototype section at the bottom of the right inspector.

Status: complete in the local macOS bundle.

Planned scope: remove the footer presentation while preserving the contextual inspector content, format and build the Tauri app, and record the result.

Decision and changes: removed the static `scope-note` footer from `apps/tauri/src/main.tsx`. The right inspector still shows its contextual version metadata or management guidance, and empty space remains below when there is no more content.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: no live UI inspection was performed for this removal. The unused legacy `.scope-note` rule remains in the compact `style.css` source and has no matching element.

Next action: no further work required for this footer removal.

### TAURI-028 — 2026-11-28T06:38:41Z — sidebar app icon brandmark

Objective: replace the Tauri sidebar's text H mark with the existing bundled app icon while preserving its 37 × 37 px footprint and dark-sidebar presentation.

Status: complete in the local macOS bundle; interactive UI inspection pending.

Planned scope: reuse the checked-in icon PNG in the frontend, keep the existing brand alignment and corner radius, format and build the macOS app, and verify the rendered asset where UI access is available. Preserve the unrelated in-progress retention-panel edit.

Decision and changes: `apps/tauri/src/main.tsx` uses the checked-in Tauri application icon as a decorative image beside the Hermetic name. `apps/tauri/src/sidebar.css` gives it the prior 37 × 37 px footprint and 10 px corner radius. The original red seal and warm paper colours were retained; inverting the image would alter the application artwork and reduce its contrast as a recognizable seal. The pre-existing uncommitted change to `retention-controls.tsx` was left intact.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. Vite emitted `dist/assets/icon-B-0ciV0X.png` from the checked-in icon; the rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`. `git diff --check` passed.

Limitations: native UI inspection was unavailable because Computer Use reported `Sky Computer Use native pipe startup failed`. The package build completed, but the icon's appearance in the running app has not been visually checked here.

Next action: inspect the rebuilt sidebar in the app; if the full icon reads too small at 37 px, adjust the visual crop while retaining the outer 37 px footprint.

### TAURI-027 — 2026-11-28T05:57:10Z — optional existing-project grants during pairing

Objective: allow a new MCP installation to pair without access to existing projects so it can create a new project through the established agent workflow.

Status: complete in the local macOS bundle; interactive UI inspection pending.

Planned scope: remove the frontend's nonempty-grants requirement, clarify the pairing copy and button label, reconcile the Tauri README and ADR, format and build the app, and verify the existing zero-grant create-project path.

Decision and changes: `apps/tauri/src/client-controls.tsx` enables pairing whenever the installation name is nonempty and the form is unlocked; checked project IDs remain optional and are sent unchanged. The panel now explains zero-grant pairing and labels the action **Pair installation**. `apps/tauri/README.md` documents that a new client can create a project and receive access to it. `docs/decisions/0022-tauri-mcp-client-management.md` records optional existing-project grants and corrects its stale revocation-checkbox wording. The Rust pairing and project-creation paths already supported this behavior, so no backend change was needed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. `cargo test -p hermetic-engine --test release_validation representative_agent_to_cleanup_release_flow` passed (1 test), including zero-grant pairing followed by project creation. `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Limitations: interactive inspection of the rebuilt panel was unavailable because the native computer-use connection returned `Sky Computer Use native pipe startup failed`. No real MCP client was paired during verification.

Next action: open the rebuilt app and confirm **Pair installation** is enabled after entering a name with no project boxes checked; the paired client should show no existing-project grants and may create its own project.

### TAURI-026 — 2026-11-28T05:47:20Z — MCP revoke confirmation repair

Objective: make the Revoke selected client button reliably present a confirmation step and submit only after the operator confirms.

Status: complete in the local macOS bundle; interactive UI inspection pending.

Planned scope: replace the browser-native confirmation with an in-app accessible dialog, preserve the existing idempotent revoke effect and pending-request guard, format and build the Tauri app, and verify cancel and confirm behavior in a disposable UI if available.

Decision and changes: `apps/tauri/src/client-controls.tsx` now opens a visible, keyboard-accessible in-app confirmation before revoking the selected client; Cancel and Escape close it without sending an effect, and the final Revoke client button alone starts the existing idempotent request. The same in-app confirmation replaces `window.confirm` when clearing an inspected pending client request, so that path can unblock a disabled revoke button. A nearby note explains the pending-request lock. `client-confirmation.css` styles the modal overlay, and the Tauri README records the behavior. The exact revoke effect, credential handling, and service authorization are unchanged. The reported no-op may have been caused by the browser-native confirmation or by an unresolved pending request; the live window was unavailable to distinguish them.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host; `git diff --check` passed. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`. Interactive cancel/confirm testing was not run because the native computer-use connection returned `Sky Computer Use native pipe startup failed`. No real client was revoked during verification.

Next action: quit any running app instance, open the rebuilt bundle, and verify the dialog opens, Cancel/Escape leave the client active, and the final Revoke client action works in a disposable fixture. If the button is disabled, reconcile the pending request shown above it first.



### TAURI-025 — 2026-11-28T05:41:05Z — MCP client setup and revoke flow

Objective: reveal the configuration block automatically after pairing or showing an existing client's configuration, and replace the revoke checkbox with a confirmation dialog.

Status: complete in the local macOS bundle; interactive UI inspection pending.

Planned scope: update the MCP client panel only, keep the existing effect and credential boundaries, format TSX, rebuild the macOS app, and verify the presentation and cancellation path where UI access is available.

Decision and changes: `apps/tauri/src/client-controls.tsx` attaches a ref to the conditional Configuration section and scrolls it into view after a successful configuration read, covering both automatic display after pairing and the Show configuration button. It removes the revoke checkbox; the revoke button now asks for an explicit confirmation naming the selected client and consequences before beginning the existing idempotent revoke effect. The Tauri README describes the behavior. No service, credential, or grant contract changed.

Verification: `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. `git diff --check` passed. The rebuilt bundle is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`. Interactive scrolling and cancellation were not inspected because the native computer-use connection returned `Sky Computer Use native pipe startup failed`. No client was paired or revoked during verification.

Next action: reopen the rebuilt app to inspect Show configuration scrolling and dialog cancellation. Pairing and revocation can be exercised in the disposable environment fixture before release validation.



### TAURI-024 — 2026-11-28T04:51:36Z — app settings and run cleanup navigation

Objective: remove selected-project context from Management, keep Retention there for app-wide policy and pressure, and place per-run cleanup after Review & approve in the runbook tab bar.

Status: complete for the local macOS bundle; interactive UI inspection pending.

Planned scope: decouple MCP client pairing defaults from the selected project, split Retention's settings and cleanup presentations while preserving durable effect recovery, add a run-scoped cleanup tab, update docs, format TypeScript, and verify the frontend and macOS bundle. Backend requests and deletion authority stay unchanged.

Decision and changes: `apps/tauri/src/main.tsx` always shows Management, replaces project breadcrumbs and subtitles with application context in MCP clients and Retention, removes their project-keyed mounting, and adds Cleanup after Review & approve. Cleanup lists only runs for the selected runbook and passes the selected run to the existing Retention flow. `apps/tauri/src/client-controls.tsx` starts new client grants empty rather than preselecting the viewed project; operators still choose exact project grants. `apps/tauri/src/retention-controls.tsx` presents global policy/pressure only in Management and run-specific preview, confirmation, and durable job recovery in Cleanup. It retains the existing effect key and project job storage formats, lets an uncertain cleanup be reconciled from a Cleanup tab in the same project even if the run is no longer listed, and labels the remembered job as project-wide. `runbook-tabs.css` makes the expanded tab bar horizontally scrollable. The Tauri README now describes the navigation and fixture procedures. No Rust service or deletion contract changed.

Verification: `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host; the Tauri build ran the TypeScript check and Vite production build. An earlier standalone `npm run build` and `git diff --check` also passed. The rebuilt bundle is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`. Interactive navigation and a cleanup preview were not run: the native computer-use connection repeatedly returned `Sky Computer Use native pipe startup failed`. No cleanup confirmation or policy/client mutation was performed during verification.

Next action: open the rebuilt app and inspect Management breadcrumbs, explicit client grants, and the Cleanup tab for a runbook with a finished run. The cleanup preview and uncertain-reply recovery still need UI validation in a disposable fixture before a release claim.



### TAURI-023 — 2026-11-28T03:09:48Z — runbook reselect loading repair

Objective: fix a runbook selection that can stay on “Loading immutable version…” after leaving Retention or another view.

Status: complete for the local macOS bundle.

Planned scope: trace runbook and version state transitions, preserve or reload the selected immutable version on reselect, verify navigation and the frontend build, format changed TS/TSX, and rebuild the local macOS app for direct testing.

Decision and changes: `apps/tauri/src/main.tsx` no longer clears child IDs when an already selected project or session is clicked. Reselecting the current runbook retains its version ID, or restores the runbook head if the ID is empty; selecting a different runbook clears the old version and comparison while the new selection loads. Previously, clearing the version ID on an unchanged runbook ID left the version-loading effect without a changed dependency, so the reader could remain on “Loading immutable version…”. This changes only frontend navigation state; service and stored data are unchanged.

Verification: `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app` (all from `apps/tauri`), and `git diff --check` passed on the arm64 macOS host. In the rebuilt app, the selected runbook’s immutable version and Source content appeared after Retention was opened and the runbook reselected. Reselecting the active session and project left that version visible. This used navigation reads only; no runbook or policy was modified. The rebuilt app is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`.

Next action: continue operator UI review in the rebuilt app. If a version read itself fails, use the existing error banner and Retry path; this fix addresses the selection state that could strand the loader without a request.


### TAURI-022 — 2026-11-28T03:03:38Z — Tauri TypeScript formatting

Objective: format the Tauri TS and TSX source consistently before task handoff.

Status: complete for the frontend source.

Planned scope: pin a formatter in the Tauri npm project, add write and check commands, format the existing TS/TSX files, document the recurring check, and verify the frontend build. This is a source-formatting change only.

Decision and changes: `apps/tauri/package.json` and `package-lock.json` pin Prettier 3.10.1 and expose `npm run format` and `npm run format:check`. `.prettierrc.json` sets the existing two-space, double-quote, semicolon style with a 100-character line target. All 12 frontend TS/TSX files were formatted; `vite.config.ts` already matched. `apps/tauri/README.md` and `CODEX.md` make formatting and the check part of future frontend handoffs. No runtime behavior or Rust code was changed.

Verification: `npm run format`, `npm run format:check`, and `npm run build` passed from `apps/tauri` on the arm64 macOS host. `git diff --check` passed. The native Tauri bundle was not rebuilt because the change only reformats frontend source.

Next action: use `npm run format` after TS/TSX edits and `npm run format:check` with the relevant build check before each frontend handoff.


### TAURI-021 — 2026-11-28T02:58:42Z — larger select text

Objective: make select choices slightly easier to read across the Tauri operator UI.

Status: complete for the local macOS bundle.

Planned scope: adjust only select typography, rebuild the app, and check the Retention view where the request arose.

Actual changes: `apps/tauri/src/selects.css` raises select text from the component styles' 12px to 14px throughout the reader; `main.tsx` loads that rule. Inputs, labels, and button sizes are unchanged.

Verification: `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. The rebuilt app at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app` was opened and the Retention run and cleanup-mode selects were visually checked at the larger size. `git diff --check` passed.

Next action: continue operator UI review with the rebuilt app.

### TAURI-020 — 2026-11-28T02:32:59Z — whole MB retention values

Objective: round Retention byte amounts up to whole decimal MB and remove decimal places from the policy inputs and size displays.

Status: complete for the local macOS bundle.

Planned scope: preserve the existing exact byte settings until an operator changes a size field, keep 1 MB stepper behavior in the visible integer units, rebuild the Tauri app, and verify the initial policy is not marked changed.

Decision and changes: `apps/tauri/src/retention-size.ts` now rounds inputs and displayed measurements up to whole decimal MB; values below 1 MB display as `<1 MB`. Input validation accepts positive whole MB only. `policyBytesFromMegabytes` maps an unchanged displayed input back to its original exact byte count, so opening the page or changing another field does not silently round existing settings. Once a size input changes, the candidate sends that whole MB value as bytes. `retention-controls.tsx` uses numeric input mode and explains the rounding; the README describes it. The Rust retention contract is unchanged.

Verification: `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. A direct Node 24 check verified ceiling, exact unchanged mapping, 1 MB steps, invalid fractions, and `<1 MB` display. In the rebuilt app, Retention displayed the original 5,368,709,120-byte soft limit as `5369` MB, with Save policy disabled. One + click showed `5370`, and one − click restored `5369` and disabled Save again. No policy change was saved. `git diff --check` passed.

Next action: continue operator UI review with the rebuilt bundle. The displayed rounded values and stored byte values may differ until an operator edits and saves a size field.

### TAURI-019 — 2026-11-27T09:03:08Z — retention megabyte controls

Objective: show byte amounts in the Tauri Retention view as MB and let operators adjust policy amounts one MB at a time.

Status: complete for the local macOS bundle.

Planned scope: convert only the frontend presentation and inputs, preserve exact byte values over load/save, provide 1 MB stepper controls, validate safe conversion, rebuild and inspect the app. Keep the Rust service contract and existing retention behavior unchanged.

Decision and changes: decimal MB means 1,000,000 bytes. `apps/tauri/src/retention-size.ts` converts policy bytes to editable MB strings without rounding, rejects nonpositive or sub-byte precision, and formats pressure/plan sizes with at most two decimals and an approximate marker where rounded. `retention-controls.tsx` uses three MB inputs with −/+ buttons that change exactly 1,000,000 bytes per click; candidate settings still send integer byte fields to the unchanged Rust service. `retention-controls.css` styles the steppers, and the Tauri README explains the unit.

Verification: `npm run build` and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. A direct Node 24 check round-tripped representative byte defaults and boundaries, verified ±1 MB steps, and rejected excess precision and zero. The rebuilt app at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app` was opened: Retention displayed the existing 5,368,709,120-byte soft limit as `5368.70912` MB, and one + click changed it to `5369.70912`; one − click restored `5368.70912` and disabled Save policy. No policy change was saved. `git diff --check` passed.

Next action: continue operator UI review with the rebuilt bundle. The stored byte policy and cleanup behavior remain unchanged.

### TAURI-018 — 2026-11-27T07:11:51Z — bottom sidebar management section

Objective: place MCP clients and Retention in a distinct bottom sidebar section and keep the project, environment, session, and runbook navigation scrollable when it exceeds the window height.

Status: complete for the local macOS bundle.

Planned scope: change the Tauri sidebar structure and CSS layout, verify the frontend build and packaged app, and record the result. No service or data changes.

Decision and changes: `apps/tauri/src/main.tsx` wraps Projects, Environments, Sessions, and Runbooks in a labeled primary navigation area and moves MCP clients and Retention into a labeled Management area above the service status. `apps/tauri/src/sidebar.css` gives the upper area the remaining sidebar height and vertical scrolling, while the brand, Management area, and status remain anchored. The Tauri README describes the layout. No request or service behavior changed.

Verification: `npm run build` and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. The rebuilt app at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app` was opened and visually inspected: the Management divider and both buttons were at the bottom above the status, and project/session/runbook navigation appeared in the upper region. `git diff --check` passed. Overflow scrolling follows from the upper region's `min-height: 0; overflow-y: auto` layout; it was not exercised with an oversized navigation fixture in this entry.

Next action: continue operator UI review with the rebuilt app and adjust spacing or overflow behavior if the operator finds a crowded account case.

### TAURI-017 — 2026-11-27T06:56:41Z — source syntax highlighting

Objective: make runbook Markdown and shell steps easier to read in the Tauri Source tab while preserving the exact stored text and review boundary.

Status: complete for the local macOS bundle.

Planned scope: add a display-only highlighter, theme it for the existing dark reader, build the app, and verify source text is unchanged. No parser, execution, or service changes.

Decision and changes: `apps/tauri/src/source-highlight.tsx` renders Markdown headings, lists, inline code, fence markers, and common Bash strings, variables, comments, and keywords within shell fences as styled React text nodes. The component preserves the source characters and line endings; highlighting does not interpret `hermetic:step` or affect the Rust parser. `source-highlight.css` adds colors that fit the current dark reader, `main.tsx` uses the component in Source, and the Tauri README states the display-only boundary. No dependency was added.

Verification: `npm run build` and `npm run tauri build -- --bundles app` passed from `apps/tauri` on the arm64 macOS host. The rebuilt app is at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app`. `git diff --check` passed. The UI was not manually inspected in this entry; visual tuning can follow operator use.

Next action: open the rebuilt app and inspect a runbook with Bash fences in Source. Correct any visual tokenization or color issue observed there.

### TAURI-016 — 2026-11-27T06:48:47Z — shared macOS application icon

Objective: use the AppKit app's paper-master icon in the Tauri macOS app bundle and Dock.

Status: complete for the local macOS bundle.

Planned scope: generate Tauri icon assets from the existing AppKit source, configure the Tauri bundle to include them, verify the packaged icon, and record the result. No service or data changes.

Decision and changes: the installed AppKit app at `/Applications/Hermetic.app` has the `HermeticIcon-paper-master.png` variant. `scripts/sync-tauri-icon.sh` uses the existing AppKit generator to write the same `.icns` into `apps/tauri/src-tauri/icons/`, and produces an RGBA `icon.png` for Tauri's compile-time icon requirement. `tauri.conf.json` lists both assets. The Tauri README documents regeneration; ImageMagick is needed only when regenerating the checked-in PNG.

Verification: `npm run tauri build -- --bundles app` passed from `apps/tauri` after an initial failed build identified Tauri's RGBA PNG requirement. The resulting bundle's `CFBundleIconFile` is `HermeticOperator.icns`; its resource SHA-256 exactly matches `/Applications/Hermetic.app/Contents/Resources/HermeticOperator.icns` (`2203df180add4bbf62c6da0d2c6f494cabbee67980700ab2b9afa6083dd72cca`). `file` confirms the checked-in PNG is 512×512 RGBA. The built Tauri app was not installed or opened for this check. `git diff --check` passed.

Next action: continue Tauri UI review with the local bundle. A release ZIP or installed app will show this icon only after it is rebuilt from these changes; the earlier installed ZIP still has its previous icon.

### SERVICE-007 — 2026-11-27T06:15:56Z — app-managed helper upgrade

Objective: replace the development-only external switch with a Tauri startup path that safely upgrades an older supervised helper and gives actionable status when work prevents it.

Status: complete for the disposable macOS helper-replacement path.

Planned scope: inspect and authenticate the current helper/configuration, establish a version/capability response for future compatibility checks, serialize startup upgrades across windows, reject unexpected plist edits, defer for nonterminal runs and unresolved receipts/jobs, back up durable state, atomically switch the LaunchAgent, verify new service health, and restore the old agent on failure. Exercise fresh, idle-upgrade, defer, and failure paths in disposable fixtures; document release limits. Keep normal account data and Keychain unchanged during testing.

Decision checkpoint: [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md) limits automatic change to a digest-verified helper path in an otherwise identical private plist. The shared Rust supervisor holds an owner-only lock across attach, upgrade, probe, and rollback; it defers active/uncertain work and retains a private backup. `service_info` provides an authenticated protocol 2 and upgrade-contract 1 probe. Future incompatible database changes require a separate migration policy.

Actual changes: `crates/hermetic-service-supervision/src/upgrade.rs` owns the private lifecycle lock, old-helper/configuration validation, quiescence checks, backup, staged plist change, authenticated health probe, and rollback. `crates/hermetic-engine/src/operator_service.rs` answers `service_info` through the existing authenticated socket; its socket test asserts the contract response. Normal Tauri reads/effects call the managed supervisor, while strict `--ensure-service` stays available and a managed CLI entry supports fixture checks. The React banner distinguishes a deferred service update. `scripts/test-tauri-managed-upgrade.sh`, [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md), [validation](docs/validation/tauri-app-managed-upgrade.md), the Tauri README, service contract, and backend roadmap record the behavior and limits. Both Cargo lockfiles include the SQLite backup dependency for the shared supervisor.

Verification: `cargo check -p hermetic-service-supervision -p hermetic-engine`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml`, `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run`, `npm run tauri build -- --bundles app` from `apps/tauri`, `sh scripts/test-tauri-managed-upgrade.sh` outside the sandbox, `cargo fmt --all`, and `git diff --check` passed on this arm64 macOS host. The final fixture included fresh attach, separate nonterminal-run and pending-receipt deferrals, idle switch with private backup, repeat attach, unhealthy-helper rollback, and edited-plist refusal. The first sandboxed LaunchAgent attempt failed because launchd registration requires host access; the same fixture passed outside the sandbox. No normal account data or Keychain item was changed during validation.

Limits and next action: A schema-changing helper could modify data before a failed health probe; the retained backup is its recovery point, and an incompatible storage migration needs a separately versioned policy. The locally built bundle is unsigned for distribution. Next validate this managed update with a deliberately populated real-Keychain disposable fixture and then a clean-account ZIP install before signing/notarization. Do not assume the currently installed `/Applications` app contains these changes until it is replaced with a newly packaged build.

### SERVICE-006 — 2026-11-27T06:04:16Z — same-account service compatibility repair

Objective: resolve the installed unsigned Tauri app's `launch agent configuration changed` error on the existing development account while preserving its database, captures, credentials, and Keychain state.

Status: complete for the current development account; installed Tauri app reconnected.

Planned scope: inspect the loaded agent and new bundled helper, check for active runs and pending receipts/jobs, make a private backup, test an explicit service switch against disposable state, then switch the account's agent only if the preconditions hold. Verify the installed app reconnects and document the upgrade boundary for the unsigned test ZIP.

Decision checkpoint: [ADR 0028](docs/decisions/0028-unreleased-macos-service-switch.md) keeps exact-plist fail-closed behavior and adds an explicit development-only switch. It requires terminal runs and no pending receipts/jobs; stops the old agent, backs up SQLite/captures/client files/credential/plist privately, retires the plist, and asks the installed Tauri executable to provision its bundled helper at the same root. On a failed switch it restores and reboots the old plist. The root and Keychain item are not reset.

Actual changes: `scripts/upgrade-tauri-macos-service.sh` provides preflight and controlled switch/rollback; `scripts/test-tauri-service-upgrade.sh` exercises a fake-secret disposable agent with an intentionally older helper path. ADR 0028, Tauri README, service contract, backend roadmap, and validation report document the same-account case. No Rust service/domain change was needed.

Verification: the loaded normal LaunchAgent pointed to `operator-bridge-a3fde9d7158151af1711fb5a`, while the installed ZIP app bundled `operator-bridge-4b8841630590562a977312ff`. Read-only database checks found 67 runs (18 finished, 49 interrupted), six projects, eight environments, no nonterminal runs, no pending receipts, and no pending deletion jobs. `./scripts/upgrade-tauri-macos-service.sh --check` passed. The disposable fake-secret upgrade test passed outside the sandbox and removed its test root and backup. The normal switch then passed outside the sandbox and kept a private backup at `~/Library/Application Support/Hermetic-service-backups/upgrade.stA6he`. `launchctl print` showed the new helper running; database counts were unchanged. In the installed Tauri UI, **Retry** changed the service state to connected and listed six existing projects. Shell syntax and diff whitespace checks passed. See [validation](docs/validation/tauri-same-account-service-switch.md).

Limits: this repairs the existing development account, not a clean install or signed release. We did not execute a new run or test decrypting an older capture through the newly loaded helper in this slice. The backup contains sensitive local state and is retained for recovery. An older AppKit reference bundle may now fail its exact helper check until rebuilt. Future helper changes will require another explicit switch until a versioned production upgrade flow exists.

Next action: continue the operator's unsigned same-account app test, especially historical transcript access and a harmless newly approved run. Correct any observed compatibility issues before signing/notarization. Independently validate a clean account/target and design a production upgrade policy before beta.

### TAURI-015 — 2026-11-27T05:54:48Z — unsigned Tauri ZIP candidate

Objective: produce an installable local ZIP of the Tauri app for the operator's clean-account test, without signing, notarization, or publication.

Status: complete for a local unsigned arm64 ZIP; operator clean-account testing is pending.

Planned scope: align the app's declared minimum macOS version with its bundled binaries; add a dedicated Tauri archive and verification path that checks identity, architecture, bundled helper/MCP executable, archive integrity, and a disposable helper smoke request; build and record the exact artifact and SHA-256. Document how to copy/install it and what the unsigned test does not prove.

Decision checkpoint: [ADR 0027](docs/decisions/0027-unsigned-tauri-zip-candidate.md) keeps the prototype app identity for the unsigned local test, sets the bundle and all three executables to a macOS 13.0 minimum, and uses a ZIP rather than a DMG for the first clean-account handoff. The archive gets a SHA-256 sidecar and manifest. Signing, notarization, and final release identity remain separate gates.

Actual changes: `apps/tauri/src-tauri/tauri.conf.json` sets `macOS.minimumSystemVersion` to `13.0`, matching the bundled MCP minimum observed before this slice. `scripts/package-tauri-macos-zip.sh` builds with `MACOSX_DEPLOYMENT_TARGET=13.0` and creates a timestamped local archive, checksum, and manifest. `scripts/verify-tauri-macos-zip.sh` checks the checksum and ZIP integrity, extracts the app, verifies identity and all three Mach-O executables, and runs a fake-secret helper smoke. ADR 0027, the Tauri README, backend roadmap, and validation report describe this artifact and installation boundary.

Verification: `./scripts/package-tauri-macos-zip.sh` passed on arm64 macOS 26.3.1. Its built-in verifier passed SHA-256, archive extraction, plist identity/version/minimum, all three arm64 `minos 13.0` binaries with system-only dynamic dependencies, and extracted-helper `bootstrap_demo`/`projects` responses. Artifact: `.build/tauri-release/Hermetic-Tauri-0.1.0-macos-arm64-unsigned-20261127T055659Z.zip` (7.2 MiB), SHA-256 `e41731fe84fc39dd9e97910703f16b34a459f2f46033f3ea704692dc3574d8ad`; adjacent checksum and manifest files were created. Source state is `modified` in the manifest because the archive includes uncommitted work. Shell syntax and diff whitespace checks passed. See [validation](docs/validation/tauri-unsigned-zip.md).

Limits: the operator has not yet copied or launched this archive in a clean account or on a second target. It is unsigned for distribution and unnotarized; no Gatekeeper or final release identity claim follows. The earlier real-Keychain fixture did not use this ZIP. There is no public release.

Next action: have the operator install and test this exact ZIP on a clean macOS 13+ arm64 account or machine, recording first-launch helper and Keychain behavior. Use that evidence to correct installation issues before a separate Developer ID signing/notarization and signed-artifact retest.

### TAURI-014 — 2026-11-27T05:45:08Z — fixture-bound packaged UI recheck

Objective: make the packaged Tauri window used for inspection reliably connect to the disposable real-Keychain service, then verify one retained-output card through repeated polling and helper restart.

Status: complete for the disposable packaged UI on one macOS development host.

Planned scope: isolate the GUI app identity and fixture connection from any existing host installation; run the existing synthetic real-Keychain flow; inspect the packaged run view, retained output, and post-restart state; fix observed UI behavior and update exact validation evidence. Keep all fixture data and Keychain items disposable.

Decision checkpoint: [ADR 0026](docs/decisions/0026-isolated-real-keychain-fixture.md) now copies the unsigned app into the private fixture root with a root-derived bundle ID, distinct display name, and `LSEnvironment` pointing at the exact disposable socket and credential path. The script exports the same paths for direct launch. The source bundle and production service configuration are unchanged; this copied bundle is only for local unsigned validation.

Actual changes: `scripts/run-tauri-keychain-fixture.sh` creates the uniquely named app copy and records its path; `scripts/tauri-keychain-fixture.py` checks the copied app's identity and connection paths. ADR 0026, the Tauri README, backend roadmap, and the real-Keychain validation report now identify the fixture-bound visual evidence. No Rust domain or React code changed in this slice.

Verification: `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-keychain-fixture.sh` passed outside the repository sandbox with the previously built unsigned bundle. The unique app's Source showed the `Real Keychain fixture` version, its finished run showed capture `healthy`, one succeeded attempt with exit 0, and **Show last 64 KiB** displayed `keychain fixture output`. After repeated polling there was one retained-output card. A second forced helper kill while the window stayed open was followed by a connected UI; **Refresh tail** decrypted the same output, still with one card. A screenshot showed one card immediately above result controls. Quitting the copied app returned fixture exit code 0; the temporary root and exact derived Keychain item were absent. Fixture shell/Python syntax and diff whitespace checks passed. See [validation](docs/validation/tauri-real-keychain-install.md).

Limits: the bundle is unsigned and tested on the same existing development account. Clean-account/clean-target installation, signing/notarization, other macOS targets, and simultaneous UI fault clicks remain open. Modifying the bundle ID or plist is limited to this disposable unsigned copy, not a signed release artifact.

Next action: exercise a signed and notarized Tauri build on a clean macOS account or target, including first-launch Keychain and helper permissions. If credentials or a clean target are unavailable, record that gate explicitly and continue only independent release preparation; keep Linux/Windows adapters separate.

### TAURI-013 — 2026-11-27T05:25:51Z — isolated real-Keychain supervised install

Objective: validate a fresh packaged Tauri and supervised-helper flow using the real macOS Keychain, while keeping every test item and file separate from the normal Hermetic installation.

Status: complete for an isolated runtime on one macOS development host.

Planned scope: add a tightly guarded fixture-only Keychain service namespace because the current fixed master-key account would otherwise collide with the normal app; launch an isolated non-fake supervised helper; verify first provisioning, private files/socket, a synthetic encrypted run and retained transcript across helper restart, and bounded cleanup of only fixture items. Record exact host evidence and clean-target limits.

Decision checkpoint: [ADR 0026](docs/decisions/0026-isolated-real-keychain-fixture.md) derives a fixture-only Keychain service name from an exact `/private/tmp/hermetic-tauri-keychain.*` runtime root. The supervisor adds it only with the explicit real-Keychain fixture flag and no fake secrets. The helper accepts only the fixture service-name shape; normal launches still use `com.hermetic.operator`. The fixture removes only its derived item.

Actual changes: `hermetic-service-supervision` guards and passes the fixture namespace through the LaunchAgent; `hermetic-engine` selects it in the helper. `scripts/run-tauri-keychain-fixture.sh` and `tauri-keychain-fixture.py` build and drive a fresh, private, supervised runtime, harmless encrypted run, killed-helper recovery, and exact cleanup. Two sibling run-view components shared one React key and retained-output cards multiplied during polling; `apps/tauri/src/main.tsx` removes those redundant keys. The ADR, validation report, Tauri README, service contract, backend roadmap, and root README record the evidence and boundaries.

Verification: the unsigned packaged app built. The real-Keychain fixture passed on the macOS development host: first provisioning with an exact-item Keychain assertion, `0700` runtime/helper and `0600` credential/plist permissions, completed run exit 0, retained transcript decryption before and after forced helper restart, a new prepared run after restart, and removal of the exact fixture root and Keychain item. `npm run build`, Tauri `cargo check` and strict Clippy, `cargo test -p hermetic-engine --test operator_socket --locked` (2 tests), Rust formatting, fixture shell/Python syntax, and diff whitespace checks passed. The first sandboxed GUI launch aborted, so host GUI runs used the approved unsandboxed fixture command. See [validation](docs/validation/tauri-real-keychain-install.md).

Limits: this was a fresh runtime on an existing user and login Keychain, not a clean-machine or clean-account install. A first packaged UI window showed the completed run, but after the duplicate-key fix the computer-use window attached to the host's normal service configuration despite fixture socket overrides; the visual recheck remains open. Signing, notarization, Keychain prompts on another account, supported-target packaging, and simultaneous UI fault clicks remain open. This is not a beta release.

Next action: bind a packaged UI validation window to the disposable fixture and recheck retained-output polling, then run clean-account/clean-target signed-package validation before beta. Preserve Linux and Windows backend adapters as separate target work.

### TAURI-012 — 2026-11-27T05:14:11Z — UI reply-loss and manual/disclosure races

Objective: exercise an effect reply lost between the Tauri Rust adapter and webview across app restart, plus competing manual-input and result-disclosure actions against one service.

Status: complete for the macOS Tauri prototype slice.

Planned scope: add a disposable, fake-secret-only one-shot reply-drop hook in the Tauri adapter; drive a harmless retention plan through the packaged UI, reopen, and retry its original key; extend focused socket fixtures for manual-gate and disclosure races while two packaged windows are open; fix actual reconciliation gaps and record exact evidence and limitations.

Decision checkpoint: [ADR 0025](docs/decisions/0025-tauri-ipc-reply-loss-fixture.md) gates the one-shot Tauri adapter hook on a fake-secret runtime root, explicit external socket and credential paths, and `HERMETIC_TAURI_FIXTURE_DROP_PLAN_REPLY_ONCE=1`. It drops only a successful `plan_cleanup` reply after the service returns, creating a marker inside the fixture's private socket directory. The webview's existing nonsecret pending request and idempotency key are reused after app restart; no cleanup confirmation is injected or retried automatically.

Actual changes: `apps/tauri/src-tauri/src/main.rs` adds the guarded one-shot reply-drop hook. `scripts/tauri-fault-fixture.py` adds `--ui-reply-loss` mode with a finished disposable run, sequential packaged windows, and a hook marker assertion; its normal mode now races release with client revocation and manual-gate closure with one input. `scripts/run-tauri-fault-fixture.sh` passes mode arguments through. The ADR, validation report, Tauri README, service contract, and backend roadmap describe the fixture and remaining gates. No production Rust domain or webview state-machine change was required.

Verification: the unsigned packaged app built, `npm run build` passed through its build command, Tauri `cargo check` and Clippy with `--all-targets -- -D warnings` passed, `cargo test -p hermetic-engine --test operator_socket --locked` and `--test disclosure_retention --locked` passed (2 tests each), and Rust formatting, shell syntax, Python AST syntax, and diff whitespace checks passed. In the packaged UI, the first window displayed an unresolved plan after the synthetic adapter error; reopening retained that pending request; same-key Retry restored the exact plan; Keep everything left 191 transcript bytes. In the two-window socket fixture, release/revocation left at most one exact client-bound snapshot and denied further preview, one manual-gate request won, and input after gate closure was rejected. Both fixture roots were removed. See [validation](docs/validation/tauri-ipc-manual-disclosure-faults.md).

Limits: competing manual and disclosure actions were sent by authenticated socket clients while packaged windows were open, not by simultaneous UI clicks. The adapter hook simulates one post-service reply loss, not arbitrary webview termination. The UI recovery used a read-only plan; uncertain destructive confirmation remains covered by the digest/job lookup and service tests rather than a packaged UI injection. The fake-secret service could not prepare a new run after restart in the first fixture layout, so the manual race was moved before restart; real Keychain restart remains unverified. Clean installation, signed packaging, and other platforms remain open. This is not a beta release.

Next action: validate a clean macOS installation with real Keychain and the supervised helper, then close signing/notarization and target-matrix release gates. Preserve manual/disclosure simultaneous UI clicks as a smaller remaining fault check.

### TAURI-011 — 2026-11-27T04:45:00Z — concurrent and crash-window reconciliation

Objective: validate the complete Tauri operator boundary under competing windows, lost replies, and supervised-service restart, then repair concrete reconciliation gaps without expanding UI authority.

Status: complete for the macOS Tauri prototype slice.

Planned scope: inspect existing socket receipt, run revision, disclosure preview, and cleanup digest checks; add a disposable concurrent/fault fixture and focused assertions for competing approvals and cleanup, lost effect replies with same-key recovery, and restart of a confirmed deletion job; exercise two packaged Tauri windows where meaningful. Record exact results and remaining limits in a validation report and update the backend roadmap.

Decision checkpoint: [ADR 0024](docs/decisions/0024-tauri-fault-reconciliation.md) preserves one Rust effect owner and adds a bounded owner-only `deletion_jobs_for_plan` read to reconcile a lost confirmation reply from the pending plan digest. It validates a 64-character hex digest and returns at most 20 job summaries without creating or resuming work. Tauri shows matching jobs during pending-request inspection and keeps the pending effect tied to its original project; it does not automatically reconfirm deletion.

Actual changes: `crates/hermetic-engine/src/disclosure.rs` adds exact-plan durable job lookup; `operator_service.rs` routes the owner-only read. `apps/tauri/src-tauri/src/main.rs` allowlists that typed read. `retention-controls.tsx` inspects matching jobs after an unresolved confirmation and prevents reconciliation under another project. `scripts/run-tauri-fault-fixture.sh` and `tauri-fault-fixture.py` build and run a disposable two-window, two-client fault scenario. The Rust retention test covers the new lookup and invalid digest. ADR, validation report, README, service contract, and backend roadmap record behavior and limits.

Verification: `npm run build`, Tauri `cargo check` and Clippy with `--all-targets -- -D warnings`, `cargo test -p hermetic-engine --test disclosure_retention --locked` (2 tests), `cargo test -p hermetic-engine --test operator_socket --locked` (2 tests), `cargo fmt --all -- --check`, shell and Python syntax checks, and `git diff --check` passed. The packaged fixture produced one accepted and one stale approval with one attempt; an exact-key retry after a dropped pairing reply produced one client and a changed request was rejected; competing cleanup confirmations produced one completed job and one stale-plan rejection; a restarted service completed a durably confirmed job and reduced transcript bytes from 191 to 0. Both packaged windows refreshed to two durable runs after restart. The disposable root was removed. See [validation](docs/validation/tauri-concurrent-faults.md).

Limits: competing requests came from authenticated socket clients while both packaged UI windows were open, not from simultaneous UI button presses. The confirmed job was injected while the service was stopped to reproduce the committed-before-execution state. A lost Tauri IPC reply and the new pending-plan reconciliation controls were not driven in the packaged UI. Manual-input and disclosure races, production multiwindow fairness, real Keychain, signed clean installation, and non-macOS targets remain open. This is not a beta release.

Next action: exercise Tauri's ambiguous IPC/reload controls and manual-input/disclosure races in disposable GUI fixtures, then complete macOS clean-install and signed distribution gates.

### TAURI-010 — 2026-11-27T04:30:23Z — confirmed retention

Objective: expose the shared Rust retention settings, pressure, dependency preview, confirmed cleanup, and durable job status in Tauri without silent deletion.

Status: complete for the macOS Tauri prototype slice.

Planned scope: inspect the Stage 07 Rust and AppKit contracts; add narrow typed Tauri reads/effects; present exact cleanup mode, target runs, disclosure-copy choice, dependencies, estimates, digest and final confirmation; retain effect identity across uncertain responses; validate cancellation, active-run protection, stale plans, and a disposable confirmed cleanup. Keep the Rust deletion engine authoritative.

Decision checkpoint: [ADR 0023](docs/decisions/0023-tauri-confirmed-retention.md) uses the existing Rust retention planner and deletion jobs without a schema or domain change. Tauri plans one run at a time, displays all returned dependencies and the digest, and requires a separate checkbox to send confirmation. Nonsecret request and effect key survive uncertain replies for same-key retry; the last known job ID is stored per project. Limits remain advisory, and external Keychain entries and backups are outside cleanup.

Actual changes: `apps/tauri/src-tauri/src/main.rs` adds typed retention settings, pressure, job reads, and settings, plan, confirmation effects. `apps/tauri/src/retention-controls.tsx` and CSS add policy editing, pressure, run and mode selection, exact dependency preview, cancellation, confirmation, uncertain-reply recovery, and job status; `main.tsx` adds Retention navigation. `scripts/run-tauri-retention-fixture.sh` creates disposable finished and active-protected runs. README, the service contract, backend roadmap, ADR, and validation report describe the boundary and remaining gates. The Rust deletion engine was unchanged.

Verification: `npm run build`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, Tauri Clippy with `--all-targets -- -D warnings`, `cargo test -p hermetic-engine --test disclosure_retention --locked` (2 tests), Rust formatting, and fixture shell syntax passed. The packaged fixture showed both runs and exact previews; active confirmation was disabled and cancelling the finished-run preview left it intact. Direct authenticated confirmation of the disposable finished run completed a durable job, reduced transcript bytes from 184 to 0, and preserved the runbook version. The temporary root was removed. See [validation](docs/validation/tauri-confirmed-retention.md).

Limits: the packaged UI did not click final cleanup confirmation, change policy, or reopen a job; service and engine checks cover the deletion path. Multiwindow races, ambiguous reply/reload reconciliation, real Keychain, clean installation, signed packaging, and non-macOS targets remain unverified. This is not a beta release.

Next action: validate cross-window and crash-window fault paths for the complete Tauri workflow, then close the macOS clean-install and release gates before platform claims.

### TAURI-009 — 2026-11-27T04:11:55Z — MCP client pairing and grant management

Objective: make Tauri capable of pairing and managing MCP client installations without AppKit while keeping credential bytes confined to the Rust service's owner-only files.

Status: complete for the macOS Tauri prototype slice.

Planned scope: bundle the existing `hermetic-mcp` bridge with the Tauri app; expose typed pair, exact grant update, revoke, and safe setup-path reads; provide a project-aware client-management view with explicit access choices and durable effect retry; exercise disposable pairing, grant changes, revocation, and an MCP round trip where practical. Confirmed retention remains the following slice.

Decision checkpoint: [ADR 0022](docs/decisions/0022-tauri-mcp-client-management.md) bundles the existing MCP stdio bridge beside the supervised helper. The shared service's `client_configuration` read checks active status and the private credential file, then returns paths only; Tauri verifies its bundled executable before pairing or presenting setup. The webview stores only nonsecret client requests and effect keys for exact retry. Project grants are explicit and separate from result disclosure; revocation removes the managed file but cannot retract information already received.

Actual changes: `scripts/prepare-tauri-helper.sh` and `apps/tauri/src-tauri/tauri.conf.json` now build and package `hermetic-mcp` with `operator-bridge`. `crates/hermetic-engine/src/operator_service.rs` adds a narrow operator-only configuration read without credential contents. `apps/tauri/src-tauri/src/main.rs` adds typed pair, grant-update, revoke, and setup reads with bundled-executable validation. `apps/tauri/src/client-controls.tsx` and CSS add project grant checkboxes, paired-client selection, reusable path-only setup JSON, exact grant updates, and confirmed revocation; `main.tsx` adds the sidebar view. The socket test, ADR, validation report, README, service contract, and backend roadmap record the new boundary.

Verification: `npm run build`, `./scripts/prepare-tauri-helper.sh`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, Tauri Clippy with `--all-targets -- -D warnings`, `cargo test -p hermetic-engine --test operator_socket --locked` (2 tests), and `cargo test -p hermetic-mcp --test round_trip --locked` (2 tests) passed. The packaged macOS bundle contained both helpers. In a disposable fake-secret GUI fixture, Tauri paired a client, showed path-only configuration, removed and restored its project grant, then revoked it. The bundled MCP bridge's stdio `list_projects` call saw zero and then one project across those grant changes; the managed credential file had mode `0600` and was removed on revocation. The fixture exited and cleaned its temporary root. See [validation](docs/validation/tauri-mcp-client-management.md).

Limits: no external MCP host consumed the displayed setup JSON; a direct bundled bridge and the official-SDK test covered the protocol. Multiwindow races, lost-reply/reload reconciliation, signed clean installation, real Keychain, and non-macOS targets remain unverified. This is not a beta release.

Next action: add Tauri confirmed retention and cleanup planning, then validate cross-window fault paths and remaining release/platform gates.

### TAURI-008 — 2026-11-27T03:56:54Z — result disclosure and export

Objective: add Tauri selection, exact preview, client-bound release and revocation of frozen result snapshots, plus reviewed Markdown run export through the shared Rust service.

Status: complete for the macOS Tauri prototype slice.

Planned scope: trace the existing Stage 07 Rust and AppKit contracts; expose narrow typed Tauri reads and effects; let the operator select completed attempts and output excerpts, inspect the exact destination and sanitized payload, release with a preview digest, and manage existing snapshots. Preview a portable run export and write it to an explicit new destination with a matching hash. Exercise disposable service and UI paths, and record release limits. Confirmed retention remains the next separate authority group.

Decision checkpoint: [ADR 0021](docs/decisions/0021-tauri-result-disclosure-export.md) keeps sanitization, destination authorization, preview binding, frozen snapshots, revocation, export hash checks, no-overwrite writes, and owner-only file mode in the existing Rust result service. Tauri adds a typed adapter and a nonsecret effect marker. A complete request stays in memory for exact-key retry; after reload an unresolved effect needs explicit inspection before clearing. The export destination is an explicit absolute path in this prototype; client pairing remains a separate Tauri workflow.

Actual changes: `apps/tauri/src-tauri/src/main.rs` now allowlists client and disclosure reads, result/export previews, release, revocation, and write-export effects. `apps/tauri/src/result-controls.tsx` and CSS add completed-attempt selection, optional relative byte excerpts, status/manual interval choices, exact payload preview with destination/hash, released-snapshot list and confirmed revocation, and full Markdown export preview plus new destination path. `apps/tauri/src/main.tsx` mounts the controls under Run history. `scripts/run-tauri-result-fixture.sh` supplies a disposable fake-secret run and paired client. README, service contract, backend roadmap, ADR, and validation report describe the behavior and open release gates. No Rust result-domain or schema changes were needed.

Verification: `npm run build`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, Tauri Clippy with `--all-targets -- -D warnings`, `cargo test -p hermetic-engine --test disclosure_retention --locked` (2 tests), `cargo test -p hermetic-engine --test operator_socket --locked` (2 tests), Rust formatting, fixture shell syntax, and diff whitespace checks passed. The packaged macOS fixture displayed the completed attempt and project-granted client; the operator previewed and released a fixed step snapshot, observed its list entry, revoked it, previewed a complete run export, and wrote a new file. The on-disk SHA-256 matched the preview and the file mode was `0600`. The fixture service and temporary root exited cleanly. See [result validation](docs/validation/tauri-result-disclosure-export.md).

Limits: the UI fixture did not exercise an excerpt, bundle, competing client, stale preview, lost reply, reload reconciliation, or overwrite rejection. Existing engine tests cover bundle/client isolation, stale export hashes, and overwrite refusal. Tauri cannot yet pair a fresh client and uses an explicit path field rather than a native save picker. Fake secrets, unsigned local packaging, and one development host do not establish the real Keychain or clean-install path. This remains a prototype, not a beta release.

Next action: add Tauri client pairing/management and confirmed retention, then validate cross-window result races and the remaining release/platform gates.

### TAURI-007 — 2026-11-27T03:23:46Z — environment editing

Objective: add Tauri environment creation, immutable revision editing, duplication, and confirmed deletion through the shared Rust operator service without exposing stored secret values.

Status: complete for the macOS Tauri prototype slice.

Planned scope: inspect the service's environment projection and AppKit workflow; add narrow typed Tauri reads and effects, a form that handles literal and secret-backed entries, current-revision checks, and a digest-bound deletion confirmation; validate the operator UI and service behavior against disposable fake-secret state.

Decision checkpoint: the existing AppKit `environments` projection contains literal placeholders, so Tauri will use a new names-and-secret-flags projection. Environment values will remain only in the form's memory for a pending effect; a nonsecret marker will prevent silent resubmission after a lost reply or reload. Edit and duplicate requests will bind the current revision observed before the form opened.

Actual changes: [ADR 0020](docs/decisions/0020-tauri-environment-editing.md) records the narrow environment read/effect boundary and receipt privacy decision. `hermetic-engine` now serves names and secret-backed flags without stored values, checks current-revision preconditions for edit, duplicate, and deletion planning, and uses an operator-credential-keyed HMAC-SHA256 effect digest. The Tauri Rust adapter accepts typed environment requests. The React Environments view creates environments, edits by immutable revision with explicit preservation or replacement of each variable, duplicates, and uses the service's dependency plan plus confirmation token for deletion. It stores only a nonsecret effect marker, permits exact-key retry while the request remains in memory, and requires explicit list inspection before clearing an unresolved marker. `scripts/run-tauri-environment-fixture.sh` builds a disposable fake-secret fixture; README, service contract, and backend roadmap now describe this authority group.

Verification: `npm run build`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, Tauri Clippy with `--all-targets -- -D warnings`, `cargo test -p hermetic-engine --test operator_socket --locked` (2 tests), `cargo fmt --all -- --check`, fixture shell syntax, and `git diff --check` passed. The packaged macOS fixture created a synthetic secret-backed environment, showed only its variable name and classification, saved a new revision while preserving the secret, duplicated it, inspected zero run references, confirmed deletion, and removed the duplicate. The fixture service and temporary root exited cleanly. Full observations: [environment validation](docs/validation/tauri-environment-editing.md).

Limits: the fixture used a fake secure store; real Keychain, clean-install packaging, multiwindow concurrent editing, ambiguous reply/reload fault injection, and run-referenced deletion were not exercised in the UI. The service test covers stale revision rejection and deletion confirmation of an unreferenced environment. HMAC receipt matching differs from pre-slice unreleased development receipts; uncertain old receipts require manual reconciliation. This is not a beta release.

Next action: add Tauri result disclosure/export and confirmed retention as separate typed authority groups, then validate remaining terminal behavior and supported-platform adapters before release.

### TAURI-006 — 2026-11-27T02:46:10Z — manual terminal input and run lifecycle controls

Objective: let the Tauri operator use the shared supervised service for gated manual terminal input and explicit run lifecycle actions, with AppKit as the macOS behavioral reference.

Status: complete for the macOS Tauri prototype slice.

Decision checkpoint: [ADR 0019](docs/decisions/0019-tauri-manual-input-lifecycle.md) keeps lifecycle intent and retry requests typed, revision-bound, and in the existing nonsecret pending-effect journal. Keyboard and paste data are not persisted in the webview or automatically retried. The UI sends xterm direct-key and paste events as human input, never xterm's general data event, so terminal-generated replies cannot gain human-input origin. The Rust controller remains the final gate. An observed oversized socket response required a narrow shared-service fix.

Actual changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `apps/tauri/src-tauri/src/main.rs` | Added typed intent, retry, and bounded human-input effect variants with run revision preconditions where required; retained credentials in Rust. | Expose the shared operator authority without an arbitrary command tunnel. |
| `apps/tauri/src/operator-effects.ts`, `approval-controls.tsx`, `run-controls.tsx`, `run-controls.css` | Shared the nonsecret pending-effect journal across approval and run controls; added service-confirmed manual gate, explicit resume, cancel, retry, continue, skip, Finish, terminate, force-kill, and separate-run restart navigation. | Preserve exact-key retries, distinct lifecycle choices, and durable-state presentation. |
| `apps/tauri/src/terminal-view.tsx`, `terminal-view.css`, `main.tsx` | Sent direct keyboard and paste to the human-input path only while the observed gate is on; bounded the in-memory input queue, stopped after uncertain delivery, and connected run controls to snapshots. | Prevent terminal-generated data from masquerading as human input and avoid silent duplicate writes. |
| `crates/hermetic-engine/src/operator_service.rs`, `tests/operator_socket.rs` | Set accepted worker sockets to blocking mode and tested an oversized read, stale gate revision, and off-gate controller rejection. | The macOS fixture's event response was cut at 8192 bytes after several lifecycle events. |
| `scripts/run-tauri-manual-fixture.sh`, ADR, validation, README and backend roadmap | Added a disposable interactive/failure fixture and recorded current behavior and remaining release work. | Keep this development slice repeatable and its claims bounded. |

Verification: `npm run build` passed TypeScript and Vite; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and Tauri Clippy passed; `cargo test -p hermetic-engine --test operator_socket --locked` passed both socket tests after the accepted-socket fix; `cargo fmt --all -- --check`, shell syntax, and `git diff --check` passed. Strict engine Clippy did not reach this crate because existing `collapsible_if` warnings in `hermetic-core` and `hermetic-service-supervision` fail the dependency check. In the disposable GUI fixture, off-gate input did not reach the shell, service-confirmed gate-on allowed pasted text and Return to complete the interactive read, manual-off required a separate resume, a failed step was retried as attempt 2, and Continue reached the next step. After rebuilding with the socket fix, a second fixture remained connected through 31 events and Finish reached durable `finished` with 34 events. See [validation](docs/validation/tauri-manual-lifecycle.md).

Limits: IME, dynamic resize, terminal-generated protocol replies, high-rate paste/gate races, simultaneous competing UI actions, and clean-machine packaging are unverified. The UI exposed Cancel, Skip, Terminate, and Force Kill but the GUI fixture did not invoke them; service/controller tests cover their underlying intent semantics. The existing effect-receipt digest of short human-input commands needs a privacy review before beta. This is not a beta release.

Next action: add Tauri environment editing as the next operator authority group, then disclosure/export and confirmed retention; separately validate remaining terminal behavior and supported-platform adapters before release.

### APPKIT-001 — 2026-11-27T02:20:02Z — supervised reference-client validation

Objective: keep AppKit as a stable macOS reference client for the shared Rust service while Tauri becomes the only planned release frontend.

Status: complete for the disposable macOS reference fixture.

Decision checkpoint: [ADR 0018](docs/decisions/0018-tauri-release-appkit-reference.md) makes Tauri the sole planned release frontend and retains AppKit as an internal macOS reference. No public AppKit release exists, so automated migration of unreleased development installations is deferred. Fail-closed helper compatibility remains in place; a deliberate upgrade path is required once beta users hold real data.

Actual changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `SharedBridgeClient.swift`, `SharedBridgeClientTests.swift` | Added a testable socket attach path and a lost-reply socket test that restarts the client, rejects a changed pending effect, retries the identical effect key, and clears its journal only after success; queued requests retain the client until completion. | Check AppKit's ambiguous-effect behavior at its own protocol boundary. |
| `apps/macos/HermeticOperatorApp/main.swift` | Reattached the live terminal when selecting an already-active service run, serialized observation polling, and waited for manual-input service acknowledgement and snapshot before showing gate state. | Make an independently started supervised run usable in AppKit without stale or optimistic UI state. |
| `scripts/build-macos.sh`, `scripts/run-appkit-reference-fixture.sh` | Ad hoc signed the local development bundle after copying binaries and added a disposable fake-secret supervised interactive run fixture. | macOS rejected the rebuilt unsigned bundle; the fixture gives AppKit a stable service run to inspect without user data. |
| ADR 0018, README, Tauri/AppKit guides, backend roadmap, validation report | Recorded Tauri-only release direction, AppKit reference scope, deferred pre-release migration, and exact fixture outcomes. | Keep product and implementation plans aligned with current release intent. |

Verification: Swift strict lint, shell syntax, and `git diff --check` passed. The focused smoke passed 25 Swift tests and the legacy bridge probe outside the managed sandbox; the sandbox could not bind its temporary Unix socket. A locally ad hoc signed AppKit build passed `codesign --verify --deep --strict`. In the disposable GUI fixture, AppKit attached an active run and rendered `READY FOR INPUT`; off-gate keyboard input was blocked, on-gate input reached the synthetic Bash `read` and rendered `RECEIVED:HELLO_FROM_APPKIT`, then turning the gate off required explicit resume. AppKit paired a disposable MCP client to the synthetic project, exposing only paths and writing an owner-only `0600` credential. See [reference validation](docs/validation/appkit-supervised-reference.md).

Limits: the GUI fixture used one AppKit window and one active run; concurrent windows and high-rate output were not exercised. The paired MCP executable was not driven through a fresh SDK round trip in this fixture. The normal user root, clean installation, and a controlled helper upgrade remain unvalidated. No public AppKit release or automated migration path is planned.

Next action: implement the remaining Tauri operator authority groups over the shared service, starting with the manual terminal input and lifecycle controls already exercised in the AppKit reference client.

### SERVICE-005 — 2026-11-27T01:44:49Z — AppKit shared-service migration

Objective: make the native AppKit and Tauri frontends attach to one supervised Rust operator service, retaining AppKit's full operator workflow while preventing independent effect owners and ambiguous effect retries.

Status: complete for the disposable macOS prototype. The production service upgrade and installation path remain open.

Planned scope: give AppKit a protocol 2 socket client with owner-only credential handling, stable effect identities and run revisions; align both apps on one service root and helper lifecycle including an explicit upgrade boundary; replace unbounded socket reads with bounded projections; preserve MCP pairing and live terminal behavior; validate AppKit/Tauri competing approvals, lost replies, frontend exit, and service restart with disposable fixtures. Record any unverified release gates.

Decision checkpoint: [ADR 0017](docs/decisions/0017-shared-appkit-operator-service.md) selects one canonical macOS runtime root and one supervised helper for AppKit and Tauri. The helper serves both operator and MCP sockets. The frontends check its exact installed binary and LaunchAgent configuration before attaching, including when a socket responds. An older AppKit stdio process or Tauri app-local service requires a deliberate shutdown and data migration; opening a new window cannot replace it.

Actual changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-service-supervision`, `operator-bridge`, Tauri Rust adapter | Extracted the LaunchAgent/bootstrap code into a shared Rust crate, added the helper `--ensure-service` entry point, aligned both frontends on the AppKit data root, served the MCP socket, and checked the helper/plist before any attach. | Give both UIs the same service/controller owner and fail closed across binary changes. |
| `SharedBridgeClient.swift`, AppKit controller | Replaced the AppKit stdio child with a protocol 2 socket client, private credential checks, durable nonsecret effect identities, revision preconditions, inspected version/settings bindings, a pending-effect reconciliation command, bounded history/tail reads, and explicit close choices that wait for cancellation acknowledgment. | Preserve AppKit's operator workflow through one service while making ambiguous effects and partial history visible. |
| `operator_service.rs` | Classified legacy `live_output` as a read. | AppKit polling must not create effect receipts. |
| Supervision fixture, README, service contract, backend roadmap, ADR and validation report | Added a live-socket plist rejection check and recorded the migration/upgrade boundary. | Make the prototype evidence and limits reviewable. |

Verification: AppKit and Tauri bundles built; engine/supervision and Tauri Clippy passed; the native smoke passed 24 Swift tests and the stdio compatibility probe; both operator socket tests passed; the supervision fixture passed run-after-exit, crash restart, and insecure plist rejection while connected. In a disposable approval fixture, AppKit reviewed the same version that Tauri displayed, Tauri prepared a run, AppKit approved that run after showing its exact settings/scope, and Tauri observed the active revision. AppKit exited with “Keep Runs Running” while the service run remained active. Both Tauri windows and the fixture exited cleanly. Rust/Swift formatting, shell syntax, and `git diff --check` passed. See [validation](docs/validation/shared-appkit-tauri-service.md).

Limits: the GUI handoff was sequential, not a simultaneous approval race; AppKit's own journal was not fault-injected with a lost reply, and its terminal input and MCP pairing were not exercised through the supervised helper. Socket tests cover competing revisions and durable receipt replay. The normal root, Keychain, older-root migration, signed clean installation, login persistence, and deliberate helper upgrade remain unvalidated. The next backend step should implement the controlled upgrade/ownership procedure and frontend fault injection before broadening Tauri authority.

### TAURI-005 — 2026-11-27T01:12:43Z — typed review and approval

Objective: let the macOS Tauri frontend mark an inspected version reviewed, prepare a run with visible settings, and approve an exact step scope through the shared Rust service while retaining safe retries and cross-frontend conflict behavior.

Status: complete for the typed Tauri review, prepare, and approval group; simultaneous multi-window and AppKit shared-owner validation remain open.

Planned scope: expose narrow typed Tauri commands and explicit UI controls; bind each effect to immutable version/source/step identity, selected environment revision and settings, and a current run revision; hold one idempotency key through ambiguous retry and show uncertain outcomes for reconciliation; exercise stale/version-change, competing frontend, disconnect, and UI failure paths. Keep terminal input, lifecycle, disclosure, and cleanup out of this slice.

Decision checkpoint: [ADR 0016](docs/decisions/0016-tauri-reviewed-approval.md) keeps the Rust adapter to three typed effects and adds a read-only environment-choice query. The service compares source SHA-256 and ordered execution hashes before review/preparation, then run version, complete settings, and revision before approval. The webview stores a separate nonsecret request and key for each pending effect before sending; all error replies remain pending for inspection because an error could follow a partial effect. AppKit stdio remains compatible but is still a separate helper process, not a proven shared effect owner.

Actual changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-engine/src/operator_service.rs` | Added version/step binding checks, run-settings checks, and read-only environment choices. | Reject an effect when the durable target differs from what Tauri displayed. |
| `apps/tauri/src-tauri/src/main.rs` | Added a Rust-side effect enum limited to review, prepare, and approve; the credential and local operator label stay in Rust, and effect replies retain their envelope. | Give the webview specific authority without an arbitrary command tunnel or credential exposure. |
| `apps/tauri/src/approval-controls.tsx`, `approval-controls.css`, `main.tsx` | Added explicit review, visible preparation settings, ordered scope selection, prepared-run inspection, prior-attempt filtering, and persistent per-effect retry/reconciliation controls. | Let the operator authorize the exact inspected work and keep an ambiguous request identity stable. |
| `crates/hermetic-engine/tests/operator_socket.rs`, `scripts/run-tauri-observation-fixture.sh` | Checked stale bindings/settings, environment-choice shape, and an unreviewed packaged fixture path. | Exercise the service guard and real UI workflow. |
| Tauri README, root README, backend roadmap, operator socket contract, ADR 0016, validation report | Recorded the new authority and remaining limits. | Keep the prototype contract reviewable. |

Verification: `cargo test -p hermetic-engine --test operator_socket --locked` passed 2 tests, including stale source/step/settings and competing approval checks, plus prior lost-response/restart receipt coverage. `npm run build` in `apps/tauri`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, engine and Tauri Clippy, and `npm run tauri build -- --bundles app` passed. The packaged `--approval` fixture passed review → prepare → approve in one window with a successful synthetic attempt, and a second run passed review/prepare in one window followed by approval and successful completion in another after the first exited. The normal packaged fixture then showed that an attempted step is omitted and fresh approval disabled. All fixtures cleaned up. Shell syntax, Rust formatting, and `git diff --check` passed. Full procedures and limitations: [Tauri approval validation](docs/validation/tauri-review-approval.md).

Limits: no simultaneous two-window approval click or packaged UI fault injection of a lost response was run; the service tests cover the stale-revision and durable-receipt contract. AppKit still uses its own stdio helper, so AppKit/Tauri competing effects have not been validated as one shared-owner workflow. The UI lists existing environments but cannot create one. The unsigned bundle, helper upgrade, clean install, signing, and non-macOS paths remain open.

Next action: migrate AppKit onto the supervised shared service and test simultaneous approval/reconciliation, then add subsequent Tauri authority groups and bound remaining expensive owner reads.

### SERVICE-004 — 2026-11-27T00:22:17Z — concurrent reads and effect receipts

Objective: keep local operator observations responsive across frontends while retaining one serialized effect/controller owner and make effect retries after disconnect or timeout safe to reconcile.

Status: complete for the bounded socket-read and durable effect-receipt slice.

Planned scope: classify socket reads versus effects; add bounded concurrent read processing with independent database handles and bounded connection work; add durable effect request receipts that bind an idempotency key to a canonical command digest, return completed responses, and hold uncertain operations after a crash; test duplicate, conflicting, lost-response, pending-after-restart, and slow-reader cases. Preserve the AppKit stdio request shape and do not expose Tauri effects yet.

Decision checkpoint: [ADR 0015](docs/decisions/0015-concurrent-operator-reads-effect-receipts.md) selects protocol version 2, eight bounded socket workers, independent read-only SQLite handles for the frequent durable projections, and one owner queue for effects and live state. Schema 9 records an effect as pending before execution and stores its response afterward. New socket effects require stable idempotency keys; approve, retry, and lifecycle intents also require a run revision. Legacy unbounded detail/transcript reads remain on stdio and are refused on the socket. A pending receipt after a crash is deliberately uncertain, never automatically replayed.

Actual changes: the socket now reads and authenticates requests on at most eight workers with a 32-request owner queue, independent read-only SQLite connections for durable projections, request/response bounds, and timeouts. Schema 9 stores effect receipts before dispatch and their result afterward; matching completed requests replay the recorded body, while conflicting or pending identities cannot execute. Protocol 2 carries the idempotency key and optional run revision. The Tauri Rust adapter and packaged test fixtures use protocol 2; the existing AppKit stdio path remains compatible. [ADR 0015](docs/decisions/0015-concurrent-operator-reads-effect-receipts.md), the [service contract](docs/operator-service-prototype.md), and the [backend roadmap](docs/future/tauri-operator-backend.md) record the behavior.

Verification: core and agent tests passed (4 + 12 and 5); engine lifecycle, secure-capture, and disclosure tests passed (13, 8, and 2); both operator socket integration tests passed, including slow partial clients, concurrent reads/effects, duplicate and conflicting keys, lost reply, restart replay, and a pending receipt after restart. Engine and Tauri checks and Clippy passed; the Tauri app bundle built. Packaged supervision passed after rebuilding the protocol 2 bundle, and the observation fixture displayed the synthetic run, events, and live terminal in two Tauri windows before clean exit. Shell syntax, formatting, and diff checks passed. Details: [concurrent read/effect validation](docs/validation/operator-concurrent-reads-effects.md).

Limits: the live-output ring, retained transcript tail, and some owner-state reads still serialize through the owner. This validation did not exercise AppKit and Tauri applying competing effects. A pending receipt is an uncertain outcome requiring inspection; it cannot guarantee exactly-once shell effects. Installed protocol 1 helpers need an upgrade procedure. The next backend slice should move remaining expensive reads behind bounded projections and define cross-frontend effect reconciliation before Tauri adds operator controls.

### TAURI-004 — 2026-11-26T08:07:06Z — terminal hardening and retained output

Objective: make the read-only Tauri terminal useful after run completion and verify its recovery behavior under actual output loss, while preserving the Rust-owned PTY and operator boundary.

Status: complete for the read-only macOS terminal hardening slice; full-capacity throughput and later resize negotiation remain open.

Planned scope: add a bounded masked and control-neutralized retained transcript tail, expose it through a narrow typed Tauri read, set xterm to the controller's initial 80×24 grid, and exercise synthetic overflow and control sequences in the real macOS UI. Document limits and evidence. No terminal input, resize effect, or operator controls.

Decisions and rationale:

- [ADR 0014](docs/decisions/0014-tauri-bounded-retained-terminal.md) keeps retained output out of xterm. A suffix cannot reconstruct screen state, so the Tauri view requests up to 64 KiB of masked, control-neutralized text only when the operator asks. The capture read decrypts intersecting authenticated chunks and reads prefix overlap for secrets split at the tail boundary. Overlap beyond 64 KiB fails the read instead of breaking its memory bound.
- Match xterm's explicit 80×24 grid to the Rust controller's initial PTY size. Later cross-frontend resize needs a separate effect contract.
- The real 8 MiB ring was impractical to overflow within the GUI fixture window. A fake-secret-only 64 KiB ring knob exercises the same production eviction and reset code without changing the normal 8 MiB service capacity. The first unpaced 9 MiB attempt closed a helper socket response; a paced attempt stayed up but did not evict within 45 seconds. Both remain performance evidence, not a passed throughput test.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-engine/src/capture.rs`, `lib.rs`, `operator_service.rs` | Added authenticated raw-tail selection, bounded best-effort masking and control neutralization, and typed `masked_transcript_tail` service response. | Expose recent retained context without decrypting a whole run or replaying a partial terminal stream. |
| `apps/tauri/src-tauri/src/main.rs`, `src/main.tsx`, terminal and observation CSS | Allowed only the new typed tail read; added an on-demand retained text panel, explicit 80×24 xterm grid, and enough terminal height. | Keep the operator credential and PTY effects in Rust while making gap and post-run inspection usable. |
| `crates/hermetic-engine/src/lib.rs`, Tauri `service_lifecycle.rs`, `scripts/run-tauri-observation-fixture.sh` | Added a fake-secret-only test ring capacity and a stress fixture with synthetic output, OSC 8, and HTML-like text. | Reach the real eviction branch in a bounded GUI test. |
| `crates/hermetic-engine/tests/secure_capture.rs`, Tauri README, backend roadmap, ADR 0014, validation report | Covered chunk-boundary tails and masking; documented behavior, procedures, and limitations. | Make the tested contract reviewable. |

Verification:

| Command or manual procedure | Target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `npm run build` in `apps/tauri`; `cargo check -p hermetic-engine --locked`; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | arm64 macOS | Passed | [Terminal hardening validation](docs/validation/tauri-retained-terminal-hardening.md). |
| `cargo test -p hermetic-engine --test secure_capture --locked`; `cargo test -p hermetic-engine --test operator_socket --locked` | Engine and authenticated socket | Passed, 8 secure-capture and 1 socket test | Same report. |
| `./scripts/run-tauri-observation-fixture.sh --stress`, two bundled windows, synthetic `finish` intent and screenshots | Disposable fake-secret LaunchAgent, 64 KiB fixture ring | Passed; eviction gap, persistent partial warning, resumed output, literal untrusted text, neutralized retained tail, post-finish retained panel, and clean fixture exit observed | Same report. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings`; engine Clippy with recorded baseline allowances; `cargo fmt --all -- --check`; `sh -n scripts/run-tauri-observation-fixture.sh`; `git diff --check` | Modified Rust, shell, and docs | Passed | Same report. |

Limits: the large-output stress attempts did not establish full 8 MiB overflow throughput or production backpressure. The UI fixture did not click an OSC link; its no-op link handler is a code boundary. Known-value masking remains best effort. The fixed grid does not follow resizes from another frontend. The service still serializes reads and effects; no input, approval, disclosure, or cleanup control was added to Tauri. Signing and clean-machine validation remain open.

Next action: design concurrent read handling and effect idempotency at the operator socket before adding the first typed review/approval controls to Tauri.

### TAURI-003 — 2026-11-26T07:46:39Z — read-only terminal recovery slice

Objective: define how a Tauri terminal view reacts to missing or changed live output, then render bounded masked frames without granting keyboard or process authority to JavaScript.

Status: complete for the read-only macOS terminal prototype; terminal hardening and operator input remain open.

Planned scope: add a read-only xterm.js view for active runs, a latest-sequence marker to support tail reset after a gap, explicit stream-change and reconnect behavior, a bounded write queue and scrollback, synthetic validation, and a decision record. Keep historical output as neutral text or unavailable and do not add input, resize, link activation, operator intents, or frontend-owned PTY state.

Decisions and rationale:

- [ADR 0013](docs/decisions/0013-tauri-read-only-terminal-recovery.md) defines a gap as lost terminal state. The renderer clears its screen, skips to the service's latest frame, and labels all later rendering partial. A temporary disconnect freezes the visible screen until contiguous same-stream frames can be read again. A changed stream or invalid frame also resets to the tail; a finished run removes the emulator.
- Pin `@xterm/xterm` 6.0.0, lazy-load it only for an active run, disable stdin, use a no-op OSC 8 link handler, register no input or resize callback, and limit scrollback to 1000 lines. The Tauri Rust adapter remains a typed read-only client; the service and controller retain all PTY and run authority.
- Wait for each xterm write callback before requesting more data. The service caps each page at 128 KiB and reports a sequence gap from its 8 MiB ring. Best-effort masked output is still sensitive operator data and does not become a released result snapshot.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-engine/src/model.rs`, `observation.rs`, `operator_service.rs` | Added `latest_sequence` to bounded live-output pages. | Let a view reset and resume only from new tail output after a gap. |
| `apps/tauri/src-tauri/src/main.rs` | Added a narrow `live_terminal_page` read mapping with protocol shape checks; removed the prior metadata-only output request. | Let xterm receive masked frames without exposing arbitrary service commands or credentials. |
| `apps/tauri/src/terminal-view.tsx`, `terminal-recovery.ts`, terminal CSS, `main.tsx` | Added lazily loaded read-only xterm rendering, bounded sequential writes, independent cursor plan, partial-view warning, and terminal removal on run end. | Present live output while keeping uncertain screen history visibly uncertain. |
| `apps/tauri/package.json`, `package-lock.json`, `scripts/test-tauri-terminal-recovery.mjs` | Pinned xterm.js and added focused cursor-decision tests. | Reproduce the dependency and verify gap/stream handling without a huge GUI fixture. |
| `docs/decisions/0013-tauri-read-only-terminal-recovery.md`, `docs/validation/tauri-read-only-terminal.md`, Tauri/service/root READMEs and roadmap | Recorded contract, observed UI behavior, and remaining gates. | Keep prototype claims precise. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `node --experimental-strip-types --test scripts/test-tauri-terminal-recovery.mjs` | Node 24, macOS | Passed 3 cursor-plan tests | [Terminal validation](docs/validation/tauri-read-only-terminal.md). |
| `npm run build` in `apps/tauri`; `cargo check -p hermetic-engine --locked`; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | arm64 macOS | Passed | Same report. |
| `cargo test -p hermetic-engine observation::tests::clients_read_independently_and_eviction_is_explicit --locked`; `cargo test -p hermetic-engine --test operator_socket --locked` | Synthetic service and ring | Passed | Same report. |
| `./scripts/run-tauri-observation-fixture.sh`, macOS accessibility and screenshot | Disposable fake-secret LaunchAgent and unsigned Tauri bundle | Passed; terminal rendered synthetic `started`/`finished` output, ignored a harmless keyboard marker, and still rendered after cursor-plan refactor | Same report. |
| Tauri Clippy with `-D warnings`; engine Clippy with recorded baseline allowances; `cargo fmt --all -- --check`; `git diff --check` | Modified Rust and documentation | Passed | Same report. |

Limitations: the terminal view has no input, resize negotiation, historical transcript replay, or operator controls. A full 8 MiB gap and changed-stream path were tested by the cursor plan and ring tests, not by UI overflow. Full-screen terminal layout, malicious control sequences, masking effectiveness, high-rate output, production multi-window stress, signing, and clean-machine installation remain unvalidated. Only macOS was exercised; AppKit still uses stdio.

Next action: harden terminal isolation and resize/neutralized history, then add operator actions in small typed authority groups only after concurrent-client request handling and idempotency are designed.

### TAURI-002 — 2026-11-26T07:30:53Z — reconnecting read-only run view

Objective: consume the new durable event cursor from Tauri, present run state and an event timeline, and distinguish service disconnection from run completion.

Status: complete for the read-only macOS run-observation prototype.

Planned scope: add narrow typed Rust read requests for event and live-output page metadata, poll selected-run observations with bounded UI state, surface reconnect and output-gap states, and validate against a synthetic supervised run in two windows and after service restart. No operator actions, terminal emulator, or raw output rendering.

Decisions and rationale:

- Add `run_snapshot` to the service so Tauri can refresh run, attempt, manual-interval, and annotation state without fetching the legacy unbounded event list. Use `events_page` for durable event history. A selected window carries its own cursor and retries after connection loss.
- The Tauri Rust adapter exposes a typed `live_output_status` request that strips all terminal frames before returning stream sequence and gap metadata to JavaScript. No output bytes or generic operator command route were added to the webview.
- Keep the visible timeline to the latest 200 records while fetching at most five 100-event pages per poll. Reconcile the run-list row from the same refreshed snapshot. Show a disconnected view as unconfirmed and preserve its last displayed state until a successful read.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-engine/src/operator_service.rs` | Added the read-only `run_snapshot` command without the unbounded event array. | Support frequent frontend refresh while preserving legacy `run_detail`. |
| `apps/tauri/src-tauri/src/main.rs` | Added typed snapshot/event/output-status reads and removed `run_detail` from the webview allowlist; output bytes are discarded in Rust. | Preserve the service authority boundary and keep terminal content out of JavaScript. |
| `apps/tauri/src/main.tsx`, `src/run-observations.css` | Added per-run polling, numbered event timeline, attempt/current-state display, retry and gap messages, bounded display, and run-list synchronization. | Give each window a reconnecting read-only observation view. |
| `scripts/run-tauri-observation-fixture.sh`, socket test, Tauri README and roadmap, `docs/validation/tauri-run-observations.md` | Added a disposable two-process synthetic run fixture and documented manual validation and limits. | Test the actual bundle against one supervised helper. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `npm run build` in `apps/tauri`; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`; `cargo check -p hermetic-engine --locked` | arm64 macOS | Passed | [Run-view validation](docs/validation/tauri-run-observations.md). |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Synthetic local service | Passed, including `run_snapshot` without events | Same report. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings`; shell syntax check | Tauri Rust shell and fixture script | Passed | Same report. |
| `./scripts/run-tauri-observation-fixture.sh`, macOS accessibility and screenshot, forced helper crash | Two local Tauri processes and one fake-secret LaunchAgent | Passed; independent timeline loading, durable recovery event, and synchronized interrupted row/detail | Same report. |

Limitations: the run view is read-only and does not render terminal bytes. The UI displays at most the latest 200 events and polls rather than subscribing. The visible output-gap banner was not exercised with an 8 MiB overflow; the service unit test covers that condition. Two windows were inspected in turn, not in one accessibility snapshot. AppKit still uses stdio, and service upgrade, signing, clean-machine validation, terminal reconstruction, multi-client fairness, and operator actions remain open.

Next action: define a terminal reset/neutralization contract for output gaps and reconnect, then add a bounded xterm.js view behind the existing Rust-only input authority boundary.

### SERVICE-003 — 2026-11-26T07:18:22Z — reconnectable run observations

Objective: let two operator clients independently resume durable run events and bounded live output without consuming each other's view, while preserving the AppKit stdio request shape.

Status: complete for bounded event and live-output polling; terminal-state replay and frontend use remain open.

Planned scope: page the existing durable run-event sequence; give live masked output a per-run stream identity, sequence cursor, bounded page, and explicit eviction gap; preserve the legacy `live_output` response for AppKit; validate two clients, pagination, restart/gap behavior, and authorization on the socket. Do not add Tauri terminal UI or operator actions in this slice.

Decisions and rationale:

- [ADR 0012](docs/decisions/0012-operator-observation-cursors.md) keeps durable run events in the existing metadata store and bounds each new page to 100 records. A page includes a current run snapshot and a next cursor; no separate observer session is required.
- Live output remains masked best effort and ephemeral. Each active run has a random stream ID, 16 KiB maximum frames, an 8 MiB ring, 16–128 KiB page reads, and explicit gaps after eviction. Each client carries its own sequence cursor. A stream ID mismatch fails rather than silently applying a stale cursor after a lifecycle change.
- Preserve the old `live_output` response shape through an independent legacy cursor so AppKit's stdio bridge behavior does not change. Output pages do not drain the ring for other clients. Closing a client does not change the run.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-engine/src/store.rs`, `lib.rs`, `model.rs` | Added bounded durable event queries and the engine's output-page API. | Let clients resume run metadata without loading the full event history. |
| `crates/hermetic-engine/src/observation.rs` | Added per-run output ring, stream/frame cursors, independent legacy cursor, and gap calculation. | Prevent clients from competing for the same in-memory output. |
| `crates/hermetic-engine/src/operator_service.rs` | Added authenticated `events_page` and `live_output_page` commands with strict bounds and base64 frames. | Expose the new observation contract without changing effect permissions. |
| `crates/hermetic-engine/tests/operator_socket.rs` | Exercised two socket clients, legacy coexistence, event pagination, invalid inputs, and event continuity across service restart. | Verify behavior at the real local transport boundary. |
| `docs/decisions/0012-operator-observation-cursors.md`, `docs/validation/operator-observation-cursors.md`, service protocol and Tauri roadmap | Documented contract, validation, and remaining frontend/replay work. | Prevent a bounded live ring from being mistaken for durable terminal replay. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo test -p hermetic-engine observation::tests::clients_read_independently_and_eviction_is_explicit --locked` | arm64 macOS | Passed | [Cursor validation](docs/validation/operator-observation-cursors.md). |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Synthetic local socket and fake secrets | Passed | Same report. |
| `cargo test -p hermetic-engine --test execution_engine --locked` | Existing lifecycle regression | Passed, 13 tests | Same report. |
| `cargo clippy -p hermetic-engine --locked -- -D warnings -A clippy::collapsible-if -A clippy::needless-pass-by-value -A clippy::unused-self -A clippy::too-many-lines` | Engine and dependencies | Passed with allowances for pre-existing unrelated warnings | Same report. |

Limitations: this is bounded polling, not a push subscription. Live frames are available only while the run is active and are lost on service restart; clients must refresh durable run state and use retained masked transcript where available. `run_detail` and other lists remain unpaged, socket requests remain serialized, and Tauri does not consume the new pages yet. No terminal-state reconstruction or Linux implementation was added.

Next action: add a typed Tauri observation client and a read-only reconnecting run view, then design terminal-state reset/neutralization and bounded delivery before xterm.js or operator controls.

### SERVICE-002 — 2026-11-26T07:00:14Z — macOS per-user operator supervision

Objective: make the Tauri prototype attach to or start a per-user supervised Rust operator service that outlives its window, while preserving the existing AppKit bridge path.

Status: complete for the disposable macOS supervision prototype; production upgrade and installation remain open.

Planned scope: bundle the Rust operator helper with Tauri, add a private runtime directory and deterministic LaunchAgent configuration, start/attach without passing operator credentials to JavaScript, test with a disposable fake-secret fixture, document lifecycle and remaining reconnect/output work. Do not install an agent into the user's normal Library during tests or migrate AppKit in this slice.

Decisions and rationale:

- [ADR 0011](docs/decisions/0011-macos-supervised-operator.md) selects an on-demand per-user LaunchAgent for the macOS prototype. Tauri attaches or bootstraps it on a read; the service continues to own the engine, PTY, socket credential, and all effects. No JavaScript command or credential surface was added.
- Copy the bundled helper to a digest-named private path before bootstrap. The loaded agent retains a stable executable across bundle replacement. Reject a changed or insecure plist rather than silently upgrading or killing a running service. A deliberate upgrade policy remains a release prerequisite.
- Keep fixture fake secrets scoped to an explicit temporary runtime-root override. The normal app-local data path does not request fake secrets. AppKit's existing stdio bridge and all engine crates remain unchanged.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `scripts/prepare-tauri-helper.sh`, `apps/tauri/package.json`, `src-tauri/tauri.conf.json`, `.gitignore` | Build and bundle the existing release `operator-bridge` sidecar for the macOS target. | Ship one shared Rust authority implementation with the Tauri prototype. |
| `apps/tauri/src-tauri/src/service_lifecycle.rs`, `main.rs`, Rust manifest/lockfile | Add private runtime and helper checks, a deterministic owner-only LaunchAgent, attach/bootstrap and readiness checks, and a temporary CLI test entry point. | Keep the service alive independently of Tauri without moving authority into the webview. |
| `scripts/test-tauri-supervision.sh`, `scripts/run-tauri-prototype.sh` | Add disposable supervised fixtures and test frontend exit, run completion, forced crash restart, and insecure configuration rejection. | Exercise the lifecycle without installing into the user's normal Library or using real secrets. |
| `docs/decisions/0011-macos-supervised-operator.md`, `docs/validation/tauri-macos-supervision.md`, roadmap, service/Tauri/root READMEs | Record the implemented boundary, checks, and remaining production work. | Keep prototype claims precise. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `npm run tauri build -- --bundles app` | arm64 macOS unsigned bundle | Passed; helper included, 14.72 MiB app | [Supervision validation](docs/validation/tauri-macos-supervision.md). |
| `./scripts/test-tauri-supervision.sh` | Disposable fake-secret LaunchAgent | Passed: run after frontend exit, restart after SIGKILL, insecure plist rejection | Same report. |
| `./scripts/run-tauri-prototype.sh --supervised`, accessibility inspection | Disposable fake-secret bundled window | Passed: connected project, session, versions, stored Markdown; temporary agent cleaned up | Same report. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings`, `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml -- --check`, shell syntax checks, `git diff --check` | Modified Tauri and scripts | Passed | Same report. |

Limitations: tests used a temporary runtime root and fake secrets. Normal app-local data/Keychain, login persistence, clean-machine install, service upgrade, signing, and notarization remain unvalidated or unimplemented. The Tauri UI remains read-only; AppKit still uses stdio. There are no bounded event/output cursors or concurrent-client guarantees.

Next action: add a resumable, bounded observation protocol with durable event cursors and explicit output gaps, then validate two clients and Tauri reconnect before adding live xterm.js or operator actions.


### TAURI-001 — 2026-11-26T06:33:23Z — macOS Tauri operator prototype

Objective: build the first macOS Tauri/React frontend against the shared Rust operator socket and document the backend work required for live terminal and execution parity.

Status: complete for the read-only macOS prototype.

Planned scope: pin a Tauri 2/React/Vite toolchain; implement a Rust-only credential and socket client with a read-only command allowlist; provide project, runbook, immutable version, diff, and run-history navigation; exercise a synthetic local service; document supervision, event cursors, multi-client transport, and AppKit migration as next backend changes. This slice will not add approval, manual input, disclosure, or live PTY presentation.

Decisions and rationale:

- Tauri's Rust process is a narrow client of the existing operator socket. The webview can invoke only typed read requests; it never receives the credential or a generic operator command tunnel. The service remains the sole owner of run state, approval policy, metadata, and PTY effects.
- Use plain text for stored Markdown and service-produced diffs. The prototype does not independently parse executable fences or render arbitrary Markdown HTML; extracted steps and hashes come from the Rust snapshot.
- Keep the fixture disposable and synthetic. The launcher seeds an inert demo through the established bridge, starts a fake-secret service, and closes it with the app. A separate installed supervisor and interactive xterm.js path belong to later backend slices, recorded in [the Tauri backend roadmap](docs/future/tauri-operator-backend.md).

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `apps/tauri/package.json`, lockfile, Vite/TypeScript config, `src-tauri/Cargo.toml` and lockfile, Tauri config/capability/icon | Added a pinned, isolated Tauri 2 + React 19 macOS project with local-only development URL, a single window, CSP, and reused Hermetic artwork. | Build the first real frontend without changing existing engine crates or AppKit packaging. |
| `apps/tauri/src-tauri/src/main.rs` | Added a typed read-only operator socket client with version/request correlation, private socket/credential checks, bounded responses, and blocking IPC off the UI thread. | Keep operator credentials and transport policy in Rust, away from JavaScript. |
| `apps/tauri/src/main.tsx`, `src/style.css` | Added project/session/runbook navigation, immutable version selection, exact source, Rust-produced diffs and executable steps, version inspector, scoped run history, refresh, and unavailable-service state. | Test useful Tauri presentation against the real service contract. |
| `scripts/run-tauri-prototype.sh`, `.gitignore` | Added a disposable fake-secret launcher for development or unsigned local app, and ignored generated frontend/Tauri output. | Make the prototype inspectable without touching the user's normal database or Keychain. |
| `apps/tauri/README.md`, `docs/future/tauri-operator-backend.md`, `docs/validation/tauri-macos-prototype.md`, root `README.md` | Documented setup, manual UI evidence, and the ordered service supervision, replay/cursor, concurrency, AppKit migration, action, and xterm.js work. | Keep prototype claims and next backend dependencies explicit. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `npm ci --offline --no-audit --no-fund` and `npm run build` in `apps/tauri` | arm64 macOS, Node 24.21.0, npm 11.19.0 | Passed | [Tauri validation](docs/validation/tauri-macos-prototype.md). |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings` | Rust 1.90.0, macOS | Passed | Same report. |
| `npm run tauri build -- --bundles app` | arm64 macOS local unsigned app | Passed | 9.63 MiB bundle; same report. |
| `./scripts/run-tauri-prototype.sh --bundle`, macOS accessibility inspection and screenshot | Disposable fake-secret local service | Passed for connected navigation, source, version switch, diff, steps, and offline error presentation | Same report. |
| `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml -- --check`, `sh -n scripts/run-tauri-prototype.sh`, `git diff --check` | Modified files | Passed | Same report. |

Limitations: Tauri operator actions, xterm.js, live/replayable output, production service supervision, multiple-window behavior, signing, notarization, and clean-target testing are not implemented. The fixture has no runs, so populated run history was not manually verified in Tauri. Only macOS was exercised. No existing Rust engine or shell crate behavior was changed.

Next action: implement supervised service startup and bounded reconnectable event/output cursors, then add Tauri live output and operator actions in authority groups while rerunning AppKit and service regression checks.


### SERVICE-001 — 2026-11-26T05:54:15Z — shared operator service boundary

Objective: record the frontend-neutral service decision and implement a versioned local operator socket that can remain available when a frontend disconnects.

Status: complete for the operator socket prototype; supervision and AppKit migration remain future work.

Planned scope: extract the existing operator request dispatcher from the stdio binary into reusable Rust code; add an authenticated owner-only Unix socket transport with serialized engine access and idle polling; retain the AppKit stdio path; validate reconnect and service lifetime with synthetic fixtures. No Tauri or VS Code UI implementation in this increment.

Decisions and rationale:

- [ADR 0010](docs/decisions/0010-shared-operator-service.md) keeps one Rust dispatcher and two transports. The socket requires its own credential and protocol version 1; MCP credentials remain a distinct authority surface. The current AppKit child continues on stdio so the local unsigned candidate's behavior is preserved during the prototype.
- The service process polls controller events while no frontend is connected. One request per socket connection keeps connection loss separate from run lifecycle. The prototype serializes requests and bounds request size and read time; concurrency and event replay need further design before frontend migration.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-engine/src/operator_service.rs`, `src/lib.rs`, `src/bin/operator-bridge.rs` | Moved operator request handling into a reusable library module; retained stdio compatibility; added versioned socket requests, owner-only credential/socket checks, authentication, request limits, and idle run polling. | Let a separately started Rust process own runs across frontend disconnects while preserving the existing app path. |
| `crates/hermetic-engine/tests/operator_socket.rs` | Starts a synthetic service, rejects an MCP-like credential and an unsupported protocol version, disconnects between calls, runs a one-second step without any connected frontend, and reconnects to inspect its completed attempt. | Exercise the new authority and lifecycle boundary with a real PTY. |
| `docs/decisions/0010-shared-operator-service.md`, `docs/operator-service-prototype.md`, `README.md` | Recorded architecture, wire format, prototype invocation, limits, and migration prerequisites. | Keep the current release claims distinct from the service experiment. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo test -p hermetic-engine` | arm64 macOS 26.3.1 | Passed | New operator socket test, 26 other active engine/integration tests, and doc tests passed; Keychain and performance tests retain their existing explicit ignored status. |
| `./scripts/build-macos.sh` | arm64 macOS app | Passed | Bundled app and bridge built after dispatcher extraction. |
| `./scripts/smoke-macos.sh` | arm64 macOS app and stdio bridge | Passed | Foundation harness, 24 Swift native tests, and operator bridge smoke passed. |
| `cargo clippy -p hermetic-engine --bin operator-bridge -- -D warnings -A clippy::collapsible_if -A clippy::needless_pass_by_value -A clippy::unused_self -A clippy::too_many_lines` | Rust workspace | Passed with explicit exemptions for pre-existing lint findings in core, agent, engine | The unmodified sources prevented an unqualified `-D warnings` pass; new operator module findings were corrected. |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations: this socket mode is not launched or supervised by the packaged app. AppKit still owns its stdio bridge; closing that app was not claimed to preserve its active child. The socket transport has no resumable event/output cursor, service credential provisioning UI, or production multi-client behavior. Only macOS was exercised. No implementation changes were made to platform shell adapters or to synced sources.

Next action: add a supervised service lifecycle and reconnectable, bounded event/output protocol, then migrate AppKit to it before building Tauri or VS Code operator controls.


### EXEC-UX-002 — 2026-11-26T03:27:45Z — remove Environment execution-details disclosure

Objective: remove the disclosure triangle and verbose run-information block below the initial
working-directory source label.

Status: complete at 2026-11-26T03:29:03Z.

Planned scope: remove the Environment section control, its hidden label and now-unused presentation
state without changing run preparation or approval behavior; then format, build, and run native
checks.

Actual changes and decisions:

- Removed the **Execution Details** disclosure button and its verbose hidden label from the
  Environment inspector section.
- Removed the label's formatting, toggle action, update calls, rendered settings-string builder, and
  presentation-only cwd/shell caches; environment selection, cwd-source indication, approval
  snapshots, run preparation fields, and engine behavior are unchanged.
- The first build found two remaining label-styling references; removing them completed the cleanup
  before final validation.

Verification:

- Confirmed no removed disclosure/settings symbols remain; strict Swift formatting and
  `git diff --check` passed.
- Final `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness,
  operator bridge smoke, and all 24 native tests passed.

### NAV-UX-004 — 2026-11-26T03:14:34Z — complete history mode transition on run selection

Objective: show the run summary and History action bar whenever a retained run is selected,
regardless of the previously active central reader mode.

Status: complete at 2026-11-26T03:15:17Z.

Planned scope: route history-row selection through the same complete reader-mode transition as the
top toolbar, preserving terminal transcript selection and avoiding duplicate history loads; then
format, build, and run native checks.

Actual changes and decisions:

- Replaced the partial `mode.selectedSegment = 3` plus direct history load with
  `selectReviewMode(3)`, the shared transition used by the top toolbar and menu.
- The shared transition immediately reveals the run summary/annotation/disclosure/cleanup action
  bar and then loads the selected history once; historical terminal selection remains unchanged.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 24 native tests passed.

### TERM-UX-010 — 2026-11-26T02:57:49Z — read-only historical terminal transcript

Objective: show the selected retained run in the terminal pane without replaying evidence through
the live terminal emulator, and disclose the run currently shown there.

Status: complete at 2026-11-26T03:01:02Z.

Planned scope: add a terminal-styled read-only transcript surface, neutralize retained control
characters, switch between live and historical surfaces by selected run, label the displayed mode
and run, bind terminal disclosure to the displayed run, preserve the live emulator and input gate,
cover formatting/state behavior, update documentation, then format, build, and run native checks.

Actual changes and decisions:

- Added a black, monospaced, selectable, read-only Historical Transcript surface alongside the
  untouched SwiftTerm live emulator. Selecting a retained non-active run reveals and sizes the
  terminal pane, loads its masked transcript, and labels the pane with its abbreviated run ID.
- Historical bytes are displayed chronologically rather than replayed: carriage returns become
  line breaks and C0/DEL controls use visible control pictures, so ANSI and other terminal controls
  cannot hide or rearrange retained evidence.
- Historical mode disables manual input and live run actions, shows only contextual disclosure when
  the run has a completed attempt, and prevents live polling from overwriting the historical
  toolbar state. The live emulator continues receiving hidden output while history is inspected.
- Selecting the active run or preparing a new run restores the real Live Terminal and binds the
  displayed run ID accordingly. Terminal-toolbar disclosure now always targets
  `terminalDisplayedRunID`, whether live/finished or historical, rather than an unrelated History
  selection.
- Clears historical disclosure and shows a selection prompt when the history scope has no run;
  retains the existing central History reader independently.
- Added unit coverage for CR/CRLF normalization and visible control neutralization, and updated the
  operator guide with live/historical behavior and disclosure targeting.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 24 native tests passed.

### DISC-UX-009 — 2026-11-26T02:47:56Z — disclose from finished terminal toolbar

Objective: let the operator disclose a just-finished run directly from the Live Terminal toolbar
without first navigating to retained history.

Status: complete at 2026-11-26T02:49:44Z.

Planned scope: show a contextual Disclose action when the Finish Run action disappears, bind it
explicitly to the terminal's active run, reuse the existing disclosure selection/preview/release
workflow, cover finished/interrupted availability, then format, build, and run native checks.

Actual changes and decisions:

- Added a hidden-by-default **Disclose…** button to the Live Terminal action group. Finished runs
  expose it when **Finish Run** is no longer available; interrupted runs do not.
- Bound the terminal action explicitly to `activeRunID`, so an unrelated retained History selection
  cannot redirect disclosure. History and terminal entry points now share one internal
  client/scope/preview/release implementation.
- Hides any prior disclosure action immediately when preparing a new run, before the first run-state
  poll arrives.
- Added state-model coverage for finished versus interrupted disclosure availability and updated the
  operator guide with both disclosure entry points.
- The first build found an Objective-C selector ambiguity from an overloaded helper name; renaming
  the internal helper resolved it before final validation.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- Final `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness,
  operator bridge smoke, and all 23 native tests passed.

### NAV-UX-003 — 2026-11-26T02:40:53Z — update summary for selected history run

Objective: keep the central run summary synchronized with the retained run selected in either
history tab.

Status: complete at 2026-11-26T02:41:39Z.

Planned scope: populate the run/state/attempt/manual-interval/capture summary from retained run
detail, reject stale detail and transcript responses after rapid selection changes, then format,
build, and run native checks.

Actual changes and decisions:

- Updated the central summary from the selected retained run's detail response, including its
  abbreviated ID, lifecycle/advancement, attempt count, manual-interval count, and capture state.
- Resets the summary to **No run selected** when the active history scope has no selection.
- Added selected-run identity checks to both detail and masked-transcript callbacks so a slower
  response for a previous selection cannot overwrite the newly selected run's summary or reader.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### NAV-UX-002 — 2026-11-26T02:23:25Z — split session and project run history

Objective: make session-relative run evidence the default while retaining an explicit project-wide
history view.

Status: complete at 2026-11-26T02:27:31Z.

Planned scope: add Session History and All History tabs to the sidebar, add a bounded operator query
for runs belonging to one session, keep stable selection behavior within the visible scope, clear
out-of-scope selections on session/tab changes, update documentation, then format, build, and run
native checks.

Actual changes and decisions:

- Replaced the single Run History outline with native **Session History** and **All History** tabs;
  Session History is selected by default, while All History retains the selected project's complete
  retained-run view.
- Added a session-scoped run query through the existing operator-only bridge and engine/store
  boundary. The SQL joins immutable versions and runbooks to the selected session rather than
  inferring membership from whichever runbooks happen to be loaded in the UI.
- Refreshes session history when the session changes, after project-wide run refreshes, and after
  new run activity. Switching scopes preserves a visible run selection when valid and clears an
  out-of-scope selection rather than leaving misleading evidence displayed.
- Extended stable-ID navigation restoration to both history outlines and kept lifecycle labels
  synchronized in both collections.
- Added engine coverage proving project and session run queries isolate their respective runs, and
  updated the macOS operator guide with the two history scopes.
- The first native build exposed an incorrect use of AppKit's tab-index API; a centralized selected
  item lookup corrected the compile-time issue before final validation.

Verification:

- `cargo test -p hermetic-engine project_run_history_excludes_runs_from_other_projects` passed,
  including the new session-isolation assertions.
- Rust formatting, strict Swift formatting, and `git diff --check` passed.
- Final `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness,
  operator bridge smoke, and all 23 native tests passed.

### NAV-UX-001 — 2026-11-25T06:04:13Z — preserve sidebar outline selections

Objective: keep selected Projects and Run History rows visibly highlighted across periodic data
refreshes.

Status: complete at 2026-11-25T06:04:51Z.

Planned scope: capture selected stable node IDs before rebuilding navigation trees, restore matching
rows after reload and expansion without replaying user-selection behavior, then format, build, and
run native checks.

Actual changes and decisions:

- Confirmed periodic catalog and lifecycle refreshes recreate navigation nodes and call
  `reloadData()`, which discarded AppKit's object-based row selection even though the controller's
  selected project or run ID remained intact.
- Captures the selected stable ID independently for each outline before rebuilding, recursively
  resolves its replacement node, and restores the row highlight after expansion.
- Suppresses outline selection callbacks during programmatic restoration so refreshes do not
  replay project/run loading or deselect the other outline as if the operator clicked a row.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### MCP-UX-002 — 2026-11-25T05:45:33Z — keep Settings open after client dialogs

Objective: preserve the visible Clients settings workflow after pairing or revocation dialogs close.

Status: complete at 2026-11-25T05:46:08Z.

Planned scope: parent the generated-configuration and revoke-confirmation sheets to Settings,
restore Settings focus when each closes, preserve pairing and revocation behavior, then format,
build, and run native checks.

Actual changes and decisions:

- Attached both client-related sheets to the Settings window instead of the main operator window.
- Restores the Settings window as key and visible after the generated configuration closes and
  after either outcome of the revoke confirmation; client-list refresh behavior is unchanged.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### MCP-UX-001 — 2026-11-25T05:31:27Z — consolidate client management in Settings

Objective: make the Clients settings tab a complete, readable workspace instead of a launcher for
nested pairing and access-management dialogs.

Status: complete at 2026-11-25T05:34:53Z.

Planned scope: embed pairing name/project controls, active-client selection, project-grant
checkboxes, and save/revoke actions in the tab; format text and spacing consistently with Storage
and Execution; retain confirmation for destructive revocation and a copyable generated
configuration after pairing; update documentation, then format, build, and run native checks.

Actual changes and decisions:

- Replaced **Pair New Client…** and **Manage Paired Clients…** launch buttons with two formatted
  in-tab sections: **Pair a client** and **Manage project access**.
- Pairing now takes the installation name and initial project directly in aligned rows. Successful
  pairing refreshes the active-client list and still presents the generated configuration in a
  copyable monospaced sheet because transferring that complete artifact is a distinct task.
- Active clients, abbreviated IDs, and grant counts are selected in the tab. Existing projects are
  shown as embedded scrollable checkboxes with in-place **Save Project Access**.
- Revocation remains a warning confirmation because it rejects future requests and removes the
  credential file; after confirmation, the embedded client state refreshes automatically.
- Enlarged the resizable Settings window to accommodate the consolidated workflow, added wrapping,
  headings, separators, spacing, disabled/empty states, and accessibility labels, and updated the
  README and operator guide to the new paths.
- The first build exposed a mismatched local parameter reference in the refresh helper; correcting
  it restored compilation before final validation.

Verification:

- Confirmed obsolete nested-dialog labels and methods are absent; strict Swift formatting and
  `git diff --check` passed.
- Final `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness,
  operator bridge smoke, and all 23 native tests passed.

### RET-UX-009 — 2026-11-25T05:09:25Z — enlarge and format cleanup confirmation

Objective: make the destructive cleanup confirmation easier to scan and verify before approval.

Status: complete at 2026-11-25T05:10:53Z.

Planned scope: replace the dense semicolon-delimited confirmation text with a wider structured
summary, human-readable values, a distinct selectable plan digest, and clearly separated deletion
caveats while preserving active-run protection and digest-bound confirmation; then format, build,
and run native checks.

Actual changes and decisions:

- Replaced the dense confirmation paragraph with a 612-point-wide summary containing one labeled
  fact per row for cleanup mode, protection state, transcript chunks, disclosures, secure
  references, estimated space, and version preservation.
- Humanized cleanup mode and Boolean values, formatted estimated reclaimed space with macOS byte
  units, and placed the plan digest in a selectable monospaced wrapping field.
- Separated the physical-erasure and Keychain caveat beneath the digest while retaining the warning
  style, disabled confirmation for protected active runs, and exact plan-digest submission.
- The first build exposed actor isolation on the local AppKit row helper; marking that helper
  `@MainActor` corrected the compile-time issue before final validation.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- Final `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness,
  operator bridge smoke, and all 23 native tests passed.

### RET-UX-008 — 2026-11-25T05:05:33Z — simplify cleanup checkbox row

Objective: remove the visually unnecessary label beside the cleanup snapshot checkbox.

Status: complete at 2026-11-25T05:06:06Z.

Planned scope: place the checkbox beneath Mode without a visible label, align it with the popup,
preserve accessibility and behavior, then format, build, and run native checks.

Actual changes and decisions:

- Removed the visible **Snapshot** label and retained an invisible alignment spacer so the checkbox
  sits directly below and aligns with the Mode popup.
- Preserved the checkbox title, accessibility label, sizing, and cleanup request behavior.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-007 — 2026-11-25T05:03:01Z — align cleanup sheet with disclosure

Objective: make the initial Clean Up Run sheet visually consistent with the initial Disclose sheet.

Status: complete at 2026-11-25T05:03:46Z.

Planned scope: use the same labeled-row dimensions, popup width, spacing, and accessory padding as
Disclose while preserving cleanup scope selection and preview behavior, then format, build, and run
native checks.

Actual changes and decisions:

- Rebuilt the cleanup accessory as two labeled rows, **Mode** and **Snapshot**, matching Disclose's
  60-point label column, 420-point control column, 8-point row spacing, and 12-point vertical inset.
- Retained the output/full-record choices, frozen-snapshot checkbox, accessibility descriptions,
  and digest-bound preview and confirmation behavior.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### EXEC-UX-001 — 2026-11-25T04:56:57Z — align Execution settings rows

Objective: give the Execution tab the same readable table-like form treatment as Storage.

Status: complete at 2026-11-25T04:57:37Z.

Planned scope: constrain explanatory text to wrap, place each label and input on one aligned row,
add spacing around the input section, preserve execution-context persistence, then format, build,
and run native checks.

Actual changes and decisions:

- Constrained the Execution explanation to the pane's usable width so it wraps cleanly.
- Replaced vertically interleaved controls with two explicit horizontal rows using the same
  210-point label and 300-point input columns as Storage.
- Added accessibility labels to both inputs and extra spacing above and below the input section;
  saving continues to use the existing user-default keys and behavior.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-006 — 2026-11-25T04:49:09Z — improve retention units and spacing

Objective: make the Storage retention section easier to read and edit without changing its byte-
based service contract.

Status: complete at 2026-11-25T04:50:25Z.

Planned scope: constrain explanatory text to wrap, separate stored size from cleanup status, present
editable size thresholds in kilobytes with boundary conversion, add spacing around the value rows,
then format, build, and run native checks.

Actual changes and decisions:

- Constrained the explanatory and pressure labels to the Storage pane's usable width so long text
  wraps instead of clipping at the right edge.
- Split stored transcript size and cleanup-required status with a blank line and present stored size
  in kilobytes.
- Changed the quota, per-run warning, and free-space warning labels, accessibility descriptions, and
  input values to kilobytes. Values are rounded up for display and safely converted back to bytes on
  save, including overflow validation; the service and persisted representation remain unchanged.
- Added custom spacing above and below the retention value rows.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-005 — 2026-11-25T04:42:07Z — restore visible retention inputs

Objective: keep the left-aligned label/value layout while ensuring every retention input remains
visible.

Status: complete at 2026-11-25T04:42:48Z.

Planned scope: replace the collapsing grid with explicit horizontal rows sharing a fixed label
width, preserve field sizing and behavior, then format, build, and run native checks.

Actual changes and decisions:

- Replaced `NSGridView`, which collapsed the input column at runtime, with four explicit horizontal
  stack rows inside a vertical table stack.
- Gave every left-aligned label the same 210-point width and retained the existing 300-point input
  widths, producing stable aligned columns without hiding the controls.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-004 — 2026-11-25T04:37:22Z — left-align retention setting labels

Objective: correct the Storage retention grid's right-heavy visual alignment.

Status: complete at 2026-11-25T04:38:06Z.

Planned scope: left-align the grid's label column while preserving the two-column layout and input
alignment, then format, build, and run native checks.

Actual changes and decisions:

- Changed the retention grid's label column from trailing to leading placement so its entries align
  visually with the left edge while the input column remains aligned and fill-sized.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-003 — 2026-11-25T04:22:47Z — align retention settings as label/value rows

Objective: present the Storage retention inputs in a compact table-like layout with each input to
the right of its label.

Status: complete at 2026-11-25T04:23:23Z.

Planned scope: replace the vertically interleaved labels and fields with aligned two-column rows,
preserve accessibility and retention behavior, then format, build, and run native checks.

Actual changes and decisions:

- Replaced the interleaved vertical controls with an `NSGridView`: labels occupy a trailing-aligned
  first column and inputs share a fill-aligned second column.
- Vertically centered every label/value row and retained the existing field widths, accessibility
  labels, pressure summary, validation, and save behavior.

Verification:

- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-002 — 2026-11-25T04:10:00Z — embed retention policy in Storage settings

Objective: make application-wide retention warnings editable directly in the Settings Storage tab
instead of opening a separate window.

Status: complete at 2026-11-25T04:16:43Z.

Planned scope: retain and refresh the four policy fields and storage-pressure summary within the
Storage view, save changes in place with positive-number validation, remove the secondary policy
sheet, update operator documentation, then rebuild and run native checks.

Actual changes and decisions:

- Embedded the current maximum-age, transcript-quota, per-run, and free-space thresholds directly
  in Settings › Storage, along with the current transcript usage and cleanup-pressure state.
- Refreshes retention data whenever Settings opens and saves changes in place; the age threshold can
  be blank, while configured values are validated as positive whole numbers before submission.
- Removed the policy alert, kept destructive cleanup exclusively in the selected run's History
  actions, and made the enlarged Settings window resizable with a minimum size that keeps the form
  usable.
- Updated the README and macOS operator guide to point directly to Settings › Storage.

Verification:

- Confirmed no `manageRetentionPolicy` or **Retention Policy…** window references remain.
- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### RET-UX-001 — 2026-11-25T04:00:30Z — separate retention policy from run cleanup

Objective: clearly distinguish application-wide retention warnings from destructive cleanup of one
selected run.

Status: complete at 2026-11-25T04:02:30Z.

Planned scope: move global thresholds to Settings › Storage › Retention Policy without requiring a
run; replace the history action with Clean Up Run; keep cleanup scope, preview digest, active-run
protection, and confirmation in the selected-run workflow; then rebuild and run native checks.

Actual changes and decisions:

- Replaced the history-adjacent **Retention…** action with **Clean Up Run…**. It requires a selected
  retained run, chooses output-only or full-record mode and optional frozen-snapshot content, then
  previews and confirms the exact digest-bound cleanup plan.
- Changed Settings › Storage to **Retention Policy…**. It requires no selected run, edits only the
  singleton application-wide age/quota/per-run/free-space warning thresholds, displays overall
  pressure, and saves without starting a cleanup workflow.
- Extracted cleanup preview/confirmation into a selected-run helper while preserving active-run
  protection, immutable-version and secure-reference preservation, plan-digest validation, and job
  status refresh.
- Updated Settings copy, README, and the operator guide to explain the separate scopes and paths.

Verification:

- Confirmed no obsolete `manageRetention`, **Retention…**, or **Retention & Cleanup…** UI/document
  references remain.
- Strict Swift formatting and `git diff --check` passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### DISC-UX-008 — 2026-11-25T03:52:32Z — separate disclosure default and cancel keys

Objective: support both Return as the emphasized **Done** action and Escape as its non-revoking
cancel equivalent in Manage Existing.

Status: complete at 2026-11-25T03:53:10Z.

Planned scope: keep Return on the default button, handle Escape at the sheet event boundary, remove
the conflicting single-button Escape assignment, clean up the event monitor with sheet completion,
then rebuild and run native checks.

Actual changes and decisions:

- Confirmed the conflict: one button cell cannot simultaneously use Return and Escape as its single
  key equivalent, and assigning the cell as the default displaced the prior Escape behavior.
- Kept **Done** as the true Return/default action and installed a sheet-scoped local key monitor for
  key code 53. Escape ends only the active disclosure-management sheet with
  `.alertFirstButtonReturn`, exactly matching Done and never entering the revoke branch.
- The monitor is installed only for the sheet lifetime and removed in every sheet completion path,
  avoiding a persistent application-wide keyboard hook.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### DISC-UX-007 — 2026-11-25T03:50:54Z — emphasize disclosure Done action

Objective: present **Done** as the default Manage Existing action while retaining Escape dismissal.

Status: complete at 2026-11-25T03:51:26Z.

Planned scope: assign the Done button cell as the alert window default in populated and empty
states, preserve its Escape key equivalent, then rebuild and run native checks.

Actual changes and decisions:

- Assigned the **Done** button cell as the alert window's default button after all buttons are added,
  restoring the standard emphasized default appearance and Return-key action while retaining the
  explicit Escape key equivalent on the same non-revoking action.
- Applied the behavior to both populated and empty disclosure-management states.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### DISC-UX-006 — 2026-11-25T03:46:22Z — close disclosure management with Escape

Objective: make Escape close Manage Existing without revoking a snapshot.

Status: complete after correction at 2026-11-25T03:49:34Z.

Planned scope: assign Escape to **Done** for both populated and empty disclosure-management states,
then rebuild and run native checks.

Actual changes and decisions:

- Assigned the Escape key equivalent to **Done** in both the populated and empty Manage Existing
  alerts. Escape therefore follows the existing non-revoking dismissal path in every state.
- Corrected the initial edit after testing showed it had matched the similarly structured Manage
  MCP Clients alert instead of Manage Existing Disclosures. Removed that unintended change and
  bound Escape to the two disclosure-management **Done** buttons specifically.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.
- Repeated the build and smoke suite after the target correction with the same passing result.

### DISC-UX-005 — 2026-11-25T03:43:59Z — size existing-disclosure selection

Objective: ensure Manage Existing visibly presents released snapshots and cannot revoke without a
valid selection.

Status: complete at 2026-11-25T03:44:33Z.

Planned scope: place the popup in a sized padded accessory container, select its first item, guard
the selected index before revocation, then rebuild and run native checks.

Actual changes and decisions:

- Wrapped the existing-disclosure popup in a 500-point-wide accessory stack with ten points of
  vertical padding so `NSAlert` receives a nonzero, stable layout instead of a bare zero-frame
  popup.
- Explicitly selects the first active snapshot after population.
- Validates the selected index against the active snapshot list before sending a revoke request and
  reports a non-destructive status message if AppKit supplies no valid selection.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### DISC-UX-004 — 2026-11-25T03:39:15Z — clarify initial disclosure controls

Objective: make disclosure destination and scope immediately understandable and favor complete-run
review when multiple completed attempts are available.

Status: complete at 2026-11-25T03:40:12Z.

Planned scope: label the client and attempt popups, default scope to all completed attempts, add
balanced vertical spacing around the popup section, then rebuild and run native checks.

Actual changes and decisions:

- Added aligned **Client** and **Attempt** labels before their respective popup controls.
- Selected **Bundle all completed attempts** after populating the scope popup, making complete-run
  disclosure the initial choice while preserving individual-attempt selection.
- Wrapped both rows in a padded vertical stack with twelve points above and below the controls and
  eight points between rows.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### DISC-UX-003 — 2026-11-25T03:29:20Z — cancel disclosure preview with Escape

Objective: make Escape close the disclosure preview as the non-releasing cancel action.

Status: complete at 2026-11-25T03:29:50Z.

Planned scope: assign the standard Escape key equivalent to **Keep Withheld**, retain pending-state
cleanup, rebuild the macOS app, and run native smoke checks.

Actual changes and decisions:

- Assigned the Escape key equivalent to **Keep Withheld**, making it the disclosure preview sheet's
  standard cancel action. It follows the existing non-releasing path, closes the sheet, and clears
  the pending preview and request.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.

### DISC-UX-002 — 2026-11-25T03:24:19Z — improve disclosure preview window

Objective: make exact disclosure review comfortable for large snapshots by presenting it in a
proper titled window with scrollable content.

Status: complete at 2026-11-25T03:26:07Z.

Planned scope: replace the alert accessory text view with a titled sheet, preserve destination and
digest context, provide a vertically and horizontally scrollable read-only monospaced preview,
retain explicit Release Snapshot and Keep Withheld actions, then rebuild and run native checks.

Actual changes and decisions:

- Replaced the disclosure confirmation alert's fixed accessory text view with a resizable titled
  sheet named **Disclosure Preview**.
- Kept the exact destination, payload SHA-256, irreversibility warning, preview digest, and original
  disclosure request bound to the confirmation action.
- Added a read-only selectable monospaced preview inside an `NSScrollView` with vertical and
  horizontal scrollers, a 560×360 minimum window size, and a larger 780×560 initial review area.
- Preserved explicit **Release Snapshot** and **Keep Withheld** actions. Closing without release
  clears the pending preview/request; release still uses the preview digest and retains the complete
  disclosure-ID confirmation and copy workflow.

Verification:

- Strict Swift formatting passed.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed, rebuilding `.build/Hermetic.app`;
  the foundation harness, operator bridge smoke, and all 23 native tests passed.
- `git diff --check` passed.

### ENV-UX-001 — 2026-11-25T01:29:20Z — adopt an accountability-oriented shell context

Objective: make approved runbooks work in a normal macOS account context without describing the
execution environment as an access-control boundary.

Status: complete at 2026-11-25T01:34:44Z.

Planned scope: use the account home by default with an optional private-home run setting; always
provide a private per-run temporary directory and derived account identity; retain explicit
`/bin/bash --noprofile --norc`; add validated operator-configured tool search paths and selected
host-variable passthrough; persist names and effective settings with the immutable run; update UI,
documentation, migrations, and real-shell security/compatibility tests.

Actual changes and decisions:

- Changed production runs to use the effective macOS account home by default while retaining an
  explicit per-run **Use a private HOME** checkbox. Synthetic/test controllers retain private-home
  defaults, and migrated historical runs preserve their prior private-home setting.
- The shell baseline now derives `USER` and `LOGNAME` with `getpwuid_r`, declares
  `SHELL=/bin/bash`, creates an owner-only per-run `TMPDIR`, and uses the explicit common macOS tool
  path `/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/local/sbin`.
  Bash remains `/bin/bash --noprofile --norc -i`; no account startup files are sourced.
- Added Settings › Execution for persisted additional absolute tool-search directories and selected
  host-variable names. Paths must exist and be absolute; variable names must be valid, unique, and
  cannot replace baseline or shell-startup controls. Only named variables are read from the bridge
  environment, and present values join transcript masking; the parent environment is never copied
  wholesale.
- Added schema migration 8 and persisted private-home choice, tool paths, and passthrough names in
  immutable run settings. All three participate in the approval settings digest and are displayed in
  the exact execution-settings summary before approval.
- Updated ADR 0005, README, and the operator guide to state the actual model: Hermetic provides
  approval and evidence, not process isolation or access control.

Verification:

- Added a real-PTY account-home/tool-path test and expanded the explicit-environment test to require
  derived `USER`/`LOGNAME`, fixed `SHELL`, and a private `TMPDIR`; all 16 real-PTY tests passed.
- Schema-one-to-current migration and all 13 execution-engine tests passed; all 8 secure environment
  and capture tests passed.
- `cargo test --workspace --all-targets` passed. The one real Keychain test and two explicit Stage 08
  performance measurements remained intentionally ignored by their existing test annotations.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed, rebuilding `.build/Hermetic.app`;
  the foundation harness, operator bridge smoke, and all 23 native tests passed.
- Rust formatting, strict Swift formatting, and `git diff --check` passed.

### DISC-UX-001 — 2026-11-22T05:26:16Z — make released snapshots discoverable

Objective: complete the operator-to-agent disclosure handoff so a snapshot deliberately released to
a paired client can be found and retrieved without guessing or manually reconstructing an opaque ID.

Status: complete at 2026-11-22T05:32:46Z.

Planned scope: expose full disclosure IDs with a copy action in the macOS release workflow; add a
bounded MCP discovery tool that returns only active snapshots bound to the authenticated client and
named run; make public run metadata report client-specific result availability without exposing
content; update guidance and tests for release, isolation, revocation/deletion filtering, and direct
retrieval; then run focused agent, MCP, native, and formatting checks.

Actual changes and decisions:

- Added the bounded `list_run_disclosures` MCP tool. It accepts a run ID plus normal pagination and
  returns complete disclosure IDs and immutable snapshot metadata, but never content, only when the
  snapshot is active, content-bearing, bound to that run, and bound to the authenticated client.
- Changed `get_run_status` and `list_runs` to return client-specific `results` availability and an
  `available_disclosure_count`. This reports `available` only for active snapshots the same client
  may discover; other-client, revoked, and content-deleted snapshots remain `withheld`.
- Updated server instructions to direct agents from availability, through discovery, to paginated
  `get_run_results`; no result authority was added to MCP and operator release remains mandatory.
- Changed the macOS release completion to display the complete disclosure ID and offer a dedicated
  copy action. Existing-disclosure management also shows the complete ID instead of an eight-character
  prefix.
- Removed the documented full-ID workflow limitation and documented the new client-discovery path.

Verification:

- Extended the official SDK disclosure round trip to prove the pre-release withheld state, complete
  ID discovery after release, `available` run/list metadata, exclusion of another client's snapshot,
  successful retrieval, disappearance after revocation, and return to `withheld`; the focused test
  passed.
- The official SDK initialization/tool-discovery and submission round trip passed with the new tool
  advertised.
- `cargo test -p hermetic-agent --test agent_service` passed all 5 tests.
- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed, rebuilding `.build/Hermetic.app`;
  the foundation harness, operator bridge smoke, and all 23 native tests passed.
- `cargo check --workspace --all-targets`, Rust formatting, strict Swift formatting, and
  `git diff --check` passed.

### UI-059 — 2026-11-22T04:49:32Z — rename the macOS application to Hermetic

Objective: remove “Operator” from the macOS product name everywhere it is user-facing or controls
the built and distributed application artifact.

Status: complete at 2026-11-22T04:52:51Z.

Planned scope: rename bundle metadata, menus and windows, built app/archive paths, main executable,
release tooling, current user documentation, MCP availability guidance, and release-candidate
documentation; retain role-specific internal module, bridge, preference, icon-resource, environment
variable, and bundle-identifier names where changing them would create compatibility churn without
affecting the displayed product name; then rebuild and run native smoke and packaging checks.

Actual changes and decisions:

- Renamed the application menu, About/Hide/Quit/Help items, help alert, and main window to
  “Hermetic”; changed `CFBundleDisplayName` and `CFBundleName` to match.
- Renamed the Swift executable product and bundled main executable from `hermetic-operator` to
  `hermetic`, the development/release bundle to `Hermetic.app`, and the distributable archive to
  `Hermetic-<version>-<architecture>.zip`.
- Updated development, run, release build, verification, signing, notarization, and packaging scripts
  for the new artifact/executable names. Release verification now explicitly asserts the three
  renamed bundle metadata fields.
- Updated README, current macOS operator guide, release-candidate documentation, acceptance matrix,
  and MCP availability instructions to use the Hermetic product name and new paths.
- Retained `app.hermetic.operator` to preserve bundle identity and app-owned preferences/Keychain
  continuity. Also retained role-specific internal names (`HermeticOperatorKit`, `OperatorApp`,
  `operator-bridge`, saved-window identifiers, `HERMETIC_OPERATOR_BRIDGE`, and the icon resource
  filename); these are not presented as the application name and renaming them would add migration
  risk without a user-visible result. Historical WORKLOG evidence retains the artifact names that
  were true when those checks ran.

Verification:

- `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` passed, producing
  `.build/Hermetic.app/Contents/MacOS/hermetic`; the foundation harness, operator bridge smoke, and
  all 23 native tests passed.
- Direct bundle inspection confirmed `CFBundleDisplayName=Hermetic`, `CFBundleName=Hermetic`,
  `CFBundleExecutable=hermetic`, and an executable main binary at the declared path.
- Shell syntax checks for all changed release scripts, strict Swift formatting, Rust formatting,
  `git diff --check`, and a repository search proving no non-historical “Hermetic Operator” or old
  executable/artifact path remains all passed.
- `make package-release-macos` compiled and linked the renamed production executable, then stopped
  at the existing release-resource prerequisite because repository-root `LICENSE` is absent. No
  archive was produced, and full release verification/packaging remains blocked until that required
  file is restored; the failure is unrelated to the rename.

### MCP-UX-002 — 2026-11-22T04:38:08Z — implement runbook authoring preflight guidance

Objective: make the executable-fence grammar discoverable at tool use and let paired agents
validate Markdown before creating an immutable runbook version.

Status: complete at 2026-11-22T04:40:44Z.

Planned scope: add exact grammar and an executable example to submission guidance, publish
machine-readable authoring metadata through capabilities, add a non-mutating validation tool backed
by the shared bounded parser, prove validation/submission parser parity and absence of durable
validation effects, then run focused and repository regression checks.

Actual changes and decisions:

- Expanded initialization and `submit_runbook` tool guidance with the exact executable fence info
  string, identifier pattern, inert ordinary-Bash behavior, and a complete executable example.
- Added `runbook_authoring` to `get_capabilities`, sourcing advertised numeric limits from
  `ParseLimits::default()` so discovery and enforcement cannot silently diverge.
- Added authenticated `validate_runbook`, which accepts Markdown only and calls the core
  `parse_runbook` implementation with production limits. It returns the parser version, source
  digest, validity, execution eligibility, extracted steps, and findings without accepting scope
  IDs, writing receipts, or creating immutable versions.
- Retained all authority boundaries: validation and submission cannot review, approve, execute,
  disclose results, or access environment values.

Verification:

- Added agent-service coverage proving valid and invalid validation results exactly match later
  immutable submission snapshots, oversized input returns `limit_exceeded`, and validation leaves
  projects, sessions, runbooks, versions, receipts, and runs unchanged.
- Added official MCP-client coverage for initialization guidance, tool-local guidance, capability
  metadata, valid/invalid preflight calls, and validation/submission parser parity.
- `cargo test -p hermetic-agent --test agent_service` passed all 5 tests (run outside the managed
  sandbox because the owner-only socket test requires Unix-socket bind permission).
- `cargo test -p hermetic-mcp --test round_trip
  official_client_submits_disconnects_reconnects_and_replays` passed.
- `cargo check --workspace --all-targets`, `cargo fmt --all -- --check`, and `git diff --check`
  passed. Focused Clippy was attempted but remains blocked by a pre-existing
  `clippy::collapsible_if` finding in `crates/hermetic-core/src/repository.rs:676`, outside this
  change.

### DOC-001 — 2026-11-22T04:33:08Z — record MCP agent-guidance improvements

Objective: document improvements that help MCP clients author valid executable runbooks without
learning the exact fence grammar through failed immutable submissions.

Status: complete at 2026-11-22T04:33:08Z.

Planned scope: capture the observed client failure, recommend tool-local grammar and example
discovery, evaluate non-mutating preflight validation, and preserve the existing agent/operator
authority boundaries.

Actual changes and decisions:

- Added `docs/mcp-agent-guidance-improvements.md` with suggested `submit_runbook` wording, a
  machine-readable `get_capabilities` extension, and a bounded `validate_runbook` proposal.
- Noted that initialization-level guidance already mentions marked fences and stable identifiers;
  the discoverability gap is specifically at individual tool use and before immutable submission.
- Kept immutable history, inert unmarked fences, structured findings, and human execution/disclosure
  authority explicitly unchanged.
- No implementation changes.

Verification:

- Reviewed the document against the current MCP server instructions, tool descriptions, parser
  grammar, and operator guide.
- Documentation-only change; no build or automated test was required.

### UI-058 — 2026-11-22T04:08:54Z — disable Mark reviewed for reviewed versions

Objective: prevent redundant review actions by disabling Mark reviewed whenever the selected
immutable version is already reviewed.

Status: complete at 2026-11-22T04:09:53Z.

Planned scope: retain the button as controller state, derive enablement from service availability,
selection, and the selected version summary's review flag, update it on selection/clear/success and
global service changes, add state coverage, then rebuild and run native checks.

Actual changes and decisions:

- Promoted Mark reviewed to a retained controller control and derived its enablement from three
  conditions: the service is available, a version is selected, and that version is not reviewed.
- Selection and clearing update the button immediately from the immutable-version summary. A
  successful review updates the local summary and disables the button before the catalog refresh
  returns, preventing repeat clicks.
- Global service disablement always disables the control; re-enablement re-applies the review-state
  rule instead of indiscriminately enabling it.

Verification:

- Added coverage for unreviewed, reviewed, absent-selection, and unavailable-service states.
- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 23 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-057 — 2026-11-22T04:04:46Z — vertically center application status text

Objective: vertically center rendered text within the application status bar while preserving its
font, horizontal inset, and multiline sizing behavior.

Status: complete at 2026-11-22T04:05:20Z.

Planned scope: size the bar from the label's intrinsic height plus balanced vertical padding, replace
edge-stretching constraints with explicit center-Y and guarded insets, then rebuild and run native
checks.

Actual changes and decisions:

- Replaced the status label's equal top/bottom edge pins, which stretched the text field to the bar
  height, with explicit center-Y alignment and minimum inset guards.
- Constrained the status bar height to the label's intrinsic wrapped height plus twice the configured
  nine-point vertical padding. This produces equal space above and below one- or multi-line text
  without changing the existing 15-point font or horizontal padding.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 22 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-056 — 2026-11-22T03:53:41Z — preserve primary action during manual input

Objective: keep the current contextual primary run action visible while manual input owns the
terminal, disabling it instead of removing it and restoring it after Continue Automated Run is
accepted.

Status: complete at 2026-11-22T03:55:30Z.

Planned scope: add a tested presentation rule that retains the prior primary action through enabled
and resume-required manual states, disable it immediately on checkbox changes, re-enable it only
after the resume intent is accepted, preserve normal hiding when no manual suspension exists, then
rebuild and run native checks.

Actual changes and decisions:

- Added a tested primary-action presentation rule: a currently available action is visible and
  enabled; during enabled or resume-required manual input the previous action remains visible but
  disabled; outside manual handoff, an unavailable action retains the existing hidden behavior.
- Checkbox changes disable the primary action immediately instead of waiting for the next backend
  poll, avoiding a brief unsafe clickable window.
- Continue Automated Run restores the retained primary action only after the operator resume intent
  is accepted by the service. Subsequent run-state polling can still replace it with the correct
  contextual action as lifecycle state advances.

Verification:

- Added coverage for active, manual-enabled, resume-required, and inactive primary-action
  presentation states.
- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 22 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-055 — 2026-11-22T03:50:51Z — rename resume action

Objective: rename the automation handoff control to Continue Automated Run so its consequence is
clearer than the implementation-oriented Resume automation label.

Status: complete at 2026-11-22T03:51:41Z.

Planned scope: update the dedicated button and the separate unknown-state contextual presentation,
leave the underlying resume intent unchanged, reconcile the adjacent worklog entry, then rebuild and
run native checks.

Actual changes and decisions:

- Renamed the dedicated manual-flow button from Resume automation to Continue Automated Run.
- Applied the same visible title to the separate contextual recovery action so the application does
  not expose two names for the same controller resume intent.
- Kept the internal action and operator intent unchanged; this is presentation-only and does not
  alter the explicit handoff safety boundary.
- Reconciled UI-054's findings and verification under their correct worklog entry.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 21 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-054 — 2026-11-22T03:44:25Z — clarify manual-input and resume controls

Objective: remove duplicate manual-flow actions so the checkbox exclusively enables/disables
off-script input and one dedicated Resume automation button performs the explicit resume transition.

Status: complete at 2026-11-22T03:45:31Z.

Planned scope: stop producing contextual enable/disable/resume actions during `paused_manual`, retain
contextual Resume only for non-manual unknown-state recovery, synchronize checkbox/resume state from
backend run details for reconnects, update state/action tests, then rebuild and run native checks.

Findings and actual changes:

- Confirmed the duplication: `paused_manual` generated contextual Disable Manual Input or Resume
  Automation actions while the toolbar simultaneously presented the checkbox and dedicated Resume
  button for the same transitions.
- Removed manual enable/disable/resume actions from the `paused_manual` contextual action model. The
  checkbox is now the sole off-script input toggle; after it is cleared, the dedicated Resume
  automation button is the sole explicit continuation action. Contextual Resume remains available
  only for the separate unknown-state recovery path.
- Removed the now-unused Disable Manual Input action case and UI mapping.
- Added backend-to-view synchronization for manual state. Polling and reconnects now restore the
  checkbox, keyboard/paste gate, accessibility value, and Resume enablement from `manual_enabled`
  plus `paused_manual`, rather than relying only on the most recent local click.

Verification:

- Added coverage proving `paused_manual` no longer emits duplicate contextual controls and that
  backend state restores enabled, resume-required, and fully disabled manual-input states.
- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 21 native tests passed.
- Confirmed no stale Disable Manual Input symbols remain. Strict Swift format lint, Rust format
  check, and `git diff --check` passed.

### UI-053 — 2026-11-22T03:18:55Z — increase terminal-toolbar row spacing

Objective: add more vertical breathing room between the two rows of controls in the Live Terminal
toolbar.

Status: complete at 2026-11-22T03:19:27Z.

Planned scope: double the inter-row spacing from four to eight points, increase the toolbar minimum
and terminal chrome height by the matching four points, preserve four visible terminal lines in
compact mode, then rebuild and run native checks.

Actual changes and decisions:

- Increased the vertical spacing between the checkbox/status header row and action row from four to
  eight points.
- Increased the terminal toolbar minimum height and terminal chrome allowance from 58 to 62 points,
  matching the additional spacing rather than taking space from terminal content.
- Compact and expanded sizing continue to reserve four actual terminal rows and clamp previously
  saved pane sizes to the updated minimum.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed, including terminal default and saved-size coverage.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-052 — 2026-11-22T02:56:34Z — realign Live Terminal toolbar header

Objective: place the manual-input checkbox at the left edge of the Live Terminal toolbar and align
the current run status at its right edge.

Status: complete at 2026-11-22T02:57:18Z.

Planned scope: make checkbox and status a full-width top row with flexible separation and explicit
right text alignment, leave contextual actions and Resume on the lower row, preserve all action and
accessibility wiring, then rebuild and run native checks.

Actual changes and decisions:

- Rebuilt the toolbar's top row as manual-input checkbox, flexible space, then run-state label.
- Explicitly right-aligned the run-state text and constrained the header to the toolbar width, so it
  stays against the right edge as lifecycle messages change length.
- Kept contextual action controls on the lower left and Resume automation on the lower right; all
  existing targets, state transitions, and accessibility labels are unchanged.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-051 — 2026-11-21T07:57:00Z — move Manual Run controls below Live Terminal

Objective: move manual-input and run-lifecycle actions out of the right inspector into a compact
toolbar anchored beneath the Live Terminal, keeping controls next to the output they affect.

Status: complete at 2026-11-21T07:59:25Z.

Planned scope: build a bottom terminal toolbar containing run state, contextual actions, overflow,
manual-input checkbox, and resume; remove the Manual Run inspector section and rebalance Step and
Environment; include toolbar chrome in saved compact/expanded sizing; preserve action wiring,
accessibility, hide/restore behavior, and four-line terminal defaults; then rebuild and verify.

Actual changes and decisions:

- Removed the Manual Run section from the right inspector and rebalanced its remaining independently
  resizable Step and Environment sections to 48/52 percent defaults.
- Added a two-row compact toolbar beneath Live Terminal: current run state on the first row, then
  contextual primary/secondary/overflow actions, flexible spacing, the off-script manual-input
  checkbox, and Resume automation on the second row.
- Reused every existing control and target/action connection, so controller-side manual-input gates,
  contextual action availability, and accessibility labels remain unchanged.
- Included the toolbar's 58-point minimum height in terminal chrome calculations. Compact and
  expanded defaults still reserve four actual terminal lines, saved manual sizes are clamped to the
  new minimum, and hiding/restoring the terminal retains its prior mode.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed, including four-line terminal sizing and saved-size
  clamping coverage.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-050 — 2026-11-21T05:55:00Z — enlarge and vertically center status bar

Objective: increase the bottom status bar by another six points, raise its font size to 15 points,
and keep status text explicitly centered on the vertical axis.

Status: complete at 2026-11-21T05:56:57Z.

Planned scope: update the tested status typography and vertical inset contract, add an explicit
center-Y constraint without losing multiline wrapping, then rebuild and run native checks.

Actual changes and decisions:

- Increased the status font from 13 to 15 points.
- Increased vertical padding from six to nine points on each side, making the status bar six points
  taller from padding alone while preserving room for the larger font and multiline status text.
- Added an explicit center-Y constraint in addition to balanced insets so the text remains vertically
  centered within the bar.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-049 — 2026-11-21T05:38:00Z — improve bottom status-line legibility

Objective: make the bottom operator status easier to read and keep its text away from the window's
left edge.

Status: complete at 2026-11-21T05:53:24Z.

Planned scope: introduce tested status typography and inset constants, place the status label inside
a padded bottom bar, retain wrapping and accessibility behavior, then rebuild and run native checks.

Actual changes and decisions:

- Increased the status label to a 13-point medium system font while retaining the secondary-label
  color and wrapping behavior.
- Placed the label inside a dedicated bottom status bar with 12 points of horizontal padding and six
  points of vertical padding, moving text away from the window edge without embedding whitespace in
  status messages.
- Added the font and inset values to the tested layout contract so later layout work cannot silently
  regress them.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-048 — 2026-11-21T05:30:00Z — remove the empty Review Queue section

Objective: remove the nonfunctional Review Queue from the left sidebar while preserving the actual
immutable-version review controls in the main reader.

Status: complete at 2026-11-21T05:34:54Z.

Planned scope: remove the Review navigation pane, outline, placeholder node kind, and stale public
destination case; rebalance the remaining Projects and Run History split sections; then rebuild and
run native checks.

Actual changes and decisions:

- Removed the Review split section, its outline view, static Review Queue node, node kind, and stale
  public navigation destination.
- Rebalanced the independently resizable left sidebar to Projects at 55 percent and Run History at
  45 percent by default. Existing divider autosave behavior remains in place.
- Preserved all real review functionality: version selection, source/diff modes, parser findings,
  and Mark reviewed remain in the main review pane.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-047 — 2026-11-21T05:24:00Z — keep Run History lifecycle state current

Objective: update Run History rows and the selected history document as a run moves through its
lifecycle, without requiring a manual refresh or changing projects.

Status: complete at 2026-11-21T05:25:56Z.

Planned scope: refresh the project-scoped run catalog on the existing bounded catalog interval,
preserve run selection across refreshes, reload history only when its selected run or lifecycle
actually changes, and immediately reflect lifecycle changes observed by active-run polling; then
rebuild and run native checks.

Actual changes and decisions:

- Added the project-scoped run catalog to the existing two-second bounded catalog refresh, so runs
  not currently attached to the active terminal also receive lifecycle updates.
- Refactored run-list replacement to preserve the selected run and reload the History document only
  when selection changes or that selected run's lifecycle changes; unchanged polling does not cause
  repeated transcript rendering.
- Active-run detail polling now patches its cached lifecycle immediately, updating both the direct
  Run History row and legacy run selector before the next bounded catalog refresh.
- Project guards remain in place so late refresh responses cannot populate History for a project the
  operator has already left.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-046 — 2026-11-21T05:16:00Z — provide an empty default environment

Objective: let operators approve variable-free runbooks without first performing environment setup
by ensuring every project has an empty `default` environment with a valid secure revision.

Status: complete at 2026-11-21T05:18:13Z.

Planned scope: add an idempotent environment-service operation that returns an existing environment
or creates an empty `default` environment when none exists; invoke it before operator environment
listing so new, MCP-created, and legacy projects are covered; add secure-service regression tests;
then run targeted engine and native verification.

Actual changes and decisions:

- Added an idempotent environment-service operation that creates a revisioned environment named
  `default` with no entries only when a project has no environments. Existing environments are
  never modified and repeated calls do not create duplicates.
- The operator bridge invokes this operation before returning a project's environments. This lazily
  covers projects created by the operator, projects submitted through MCP, and legacy projects
  already stored without an environment.
- The empty environment still has a normal encrypted immutable revision and passes the same project
  scope validation as a variable-bearing environment; approval requirements are not bypassed.

Verification:

- `cargo test -p hermetic-engine --test secure_capture
  default_environment_is_empty_revisioned_and_idempotent` passed, proving one empty revision is
  created across repeated calls and can be used to prepare a variable-free run.
- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-045 — 2026-11-21T05:12:00Z — uppercase every displayed system ID

Objective: consistently uppercase alphabetic characters whenever the native application presents a
system identifier, including run IDs in the Run History list and retained history document.

Status: complete at 2026-11-21T05:14:00Z.

Planned scope: generalize the display-only ID formatter, cover all explicit UI labels and generated
display filenames containing IDs, transform known system-ID fields in retained history JSON without
touching user-authored step IDs or canonical data, add tests, and run native verification.

Actual changes and decisions:

- Generalized the display formatter from version IDs to all system identifiers and applied it to
  run navigation/history, client management, disclosure/release status, cleanup jobs, environment
  revisions, terminal/status summaries, and the default run-export filename.
- The retained Run History JSON is recursively transformed for presentation so known system-ID
  fields are uppercase. User-authored `step_id` values and other content remain byte-for-byte in
  their original case.
- Canonical identifiers remain unchanged in application state, persistence, request payloads, and
  equality checks.

Verification:

- Audited every remaining eight-character ID presentation in the native app; each now passes
  through the display formatter.
- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 20 native tests passed, including retained-history transformation coverage.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-044 — 2026-11-21T05:10:00Z — uppercase displayed version IDs

Objective: render alphabetic characters in version identifiers as uppercase throughout native UI
labels without changing canonical IDs used by storage or service requests.

Status: complete at 2026-11-21T05:11:16Z.

Planned scope: add a tested display formatter and apply it to the version selector, run-history
labels, and exact execution-settings summary, then rebuild and run native checks.

Actual changes and decisions:

- Added one tested display-only formatter that uppercases version identifiers while leaving the
  canonical input string untouched.
- Applied it to the immutable-version selector, version references in run-history choices, and the
  full selected version ID in the exact execution-settings summary.
- Kept canonical lowercase IDs unchanged for selection, equality checks, persistence, and operator
  bridge requests.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 19 native tests passed, including display/canonical-ID coverage.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-043 — 2026-11-21T05:06:55Z — vertically center table text

Objective: correct the table alignment treatment so row text remains horizontally left-aligned and
is centered only on the vertical axis.

Status: complete at 2026-11-21T05:07:10Z.

Planned scope: revert horizontal centering in table cells and headers, give navigation labels an
explicit vertically centered row container, preserve existing step-row vertical constraints and the
reduced selection rounding, then rebuild and run native checks.

Actual changes and decisions:

- Restored native left alignment for navigation labels, step labels, editable environment values,
  and environment-table headings.
- Wrapped navigation labels in constrained row containers so they are explicitly centered on the
  vertical axis while retaining left/right padding and truncation. Step labels keep their existing
  `centerY` constraint; native editable fields retain their standard vertical text placement.
- Preserved the one-point selection-highlight corner radius from UI-042.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 18 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-042 — 2026-11-21T05:04:00Z — center table content and reduce selection rounding

Objective: center text within native table and outline rows and make highlighted rows use a
subtler, less-rounded selection shape.

Status: complete at 2026-11-21T05:05:37Z.

Planned scope: apply centered alignment to navigation, step, and environment table text; reuse the
custom selection row across tables and outlines; reduce its corner radius; then rebuild and run the
native checks.

Actual changes and decisions:

- Centered navigation-outline labels and exact-step table labels, and centered editable text plus
  column headings in the environment-variable table. Checkbox controls retain their native layout.
- Reused the custom selection row for navigation outlines and the environment editor as well as the
  step table, giving table-like collections a consistent highlight.
- Reduced the selection highlight corner radius from three points to one while retaining a small
  inset so adjacent highlighted rows remain visually distinct.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 18 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-041 — 2026-11-21T04:48:00Z — flatten and rename Run History navigation

Objective: remove the redundant Recent Runs grouping and show project-scoped runs directly under a
left-sidebar section named Run History.

Status: complete at 2026-11-21T05:03:42Z.

Planned scope: rename the sidebar section and navigation root, make run nodes direct root children,
remove the obsolete grouping node kind and action, then rebuild and run native checks.

Actual changes and decisions:

- Renamed the left-sidebar section and its navigation root from History to Run History.
- Made the project-scoped run nodes direct children of that root, removing the Recent Runs row,
  its expandable hierarchy, its navigation kind, and its selection handler.
- Kept the reader mode label as History because it describes the selected run's document view rather
  than the sidebar section.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 18 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-040 — 2026-11-21T03:24:00Z — scope History to the selected project

Objective: keep the left-sidebar History section synchronized with the selected project and prevent
a run from another project remaining selected or displayed after project navigation.

Status: complete at 2026-11-21T04:43:05Z.

Planned scope: add project filtering to the operator run-list service boundary and database query,
request runs for the current project, clear stale history selection on project changes, reload the
history outline, add cross-project isolation coverage, and run native and engine verification.

Actual changes and decisions:

- Changed the operator bridge `runs` request to require a project ID and added an engine/store query
  that joins each run through its immutable version, runbook, and session before filtering by
  `sessions.project_id`. Project isolation is therefore enforced before data reaches the view.
- Project navigation now immediately clears the prior history selection and visible run collection,
  then requests only the newly selected project's runs. Late responses are ignored if the operator
  has already selected another project.
- Empty projects now display no retained run rather than falling back to an active run from another
  project. A matching active run is restored only when it is present in the returned project list.
- Added a two-project engine test proving each project query returns only its own prepared run.

Verification:

- `cargo test -p hermetic-engine --test execution_engine
  project_run_history_excludes_runs_from_other_projects` passed.
- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 18 native tests passed.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### UI-039 — 2026-11-21T03:18:00Z — keep findings clear of source gutter

Objective: inset the bottom-right findings overlay far enough to avoid covering the source view's
vertical gutter while preserving its transparent overlay layout.

Status: partial at 2026-11-21T03:09:52Z; gutter clearance is complete and the colour preference
needs clarification.

Planned scope: encode and test a shared trailing inset, apply it to the findings constraint, and
verify the rebuilt native application. The requested text-colour change is awaiting the remainder
of the user's preference, which arrived truncated after `a`.

Actual changes and decisions:

- Added a tested 24-point trailing inset to the findings overlay, moving its right-aligned text
  inward from the source view's vertical scroller/gutter without changing the source layout.
- Left the text colour unchanged because the requested colour was not included in the complete
  message; guessing would create an arbitrary visual treatment.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 18 native tests passed.
- Relaunched the rebuilt bundle and confirmed the accessible findings overlay and source view are
  present in the expected review-pane hierarchy.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

Remaining action: apply and visually verify the text colour once the intended colour is supplied.

### UI-038 — 2026-11-21T03:02:24Z — overlay findings on source view

Objective: move parser findings from the review header into a transparent overlay above the source
view, sized to 80 percent of its width and aligned to the bottom-right.

Status: complete at 2026-11-21T03:04:41Z.

Planned scope: preserve findings content and accessibility, remove its effect on header/document
layout, add a clear non-editable overlay child above the source scroll view, encode the requested
width fraction in the tested layout contract, and visually verify source scrolling and placement.

Actual changes and decisions:

- Removed findings from the review header and placed the existing accessible wrapping label above
  the source/diff scroll view in a shared overlay container. The label has no background or bezel,
  is non-editable, remains selectable, and is right-aligned.
- Constrained the overlay to exactly 80 percent of the full source container width and pinned it
  eight points from the bottom-right. The source scroll view remains edge-to-edge beneath it, so
  overlay size and content never consume document layout space.
- Added the width fraction to the shared tested layout contract. An initial visual pass caught the
  container adopting the overlay's intrinsic width; an explicit full-stack width constraint fixed
  that before handoff.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 18 native tests passed.
- Relaunched the rebuilt bundle and visually confirmed the full-width source view, transparent
  bottom-right findings text, and fixed overlay position above the independently scrolling source.
- Strict Swift format lint, Rust format check, and `git diff --check` passed.

### MCP-UX-001 — 2026-11-20T03:18:44Z — comprehensive agent initialization instructions

Objective: provide MCP clients with complete, current instructions for using Hermetic safely and
effectively as a human-supervised runbook handoff.

Status: complete at 2026-11-20T03:20:06Z.

Planned scope: replace the existing single-sentence initialization text with an actionable workflow,
authority and data boundaries, runbook authoring guidance, idempotency/pagination/retry semantics,
and result-disclosure behavior; add wire-level coverage proving official clients receive it; update
the operator guide and run the relevant MCP and repository checks.

Finding and actual changes:

- `hermetic-mcp` already populated MCP `initialize.instructions`, but only with one boundary sentence.
  It was insufficient as operating guidance and stale because it described disclosed result retrieval
  as future work after Stage 07 had implemented immutable client-bound snapshots.
- Replaced it with current agent instructions covering the recommended hierarchy and submission
  workflow; marked-step Markdown and secret-safe authoring; immutable updates and parent conflicts;
  idempotency, pagination, structured errors, and service-unavailable retries; public run-state and
  operator disclosure semantics; client/project authorization; and the rationale for the hard
  submission/review/execution/disclosure authority split.
- Added official-SDK wire coverage that reads negotiated server peer information and asserts the
  critical workflow, idempotency, authority, result, and retry guidance is delivered during MCP
  initialization. Updated the macOS operator guide to document this client behavior.

Verification:

- `cargo test -p hermetic-mcp` passed both official-client round-trip tests. The first sandboxed run
  could not bind its temporary Unix sockets (`Operation not permitted`); the identical approved
  local-socket run passed.
- `cargo check --workspace --all-targets`, `cargo fmt --all --check`, and `git diff --check` passed.

### UI-037 — 2026-11-15T03:21:21Z — bind approval dropdown to exact scope

Objective: ensure the approval dropdown reliably submits the displayed one-step, selected-steps, or
whole-runbook scope.

Status: complete at 2026-11-15T03:23:43Z.

Planned scope: replace mutable popup-title/index behavior with a stable tested scope choice, stop
table selection updates from silently changing the chosen mode, retain dynamic count labels by
updating the three existing menu items, and verify exact request mapping for every choice.

Root cause and actual changes:

- AppKit's `NSPopUpButton.title` setter appends a new menu item when the requested title does not
  match an existing item. Each count-label refresh therefore created a fourth item and selected
  index 3; the approval switch treated every unknown index as its default one-step case.
- Added a stable `ApprovalScopeChoice` model that converts the three fixed popup indexes into exact
  ordered `ApprovalScope` values. The approve action now constructs and submits that value directly.
- Dynamic counts now update the titles of the three existing menu items rather than the popup title.
  Table selection changes no longer silently switch between one-step and selected-steps modes, and
  button availability is derived from whether the chosen scope can produce a valid approval.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 18 native tests passed. The new regression test checks one-step, noncontiguous
  selected-step, and whole-runbook mapping against exact ordered IDs.
- Reproduced the original AppKit behavior in isolation: setting `popup.title` changed a three-item
  popup's selected index from 2 to 3. Verified the replacement item-title updates retain exactly
  three items, selected index 2, and the displayed `Whole Runbook (5)` title.
- Strict Swift format lint and `git diff --check` passed.

### UI-036 — 2026-11-15T03:18:17Z — strengthen sidebar section headings

Objective: slightly increase the section-name font size on both sidebars.

Status: complete at 2026-11-15T03:18:59Z.

Planned scope: increase only Review, Projects, History, Step, Environment, and Manual Run from 12 to
13 points, leaving terminal and other pane headings unchanged, then rebuild and visually inspect the
sidebar hierarchy.

Actual change: added a configurable font size to the shared labelled-pane helper and selected 13
points for the three navigation section headings. The three inspector headings now use the same
13-point semibold treatment. Other uses of the helper, including Live Terminal, retain the 12-point
default.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 17 native tests passed.
- Inspected both sidebar hierarchies in the running native app. A rebuilt-bundle relaunch was not
  forced because the app reported live runs during the check; the close guard correctly retained
  the running session rather than interrupting it.
- Strict Swift format lint and `git diff --check` passed.

### UI-035 — 2026-11-15T03:13:54Z — independently sizable navigation sections

Objective: divide the left navigation sidebar into Review, Projects, and History sections whose
heights can be adjusted and restored independently.

Status: complete at 2026-11-15T03:15:32Z.

Planned scope: introduce a retained vertical navigation split controller, give each section its own
outline and scroll view over the existing navigation model, route selection through the originating
outline, persist divider positions with a stable autosave key, and verify resizing and relaunch.

Actual changes and decisions:

- Replaced the single combined source-list outline with a retained horizontal-divider split
  controller containing separately labelled Review, Projects, and History source lists. Each list
  scrolls independently and retains the existing hierarchy and expansion behavior for its section.
- Kept one navigation model and delegate while resolving each outline to its corresponding root.
  Selection events now use their originating outline and clear selection in the other two sections,
  preserving a single unambiguous navigation target.
- Added a stable navigation split autosave name to the shared layout contract so both divider
  positions persist independently of the outer sidebar width and main-window sizing.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 17 native tests passed. The layout contract test now covers the navigation autosave
  key.
- Relaunched the rebuilt app and visually confirmed the three labelled, independently scrolling
  sections. Resized Review to 239 points and Projects to 400 points, then relaunched; both exact
  divider positions were restored and History retained the remaining space.
- Strict Swift format lint and `git diff --check` passed.

### UI-034 — 2026-11-15T03:07:30Z — independently sizable inspector sections

Objective: divide the right inspector into Step, Environment, and Manual Run sections whose heights
can be adjusted and restored independently.

Status: complete at 2026-11-15T03:09:27Z.

Planned scope: introduce a retained vertical inspector split controller, group the existing controls
under the three requested sections, make each section independently scrollable, persist divider
positions with a stable autosave key, and verify resize and relaunch restoration in the native app.

Actual changes and decisions:

- Replaced the single inspector scroll document with a retained horizontal-divider split controller
  containing Step, Environment, and Manual Run sections. Each section has its own top-aligned scroll
  view and a minimum useful height.
- Step contains exact executable steps and approval scope/action. Environment contains environment
  selection/management, initial cwd, and execution details. Manual Run contains current run state,
  contextual run actions, and the off-script input/resume controls.
- Added a stable inspector split autosave name to the shared layout contract. AppKit now persists
  both section dividers independently and restores them without coupling them to main-window sizing.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 17 native tests passed. The layout contract test now covers the inspector autosave
  key.
- Relaunched the rebuilt app and visually confirmed all three labelled, independently scrolling
  sections. Dragged the Step/Environment divider from 754 to 448 points and the
  Environment/Manual Run divider from 516 to 348 points, then relaunched; both exact divider
  positions were restored.
- Strict Swift format lint and `git diff --check` passed.

### UI-033 — 2026-11-15T03:00:19Z — repair inspector layout regression

Objective: restore the main window's normal resizable height while retaining top-aligned inspector
content.

Status: complete at 2026-11-15T03:02:18Z.

Planned scope: remove the scroll-document-to-viewport height constraint that entered the window's
Auto Layout sizing graph, align short inspector documents through the clip view instead, repair any
invalid undersized frame already saved by the affected build, and visually verify resizing.

Root cause and actual change: UI-032's required document-height constraint connected the inspector
stack to its enclosing clip view and fed that relationship into the main window's sizing graph. It
collapsed the autosaved window height and prevented normal resizing. The constraint is removed.
A dedicated inspector scroll view now sizes its document frame outside Auto Layout to the larger of
the viewport or the content's fitting height, so top gravity works and overflow still scrolls. At
startup, the app also raises any invalid frame saved by the affected build to the established
minimum window size while preserving its top edge.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 17 native tests passed.
- Relaunched the exact rebuilt bundle from the previously collapsed saved state. The window restored
  to normal height, the inspector controls rendered at the top with empty space beneath, and a live
  bottom-right-corner drag resized the window successfully. Restored the prior larger size afterward.
- Strict Swift format lint and `git diff --check` passed.

### UI-032 — 2026-11-15T02:55:58Z — top-align inspector content

Objective: align the right inspector pane's content to the top of the available viewport.

Status: complete at 2026-11-15T02:58:40Z.

Planned scope: give the inspector scroll view a top-oriented document container, retain scrolling
when the controls exceed the viewport, and verify the rebuilt native layout without changing the
inspector's controls or actions.

Root cause and actual change: the inspector controls were added to the vertical stack's default
gravity area, and its document view could remain shorter than the scroll viewport. The inspector
now assigns its controls to AppKit's explicit top gravity area and constrains the document stack to
be at least as tall as the viewport. Extra space therefore remains below the controls, while the
stack can still grow beyond the viewport and scroll normally.

Verification:

- `scripts/build-macos.sh` and `scripts/smoke-macos.sh` passed; the foundation harness, operator
  bridge smoke, and all 17 native tests passed.
- Relaunched the rebuilt bundle and confirmed through the native accessibility hierarchy that the
  complete inspector control sequence remains present inside its scroll area after the layout
  change.
- Strict Swift format lint and `git diff --check` passed.

### UI-031 — 2026-11-15T02:26:54Z — preserve terminal visibility during live runs

Objective: keep the Live Terminal show/hide control effective after a step starts running.

Status: complete at 2026-11-15T02:27:42Z.

Planned scope: reveal the terminal automatically only on the first live update for each run, allow
later polling to update run state without overriding operator-controlled visibility, and add a
native state regression test for repeated live updates and subsequent runs.

Root cause and actual change: each polled live `run_detail` called the terminal reveal-and-size
restoration path, so the next response reversed an operator hide action. A dedicated auto-reveal
state now permits that transition only once per live run ID. Polling continues to update run status
and output without changing visibility; a different run still reveals the terminal automatically.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 17 native tests passed.
- The new state test verifies that a non-live update does not reveal, the first live update does,
  repeated updates for the same run do not, and a new run reveals normally.
- Strict Swift format lint and `git diff --check` passed.

### UI-030 — 2026-11-15T02:20:00Z — restore terminal content after centered header

Objective: correct the centered terminal header layout so SwiftTerm continues to occupy the pane
below the title row.

Status: complete at 2026-11-15T02:24:00Z.

Planned scope: give the title row a fixed single-line height and explicit vertical layout priorities,
then verify both compact and expanded terminal content visually.

Root cause and actual change: the centered title container had only a minimum height and no intrinsic
height, so the vertical stack expanded it to fill the pane and compressed SwiftTerm to zero. The
title row now has an exact 22-point height with required vertical hugging/compression resistance;
the terminal content has low hugging/compression priorities and receives all remaining height.
Horizontal title centering and the trailing resize button constraints are unchanged.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 16 native tests passed.
- Relaunched the rebuilt bundle and visually verified the black SwiftTerm surface and cursor beneath
  the centered title in expanded mode. Switched to compact and verified the terminal surface and
  four-row viewport remained visible there as well.
- Strict Swift format lint and `git diff --check` passed.

### UI-029 — 2026-11-15T02:15:00Z — center the Live Terminal title

Objective: return the Live Terminal heading to the horizontal center of its pane without moving the
trailing compact/expanded control.

Status: complete at 2026-11-15T02:14:00Z.

Planned scope: make the terminal title independent of the accessory button's width, rebuild, and
visually verify centered text with the resize button still pinned to the trailing edge.

Actual change: replaced the terminal title's sequential horizontal stack with an overlaid title-row
layout. The heading is constrained to the pane's horizontal center, while the existing size button
is independently constrained to the trailing edge. A collision constraint protects narrow layouts;
other labelled panes retain their existing leading headings.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 16 native tests passed.
- Relaunched the rebuilt bundle, revealed the saved expanded terminal, and visually confirmed that
  Live Terminal is centered across the terminal pane while Compact Live Terminal remains at the
  far trailing edge.
- Strict Swift format lint and `git diff --check` passed.

### UI-028 — 2026-11-15T01:48:00Z — persistent compact/expanded terminal sizes

Objective: add a Live Terminal title control that alternates between persistent compact and
expanded heights, while keeping terminal visibility independent from its size state.

Status: complete at 2026-11-15T02:11:00Z.

Planned scope: default compact to four terminal rows and expanded to all available space except the
review header plus four source rows; save manual divider changes into the active size slot; restore
the prior compact/expanded state after hiding and showing; add sizing-state tests and native visual
verification.

Actual changes and decisions:

- Added an icon button at the trailing edge of the Live Terminal title. Its action and accessibility
  label alternate between Expand Live Terminal and Compact Live Terminal.
- Added a testable compact/expanded sizing model. With no saved values, compact height is the title
  chrome plus four SwiftTerm rows; expanded height consumes the remaining split except the review
  header plus four source rows. Targets clamp safely when the window is too small.
- Persisted compact height, expanded height, and active mode separately in user defaults. Divider
  drags update only the currently active slot. The terminal font metrics determine row height.
- Kept visibility independent from size: the existing toolbar/View-menu command only collapses or
  reveals the terminal, and reveal reapplies the prior mode and its saved height. Opening for a live
  run uses the same restoration path.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 16 native tests passed. Two new tests cover four-row defaults, mode alternation,
  saved heights, and window-size clamping.
- Relaunched the app and inspected it visually and through accessibility. Compact produced a
  108-point terminal pane; expanded left approximately four source rows above the terminal.
- Dragged the expanded divider to a custom 296-point split position, hid and restored the terminal,
  and observed the exact 296-point position return. Switched to compact and back and again observed
  the saved expanded position, proving that the two stored values remain independent.
- `cargo check --workspace --all-targets`, `cargo fmt --all --check`, strict Swift format lint, and
  `git diff --check` passed.

### UI-027 — 2026-11-15T01:14:00Z — restore sidebar toggle ownership

Objective: make the toolbar and View-menu sidebar/inspector controls reliably collapse and restore
their panes.

Status: complete at 2026-11-15T01:37:00Z.

Planned scope: retain the split-view controllers that own the collapsible items, verify both panes
through repeated toolbar and keyboard/menu toggles, and preserve autosaved pane configuration.

Root cause and actual change: `buildWindow` retained each `NSSplitViewItem` but created both owning
`NSSplitViewController` instances as local variables. After construction, AppKit kept their views
visible but the controllers could be deallocated, so changing an item's `isCollapsed` state had no
controller available to perform the layout transition. `OperatorController` now retains the
workspace and review/terminal split controllers for the complete window lifetime. Toolbar and View
menu actions continue to share the same toggle methods and autosave identifiers.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 14 native state tests passed.
- Relaunched the rebuilt bundle and exercised the toolbar controls through the accessibility API.
  The navigation sidebar disappeared and restored on consecutive Sidebar presses; the inspector
  disappeared and restored on consecutive Inspector presses. The center review pane expanded into
  the released space in both cases.
- Strict Swift format lint and `git diff --check` passed.

### FUTURE-VSCODE-001 — 2026-11-15T01:00:00Z — VS Code extension feasibility research

Objective: assess a Visual Studio Code operator frontend using the same shared-service and authority
principles as the accepted TUI direction, with current official extension API evidence.

Status: complete at 2026-11-15T01:07:00Z; documentation/research only, with no extension or service
implementation changes.

Planned scope: document feasible VS Code surfaces, extension-host and remote-workspace constraints,
the required operator-service extraction, terminal-output risks, security invariants, a phased
prototype sequence, and explicit non-goals. No extension implementation is authorized by this entry.

Outcome and decisions:

- A macOS VS Code Desktop extension is feasible as an operator frontend, but the extension host is
  unsuitable for ownership of durable runs, PTYs, capture, secure-store access, cleanup jobs, or MCP
  service lifetime. Extracting a separately supervised, authenticated operator service is the first
  prerequisite and also benefits the accepted TUI direction.
- Recommended a local UI extension using native Tree Views plus a constrained review webview/read-only
  editor. Operator IPC remains separate from MCP authority, and all approval/action checks remain in
  the service.
- Initial scope excludes browser VS Code and remote workspaces. Local, remote-service, and split-runner
  execution are materially different trust models and must not be selected implicitly.
- Read-only captured output precedes interactive terminal work. Any later terminal must neutralize
  untrusted control sequences and retain controller-side input generations and origin separation.
- Defined eight prototype gates covering lifecycle, authority, immutable review, hostile content,
  concurrency, bounded output, manual input, and packaging.

Verification:

- Cross-checked the recommendation against the implemented AppKit operator boundary, paired MCP
  boundary, technical specification, and `docs/future/hermetic-tui.md`.
- Reviewed current official VS Code documentation for extension-host placement, remote extensions,
  Tree Views, webviews/security, custom editors, Workspace Trust, SecretStorage, terminals, and
  pseudoterminals; direct reference links are recorded in the new document.
- `git diff --check` passed. No build or runtime tests were run because this task changes research
  documentation and the worklog only.

### UI-026 — 2026-11-14T07:48:00Z — compact immutable-version picker

Objective: replace the dedicated versions table pane with a version dropdown immediately before
the Mark Reviewed button, defaulting each runbook to its newest immutable version.

Status: complete at 2026-11-14T07:47:00Z.

Planned scope: preserve version review, comparison, approval invalidation, and refresh semantics;
make newest-first ordering explicit rather than relying on service response order; rebuild and
inspect the compact review header.

Actual changes and decisions:

- Removed the standalone immutable-versions split pane and its table delegate paths. Added an
  accessibility-labelled version popup as the first control in the review header, immediately
  followed by Mark Reviewed and then the parser findings summary.
- Initial runbook selection chooses popup index zero. This is an explicit use of the repository's
  `list_versions` contract, which orders by creation time descending and SQLite row ID descending;
  the row-ID tie-breaker correctly handles versions created within the same timestamp precision.
- Catalog refresh preserves the currently selected stable version ID if it still exists, while a
  newly selected runbook defaults to its newest version. Version changes continue through the same
  `state.selectVersion` path, so stale approvals are invalidated exactly as before. Added a stale
  asynchronous-response guard so rapidly changing the dropdown cannot render a prior selection.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 14 native state tests passed.
- Strict Swift formatting and `git diff --check` passed.
- Inspected the rebuilt app accessibility tree. The former version table/split is absent; the review
  header exposes “Immutable runbook version” before Mark Reviewed, and it initially displays the
  first/newest version returned by the repository.

### UI-025 — 2026-11-14T07:44:00Z — fill the operator window vertically

Objective: remove the unused area below the main workspace so the split-view content consumes all
available space above the status bar at every supported window size.

Status: complete at 2026-11-14T07:42:00Z.

Planned scope: replace the root stack's intrinsic-size allocation with explicit edge constraints,
rebuild the native app, and inspect the resulting window geometry without changing pane behavior.

Root cause and actual change: the root `NSStackView` was allowed to size the split-controller view
from its intrinsic fitting size, leaving unused space when the window was taller. The window now
hosts the workspace and status label directly: the workspace is constrained to every top/side edge
and to the status label's top edge, while the status label is pinned to the bottom edge. This makes
the workspace absorb all remaining height and preserves the status bar's intrinsic height.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the foundation harness, operator bridge
  smoke, and all 14 native state tests passed.
- Strict Swift format lint passed.
- Inspected the rebuilt app's accessibility geometry at the restored large window size. The review
  split now extends to the bottom status bar (reported split position 1172 rather than its former
  280-point preferred height), and the sidebar, version list, review canvas, and inspector all fill
  the available vertical workspace.

### UI-024 — 2026-11-14T07:10:00Z — Apple-aligned operator UI structural refresh

Objective: restructure the macOS operator around native sidebar, toolbar, inspector, contextual run
actions, and window-modal secondary workflows while preserving every service-side authority and
evidence boundary.

Status: complete at 2026-11-14T07:38:00Z — all three UI increments implemented and verified on the
available macOS 14 arm64 host.

Planned scope:

1. Introduce testable navigation, review-mode, approval-draft, and run-action presentation state;
   rebuild the window as persistent source-list, version-list, review, inspector, and collapsible
   terminal panes with menu/toolbar parity.
2. Move exact steps and run setup into the inspector; replace the dense approval and execution rows
   with an explicit scope selector and lifecycle-driven contextual actions.
3. Move complex environment, disclosure, retention, and client workflows from application-modal
   alerts to sheets/settings panes; finish keyboard, accessibility, appearance, and sizing checks.

Constraints: retain AppKit, the macOS 13 deployment target, the existing bridge payloads, and all
controller-side approval, input-gating, capture, disclosure, and cleanup enforcement.

Material decisions and actual changes:

- Rebuilt the main window as nested native split views: a source-list sidebar for review, project
  hierarchy, and recent runs; a persistent immutable-version list; a central review canvas; a
  collapsible live terminal; and a collapsible inspector. Pane and toolbar configuration use AppKit
  autosave, while the terminal defaults closed without an active run and opens for live execution.
- Added a unified customizable toolbar for sidebar, review mode, refresh, terminal, and inspector.
  Added matching View-menu commands and keyboard equivalents for sidebar, inspector, terminal, and
  Source/Full Diff/Command Diff modes.
- Moved exact steps, environment selection/management, cwd, exact settings disclosure, approval
  scope, live run state, and manual-input controls into the inspector. Exact settings are collapsed
  by default instead of presenting an unbroken monospaced metadata line.
- Replaced three approval buttons with one explicit scope selector and Approve action. It defaults
  to the narrowest selected scope, requires an explicit Whole Runbook choice, resets on version
  selection, and disables itself without a valid version, environment, and step scope.
- Added typed `RunActionAvailability` presentation state. Running, failed, manual, storage,
  unknown, awaiting-finish, and completed states now expose a contextual primary action, limited
  secondary actions, and escalation/restart commands in More instead of eleven persistent buttons.
- Made history a sidebar destination and restored annotations, disclosure, and retention actions in
  its contextual detail header. Settings now uses standard Clients and Storage toolbar panes.
- Converted environment creation/editing from application-modal alerts to window-modal sheets,
  retaining in-place validation and the untouched-value preservation contract.
- Converted project creation/import, environment duplication/deletion, MCP pairing/access/revocation,
  disclosure preview/release/revocation, export previews/save panels, and retention planning/deletion
  to asynchronous sheets attached to the operator window. Chained confirmations begin only after
  their preceding sheet ends, preserving focus and keeping unrelated application windows usable.
- Kept the Help alert intentionally application-modal because it is a one-action informational
  message. Kept the live-run close choice synchronous because `windowShouldClose` must return a
  disposition immediately; controller-side cancellation and delayed close behavior are unchanged.
- Centralized review-mode menu metadata, pane command keys, minimum window size, and split-view
  restoration identifiers in the testable operator kit. The app consumes the same contract used by
  native tests, preventing toolbar/menu and restoration metadata from drifting independently.

Verification:

- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed after the completed redesign. The
  foundation harness, operator bridge smoke, and all 14 native state tests passed. Coverage includes
  contextual execution actions, manual resume, absence of live controls on finished runs, stable
  review-mode menu mappings, pane shortcuts, minimum layout, and split-view restoration keys.
- `cargo check --workspace --all-targets`, Rust formatting, strict Swift format lint, and
  `git diff --check` passed before final reconciliation.
- Launched the rebuilt bundle and inspected its rendered window plus accessibility tree. The source
  list exposes project/session/runbook and recent-run hierarchy; version and step selection remain
  persistent; toolbar controls, inspector fields, approval scope, manual gate, status, and history
  destinations are accessibility-visible.
- `cargo check --workspace --all-targets`, `cargo fmt --all --check`, strict Swift format lint, and
  `git diff --check` passed in final reconciliation.

Limitations: macOS 13 runtime testing remains unavailable on this host. Full Keyboard Access,
VoiceOver speech output, increased contrast, and reduced-transparency system settings were not
toggled because that would alter the user's global accessibility configuration; the available
accessibility-tree inspection passed and the UI uses semantic AppKit controls and system colors.

### UI-023 — 2026-11-14T06:58:00Z — preserve untouched environment values

Objective: correct environment editing so display-only placeholders do not cause untouched values
to be replaced with empty strings when a new revision is saved.

Status: complete at 2026-11-14T06:58:00Z.

Planned scope: distinguish untouched existing rows from explicit replacements in the native editor,
carry that intent through the operator-only bridge, merge preserved values from the current encrypted
revision without resolving secure references, and add regression coverage for literal and Keychain
entries.

Root cause: placeholders were correctly returned and rendered, but the edit payload represented every
untouched field as an explicit empty replacement. Saving once therefore created a current revision
whose literal values were empty and whose secure values referenced newly stored empty secrets; the
next edit correctly fell back to the generic `Value` placeholder for those empty literals.

Material decisions and actual changes:

- Existing editor rows now begin with `preserve_existing` intent. Typing in the value field or
  changing its Keychain classification turns that row into an explicit replacement; newly added
  rows are always replacements.
- The operator bridge accepts the new intent only for environment edits. It avoids creating a new
  Keychain item for preserved rows and passes their names to the environment service.
- The environment service decrypts the current revision payload, carries forward the exact literal
  or secure-reference value for each preserved name, then creates the normal complete immutable
  revision. Secure references are copied without reading their Keychain values. Create-environment
  behavior and agent-facing discovery remain unchanged.

Verification:

- Extended the focused secure-capture regression to save an edit with both a preserved literal and
  preserved Keychain entry, then assert that the new revision still exposes `two` and `********`
  respectively. The test passed.
- `cargo check --workspace --all-targets` passed.
- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the native app rebuilt, the foundation
  harness and all nine native state tests passed, and the operator bridge smoke passed.
- Rust formatting, strict Swift format lint, and `git diff --check` passed.

Limitation: revisions already saved by the prior buggy build remain immutable and are not silently
rewritten. If such a revision replaced values with empty strings, the earlier values remain only in
its preceding revision or original secure reference and require an explicit operator-entered repair.

### UI-022 — 2026-11-14T06:52:00Z — preserve environment selection after editing

Objective: keep the currently edited environment selected after saving its new immutable revision.

Status: complete at 2026-11-14T06:54:00Z.

Planned scope: carry the edited environment's stable identity through the asynchronous environment
list refresh, restore its popup row before updating settings, and rebuild and smoke-test the native
application. Cancelling the editor remains a no-op.

Material decisions and actual changes:

- `loadEnvironments` now accepts an optional stable environment ID. After repopulating the popup,
  it selects the matching environment before invoking the normal selection/settings update path.
- The edit action captures both the environment and project IDs before presenting the modal editor,
  then requests that same environment after a successful save. This avoids both the former
  first-row reset and any dependency on popup state changing while the asynchronous request runs.
- Cancelling returns before the edit request and list reload, preserving the existing selection and
  making no revision.

Verification:

- Strict Swift format lint passed for `apps/macos/HermeticOperatorApp/main.swift`.
- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the app rebuilt, the foundation harness
  passed, all nine native state tests passed, and the operator bridge smoke passed.
- `git diff --check` passed.

Limitation: the existing native tests do not drive the modal AppKit environment editor, so exact
popup restoration is verified by the stable-ID selection implementation and successful native
compilation rather than an automated click-through test.

### UI-021 — 2026-11-14T06:45:00Z — brighter paper-background application icon

Objective: improve Dock and application-switcher legibility by replacing the dark charcoal icon
master with the supplied warm white paper-background variant.

Status: complete at 2026-11-14T06:48:00Z.

Planned scope: retain all supplied alternatives, give the selected paper variant a stable asset
name, point the deterministic ICNS generator at it, rebuild the development app, and verify the
bundle's extracted icon representations.

Material decisions and actual changes:

- Selected the supplied warm white paper variant because it gives the red seal the highest contrast
  against both light and dark macOS surfaces. Renamed it to the stable
  `apps/macos/Assets/HermeticIcon-paper-master.png`; retained the charcoal master and the other tan,
  brown, and dark alternatives unchanged.
- Pointed the existing deterministic ICNS generator at the paper master. Bundle metadata, resource
  naming, debug/release integration, and verification contracts remain unchanged.

Verification:

- Confirmed the selected master is a square 1254×1254 PNG, rebuilt `.build/Hermetic Operator.app`,
  and touched the bundle so Launch Services can observe the changed resource.
- The rebuilt `HermeticOperator.icns` is a valid 2,163,388-byte ICNS. `iconutil -c iconset`
  successfully extracted it, and visual inspection of the 128×128 representation confirmed the
  warm white paper background and legible red seal at Dock scale.
- `scripts/smoke-macos.sh` passed the foundation harness, all nine native state tests, and the
  operator bridge smoke. Shell syntax and `git diff --check` passed.

Limitation: an already-running process must be quit and the `.app` bundle reopened for Dock and
application-switcher caches to pick up the new artwork.

### UI-020 — 2026-11-14T06:30:00Z — bundle the wax-seal application icon

Objective: promote the accepted wax-seal master under `apps/macos/Assets` to the actual Hermetic
Operator application icon in both development and release bundles.

Status: complete at 2026-11-14T06:39:00Z; full release assembly remains blocked by the pre-existing
missing root `LICENSE` input.

Planned scope: generate a complete macOS ICNS from the retained master with native tooling, declare
it in the bundle metadata, copy it into debug and release resources, extend release verification,
and rebuild and inspect the resulting application bundle.

Material decisions and actual changes:

- Retained `apps/macos/Assets/HermeticIcon-master.png` as the single artwork source and added
  `scripts/generate-app-icon.sh`, which creates the complete 16–1024 pixel macOS icon family and
  packs deterministic PNG-backed ICNS chunks. This avoids committing redundant resized bitmaps.
- Declared `HermeticOperator.icns` through `CFBundleIconFile`. Both development and release builders
  now generate it into `Contents/Resources`; release verification requires the declaration and a
  non-empty bundled resource.
- The host's `iconutil` successfully extracts and validates the generated ICNS, but rejects iconset
  compilation on this macOS host (including iconsets it extracts itself). The generator therefore
  writes the documented ICNS container/chunk structure directly and uses native `sips` for every
  raster size.

Verification:

- `scripts/generate-app-icon.sh .build/HermeticOperator.icns` produced a 1,864,647-byte ICNS;
  `iconutil -c iconset` extracted its 16, 32, 64-class, 128, 256, 512, and 1024 pixel representations,
  and the largest extracted PNG measured 1024×1024.
- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed. The rebuilt development app declares
  `HermeticOperator.icns`, contains the non-empty ICNS resource, passes the foundation harness and
  all nine native state tests, and passes the operator bridge smoke.
- `scripts/build-release-macos.sh` compiled all release executables and generated the release app's
  ICNS, then stopped at its existing `cp LICENSE` step because the repository has no root `LICENSE`.
  Consequently the complete release verifier was not run; this task does not fabricate or choose a
  project license to bypass that separate packaging decision.
- `plutil -lint`, `sh -n` for all changed shell scripts, and `git diff --check` passed.

Limitation: Finder/Dock visual presentation was not automated pixel-for-pixel. The bundle metadata,
resource presence, ICNS structure, extracted representations, and native app build were verified.

### UI-019 — 2026-11-14T06:25:00Z — environment edit value placeholders

Objective: show each environment variable's current literal value as the initial value-field
placeholder when editing an environment, while representing Keychain-backed values only with
asterisks so their contents remain occluded.

Status: complete at 2026-11-14T06:27:00Z.

Planned scope: add an operator-only edit descriptor that reads literal values from the encrypted
environment revision without resolving secure references; render that descriptor as the edit form's
placeholder; retain blank replacement fields and the existing explicit-replacement revision flow;
and cover the disclosure boundary and native build/smoke path.

Material decisions and actual changes:

- Added a distinct operator-edit descriptor to the environment service. It decrypts the immutable
  environment revision but returns literal values only; secure references become the fixed
  `********` placeholder without reading the referenced Keychain item. The MCP/agent discovery API
  remains unchanged and continues to expose names and secret-backed flags only.
- The operator bridge now supplies those edit descriptors to the native environment manager. Value
  fields remain empty replacement inputs, with the current literal value displayed as the initial
  placeholder and Keychain-backed values displayed as asterisks in a secure text field.
- Updated the edit explanation to distinguish visible literal placeholders from occluded Keychain
  values. Saving still requires every replacement value and creates a complete immutable revision;
  placeholder text is never submitted as a replacement.

Verification:

- `cargo test -p hermetic-engine --test secure_capture
  immutable_environments_resolve_rotation_only_for_new_shells_and_capture_is_encrypted` passed and
  asserts the literal placeholder, the fixed asterisk placeholder, and absence of the secret value.
- `cargo check --workspace --all-targets` passed.
- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed; the app rebuilt, the foundation harness
  passed, all nine native state tests passed, and the operator bridge smoke passed.
- `cargo fmt --all -- --check`, strict Swift format lint for the changed application source, and
  `git diff --check` passed.

Limitations: the automated native checks compile the AppKit placeholder wiring but do not perform a
pixel-level assertion of placeholder rendering. Existing unrelated icon and diff-colorization work
in the worktree was preserved.

### UI-018 — 2026-11-08T04:38:05Z — wax-seal icon concept

Objective: create a distinctive Hermetic application-icon master based on a traditional wax seal,
explicitly not the animal.

Status: concept complete; app-bundle icon integration remains a separate follow-up.

Actual changes: generated and retained `apps/macos/Assets/HermeticIcon-master.png`, a 1254×1254 RGB
master featuring a tactile oxblood wax seal on charcoal with an embossed `H >_` terminal mark,
generous safe margins, and no text, animal, envelope, hands, or watermark. The bitmap was produced
with the built-in image generation workflow and copied into the workspace without replacing an
existing asset.

Verification: inspected the generated composition at full size and verified the saved workspace
asset is a valid non-interlaced 8-bit RGB PNG. Packaging does not yet reference it; create the macOS
icon size set/ICNS and update the bundle metadata only after this direction is accepted.

### UI-017 — 2026-11-08T04:34:00Z — diff colorization only

Objective: retain the existing full and command diff content/layout exactly while adding readable
semantic color to additions and removals.

Status: complete at 2026-11-08T04:34:30Z.

Planned scope: apply adaptive soft green styling to existing `+ ` rows and adaptive soft red styling
to existing `- ` rows, leaving headers, whitespace, prefixes, ordering, and diff generation unchanged.

Actual changes: both existing diff strings now pass through an attributed colorizer. Added rows use
adaptive system-green text with a 14% green tint; removed rows use adaptive system-red text with a
12% red tint. Context, command section headers, all whitespace, and the underlying diff text remain
byte-for-byte unchanged.

Verification: `scripts/build-macos.sh` rebuilt the app; `scripts/smoke-macos.sh` passed the foundation
bridge and all nine native state tests; Swift formatting and `git diff --check` passed.

Newline correction at 2026-11-08T04:36:00Z: the shared diff model uses `split_inclusive`, so every
non-final `DiffLine.text` already carries its authored newline. The native renderer had also joined
records with `\n`, doubling every displayed line, and command sections added another separator after
newline-terminated bodies. Rendering now adds a separator only when a non-final payload lacks one,
and concatenates normalized command sections directly. Genuine empty source lines remain unchanged.

### UI-016 — 2026-11-08T04:14:53Z — step-name-only pane

Objective: show only stable step names in the right-hand steps pane.

Status: complete at 2026-11-08T04:15:17Z.

Planned scope: remove ordinals and execution text from step rows, retain selection behavior, and use
the compact centered single-line row geometry while leaving exact commands available in the central
review view.

Actual changes: step rows now display only `step_id`, expose only that name in their accessibility
label, and use the same centered 28-point geometry as version rows. Exact execution text remains in
the immutable Markdown source and approval model; selection and execution behavior are unchanged.

Correction at 2026-11-08T04:16:00Z: retained human-friendly 1-based numbering before each step name;
only execution text and other detail remain removed from the pane.

Verification: `scripts/build-macos.sh` rebuilt the app; `scripts/smoke-macos.sh` passed the foundation
bridge and all nine native state tests; Swift formatting and `git diff --check` passed.

### UI-015 — 2026-11-08T04:12:40Z — vertically centered review table rows

Objective: vertically center version and executable-step labels and reduce the corner radius of
their selected-row treatment.

Status: complete at 2026-11-08T04:13:29Z.

Planned scope:

- Give each table an intentional row height and embed labels in constrained cell containers so
  single- and multi-line content is centered vertically.
- Replace the platform's more-rounded selection drawing with a compact low-radius highlight while
  preserving selection emphasis, alternating rows, accessibility labels, and multi-selection.
- Rebuild and smoke-test the native application.

Initial evidence: both review tables return a bare intrinsic-height `NSTextField` as the cell view,
so AppKit positions the label without a vertical centering constraint. Selection appearance is left
entirely to the default row view.

Material decisions and actual changes:

- Version rows now use a deliberate 28-point height; multi-line executable-step rows use 54 points.
  Each label sits in a full-row container with a `centerY` constraint, six-point horizontal inset,
  and three-point minimum vertical clearance, so both single- and multi-line content is centered.
- Both tables use plain AppKit table styling and a two-point row gap. A shared row view draws active
  and inactive selection with a compact three-point corner radius and two-point horizontal inset,
  replacing the more-pill-shaped platform default without changing selection semantics.
- Existing alternating backgrounds, version/step accessibility labels, and step multi-selection are
  preserved.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app` with the new AppKit row
  layout and selection renderer.
- `scripts/smoke-macos.sh` passed the foundation bridge and all nine native state tests.
- Strict Swift formatting and `git diff --check` passed.

Limitation: automated accessibility inspection can confirm the two tables and their labels but does
not measure pixel alignment. The layout is expressed through AppKit center constraints rather than
manual text baselines, so it remains centered as row geometry changes.

### UI-014 — 2026-11-08T02:56:31Z — runbook-only export

Objective: add **File › Export Runbook…** for a portable immutable Markdown version with YAML
metadata but no transcript, attempts, capture state, or other run results.

Status: complete at 2026-11-08T02:58:59Z.

Planned scope:

- Export the currently selected immutable version using the same source length/hash and ordered step
  manifest integrity contract as imported run artifacts.
- Keep **Export Run…** as the evidence-bearing artifact and make the two YAML kinds explicit.
- Extend import to accept both kinds without weakening source/step verification, then cover absence
  of result content, round-trip import, native File-menu wiring, and overwrite protection.

Initial evidence: the v1 run artifact can already round-trip its runnable source, but it always
attaches a sanitized transcript. There is no operator action for exporting only the reviewed
runbook version suitable for source control.

Initial next action: add a deterministic version-only serializer/writer and bridge commands, then
connect the menu item to the selected version.

Material decisions and actual changes:

- Added **File › Export Runbook…** for the selected immutable version. The operator sees the complete
  artifact before choosing a new owner-only destination; existing files are never overwritten.
- Split the v1 artifact kinds explicitly: `hermetic_run` contains the environment-aware masked
  source plus sanitized transcript evidence, while `hermetic_runbook` contains the exact reviewed
  Markdown and no run/result section.
- Runbook-only YAML retains project/session/title provenance, version/original-source identity,
  parser version, exact runnable-source byte length/SHA-256, ordered step IDs/shells/execution
  hashes, and the optional client cwd suggestion. It omits run ID/settings, environment metadata,
  capture state, attempts, output, and transcript.
- The shared importer accepts both v1 kinds and applies the same source length/hash and extracted
  step-manifest verification. A runbook-only import remains pending normal review and approval.
- The preview and documentation explicitly warn that exact authored Markdown can itself contain
  sensitive literals; runbook-only export does not claim environment-aware masking.

Verification:

- `cargo check --workspace --all-targets` passed.
- The focused disclosure/export integration test passed and verifies that the runbook artifact has
  `kind: hermetic_runbook`, round-trips through the strict importer, contains no capture/environment/
  transcript sections, writes byte-for-byte, and refuses an existing destination. Existing
  `hermetic_run` export/import and real local execution coverage continues to pass in the same test.
- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed with the new File menu action and bridge
  commands; all nine native state tests passed.
- Rust/Swift formatting and `git diff --check` passed.

### UI-013 — 2026-11-08T02:44:42Z — round-trippable YAML run exports

Objective: make **Export Run…** produce a revision-control-friendly Markdown artifact with YAML
front matter and enough bounded provenance/runtime metadata to import, review, and execute its tasks
locally without an MCP client.

Status: complete at 2026-11-08T02:50:03Z.

Planned scope:

- Replace the Markdown metadata list with a versioned YAML front matter contract covering runnable
  source identity, parser/step hashes, original run settings, and environment variable schema only.
- Keep the sanitized transcript as non-executable evidence and add a hash-bound source boundary so
  import cannot accidentally treat transcript text as commands.
- Add **File › Import Runbook…** into the currently selected project/session, creating a new pending
  immutable runbook authored as an import; preserve the exported initial cwd as an overridable
  suggestion and require normal review/environment selection/approval.
- Verify safe masking/fences, malformed or altered artifact rejection, and a real local import-to-
  execution flow with no MCP authority involved.

Initial evidence: the current export uses a Markdown bullet list for run/version/capture metadata,
wraps the reviewed source inside a report, and has no importer. It is suitable for operator-readable
evidence but does not define a stable interchange boundary or local execution workflow.

Initial next action: define the v1 front matter and source/transcript boundary in the result service,
then connect a bounded operator-only import command and File menu workflow.

Material decisions and actual changes:

- Export now emits a deterministic `hermetic_export_version: 1` YAML front matter document. It
  records the project/session/runbook title, origin run/version/source identity, runnable source
  byte length and SHA-256, parser version, exact ordered step IDs/shells/execution hashes, capture
  state, initial cwd, host, shell/version/flags, timeout, and environment name plus variable names
  and literal/Keychain classification. It never includes environment values or secure references.
- The sanitized runnable Markdown is the primary body. Its byte length and hash identify an exact
  boundary before an inert sanitized transcript section; a marker-like string inside the runbook
  cannot shorten the imported source. Step manifests are regenerated after masking so the artifact
  describes exactly what an import will review and execute.
- Added a bounded v1 importer that rejects unsupported/malformed, oversized, source-altered, or
  step-manifest-altered artifacts. **File › Import Runbook…** imports into the selected project and
  session as a new pending immutable version with `Import` authorship and the exported run initial
  cwd as an overridable suggestion.
- Import remains an operator-only local path. It neither requires nor grants MCP authority, and it
  deliberately does not recreate credentials or environment values; the operator selects or
  creates a compatible local environment and performs normal review and approval.
- Added pinned YAML serialization support and documented the front matter contract, revision-control
  workflow, security boundary, and local import/execute procedure in README and the operator guide.

Verification:

- `cargo check --workspace --all-targets` passed.
- `cargo test -p hermetic-engine` passed: 24 applicable unit/integration tests across masking,
  disclosure/retention, execution, capture, and release validation; the existing Keychain and two
  measured performance tests remained ignored by their explicit gates.
- The disclosure/export integration test verifies YAML metadata and non-secret environment schema,
  safe masking/fences, deterministic preview/write, exact source and step-manifest parsing, altered
  source rejection, local import as `AuthorKind::Import`, normal review/preparation, and successful
  execution of both imported steps through a real shell without an MCP service call.
- `scripts/build-macos.sh` rebuilt `.build/Hermetic Operator.app`; `scripts/smoke-macos.sh` passed the
  foundation bridge and all nine native state tests after the new File-menu importer compiled.
- Strict Rust/Swift formatting and `git diff --check` passed.

Limitation: the v1 artifact carries the environment schema but intentionally not values. Import can
be executed without MCP, but the operator must select or create a local environment providing the
named variables before approval. This prevents revision control from becoming a credential bundle.

### UI-012 — 2026-11-08T01:05:00Z — client-suggested initial cwd

Objective: let an MCP client attach an initial working-directory suggestion to an immutable runbook
version while preserving the operator's visible, editable, approval-bound override.

Status: complete at 2026-11-08T01:31:05Z.

Planned scope:

- Store an optional bounded `suggested_initial_cwd` with each immutable version and include it in
  submission idempotency.
- Expose the field on `submit_runbook`, return it through version review, and prefill the native
  Initial cwd control when that version is selected.
- Keep run preparation authoritative: the operator may edit the prefilled path, and the exact final
  value remains part of the approval settings snapshot.
- Verify migration, replay/conflict behavior, MCP round trips, native override behavior, and real
  shell cwd execution.

Initial evidence: initial cwd currently exists only as an operator-entered `RunSettings` value at
prepare time. The immutable version has no place for a client suggestion, while the service already
binds and displays the final operator-visible cwd before approval.

Initial next action: add schema 7 and the optional version field, then thread it through submission,
review, and the native prefill without granting MCP any prepare/approve/execute authority.

Material decisions and actual changes:

- Added schema 7 with an optional, immutable `suggested_initial_cwd` on each runbook version. The
  bounded field is part of the canonical submission hash, so a retry that changes only the cwd is
  an idempotency conflict rather than a silent replay.
- `submit_runbook` accepts the optional suggestion and both its response and `get_runbook` return
  it. This adds no MCP preparation, approval, execution, or environment-value authority.
- Selecting a version in the native app prefills **Initial cwd** from the suggestion, or retains the
  local process cwd fallback when none exists. A visible source label says **Client suggestion** and
  changes live to **Operator override** when edited. Run preparation still reads the field's final
  operator-visible value into the approval snapshot.
- README and the macOS operator guide document the convenience/authority boundary and operator
  override workflow.

Verification:

- `cargo check --workspace --all-targets` passed with schema 7 across all services and fixtures.
- `cargo test -p hermetic-core -p hermetic-agent -p hermetic-mcp` passed after the MCP round-trip
  was extended to submit and retrieve `/tmp/mcp-suggested`; the focused official-SDK MCP rerun
  passed 2/2 tests.
- `cargo test -p hermetic-core --test runbook_core` passed 12/12, including conflict detection when
  only the cwd suggestion changes.
- `cargo test -p hermetic-engine --test execution_engine
  separate_approval_units_share_exact_shell_state_and_cwd` passed against a real Bash PTY, retaining
  the approval-bound operator cwd and later shell cwd changes.
- `scripts/build-macos.sh && scripts/smoke-macos.sh` passed. The rebuilt app compiled and all nine
  native state tests passed, including client-suggestion/operator-override labeling.
- `cargo test -p hermetic-engine` passed its full applicable suite; expected Keychain/performance
  tests remained ignored by their existing gates. Strict Rust/Swift formatting and
  `git diff --check` passed.

Operational note: restart the running app and MCP host to load the rebuilt bridge, migrated schema,
new tool schema, and native prefill behavior. Existing versions have no suggestion and continue to
use the local fallback until the operator changes it.

### UI-011 — 2026-11-07T06:23:15Z — MCP project grants and lookup

Objective: let operators manage the complete set of existing projects granted to each paired MCP
client, and add an explicit authorized `get_project(project_id)` MCP tool.

Status: complete at 2026-11-07T06:38:08Z.

Planned scope:

- Replace the destructive **Grant Only Current Project** shortcut with a multi-project checklist
  showing exact current grants before save.
- Preserve separate client revocation and make grant replacement explicit without affecting live
  operator-approved runs.
- Add a project-ID lookup tool that returns metadata only through the authenticated grant join, with
  the same indistinguishable absent/unauthorized behavior as other MCP objects.
- Cover service isolation, official SDK discovery/round-trip, native UI, and regression checks.

Initial evidence: the operator service already supports atomic exact-set grant replacement, but the
native UI exposes only a one-project replacement action. MCP can page authorized projects but has no
direct exact-ID project lookup.

Initial next action: add the bounded agent command/tool and tests, then replace the client dialog's
single-project action with an exact checkbox grant editor.

Material decisions and actual changes:

- `hermetic-agent` now handles `GetProject` through a direct authenticated client/project grant
  join. It returns project ID, name, creation time, and bounded session/runbook/environment counts;
  absent and unauthorized IDs retain the uniform `not_found_or_forbidden` result.
- `hermetic-mcp` exposes `get_project(project_id)` with an explicit-ID schema and official SDK tool
  metadata. It adds no implicit current-project state and no new mutation authority.
- The native **Manage Paired Clients…** flow now separates **Manage Project Access…** from
  **Revoke Selected**. Access management shows every existing project as a checkbox initialized
  from the client's actual grants and atomically saves the exact checked set, including zero or
  multiple projects. Live approved runs are explicitly unaffected.
- README and the macOS operator guide now describe Settings-based pairing, exact multi-project grant
  management, troubleshooting, and the new lookup tool instead of the removed one-project shortcut.

Verification:

- `cargo test -p hermetic-agent -p hermetic-mcp` passed outside the restricted sandbox where the
  owner-only Unix-socket fixtures are permitted: four agent tests and two official-SDK MCP round
  trips passed. The SDK enumerated `get_project` and retrieved an authorized created project.
- Agent isolation tests verify authorized lookup metadata/counts, indistinguishable unauthorized
  lookup, adding a second grant, successful lookup after grant, exact-set replacement, and denial
  after removing that grant.
- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app` with the checkbox access
  editor; `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests.
- Strict Rust/Swift formatting and `git diff --check` passed.

Operational note: existing running app and MCP processes must be restarted to load the rebuilt
operator bridge, native grant editor, and MCP tool inventory. Existing credentials and grants remain
valid; no re-pairing or schema migration is required.

### UI-010 — 2026-11-07T05:56:21Z — multi-variable environment editor

Objective: represent each runtime environment as a named collection of environment variables, with
independent literal or system-credential-store backing per variable.

Status: complete at 2026-11-07T06:05:33Z.

Planned scope:

- Replace the single name/value environment form with an editable variable table supporting add,
  remove, and multiple entries in one immutable environment revision.
- Preserve project-scoped environments, revision creation, value concealment, Keychain storage,
  duplicate/delete behavior, and exact environment selection at run preparation.
- Validate collection semantics in the UI and verify that multiple variables reach shell
  construction through the existing engine boundary.

Initial evidence: the Rust environment service and operator bridge already accept and validate a
vector of `EnvironmentEntry` values, persist immutable revisions, resolve all selected entries into
the constructed shell, and support secure references per entry. Only the native editor truncates
the model to `descriptors.first` and submits a one-element array.

Initial next action: add a native table-backed draft editor and route create/edit through its full
entry collection.

Material decisions and actual changes:

- Added a table-backed environment draft editor with one row per variable, editable names and
  values, **Add Variable**, **Remove Selected**, and an independent Keychain checkbox per row.
- A new environment is named for its runtime purpose (for example development, staging, or
  production) and saves the complete row collection in one immutable revision. Editing preloads
  every variable name and secret-backed flag, requires replacement values because existing values
  are never returned, and leaves the environment's stable name unchanged.
- Literal rows use normal text fields; selecting Keychain immediately changes that row to a secure
  concealed field. Saving still delegates secure-reference creation to the operator bridge and
  system credential store; no secret value is retained in view state after the dialog closes.
- UI validation trims names, rejects invalid shell identifiers, duplicates, and the same reserved
  baseline variables rejected by the engine before the payload reaches secure storage.
- No schema or engine change was required: `EnvironmentService` already stores entry collections
  per revision and resolves every selected entry into the isolated shell environment.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`.
- An isolated copy of the rebuilt app displayed the collection editor. A canceled `staging` draft
  successfully held `API_URL=https://staging.example.invalid` as a visible literal and `API_TOKEN`
  as a separately concealed Keychain-backed row. Add Variable produced a second editable row; no
  environment or credential was persisted by the canceled visual test.
- `cargo test -p hermetic-engine immutable_environments_resolve_rotation_only_for_new_shells_and_capture_is_encrypted`
  passed. That real-shell test uses a two-entry environment (`MODE` literal plus `TOKEN` secure),
  verifies both values are constructed into the shell, and covers revision/rotation behavior.
- `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests; strict Swift
  formatting and `git diff --check` passed.

Limitations: revision editing deliberately requires re-entry of every value; Hermetic cannot safely
reveal or silently reuse concealed values through this UI. Duplication continues to copy the full
existing immutable collection through the service without exposing it.

### UI-009 — 2026-11-07T05:50:05Z — divider drag correction

Objective: reproduce and fix the reported inability to resize either review sidebar, then verify
actual geometry changes rather than merely checking that splitters are drawn.

Status: complete at 2026-11-07T05:51:45Z.

Initial finding: the prior change assigned `.defaultHigh` (750) holding and hugging priorities to
both sidebars. AppKit's `NSSplitView` contract explicitly requires holding priorities below
`NSLayoutPriorityDragThatCannotResizeWindow` (490); higher constraints can win over the drag and pin
the panes. The prior UI automation attempts correctly failed to move either divider.

Planned scope: move sidebar holding and hugging priorities below 490 while keeping them above the
central pane, rebuild, and verify both divider positions change independently.

Actual correction:

- Set both sidebar hugging and holding priorities to 450, below AppKit's 490 drag threshold but
  above the central pane's 250 preference. Required minimum width constraints remain 190 points for
  versions, 225 points for steps, and 430 points for source.
- This supersedes UI-008's incomplete visual-only verification; the pane splitters were present but
  the 750 priorities prevented effective resizing.

Verification:

- A focused AppKit geometry test constructed the same 1,200-point three-pane split with the same
  constraints and called `setPosition`, which AppKit documents as applying the same constraints as
  a user divider drag. Initial widths `[188, 769, 223]` changed to `[320, 637, 223]` for the left
  divider, then `[320, 520, 340]` for the right divider. Both assertions passed.
- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`.
- `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests; strict Swift
  formatting and `git diff --check` passed.

Operational note: an already-running app process still contains the old 750-priority layout and
must be quit and reopened to load this correction. The current live test run was not cancelled or
interrupted merely to replace that process.

### UI-008 — 2026-11-07T05:42:53Z — resizable review sidebars

Objective: make the immutable-version and exact-step sidebars visibly and independently resizable
from the main review surface.

Status: complete at 2026-11-07T05:44:12Z.

Planned scope: replace the difficult-to-grab thin separators with native pane splitters, preserve
safe minimum sidebar widths and central-pane expansion, then drag both dividers in the real app and
run the native regression checks.

Actual changes and decisions:

- Changed both separators in the three-pane review `NSSplitView` from `.thin` to native
  `.paneSplitter`, giving the left and right boundaries the standard macOS draggable hit region.
- Assigned an autosave name so operator-adjusted sidebar widths persist across launches. Existing
  minimum widths, independent holding priorities, and central-pane expansion remain intact.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`.
- Real dark-mode inspection confirmed both native pane splitters are present between versions/source
  and source/steps at the expected stable sidebar boundaries.
- `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests; strict Swift
  formatting and `git diff --check` passed.

Limitation: the computer-control harness exposed the splitters but did not successfully synthesize
a divider drag, so direct pointer-drag behavior remains dependent on the standard AppKit
`NSSplitView` implementation rather than a completed automated pointer assertion.

### UI-007 — 2026-11-07T05:32:10Z — expanding central review pane

Objective: make the central Markdown review pane consume additional horizontal space whenever the
main window widens, while keeping the version and executable-step sidebars stable.

Status: complete at 2026-11-07T05:33:11Z.

Planned scope: constrain the review split view to the full stack width, lower the central pane's
horizontal hugging/holding priority, retain higher sidebar priorities, then rebuild and verify the
behavior by resizing the real application window.

Actual changes and decisions:

- The review `NSSplitView` now tracks the full content-stack width (inside the existing 10-point
  insets) instead of remaining at its intrinsic minimum width.
- The version and exact-step panes have high horizontal hugging and split holding priorities; the
  central Markdown pane has low priorities. Extra width therefore flows to the source/diff/history
  reader while both sidebars remain stable and manually adjustable.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`.
- Real dark-mode wide-window verification passed: the version pane remained approximately 190
  points, the exact-step pane stayed compact, and the central highlighted Markdown pane expanded to
  more than 1,300 points and reflowed its text across the available width.
- `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests; strict Swift
  formatting and `git diff --check` passed.

### UI-006 — 2026-11-07T05:26:45Z — full Markdown source highlighting

Objective: ensure the central runbook reader displays the complete immutable Markdown source with
clear native syntax highlighting.

Status: complete at 2026-11-07T05:29:24Z.

Planned scope:

- Keep Source mode bound to the exact stored source, without parsing or rewriting execution text.
- Add read-only highlighting for Markdown structure and fenced command bodies using dynamic macOS
  colors and accessible text rendering.
- Preserve plain diff/history behavior, build the native app, and visually verify the MCP-created
  test runbook in the central reader.

Initial evidence: Source mode already assigns the complete `source` returned by the shared parser
snapshot to the central `NSTextView`, but the view is configured and populated as undifferentiated
plain monospaced text.

Initial next action: add an attributed-source renderer at the view layer and route only Source mode
through it.

Material decisions and actual changes:

- Source mode still consumes the exact immutable `source` string returned by the operator bridge;
  highlighting is a display-only attributed-string pass and does not feed the parser or execution.
- Added dynamic macOS styling for headings, block quotes, list markers, links, strong emphasis,
  inline code, fenced delimiters, and fenced command bodies. Diff and history modes explicitly
  reset to accessible plain monospaced rendering.
- Corrected the central `NSTextView` document layout: it now fills the scroll view, tracks width,
  wraps long Markdown lines, resizes vertically, and uses text-specific adaptive foreground and
  background colors. This fixed a pre-existing condition where accessibility contained the source
  but the pane could draw blank.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`.
- Real dark-mode visual verification passed against **Hermetic UI Test → Basic command smoke test →
  Basic macOS Commands**: the central Source pane visibly showed the complete document from its H1
  through all four fenced steps, with blue headings, purple fences, teal command bodies, wrapping,
  and a vertical scrollbar. The accessibility tree exposed the same complete source.
- `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests; strict Swift
  formatting and `git diff --check` passed.

Limitations and next action: highlighting intentionally covers common review-oriented Markdown and
does not attempt to be a full CommonMark presentation renderer. The exact stored source remains
visible, including fence metadata required for execution review.

### UI-005 — 2026-11-07T05:22:24Z — live MCP catalog refresh

Objective: make projects, sessions, runbooks, and immutable versions created through the paired MCP
service appear in the running macOS application without requiring an application restart.

Status: complete at 2026-11-07T05:24:31Z.

Planned scope:

- Periodically refresh lightweight catalog metadata through the existing app-owned bridge.
- Preserve current project/session/runbook/version selections and only rebuild controls whose
  metadata changed, avoiding review-context churn while a user is working.
- Add an explicit Command-R refresh action and verify the native build and smoke suite.

Initial evidence: navigation is loaded only at bootstrap, after in-app project creation, or after a
direct selection change. MCP mutations share the database through the app service but do not emit a
native UI invalidation event, so the running popup state remains stale indefinitely.

Initial next action: add selection-preserving hierarchical refresh helpers and invoke them on a
bounded cadence from the existing UI poll timer.

Material decisions and actual changes:

- Reuse the existing serialized operator bridge rather than add filesystem watching or let the UI
  read SQLite. Every two seconds the app requests bounded project/session/runbook/version metadata,
  compares ID/label signatures, and rebuilds only changed controls.
- Preserve selected IDs at every navigation level. New MCP objects become available without
  forcing the operator away from the version currently under review; removed/empty selections fall
  back safely and clear dependent stale state.
- Added **View → Refresh** with Command-R for immediate synchronization. Background refresh errors
  remain non-disruptive and do not replace more relevant operator status messages.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`.
- Real running-app check passed: while the rebuilt app remained open on **Hermetic Demo**, the
  paired MCP client created **Live Refresh Verification**. Three seconds later the open Project
  popup contained Hermetic Demo, Hermetic UI Test, Live Refresh Verification, and test without an
  application restart, while Hermetic Demo remained selected.
- `scripts/smoke-macos.sh` passed the foundation smoke and all eight native state tests; strict Swift
  formatting and `git diff --check` passed.

Limitations and next action: refresh is bounded polling rather than push notification, so external
changes may take up to roughly two seconds to appear. The verification project is an intentional
local test fixture and was not destructively removed.

### UI-004 — 2026-11-07T05:15:09Z — File menu export

Objective: move the sanitized run export action from the main operator navigation into the
conventional macOS File menu.

Status: complete at 2026-11-07T05:15:37Z.

Planned scope: add **Export Run…** to File with the standard Command-Shift-E shortcut, forward the
menu command to the existing export preview/save workflow, remove the redundant main-window button,
and rerun the native build and smoke checks without changing export authorization or masking.

Actual changes and decisions:

- Added **File → Export Run…** with Command-Shift-E and forwarded it through the app delegate to the
  existing controller-owned sanitized export workflow.
- Removed the Export button from the main navigation. Selection requirements, complete preview,
  best-effort masking warning, explicit destination choice, no-overwrite behavior, and mode-0600
  file creation remain unchanged.

Verification: `scripts/build-macos.sh` passed and rebuilt the application; `scripts/smoke-macos.sh`
passed the foundation smoke and all eight native tests; strict Swift formatting and
`git diff --check` passed.

### UI-003 — 2026-11-07T05:09:53Z — native settings window

Objective: provide a conventional macOS settings window through the application Settings menu and
move MCP pairing out of the main operator window into that settings surface.

Status: complete at 2026-11-07T05:10:56Z.

Planned scope:

- Replace the Settings menu's direct retention action with a reusable, single-instance settings
  window that is brought forward by Command-comma.
- Move MCP pairing and paired-client management controls from the main navigation row into an MCP
  Clients section in Settings while retaining the existing authorization flow.
- Preserve project-scoped pairing, owner-only credential files, and the existing operator-service
  boundary; run native build/smoke and formatting checks before handoff.

Initial evidence: Settings currently opens the run-specific retention cleanup alert, while Pair MCP
and Clients occupy the already dense main navigation row. The pairing implementation is controller
owned and can be invoked from a settings-window control without changing bridge authority.

Initial next action: add the settings window lifecycle and move the two MCP client actions into it.

Material decisions and actual changes:

- `apps/macos/HermeticOperatorApp/main.swift` now keeps one reusable Settings window and brings it
  forward through the conventional Command-comma menu item. Closing Settings hides that window;
  closing the operator window also closes Settings before stopping the bridge.
- The Settings window begins with an MCP Clients section, explains the credential boundary, shows
  the project that a new client will receive, and exposes **Pair New Client…** plus **Manage Paired
  Clients…**. The prior Pair MCP and Clients buttons were removed from the main navigation row.
- The pairing and client-management implementations remain unchanged behind those controls, so
  project-scoped grants, concealed credentials, revocation, and grant replacement still flow
  through the app-owned operator service. Retention remains a run-specific main-window action.

Verification:

- `scripts/build-macos.sh` passed and rebuilt `.build/Hermetic Operator.app`, compile-checking the
  Settings menu target, window construction, constraints, and MCP action selectors.
- `scripts/smoke-macos.sh` passed: foundation smoke and all eight native operator-state tests.
- Strict Swift formatting and `git diff --check` passed.

Limitations and next action: the new Settings window was not manually inspected with VoiceOver in
this task. Additional settings categories can now be added to this surface without returning
configuration controls to the main operator workflow.

### UI-002 — 2026-11-07T04:59:22Z — macOS menus and project creation

Objective: make the native macOS application provide the conventional application, File, Edit,
View, Window, and Help menus with standard keyboard behavior, and let an operator create a new
project without leaving the interface.

Status: complete at 2026-11-07T05:01:44Z.

Planned scope:

- Add a conventional AppKit main menu whose standard items use the native responder chain and
  whose New Project action is available as Command-N.
- Add an operator-only project-creation command to the existing local bridge/repository boundary;
  keep execution and agent authority unchanged.
- Refresh and select the created project, clear empty dependent navigation state, and cover the
  service behavior plus relevant native state with automated checks.
- Run focused Rust and Swift checks, strict formatting, and reconcile this entry before handoff.

Initial evidence: the application currently constructs its window programmatically without an
`NSMenu`, and projects can only be created through the paired agent API or demo bootstrap. The
repository already validates and persists project names, but the operator bridge exposes only
project listing.

Initial next action: expose repository-backed creation through the operator bridge, then wire it to
a native New Project sheet and standard menu command.

Material decisions:

- Use AppKit's responder chain for Undo/Redo, Cut/Copy/Paste, Select All, window management, and
  full-screen actions. Only application-specific commands target the app delegate/controller.
- Treat Settings as the existing retention/settings workflow rather than adding a second settings
  store. Keep project creation operator-only through the app-owned bridge and existing repository;
  it grants no execution or agent authority.
- A new project is intentionally empty. After creation the UI selects it and clears all dependent
  navigation and review state instead of displaying stale objects from the previous project.

Actual changes:

- `apps/macos/HermeticOperatorApp/main.swift`: added conventional application, File, Edit, View,
  Window, and Help menus; standard shortcuts and responder-chain actions; Command-N New Project;
  a focused native name sheet; created-project selection; and empty-navigation state clearing.
- `crates/hermetic-engine/src/bin/operator-bridge.rs`: added the `create_project` operator command,
  delegating validation and persistence to `Repository::create_project`.
- No schema, execution-engine authority, MCP permissions, or immutable runbook behavior changed.

Verification:

- `scripts/build-macos.sh` passed and produced `.build/Hermetic Operator.app`; this compile-checks
  every selector and the programmatic menu construction on the tested arm64 macOS host.
- `cargo test -p hermetic-core -p hermetic-engine` passed: 40 tests passed, three performance tests
  and the authorization-requiring login-Keychain test remained intentionally ignored.
- `scripts/smoke-macos.sh` passed: foundation smoke plus all eight native state tests.
- A disposable direct `operator-bridge` round trip created `Interface Project` and immediately
  listed the same ID/name through the new command and existing projects command.
- Strict Swift/Rust formatting and `git diff --check` passed.

Limitations and next action: no manual menu click-through or accessibility inspection was performed
in this task, so visual placement, dynamic menu-title changes, and VoiceOver behavior remain not
manually verified. A useful next UI slice is native session/runbook creation inside an empty project;
today those still arrive through the paired agent workflow.

### DOCS-002 — 2026-10-31T05:15:45Z — macOS operator guide

Objective: create a task-oriented operator guide for the macOS application, including first launch, review and execution, environment/Keychain handling, MCP pairing and client management, result disclosure, export, retention, recovery, and troubleshooting.

Status: complete at 2026-10-31T05:16:56Z.

Planned scope:

- Document only controls and behavior verified in the current AppKit application and Stages 05–08; distinguish unsigned local-candidate setup from normal operator workflow.
- Explain the generated path-based stdio MCP configuration, project grants, app-lifetime socket, credential-file handling, supported agent tools, and the authority that MCP deliberately lacks.
- Provide concise operational playbooks for review/approval, manual input, retry versus restart, disclosure/export, cleanup, shutdown, and common failures.
- Link the guide from README and record any operator-facing limitation discovered while reconciling documentation with the implemented UI.

Initial evidence: the packaged arm64 application, native walkthroughs, MCP official-client tests, and release reports pass. The UI generates its client configuration from the bundled `hermetic-mcp` path, application-owned socket, and owner-only per-client credential file; no generic operator guide currently joins these workflows.

Initial next action: reconcile the UI controls and MCP tool surface with the validation reports, then write and link the guide without changing application behavior.

Actual documentation changes:

- Added [the macOS operator guide](docs/operator-guide-macos.md), covering release status and first launch, application data/security boundaries, a window map, generated MCP configuration, connection verification, all exposed MCP tools and excluded authorities, client grants/revocation, immutable review, environment/Keychain revisions, approval scopes, execution/recovery controls, manual input, history/annotations, disclosure/export/retention, shutdown, troubleshooting, and pre-action checklists.
- Added the guide to README's primary document table and MCP section so operators do not need to reconstruct a workflow from stage-validation reports.
- Used placeholder-only paths and labels in examples. No credential value, personal path, or client-specific configuration was recorded.

Material documentation finding:

- The tested agent API requires an exact disclosure ID for `get_run_results`, but the current operator UI shows only the first eight characters after release and in **Manage Existing**. The storage/MCP retrieval boundary remains tested, but the normal UI cannot yet transfer the complete identifier to the intended client. The guide and README label this as a current release-candidate operator-workflow gap and direct operators to the fully previewed sanitized Markdown export when a usable complete artifact is needed. No application behavior was changed in this documentation task.

Verification:

- Reconciled every documented control and tool name against `apps/macos/HermeticOperatorApp/main.swift`, `OperatorState.swift`, `crates/hermetic-mcp/src/main.rs`, and Stage 05–08 validation evidence.
- Verified all relative guide links resolve to existing repository files; `git diff --check` passed.
- Documentation-only change: no application build or test was rerun because source, schema, package, and runtime behavior are unchanged.

Limitations and next action: MCP-host configuration file locations and reload procedures remain host-specific, so the guide uses the exact JSON generated by Hermetic rather than inventing per-client instructions. A ready follow-up is to expose a safe full disclosure identifier/copy action—or add authorized disclosure discovery to the paired client's bounded API—then validate and remove the documented retrieval handoff gap.

### STAGE-08-001 — 2026-10-31T04:33:30Z — Release validation and distribution

Objective: produce a reproducible macOS release candidate with criterion-by-criterion evidence, packaged-runtime validation, and an explicit distribution handoff without claiming unavailable signing, notarization, publication, or clean-machine results.

Status: complete for the tested local unsigned release candidate at 2026-10-31T04:47:00Z. P7 remains partial and the candidate is not approved for public distribution.

Planned scope:

- Audit all 26 product acceptance criteria and P1–P7 against current code, prior validation, and fresh Stage 08 checks; record pass/fail/not-run with commands, targets, references, and gaps.
- Add deterministic local release packaging plus optional signing/notarization helpers that require explicit authorized credentials and never imply success when credentials are absent.
- Exercise the representative submission/revision/review/environment/approval/state/manual-input/retry/disclosure/cleanup path and four-run isolation using packaged helpers rather than development-only process paths.
- Re-run crash, capture, storage, authorization, and performance workloads as evidence and measurements, not throughput promises.
- Inspect packaged architectures, deployment targets, resources, dynamic libraries, helper paths, IPC permissions, renderer pins, and available Keychain behavior; test the artifact on every actually available target.
- Publish acceptance, performance/fault, release-candidate, troubleshooting, and portability documentation; do not publish or upload an artifact.

Initial evidence and constraints:

- Stages 00–07 are implemented at commits through `d109764`; the clean starting tree also contains committed post-release design notes at `833152d` and preserves Stage 08 as the next implementation stage.
- The existing development bundle builds an unsigned `.app` with `operator-bridge` and `hermetic-mcp`, and prior checks cover the engine, real PTY, official MCP client, native state, and isolated operator fixtures. No release archive, signing/notarization workflow, clean-target report, or complete acceptance matrix exists.
- No signing identity, notarization credentials, second architecture, clean machine, virtual machine, or publication authorization has been supplied. Those checks will remain visibly blocked unless the local environment independently provides an authorized non-interactive path.

Initial next action: inventory the current build/package boundary and map product criteria to concrete code/tests before modifying release scripts.

Material decisions recorded 2026-10-31T04:44:39Z:

- Accepted [ADR 0009](docs/decisions/0009-local-unsigned-release-candidate.md). Build one self-describing release-mode arm64 app/archive and keep optional Developer ID signing and notarization as separate credential-gated operations. Product acceptance, local artifact validation, and public-distribution gates are reported independently.
- Keep the minimum deployment target at macOS 13.0 and inspect it in every packaged Mach-O, but make no runtime-support claim for macOS versions or architectures that were unavailable. A fresh extraction on the build Mac is useful package evidence, not a clean-machine result.
- Record exact SwiftTerm commit/patch state, component inventory, source revision/dirty state, resources, helper layout, and dynamic dependencies in or beside the artifact. This is a reproducible local procedure, not a bit-for-bit reproducibility claim.
- Treat the 2 MiB/500-step and 10 MiB/s-for-60-seconds workloads as opt-in release measurements. They are not normal regression duration or throughput promises.

Implementation progress:

- Added release build, verification, packaging, signing, and notarization scripts plus Make targets. The app now uses bundle ID `app.hermetic.operator`, packages its license/notices/build metadata/component inventory, pins SwiftTerm `2dad6a1e516f755bed77cf9bbd09455062f54758`, and contains release-mode `operator-bridge` and `hermetic-mcp` helpers.
- Added a representative agent-to-cleanup integration test, four-concurrent-run isolation test, and two explicit optimized performance workloads. The representative test covers prose-only revision, document/command diffs, environment selection, immutable review, one/selected approvals, exported state/cwd, disabled/enabled manual input, explicit resume, failure/retry, withheld results, fixed bundle release, and digest-confirmed output cleanup.
- Added the 26-row acceptance matrix, release-candidate and performance/fault reports, Linux/Windows portability boundary, ADR 0009, and README build/install/use/troubleshooting guidance.

Observed release evidence so far:

- `make verify-release-macos` passed for all three arm64 executables with macOS 13.0 load commands, system-only dynamic libraries, required resources, exact renderer pin, and a bundled bridge smoke test. `make package-release-macos` produced the explicitly unsigned local archive and sidecars.
- The archive was extracted to a fresh temporary directory and verified again. Its app launched directly with no development launcher or helper override, loaded through the bundled bridge, marked an immutable version reviewed, executed three real Bash attempts under whole-runbook approval with healthy capture/exported state/current cwd, and visibly finished.
- The optimized maximum workload parsed two exact 2 MiB/500-step documents in 14 ms and reported their reverse-order diff below 1 ms; maximum RSS was 51,396,608 bytes. The sustained capture workload stored 629,145,600 bytes in 2,400 encrypted chunks over 60,004 ms (9.99 MiB/s observed); maximum RSS was 51,527,680 bytes and SQLite totals matched.
- The release Keychain test created, read, and removed a synthetic login-Keychain item. Missing signing/notary variables were exercised and both scripts refused with status 2. No credential, signature, submission, upload, or OS-security bypass occurred.

Final verification:

- `make check` passed on the final source tree: toolchain/format checks, warning-denied Rust Clippy, all non-ignored core/FFI/shell/engine/agent/MCP tests, 15 real-PTY tests, both Stage 08 release-validation tests, both official-SDK MCP round trips, native build/foundation/bridge smoke, and eight Swift state tests. The aggregate suite left the credential-requiring Keychain test and two long measurements ignored by design; all three were run explicitly as described below.
- `cargo test --release --locked --package hermetic-engine --test a_keychain -- --ignored --test-threads=1` passed the synthetic real login-Keychain create/read/delete round trip.
- Both ignored release-performance tests passed explicitly under optimized builds. The 2 MiB/500-step pair and 60-second 600 MiB encrypted capture results are recorded in [the performance/fault report](docs/validation/stage-08-performance-faults.md).
- `make package-release-macos` passed after the implementation and release-documentation update, before this closing worklog record. It rebuilt and reverified the unsigned arm64 app, then produced `.build/release/Hermetic-Operator-0.1.0-arm64.zip`; final local SHA-256 is `d8aed40e10afb671210a554f7f91f1627d34c1aaa65f593ed863f4591b5ef2f0`. Its sidecar says arm64, bundle ID `app.hermetic.operator`, deployment target 13.0, base commit `833152d4a9a5a86efcc7efaa9088e0ce6c4c97f7`, dirty source, unsigned, and not submitted.
- The packaged UI walkthrough and fresh extraction verification passed before the final documentation-only/package-manifest refinement; the final rebuilt executables passed the same automated verifier and bundled-bridge smoke. `sh -n` on all five release scripts and `git diff --check` passed.
- Negative credential checks passed: signing without `HERMETIC_SIGN_IDENTITY` and notarization without `HERMETIC_NOTARY_PROFILE` each refused with exit 2. No signing identity, notarization profile, upload, or publication operation was attempted.

Known limitations and handoff:

- All 26 first-release behavior criteria pass only for the tested arm64 macOS host and evidence named in [the acceptance matrix](docs/validation/acceptance-matrix.md). The candidate records dirty source because Stage 08 is uncommitted; make a clean committed-checkout build before any release ceremony.
- P7 is partial: no authorized Developer ID signature/notarization, clean second Mac/VM, x86_64 system, macOS 13–15 runtime, distribution-time legal review, or publication authorization was available. The extracted archive was tested only on the build Mac and is not misreported as a clean target.
- The next release action is an authorized release ceremony: commit/review the tree; build from a clean checkout; audit component licenses; sign/notarize; run the clean target/architecture/OS matrix; and obtain separate publication approval. Product development can meanwhile begin the separately scoped `hermetic-tui` roadmap only when explicitly requested.

### ROADMAP-001 — 2026-10-28T00:26:15Z — Post-AppKit Hermetic TUI direction

Objective: preserve the agreed direction for a future terminal-only Hermetic operator frontend without expanding the current AppKit release scope.

Status: complete at 2026-10-28T00:26:15Z.

Actual documentation changes:

- Added `docs/future/hermetic-tui.md` with the frontend/service boundary, parsed terminal-pane direction, input and authority invariants, workflow target, portability limits, suggested sequence, and explicit post-Stage-08 scope.
- Linked the direction from README and registered FUTURE-01 without changing any current stage status or implementation.

Verification: documentation-only change; `git diff --check` passed. No application source, dependency, schema, build, or test behavior changed.

Next action: finish the AppKit-first Stage 08 release work. Begin `hermetic-tui` only through a separately authorized plan afterward.

### DESIGN-001 — 2026-10-28T00:08:47Z — Portable libghostty terminal-view specification

Objective: produce a self-contained specification for a separate reusable project that wraps `libghostty-vt` in externally driven desktop terminal views without taking ownership of the host application's PTY or process lifecycle.

Status: complete at 2026-10-28T00:10:47Z.

Planned scope:

- Define the transport/view authority boundary, typed separation of human input and terminal protocol replies, rendering and native-integration requirements, platform targets, packaging, conformance tests, milestones, risks, and upstream adoption criteria.
- Keep the document implementation-neutral and portable outside this repository; use Hermetic only as a motivating consumer and make no Hermetic application changes.

Initial evidence:

- `libghostty-vt` currently exposes portable terminal parsing, state, input encoding, selection/search, and incremental render-state APIs, but deliberately leaves drawing and windowing to consumers and warns that its public API is still evolving.
- Ghostty's `Ghostling` reference demonstrates an external renderer over `libghostty-vt`; Hermetic's existing renderer boundary establishes the need for an externally supplied byte stream and separately classified output paths.

Initial next action: write the standalone specification and verify its requirements against the current official `libghostty-vt` and Ghostling documentation.

Actual changes:

- Produced and handed off `PORTABLE-LIBGHOSTTY-VIEW-SPEC.md`, a portable 0.1 project specification covering goals/non-goals, authority and layering, versioned host semantics, lossless byte ingestion, separately typed human/protocol writes, native rendering/input/accessibility, bounded concurrency, security, packaging, conformance, acceptance criteria, staged delivery, risks, and open decisions. The user moved the standalone artifact out of this repository as intended, so it is not retained here.
- Kept the proposed project independent of Hermetic and the Ghostty internal rendered-surface API. Hermetic appears only as a motivating policy-controlled host pattern.

Verification:

- Reconciled claims with the current official `libghostty-vt` header, Ghostty repository guidance, internal embedder header, and Ghostling reference project on 2026-10-28.
- `git diff --check` passed. No application source, dependency, schema, build, or stage-status changes were made for this documentation-only task.

Limitations and next action:

- The specification deliberately leaves implementation language, renderer strategy, Linux toolkit, snapshot/replay model, and numeric performance budgets for evidence-driven Stages 0–2 of the separate project.
- The handed-off specification's upstream `main` links must become audited commit-pinned references during that project's Stage 0.

### STAGE-07-001 — 2026-10-25T00:51:57Z — Disclosure, export, and confirmed retention

Objective: let operators freeze and preview narrowly selected result content for one paired client, export deliberately sanitized Markdown, and execute only explicitly confirmed retention plans without silent deletion.

Status: complete at 2026-10-25T01:11:13Z.

Planned scope:

- Add immutable disclosure snapshots with client/run/version/step/attempt provenance, selected finite transcript ranges and summaries, completeness/manual-interval/observation caveats, exact preview hashes, revocation, and deleted-content states.
- Replace Stage 06's always-withheld result path with disclosure-ID authorization and opaque bounded snapshot pagination while preserving uniform project/client isolation and preventing adjacent-range or unrestricted-status leakage.
- Add operator-only Markdown export preview/write using inert adaptive fences, terminal-control neutralization, configured-value/reference exclusion, and best-effort streaming masking with explicit limitations.
- Add visible retention settings and a planner for output-only or full-record cleanup, including active-run/reference/bundle dependencies and conservative byte estimates.
- Bind every cleanup confirmation to a dependency-aware plan digest, persist confirmed deletion jobs before mutation, safely resume them after restart, and surface stale plans, protected records, deleted snapshot content, and partial failures.
- Add native disclosure/export/cleanup previews and final confirmation controls; quota pressure must prompt rather than delete and capture/storage failures must remain explicit.
- Verify exact snapshot stability/isolation/revocation, safe exports, cancel/stale/restart cleanup behavior, active-run protection, and disk-pressure failure semantics before marking the stage complete.

Initial evidence:

- Stages 04–06 provide encrypted chunked capture, streaming known-secret masking, immutable run/attempt evidence, native operator-only commands, per-client project grants, and an authenticated MCP result endpoint that currently returns `results_withheld`.
- Schema 5 has no disclosure, retention-setting, cleanup-plan, or deletion-job tables. The app has no disclosure/export/retention controls, and transcript deletion has no confirmed planner.
- Existing capture failure handling pauses further dispatch without claiming the active command stopped; Stage 07 must preserve and extend this evidence rather than introducing quota-triggered truncation or deletion.

Initial next action: define schema 6 and portable disclosure/retention models around the existing encrypted capture and authorization joins, then expose operator and MCP paths only after transaction-level tests pass.

Material decisions:

- Accepted [ADR 0008](docs/decisions/0008-frozen-disclosure-confirmed-retention.md). Operator previews resolve exact transcript ranges, provenance, optional summaries/manual intervals, completeness, and observation caveats into a canonical sanitized payload; release requires the preview digest and stores the snapshot plus range manifest transactionally.
- Keep result delivery in the existing application-owned agent service. The stdio process receives bounded pages of one stored snapshot and never obtains Keychain, raw-capture, disclosure-grant, or cleanup authority.
- Store deliberately released sanitized copies in local SQLite so they survive raw-output deletion and can be paged without decrypting the capture. Treat them as potentially sensitive same-user/backup data; preserve hashes and return explicit revoked/deleted states.
- Make all retention thresholds prompts, never timers with deletion authority. Plans distinguish output-only/full-record modes, active protection, frozen copies, referenced-version preservation, secure-reference preservation, and conservative bytes.
- Persist the confirmed plan and items before deleting files. File-first/idempotent cleanup can resume confirmed/running/partial jobs after restart; stale pre-confirmation dependencies require a new digest and preview.
- Export only after a complete preview, mask configured literals/resolved secrets/reference identifiers, render terminal controls inert, choose adaptive fences, refuse overwrite, and create the deliberate destination mode 0600.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-core/migrations/0006_disclosure_retention.sql` and repository | Added schema 6 disclosure/range snapshots, retention settings, and durable deletion job/item records. | Make releases and confirmed cleanup recoverable, inspectable, and independent of process memory. |
| `hermetic-engine::disclosure` | Added authorized step/bundle preview and release, immutable sanitized payloads, revocation/deleted-content states, safe Markdown export, retention pressure/planning, digest confirmation, file-first idempotent deletion, and startup resumption. | Centralize raw-capture, secret-masking, snapshot, and cleanup authority behind the operator service. |
| `hermetic-agent` and `hermetic-mcp` | Replaced the always-withheld result path with exact client-bound disclosure lookup and bounded opaque UTF-8 pagination; preserved withheld, revoked, and content-deleted outcomes. | Let agents retrieve only a named frozen release without broad run or storage access. |
| `operator-bridge` and native app | Added disclosure selection/exact preview/release/revoke, full sanitized export preview/write, configurable retention warnings, pressure display, dependency-aware output/full-record plans, active-run protection, and final digest-bound confirmation. | Keep release and deletion authority explicit and human-controlled. |
| Engine/MCP/Swift tests | Added secure real-PTY disclosure/export/cleanup scenarios, restart recovery, isolation/revocation/pagination through the official MCP client, and exact confirmation-state tests. | Exercise the sensitive boundaries with real persistence, capture, socket, and native-state paths. |
| ADR 0008, README, and Stage 07 validation | Documented snapshot, export, retention, threat-boundary, evidence, and limitation decisions. | Keep operator and release claims aligned with what was actually tested. |

Verification:

- `make check` passed on 2026-10-25: strict Rust/Swift formatting, package Clippy with warnings denied, all portable/shell/engine/agent/MCP tests, real local-socket official-SDK MCP round trips, native build, foundation harness, and eight Swift tests.
- The Rust suites executed 64 passing tests with zero failures; the opt-in login-Keychain authorization test remained explicitly ignored. The Stage 07 engine scenarios covered fixed multi-page snapshots, destination isolation, revocation, sanitized adaptive-fence exports, active/stale/cancelled plans, quota prompts without deletion, durable restart resumption, output-only cleanup, and full-record cleanup.
- A native isolated-fixture walkthrough exercised destination/scope preview, release management and revocation warning, complete export preview, visible non-destructive pressure, dependency/digest cleanup preview, and active-run protection. The final rebuilt UI passed strict lint/build/smoke; fresh automated capture assertions verify internal dispatch paths are omitted from disclosure and export payloads.

Known limitations:

- Masking is exact-known-value and best effort. Transformed, encoded, fragmented beyond the streaming overlap contract, or otherwise unrecognized sensitive output can survive; the complete operator preview remains authoritative.
- Frozen sanitized payloads are plaintext in the local SQLite database and inherit same-user and backup exposure. Raw transcript chunks remain separately encrypted.
- Cleanup is logical deletion, not assured physical erasure from SQLite/WAL pages, SSD media, caches, or backups. Free-space and reclaim estimates are point-in-time and can race other activity.
- Full-record cleanup preserves immutable referenced runbook versions and never deletes external Keychain entries. Signed packaging, clean-machine backup/restore validation, and distribution remain Stage 08.

Next action: begin Stage 08 release validation and distribution from `docs/stages/08-release-validation.md`.

### STAGE-06-001 — 2026-10-24T05:57:28Z — Paired MCP agent workflow

Objective: deliver an authenticated stdio MCP bridge that lets paired agents create and inspect authorized runbook metadata while preserving the absolute separation between submission, operator approval, execution, and disclosure.

Status: complete at 2026-10-24T06:24:47Z.

Planned scope:

- Add durable per-installation client grants, project membership, credential hashing, revocation, and idempotent project/session creation without trusting MCP client-supplied identity.
- Extend the app-owned local service with an owner-only Unix socket and a value-free, bounded agent command surface; keep application unavailability distinct and never start an execution daemon from the MCP bridge.
- Add a native permission UI that creates a per-client credential file with owner-only permissions, manages project grants, lists/revokes clients, and never prints credential material.
- Build `hermetic-mcp` on the official Rust MCP SDK, pinned to a tested release, using stdio exclusively for protocol frames and stderr for non-sensitive diagnostics.
- Implement capabilities, bounded opaque pagination, project/session/runbook creation/listing, idempotent submit/retry, immutable retrieval/diff/review status, environment schema discovery, public run metadata, and explicitly withheld results.
- Add cross-client/project isolation, guessed-ID indistinguishability, request/Markdown limits, stale-parent/idempotency errors, stdout framing, disconnect/reconnect, and no-process-on-submission tests plus a real MCP client round trip.

Initial evidence:

- Stages 02–05 are present in the working tree: immutable parser/version/diff APIs, atomic idempotent submission receipts, operator-only execution intents, revisioned value-free environment indexes, retained run metadata, and a working native operator bridge/UI.
- `hermetic-ffi` contains only the foundation probe and remains free of execution or environment-value authority. No MCP crate, paired client/grant schema, application socket, or agent tool surface currently exists.
- Current official sources identify `rmcp` as the Tier-1 official Rust SDK. Published `rmcp` 3.7.0 requires Rust 1.88 and supports the stable MCP 2026-07-28 protocol plus earlier compatible revisions; this repository uses Rust 1.90.0.

Initial next action: add the authorization/idempotency schema and an independently testable agent service before binding it to Unix-socket IPC and the SDK transport.

Material decisions:

- Accepted [ADR 0007](docs/decisions/0007-paired-mcp-boundary.md). Pin official Tier-1 Rust SDK `rmcp` 3.7.0 and stable MCP 2026-07-28 support with SDK-compatible earlier negotiation; use its stdio transport and generated tool schemas instead of maintaining protocol framing locally.
- Bind identity to a random per-installation credential whose SHA-256 digest is stored in schema 5. The native UI writes the credential once to a managed mode-0600 file in a mode-0700 directory; MCP configuration and operator responses contain the file path but never credential material.
- Keep `hermetic-mcp` runtime authority to socket calls only. The application service owns the SQLite writer and engine lifecycle; an unavailable app returns `service_unavailable`, and MCP cancellation/disconnection cannot reach a run controller.
- Authorize every object through authenticated client/project joins and collapse absent and unauthorized IDs to `not_found_or_forbidden`. Project/session creation and submission receipts are client-scoped; new agent-created projects are granted atomically.
- Return only deliberately public run lifecycle/capture metadata and value-free environment schema indexes. Stage 06 `get_run_results` always returns `results_withheld`; no provisional raw/live-output path exists.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-core/migrations/0005_mcp_authorization.sql` and repository | Added schema 5 client credential digests, project grants, revocation, and client-scoped operation receipts. | Make authenticated membership and idempotency durable without storing plaintext credentials. |
| `crates/hermetic-agent` | Added pairing/grant management, bounded authenticated commands, opaque client-bound pagination, uniform object authorization, owner-only credential files/socket IPC, structured errors, and deliberately minimized environment/run projections. | Keep agent policy in an independently testable app-owned service. |
| `crates/hermetic-mcp` | Added the pinned official `rmcp` stdio server, generated tool schemas, credential-file startup checks, socket-only calls, and real official-client integration tests. | Provide protocol-compliant submission/inspection without database, engine, execution, terminal, or disclosure authority. |
| `operator-bridge`, `BridgeClient`, native app | Added application-lifetime agent IPC plus Pair MCP and Clients dialogs for selected-project grants, grant replacement, and revocation. Pairing returns a path-only client configuration and never credential material. | Keep installation identity and permission decisions under native operator control. |
| `crates/hermetic-shell/src/macos.rs` | Replaced the post-`SIGKILL` blocking `waitpid` with a bounded nonblocking reap. | A final crash-window regression exposed an existing teardown process blocked for over 21 hours; controller destruction must not hang indefinitely. |
| Build/package/README/ADR/validation | Bundled both helper executables, added `make check-agent`, documented configuration and authority boundaries, and recorded Stage 06 evidence/limitations. | Make the implemented bridge reproducible and its restrictions auditable. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | arm64 macOS 26.3.1, Rust 1.90.0 | Passed | All workspace targets, including the agent service, stdio server, and real-client tests, are warning-free. |
| `cargo test --workspace --locked --offline -- --test-threads=1` | Rust unit/integration/real PTY/MCP | Passed | 62 passed; 0 failed; one opt-in login-Keychain test ignored. Includes four authorization/IPC tests and two official-SDK MCP round trips. |
| `make smoke-macos` | Swift 6.3.3, Xcode 26.6, macOS SDK 26.5 | Passed | Bundled unsigned app and both helper executables built; foundation probe, six Swift state tests, and fresh fake-secret operator fixture passed. |
| Native accessibility walkthrough with isolated fake-secret database | `.build/Hermetic Operator.app` on arm64 macOS | Passed | Pair dialog named the selected project and concealed the credential; returned configuration contained only executable/socket/credential-file paths. Clients dialog showed the label, abbreviated ID, and one grant. Directory/file/socket modes observed as 0700/0600/0600. |
| `make check` | Full repository staged check | Passed | Formatting, strict package Clippy/tests, two real MCP client round trips, native bundle assembly, six Swift tests, and bridge smoke all passed on the final tree. The Unix-socket test was run outside the restricted command sandbox so it could bind its local fixture socket. |
| `git diff --check` | Final working tree | Passed | No whitespace errors after the final worklog update. |

Limitations/blockers:

- The Unix socket and credential file protect against other OS users, not compromise of the logged-in operator account. Credentials are files so external MCP hosts can consume them without a Keychain prompt.
- The app process currently owns the socket lifecycle. A separately supervised XPC service is a possible hardening step, not a prerequisite for the Stage 06 tool contract.
- The unsigned development bundle uses local absolute paths in generated client configuration. Installed/signed path validation remains Stage 08.
- Result content is intentionally unavailable. Fixed disclosure snapshots, bundle pagination, exports, and confirmed retention deletion remain Stage 07.

Next action: Stage 07 — add operator-frozen result disclosures, export integrity, and confirmed retention controls without widening the Stage 06 agent boundary.

### STAGE-05-001 — 2026-10-23T23:21:17Z — Native operator workflow

Objective: deliver a runnable macOS operator application that makes immutable review, environment selection, execution approval, live terminal control, and honest retained history available without moving integrity or authorization checks into the view layer.

Status: complete at 2026-10-23T23:35:07Z.

Planned scope:

- Add operator projections for project/session/runbook navigation, review queue, immutable version reading, validation findings, and full/command-focused comparisons using the Stage 02 parser/diff results.
- Add an app-owned local operator bridge and native AppKit application; keep the existing agent FFI free of execution/environment-value/raw-transcript authority.
- Provide revisioned environment creation/edit/duplicate/confirmed deletion with concealed secret inputs and dependency errors from the Stage 04 service.
- Wire one/selected/all approval, retry versus new-run restart, skip/continue, cancellation/escalation/Finish, manual-input gating/resume, resize, masked live output, and retained attempt/event/interval history.
- Keep selected version, environment revision, host, shell/flags, initial/current cwd, approval scope, capture health, and uncertain/interrupted states visible and accessibly labelled.
- Add close-with-live-run choice, unavailable-service/secret errors, bounded transcript rendering, remote/active Markdown suppression, keyboard/focus/paste/resize checks, and native boundary tests.

Initial evidence:

- Stages 02–04 are present in the current worktree: immutable parser/version/diff APIs, operator-only execution intents, explicit manual gate, encrypted capture/reconciliation, revisioned environments, and real Keychain integration all pass their recorded checks.
- The root Swift package currently builds only a foundation smoke harness. The selected SwiftTerm v1.99.0 commit remains isolated in the Stage 01 prototype and is not yet connected to a production operator target.
- The Rust engine is intentionally absent from `hermetic-ffi`; Stage 05 needs a separate app-owned operator boundary rather than widening the agent-facing foundation protocol.

Initial next action: add read-only navigation/review projections and a narrow stateful operator bridge, then connect a testable native view model before embedding the terminal adapter.

Material decisions:

- Accepted [ADR 0006](docs/decisions/0006-native-operator-boundary.md). The AppKit process owns a stateful local JSON-lines child bridge; `hermetic-ffi` remains agent-safe and has no engine/operator/raw-capture dependency.
- Reused the pinned, patched SwiftTerm renderer behind separate human-input, protocol-reply, resize, and app-local clipboard paths. The Rust controller remains the final gate and PTY owner.
- Added schema migration 4 for version review acknowledgements and append-only run annotations. Neither operation rewrites immutable runbook versions, attempts, events, or capture evidence.
- Bound the live masked-output queue to 8 MiB and the formatted history view to 2 MiB. Overflow is labelled in the view; encrypted capture/database evidence remains authoritative.
- Package an unsigned local `.app` for development. Signing, notarization, and release packaging remain Stage 08 rather than being implied by a successful local build.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-core/migrations/0004_operator_ui.sql`, repository/model | Added schema 4, project/session/runbook/version navigation projections, review status, append-only review acknowledgements, and lightweight version summaries. | Supply a review queue without changing immutable submissions. |
| `crates/hermetic-engine` store/model/engine | Added retained run listing/annotations, masked transcript access, live-run discovery, and an 8 MiB masked live-output queue; upgraded secure/capture services to schema 4. | Give the app honest operator projections while preserving engine ownership of gates and evidence. |
| `crates/hermetic-engine/src/bin/operator-bridge.rs` | Added the stateful local operator-only JSON-lines service, safe demo fixture, environment management, review/diff/history calls, and every execution/manual/terminal intent. | Keep privileged operator authority separate from agent FFI. |
| `apps/macos/HermeticOperatorKit` and tests | Added correlated bridge transport plus view-state boundaries for exact approval, version invalidation, manual/paste gating, new-run reset, live close choice, and accessible states. | Make material UI races deterministic and testable outside widgets. |
| `apps/macos/HermeticOperatorApp` and `Packaging` | Added the AppKit navigation/review/diff/environment/execution/history window, embedded SwiftTerm, app-local clipboard, settings/capture labels, retained masked transcript, close protection, and unsigned `.app` metadata. | Deliver the runnable review-to-history operator workflow. |
| Package/Make/scripts | Added pinned SwiftTerm dependency resolution, operator/kit targets, bridge/app build, local bundle assembly, run target, six Swift tests, and bridge smoke. | Make the native application reproducible from documented commands. |
| README, [ADR 0006](docs/decisions/0006-native-operator-boundary.md), [Stage 05 validation](docs/validation/stage-05-native-operator-ui.md) | Documented real setup/run commands, process boundaries, evidence, and limitations. | Keep application claims aligned with observed behavior. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | arm64 macOS 26.3.1, Rust 1.90.0 | Passed | All workspace targets, including `operator-bridge`, warning-free. |
| `cargo test --workspace --locked --offline -- --test-threads=1` | Rust unit/integration/real PTY | Passed | 56 passed; 0 failed; one opt-in login-Keychain test ignored. |
| `./scripts/build-macos.sh && ./scripts/smoke-macos.sh` | Swift 6.3.3, Xcode 26.6, macOS SDK 26.5 | Passed | Unsigned `.app` built; foundation probe, 6 Swift state tests, and fresh fake-secret bridge fixture passed. |
| `make check` | Full repository staged check | Passed | Formatting, package Clippy/tests, native build, Swift tests, and smoke path all passed before the final UI-only refinements; the broader commands above reran the final tree. |
| Native accessibility walkthrough with isolated fake-secret database/capture | `.build/Hermetic Operator.app` on arm64 macOS | Passed | Newest version/source and command diff visible; reviewed; 3-step run succeeded with `/tmp` cwd preservation; manual on/off/resume recorded; annotation/history retained; Finish succeeded; live close showed Keep Open/End Runs and Quit. See validation report. |
| Final fresh launch plus `git diff --check` | Final working tree | Passed | Newest changed submission selected by default; retained-run selector and explicit settings visible; no whitespace errors. |

Limitations/blockers:

- The application is an unsigned local development bundle. Signing, notarization, supported-version/architecture matrix, and distributable packaging remain Stage 08.
- The real login-Keychain test remains opt-in because macOS may request user authorization; fake-store denial/missing/unavailable behavior is automated and the native walkthrough deliberately used fake secrets.
- Exact-known-value masking remains best effort and cannot guarantee removal of transformed or encoded secrets. Raw encrypted capture stays operator-only; the live view and formatted history are deliberately bounded.
- The local operator bridge shares app lifetime and is not an XPC service. This does not weaken controller approval/manual gates, but process hardening remains a release consideration.
- MCP submission/discovery, result release bundles, and retention deletion are intentionally not implemented in this stage.

Next action: Stage 06 — add the paired MCP bridge and agent submission workflow without exposing execution authority, environment values, raw capture, or the operator bridge.

### STAGE-04-001 — 2026-10-23T08:20:44Z — Secure environments and capture

Objective: replace Stage 03's synthetic-only run configuration and limited observation metadata with revisioned encrypted environments, macOS Keychain resolution, bounded authenticated transcript capture, masking, and visible recovery/failure behavior.

Status: complete at 2026-10-23T08:44:16Z.

Planned scope:

- Add named environments with immutable revisions, encrypted literal/reference payloads, name/secret-flag-only discovery, operator create/edit/duplicate, and confirmed deletion guarded by run references.
- Add a real macOS Keychain adapter plus deterministic fake store; use Keychain-protected application keys and per-run wrapped data keys without persisting resolved plaintext secrets.
- Build the shell environment from an explicit host allowlist and revision entries, reject reserved/startup-control names, and prove unrelated parent credentials are absent.
- Replace capture `limited` with bounded ordered PTY/resize capture using AES-256-GCM, unique nonces, atomic blob writes, manifests, authentication on read, reconciliation, and explicit incomplete/failed state.
- Add streaming best-effort masking with cross-chunk overlap for operator views while keeping encrypted raw bytes operator-only and preserving UTF-8/control bytes without semantic claims.
- Integrate capture/storage failures with Stage 03 advancement: block new dispatch, leave an active job honest, expose interruption controls, and preserve no-replay restart behavior.
- Validate environment isolation/rotation, missing and denied Keychain access, plaintext storage inspection, tamper detection, bounded sustained output, disk faults, orphan/missing chunks, unavailable keys, and P5/P6 evidence using synthetic secrets only.

Initial evidence:

- Clean worktree at Stage 04 start on commit `1677dd6` (`STAGE 03`).
- Stage 03 provides immutable run settings, operator-only approvals, one controller per run, terminal byte sequence observations, and conservative recovery, but deliberately rejects production settings and does not retain terminal bytes.
- Cached and current primary documentation identify `ring` 0.17.14 AES-256-GCM as a 128-bit-tag/96-bit-nonce AEAD and `security-framework` 3.7.0 generic-password APIs for macOS Keychain access. Both exact versions are locally cached; implementation will pin and test them.

Initial next action: introduce schema v3 and encryption/secure-store primitives, then make environment revision resolution and capture lifecycle prerequisites for shell startup.

Material decisions at 2026-10-23T08:30:00Z:

- Accepted [ADR 0005](docs/decisions/0005-secure-environments-capture.md). `ring` 0.17.14 owns AES-256-GCM and random 96-bit nonces; `security-framework` 3.7.0 owns the production macOS Keychain adapter; secret bytes and keys use zeroizing buffers where they cross the application boundary.
- Schema v3 stores only environment identity, names, and secret-backed flags in discovery tables. The serialized literal/reference payload is authenticated ciphertext. A versioned Keychain master key wraps independent per-run transcript keys; identifiers, sequence, timestamps, byte ranges, nonce, and ciphertext hash remain manifest metadata.
- Production preparation validates that the immutable environment revision belongs to the runbook project and provisions capture before approval. Approval resolves secure references once and then launches with an explicit `execve` environment. Missing/denied references fail before an approval or shell exists.
- The host baseline owns private `HOME`, `/usr/bin:/bin` PATH, terminal/locale, disabled history, and Bash warning behavior. Environment revisions cannot replace baseline names or Bash startup controls. Parent process variables are never enumerated.
- Capture uses a per-run 64-message bounded writer, a five-second completion barrier, mode-0600 atomic files under a mode-0700 root, authenticated per-chunk byte ranges, a 256-KiB default chunk bound and 1-GiB default run bound, and SQLite manifests after rename. Queue exhaustion/stall, writer loss, and I/O failure are storage failures; reconciliation removes temp/orphan blobs and makes missing manifest targets explicitly incomplete.
- Capture failure is `paused_storage` and prevents another dispatch. It does not imply the foreground command stopped; the existing interrupt, terminate, and force-kill intents remain explicit operator controls.
- Streaming masking operates on bytes with overlap equal to the longest known value, so exact secrets split across chunks/UTF-8/control bytes are replaced. It remains best effort and makes no promise for transformed output.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-core/migrations/0003_secure_environments_capture.sql`, repository migration runner | Added schema v3 for named environments/revisions, name-only entry discovery, production-run classification, wrapped run keys, ordered transcript manifests, and resize observations. | Make configuration and capture durable without putting values in discovery metadata. |
| `crates/hermetic-engine/src/secure_store.rs`, `crypto.rs`, `environment.rs` | Added real macOS Keychain and deterministic fake adapters, AES-256-GCM helpers, zeroizing key/value buffers, immutable encrypted environment CRUD/duplicate/discovery/resolution, scope validation, and confirmed reference-checked deletion. | Resolve opaque references once at startup and keep plaintext out of SQLite and diagnostics. |
| `crates/hermetic-engine/src/capture.rs`, `masking.rs` | Added per-run wrapped keys, bounded authenticated chunks, timestamps/byte ranges/resize manifests, atomic writes, operator-only authenticated reads, reconciliation, explicit limits, and byte-stream masking across boundaries. | Retain sensitive raw PTY output safely while supporting best-effort masked views. |
| `crates/hermetic-engine/src/lib.rs`, `store.rs` | Added secure initialization/open paths, project-scoped revision validation, transient resolution, a per-run 64-message capture writer with a five-second flush barrier, capture failure state/dispatch blocking, and raw operator transcript access. | Connect production settings and capture to the Stage 03 lifecycle without replay or false termination claims. |
| `crates/hermetic-shell/src/macos.rs` | Added explicit environment overlays, a fixed `/usr/bin:/bin` host PATH, baseline/startup-control rejection, and continued `execve` construction without parent environment inheritance. | Prevent unrelated application credentials and shell startup hooks from entering a run. |
| `crates/hermetic-engine/tests/secure_capture.rs`, `a_keychain.rs`, shell/engine regression tests | Added environment revision/rotation, plaintext inspection, real/fake Keychain, tamper, alternate-screen, sustained/bounded capture, I/O failure, paused-storage, reconciliation, deletion, parent-sentinel, and migration evidence. | Exercise P5/P6 boundaries with synthetic data and real PTYs/Security.framework. |
| Cargo manifests/lockfile, README, [ADR 0005](docs/decisions/0005-secure-environments-capture.md), [Stage 04 validation](docs/validation/stage-04-secrets-capture-recovery.md) | Pinned `ring` 0.17.14, `zeroize` 1.8.2, and `security-framework` 3.7.0; documented key/nonce/rotation/backup/PATH/failure policy and updated project status. | Keep implementation, evidence, and recovery claims aligned. |

Verification:

| Command or procedure | Target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo test --package hermetic-engine --test a_keychain --locked --offline -- --ignored --test-threads=1` outside the managed sandbox | Real macOS Security.framework and login Keychain; one uniquely named synthetic item | Passed: create/update, read, delete, and missing-after-delete | The synthetic item was deleted before success; routine sandboxed runs keep this test ignored. |
| `cargo test --package hermetic-engine --test secure_capture --locked --offline -- --test-threads=1` | Secure environment/capture integration with real Bash PTYs and fake deterministic secret store | Passed: 7 tests | Revisions/rotation, encrypted storage inspection, missing/denied access, tamper, ordering/bounds, writer fault/dispatch pause, reconciliation, and deletion references. |
| `cargo clippy --package hermetic-engine --package hermetic-shell --all-targets --locked --offline -- -D warnings` | Stage 04 engine and shell surfaces | Passed | Production and test targets compiled with warnings denied. |
| `make check` | Full repository on arm64 macOS | Passed | Strict Rust/Swift formatting, Clippy, 55 default Rust tests (plus one authorized Keychain test run separately), Swift build, and foundation smoke; see [Stage 04 validation](docs/validation/stage-04-secrets-capture-recovery.md). |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations/blockers:

- Exact known-value masking is an engine byte-stream API for Stage 05 views/future Stage 07 exports; arbitrary transformed, encoded, or terminal-generated representations are not guaranteed secret-free. Raw capture remains a local operator-only API and is not exposed through the agent FFI.
- A writer that remains inside an unreturning kernel filesystem call is detached after the queue/flush failure is recorded; the engine blocks new dispatch and retains explicit interruption controls, but cannot forcibly cancel that kernel call or claim the active job stopped.
- Master-key rotation/re-encryption and backup orchestration are not automated. A consistent recovery set requires SQLite/WAL state, the capture tree, and separately protected Keychain material; losing the key is explicit unavailability, not silent data loss.
- The authorized real-Keychain test uses one synthetic login-Keychain item and deletes it. Missing/denied/unavailable branching is deterministic through the fake adapter because intentionally provoking login-Keychain denial would require prompts and unstable user policy.
- The native operator application, transcript renderer/view integration, and environment editor UI remain Stage 05. MCP and result disclosure remain later stages; the agent FFI still has no execution or raw-capture dependency.

Next action: Stage 05 — build the native macOS operator workflow over the operator-only engine, including environment management and masked transcript presentation without exposing raw capture or secret values to agent surfaces.

### STAGE-03-001 — 2026-10-20T07:57:19Z — Operator-authorized execution engine

Objective: connect immutable Stage 02 version snapshots to the proven Stage 01 controller through a durable, operator-only run/approval state machine without adding any agent or MCP execution path.

Status: in progress.

Planned scope:

- Add durable run, approval, step-attempt, event, and manual-interval records with separate lifecycle, controller-readiness, advancement, and capture state.
- Snapshot version/settings and bind every approval digest to ordered stable step IDs and hashes, environment revision identity, shell/version/flags, cwd, host, and timeout policy.
- Persist prepared/dispatched/running/ended transitions before their external effects, integrate exact stored execution text with the real controller, and conservatively recover uncertain crash windows without replay.
- Implement a local operator-only intent service for one/selected/all approvals, multiple units in one live shell, retry, skip/continue, manual gating/resume, cancellation, timeout, escalation, finish, and independent concurrent runs.
- Verify all public intents with state tests and exercise real PTYs for persistent multi-unit state, retry versus restart, failure pause, cancellation, timeout/shell loss, manual resume, version immutability, and cross-run isolation.
- Keep the harness synthetic/disposable until Stage 04 provides secure environment resolution and encrypted transcript capture; do not expose execution through the existing agent-facing protocol.

Initial evidence:

- Clean worktree at Stage 03 start on commit `f498e00` (`STAGE 02`).
- Stage 02 stores immutable version snapshots and exact extracted execution text with eligibility flags. Stage 01 exposes a serialized controller with correlated start/completion/unknown events, manual gate epochs, foreground signals, and independently observed shell exit.
- The Stage 01 controller currently owns its own fixed synthetic environment and temporary cwd. Stage 03 can integrate it only as an explicitly disposable local harness; configurable environments, secure values, and durable encrypted transcript capture remain Stage 04 work.

Initial next action: add the execution schema/domain and portable transition repository, then place the macOS controller behind the operator service and validate crash-window recovery before running real PTY scenarios.

Material decisions at 2026-10-20T08:12:45Z:

- Accepted [ADR 0004](docs/decisions/0004-operator-execution-engine.md). The new `hermetic-engine` crate is local/operator-only and is intentionally absent from `hermetic-ffi`; preparation never spawns a run shell, and approval is the first action that can do so.
- Added transactional schema v2 with orthogonal run lifecycle, controller readiness, advancement, and capture state plus immutable approvals, append-only attempts/events, and manual intervals. Approval SHA-256 binds the version, ordered stable IDs and execution hashes, environment revision identity, host, observed shell/version/flags, initial cwd, and timeout.
- Persist `prepared` before shell creation/dispatch and `dispatched` plus an externally assigned controller correlation ID before writing the exact stored execution text. Recovery converts all non-ended attempts and formerly live runs to unknown/interrupted/incomplete without spawning or retrying.
- Treat the controller's attempt-start event as a write/start observation, not proof of command semantics. Store terminal byte sequence boundaries and byte counts without claiming process causality; terminal bytes are deliberately not retained until Stage 04 encryption/capture exists.
- Require a fresh control-channel ready/completion observation after non-empty manual input before scripted resumption. Bash prompt records reset to off-script correlation ID zero, so a foreground manual command cannot be overtaken merely because the checkbox was disabled.
- Run `/bin/bash --noprofile --norc -n` in an environment-cleared diagnostic process before creating a run, snapshot the observed Bash version, enforce the tested flags and explicit existing cwd, and reject every non-disposable Stage 03 settings request.

Focused evidence at 2026-10-20T08:12:45Z:

- `cargo clippy --offline --locked --package hermetic-engine --all-targets -- -D warnings` passed.
- `cargo test --offline --locked --package hermetic-engine -- --test-threads=1` passed 11 real-adapter integration tests.
- Tests cover all public operator intents; one/selected/all approval; multi-unit persistent exports/cwd; retry versus restart; distinct skip/continue; manual intervals/no raw keystrokes/fresh readiness; cancellation, timeout, termination, force-kill, shell exit, and finish; schema upgrade; active-version immutability; concurrent input/completion/event isolation; and both persist-before-send and send-before-completion recovery windows.

Status: complete at 2026-10-20T08:14:40Z.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-core/migrations/0002_execution_engine.sql`, core repository migration runner | Added transactional schema v2 for runs, approvals, attempts, events, and manual intervals; schema 1 now upgrades in order to schema 2. | Make execution intent and uncertain outcomes durable with foreign keys before process effects. |
| `crates/hermetic-engine/src/model.rs`, `store.rs` | Added orthogonal run/readiness/advancement/capture state, immutable settings and approval records, digest binding, attempt transitions, event sequences, manual intervals, conservative recovery, and query models. | Keep approval, execution tracking, and recovery independent of UI and agent submission. |
| `crates/hermetic-engine/src/lib.rs` | Added the local operator-only service, Bash syntax/version validation, one/selected/all/retry approvals, automatic units, skip/continue, manual input/resume, cancellation/timeout/escalation/finish, concurrent live controllers, and exact snapshot dispatch. | Connect Stage 02 reviewed text to Stage 01 only after durable human authorization. |
| `crates/hermetic-shell/src/macos.rs` | Added explicit initial cwd, externally assigned attempt IDs, clean idle Finish, off-script prompt correlation reset, and fresh-readiness gating after human input. | Bind actual controller settings to approvals and prevent automation from overtaking an off-script foreground command. |
| `crates/hermetic-engine/tests/execution_engine.rs` | Added 11 real-PTY integration tests covering every public intent, lifecycle paths, migration, isolation, immutable active versions, and both crash windows. | Establish actual controller behavior rather than mock-only state evidence. |
| Cargo workspace/lockfile and `Makefile` | Added the engine crate and `check-engine`; included it in `make check`. | Make Stage 03 checks reproducible and part of regression validation. |
| README, [ADR 0004](docs/decisions/0004-operator-execution-engine.md), [Stage 03 validation](docs/validation/stage-03-execution-engine.md) | Updated project status, decisions, tested commands, claims, and remaining safety boundary. | Keep operator/development evidence distinct from production readiness. |

Verification:

| Command | Target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo clippy --offline --locked --package hermetic-engine --all-targets -- -D warnings` | Stage 03 engine and adapter | Passed | Library and real-adapter integration target compiled without warnings. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-engine -- --test-threads=1` | Real `/bin/bash` 3.2.57 PTYs | Passed: 11 integration tests | All public intents, settings/approval binding, state persistence, recovery, isolation, and adverse control paths. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-core --package hermetic-shell -- --test-threads=1` | Stage 01–02 regression | Passed: 31 tests | Parser/history behavior and all original controller adverse cases remain green after schema/controller changes. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin make check` | Full Stage 00–03 repository on arm64 macOS | Passed | Toolchain/format checks, strict Clippy, 46 Rust tests, Swift build, and correlated macOS foundation smoke; see [validation report](docs/validation/stage-03-execution-engine.md). |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations/blockers:

- Stage 03 runs are rejected unless explicitly synthetic/disposable. The shell still receives only the Stage 01 fixed minimal environment; environment persistence, Keychain references, allowlisted effective values, and missing-secret startup failures remain Stage 04.
- Capture state is intentionally `limited`. Terminal observation sequence/count metadata is durable, but terminal bytes are not retained, encrypted, replayable, or disclosed; Stage 04 must add bounded durable capture and storage-failure behavior.
- The Rust operator service is not yet connected to a native operator UI. It is deliberately absent from the FFI/agent protocol, so no MCP or Swift caller can execute through this stage.
- Bash syntax validation is diagnostic only. Commands run with operator privileges without sandbox, rollback, exactly-once guarantees, or causal attribution of background PTY bytes.
- Recovery assumes one application metadata writer and never reconnects to a prior shell. All formerly live state is interrupted/unknown/incomplete on reopen, even if a process may briefly survive the application boundary.

Next action: Stage 04 — add revisioned environments, Keychain-backed secure references, bounded encrypted transcript capture, capture-failure pausing, and durable recovery/reconciliation while preserving Stage 03 approval and uncertainty rules.

### STAGE-02-001 — 2026-10-20T07:41:47Z — Runbook core

Objective: build the portable parser, immutable runbook version repository, and full-source/command comparison APIs without adding any process-launch or execution authority.

Status: in progress.

Planned scope:

- Parse original UTF-8 Markdown once through a CommonMark-compatible event/AST path for both rendering data and executable extraction.
- Enforce the exact marked-fence grammar, Bash-only v1 dialect, stable step IDs, source/block/step limits, NUL rules, source spans, parser version, and separate source/execution hashes.
- Store projects, sessions, multiple runbooks, immutable versions, steps, findings, author metadata, idempotency receipts, and explicit execution-reference metadata in transactional SQLite migrations with foreign keys.
- Make runbook creation/update atomic: compare-and-swap the head and store the receipt in the same transaction; identical retries return the original receipt while changed retries and stale parents append nothing.
- Produce full-source and stable-ID command comparisons covering additions, removals, modifications, reorder, shell changes, parser-version warnings, and prose-only changes.
- Test invalid stored documents separately from request-level failures, concurrent updates, immutable run snapshots, default-prior/last-executed lookup, partial execution context, and the absence of any process-launch path.

Initial evidence:

- Clean worktree at stage start on commit `f956b46` (`STAGE 01`).
- Stage 00 protocol and Stage 01 shell/controller checks are implemented; Stage 02 will not call or depend on `hermetic-shell`.
- `rusqlite` 0.32.1 and its native dependencies are locally cached. A CommonMark parser dependency still needs to be pinned and resolved before implementation.

Initial next action: select and pin the CommonMark parser, then implement parser/domain types before the transactional repository.

Material decisions at 2026-10-20T07:52:42Z:

- Accepted [ADR 0003](docs/decisions/0003-runbook-core-contract.md). One `pulldown-cmark` 0.13.4 event stream owns rendering spans and executable extraction; stored parser version is `hermetic-commonmark-1`.
- Preserve exact source bytes/hash separately from the CommonMark LF-normalized literal/hash. Only exact Bash markers become executable; invalid UTF-8 and limits reject the request, while document grammar, duplicate-ID, and executable-NUL findings are stored but execution-ineligible.
- Keep duplicate extracted candidates in invalid snapshots by ordinal rather than enforcing a database step-ID uniqueness constraint that would discard review evidence.
- Serialize writers with an immediate SQLite transaction. Idempotency lookup precedes head validation, so an identical late retry returns its original receipt; append, CAS head/revision, and receipt commit atomically.
- Interpret reorder as a change in relative order among matched stable IDs. Added/removed steps do not make every shifted ordinal look reordered. Cross-lineage comparison remains an explicit mode.
- Stage 02 records validated partial execution references only as diff context and contains no process-launch path. The proposed clean-process Bash syntax diagnostic remains for the later execution-adapter boundary.

Focused evidence at 2026-10-20T07:54:31Z:

- `cargo clippy --offline --locked --package hermetic-core --all-targets -- -D warnings` passed.
- `cargo test --offline --locked --package hermetic-core` passed: 4 foundation unit tests and 12 runbook-core integration tests.
- The integration suite includes a two-connection SQLite race with one winner/one stale-parent conflict, late idempotent replay after a newer head, invalid stored versions, immutable detached snapshots, exact source/execution hashes, explicit baseline context, and a process-launch surface guard.

Status: complete at 2026-10-20T07:54:31Z.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-core/src/model.rs`, `parser.rs` | Added the versioned CommonMark runbook model, exact source/execution hashes, spans, limits, Bash marker validation, inert-fence handling, findings, and LF-normalized extraction from one parser event stream. | Make reviewed source and future dispatched bytes share one parsing contract without regular-expression extraction. |
| `crates/hermetic-core/migrations/0001_runbook_core.sql`, `repository.rs` | Added transactional schema migration, per-connection foreign keys, WAL file repositories, projects/sessions/multiple runbooks, immutable versions/steps/findings/authors, head revisions, atomic CAS/idempotency, detached snapshots, and validated partial execution references. | Preserve history and make retry/race outcomes explicit without granting execution authority. |
| `crates/hermetic-core/src/diff.rs` | Added exact full-source and stable-ID command comparisons for add/remove/text/shell/relative-order changes, prose-only classification, parser warnings, and explicit cross-lineage scope. | Give later operator interfaces honest review data without semantic-equivalence claims. |
| `fixtures/runbooks`, `crates/hermetic-core/tests/runbook_core.rs` | Added textual/hex edge fixtures and 12 integration tests, including a real two-connection writer race, durable replay across changed parser limits, and static process-launch guard. | Exercise the named Stage 02 happy paths and failure boundaries with harmless data. |
| Cargo manifests/lockfile | Pinned `pulldown-cmark` 0.13.4, `rusqlite` 0.32.1 with bundled SQLite, and `uuid` 1.23.2. | Make the portable parse/storage contract reproducible. |
| README, [ADR 0003](docs/decisions/0003-runbook-core-contract.md), [Stage 02 validation](docs/validation/stage-02-runbook-core.md) | Updated status, commands, decisions, evidence, and boundaries. | Keep the documented project state aligned with the implementation. |

Verification:

| Command | Target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo clippy --offline --locked --package hermetic-core --all-targets -- -D warnings` | Portable Stage 02 core | Passed | Library and all test targets compiled without warnings. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-core` | Portable Stage 02 core | Passed: 4 foundation unit tests and 12 runbook-core integration tests | Parser fixtures, invalid/request separation, hash/diff behavior, migrations/history, CAS/idempotency race, durable replay, snapshots, baselines, cross-lineage scope, and no-process surface. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin make check` | Full Stage 00–02 repository on arm64 macOS | Passed | Toolchain/format checks, strict Clippy, 35 Rust tests, Swift build, and correlated macOS foundation smoke passed; see [validation report](docs/validation/stage-02-runbook-core.md). |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations/blockers:

- Stage 02 has no process-launch or execution API. The proposed clean-process Bash syntax diagnostic is intentionally deferred to the Stage 03 shell-adapter validation boundary; it was not run and is not claimed here.
- Rendering nodes/spans are portable data only. The future native renderer must enforce raw-HTML suppression, remote-resource blocking, and operator-only link opening.
- The line diff is exact and bounded but does not promise a minimal edit script or semantic equivalence. Only Bash markers are executable; preserved `Other` shell labels exist solely for imported/future historical comparison.
- Execution references are validated comparison metadata, not evidence that a run occurred. Stage 03 must attach actual lifecycle records to immutable version snapshots.

Next action: Stage 03 — implement the explicit run/approval lifecycle and connect immutable reviewed execution text to the proven Stage 01 controller without giving submission an execution path.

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

### MCP-GUIDE-004 — 2026-11-26T05:28:25Z — discourage paged and interactive runbook commands

Objective: extend the MCP initialization instructions with practical command-authoring guidance that prevents pagers and unintended interactive waits without changing tool schemas or descriptions.

Status: complete.

Decisions and rationale:

- Put the guidance in the server-level agent instructions because it applies across runbook authoring, while leaving every tool-call description unchanged as requested.
- Prefer documented command-specific no-pager mechanisms, require agents to verify uncertain syntax, and warn against broad flags or environment settings that could alter command semantics.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-mcp/src/main.rs` | Added command-execution hygiene to the initialization instructions, including no-pager precedence, known examples, bounded-output guidance, and semantic-safety cautions. | Help agents author unattended, reviewable steps without expanding any tool contract. |
| `crates/hermetic-mcp/tests/round_trip.rs` | Asserted that an official MCP client receives the new guidance during initialization. | Keep the server-level instruction contract regression-tested. |
| `WORKLOG.md` | Recorded scope, rationale, changes, and verification. | Preserve the Stage 06 maintenance history. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo fmt --all -- --check` | Rust workspace | Passed | Formatting was already compliant. |
| `cargo test -p hermetic-mcp` | MCP bridge and official SDK round trip | Passed outside the managed sandbox | 2 integration tests passed; the sandboxed attempt could not bind its temporary Unix socket (`Operation not permitted`). |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations/blockers: the examples are deliberately representative rather than an exhaustive CLI registry; agents are instructed to inspect installed help or authoritative documentation when uncertain. Tool schemas and tool-call descriptions were not changed.

Next action: no further work required for this increment.

### MCP-GUIDE-005 — 2026-11-26T05:32:15Z — create explicitly requested missing projects

Objective: tell paired agents when they may create a project whose user-requested name does not exist, while preventing silent creation from ambiguous or approximate matches.

Status: complete.

Decisions and rationale:

- Permit creation only for an explicit requested name with no exact authorized match; require clarification for ambiguity, approximate matches, or uncertain lookup results to avoid duplicates.
- Keep this cross-workflow behavior in initialization instructions and leave tool schemas and descriptions unchanged.

Actual code/documentation changes:

| File/module | Behavior changed | Why |
| --- | --- | --- |
| `crates/hermetic-mcp/src/main.rs` | Permitted `create_project` after an explicit name request has no exact authorized match, and required clarification for ambiguous, approximate, or uncertain matches. | Let agents satisfy clear user intent without silently creating likely duplicates. |
| `crates/hermetic-mcp/tests/round_trip.rs` | Asserted that the official client receives both the creation permission and ambiguity guard. | Protect the initialization guidance contract. |
| `WORKLOG.md` | Recorded the increment and validation. | Preserve Stage 06 maintenance evidence. |

Verification:

| Command or manual procedure | Platform/target | Outcome | Evidence/report |
| --- | --- | --- | --- |
| `cargo fmt --all -- --check` | Rust workspace | Passed | Formatting compliant. |
| `cargo test -p hermetic-mcp` | MCP bridge and official SDK round trip | Passed on retry | 2 tests passed. The first run had an unrelated timing-sensitive cleanup failure, `force kill requires an active attempt`; the unchanged test passed on immediate full-suite retry. |
| `git diff --check` | Repository changes | Passed | No whitespace errors. |

Limitations/blockers: project visibility remains client-grant scoped, so the instruction distinguishes an exact authorized-name miss from an uncertain lookup. Tool schemas and descriptions remain unchanged.

Next action: no further work required for this increment.

### LINUX-PTY-001 — 2026-12-03T04:55:16Z — Linux shell controller

Objective: start the Linux port by adapting the existing controller and exercising its real-PTY regression suite on Ubuntu aarch64.

Status: complete for the PTY increment. The Linux application port is partial.

Scope: reuse the controller and explicit Bash completion channel from Stage 01. Establish a Rust-only validation path before enabling the operator engine, secure store, or desktop frontend on Linux.

Decisions and changes:

- Moved the existing shell implementation to `crates/hermetic-shell/src/unix.rs` and enabled it on macOS and Linux. Used native `libc::c_char` for the account buffer and matched each target's `forkpty` signature. Linux uses `C.UTF-8` and a default PATH without Homebrew directories.
- Enabled the existing real-PTY integration suite on Linux. Split Rust-only format checks in the Makefile so portable and shell validation can run without Apple tools.
- Documented the development commands and tested scope in the README and [portability notes](docs/portability.md#linux).

Verification on Ubuntu 24.04.4 LTS arm64 with Rust 1.100.1 and Bash 5.2.21:

| Command | Outcome |
| --- | --- |
| `make check-shell` | Rust format and Clippy passed. All 16 real-PTY integration tests and the step-integrity test passed. |
| `make check-portable` | Rust format and Clippy passed. All 20 core and FFI tests passed. |
| `git diff --check` | Passed. |

Limitations: macOS checks were not rerun on this Linux host. Linux evidence covers the shared shell and portable crates on this target. It does not cover operator approvals, secure storage, capture and recovery integration, renderer behavior, packaging, or full product acceptance.

Next action: bring up an isolated Linux operator service using synthetic credentials, verify private runtime paths and Unix peer credentials, and run the engine and operator-socket suites against the Linux PTY.

### LINUX-PTY-002 — 2026-12-03T06:36:57Z — reconcile Linux work with Tauri-only guidance

Objective: resolve the README and portability conflicts, preserve macOS Tauri packaging guidance, and remove frozen AppKit validation from active Rust checks.

Status: complete.

Changes: reconciled `README.md` and `docs/portability.md` using ADR 0034, preserving the current Tauri ZIP/DMG instructions and the Ubuntu PTY results. In `Makefile`, engine and agent checks now use the Rust formatting prerequisite, and the combined Rust check drops the AppKit smoke prerequisite. The standalone historical AppKit targets remain available. No product code changed in this reconciliation.

Verification on Ubuntu 24.04 arm64: `make check-shell check-portable` passed formatting, Clippy, and 37 tests. `make -n check` listed Rust formatting, Clippy, and tests for the portable, shell, engine, and agent groups. macOS engine and agent runtime checks and the DMG build were not rerun on this Linux host.

Next action: the isolated Linux operator-service milestone remains as recorded in LINUX-PTY-001.

### LINUX-SERVICE-001 — 2026-12-03T06:40:43Z — isolated Linux operator service

Objective: run the shared operator bridge and real PTY on Linux using synthetic secrets, validate private IPC and peer identity, and run approval, capture, and recovery regressions.

Status: complete for the synthetic operator service. The Linux desktop port is partial.

Scope: foreground development bridge and shared Rust tests. Production secure storage, supervision, and desktop packaging are later increments.

Changes and decisions:

- Enabled the shared execution engine and foreground operator bridge on Linux. Linux startup requires explicit fake secrets. Keychain selection and LaunchAgent startup remain macOS-specific.
- Required owner-only fixture directories before opening the database, and held a nonblocking Linux lock beside the database for the life of the service. Operator IPC checks the kernel peer UID and the existing application credential. [Linux Unix sockets](https://man7.org/linux/man-pages/man7/unix.7.html)
- Adapted filesystem statistics conversions to the native field widths. Enabled the engine, socket, encrypted-capture, and disclosure/retention regressions on Linux. Socket fixtures use private temporary roots, including the agent and official MCP SDK fixtures.
- Added Linux socket coverage for explicit fixture mode, rejection of public IPC directories, and refusal to start a second bridge on the same database.

Verification on Ubuntu 24.04.4 LTS arm64 with Rust 1.100.1 and Bash 5.2.21:

| Command | Result |
| --- | --- |
| `make check-engine` | Passed formatting, Clippy, and 33 tests. Initial socket startup rejected fixture roots created with default permissions. Explicit mode-0700 fixtures resolved the failure. |
| `make check-agent` | Passed formatting, Clippy, five agent tests, and two official SDK round trips. |
| `make check` | Passed formatting, Clippy, and all 77 tests across the portable, PTY, engine, agent, and MCP suites. |
| `git diff --check` | Passed. |

Limitations: socket requests exercised the same-user kernel credential path and wrong application credentials. A different-UID connection was not exercised. Restart tests covered durable metadata and receipts. The in-memory fake store cannot recover the key needed to decrypt captures written before a bridge-process restart. macOS regression tests and Linux release/performance and desktop validation were not run.

Next action: implement a Linux secure-store adapter and verify retained-output decryption across a helper restart with a real isolated Secret Service.

### LINUX-SECRETS-001 — 2026-12-03T06:52:13Z — Linux Secret Service

Objective: connect the foreground Linux operator bridge to the desktop Secret Service and verify retained encrypted output across a helper restart on an isolated D-Bus session.

Status: complete for the isolated Linux secure-store and bridge restart milestone.

Scope: persistent secure-store adapter and fail-closed startup. Per-user service supervision and Tauri integration remain later increments.

Changes and decisions:

- Added the Linux `SecretStore` adapter using pinned `secret-service` 5.2.0 and `zbus` 5.19.0. It uses encrypted D-Bus sessions with the default collection, rejects the session-only alias, distinguishes missing, locked, denied, and unavailable outcomes, and redacts provider details. A D-Bus name guard serializes first-key provisioning across bridge processes on the same bus.
- Wired the Linux bridge to the real store by default. Existing capture keys or encrypted environment revisions require opening with the existing master. Explicit synthetic mode remains available for isolated fixtures.
- Reused the end-to-end socket fixture with a disposable GNOME Keyring session. It compared retained transcript pages across a killed and restarted bridge, then tested missing and locked startup failures. The regular socket suite covers an unavailable bus.

Verification on Ubuntu 24.04.4 LTS arm64:

| Command | Result |
| --- | --- |
| `./scripts/test-linux-secret-service.sh` | Passed against GNOME Keyring 46.1. The first launcher attempt ran snap-packaged Cargo on the isolated D-Bus session and hit snap process tracking. Building outside the bus and running only the test binary inside resolved it. [Fixture evidence](docs/validation/linux-secret-service.md) |
| `make check` | Passed formatting, Clippy, and all 77 regular tests. The real-keyring test runs separately. |
| `sh -n scripts/test-linux-secret-service.sh` and `git diff --check` | Passed. |

Limitations: provider-denied access is mapped but was not exercised with a live denial policy. The bridge restarted while the isolated keyring daemon remained available. Other providers, macOS regression checks, Linux supervision, and desktop validation remain open.

Next action: implement per-user Linux supervision and verify that a crashed bridge restarts with access to the same session keyring and retained output.

### LINUX-SUPERVISION-001 — 2026-12-03T07:02:20Z — per-user Linux supervision

Objective: start and attach to one systemd user service per runtime root and verify automatic bridge restart with the same isolated Secret Service and retained capture.

Status: complete for on-demand Linux systemd supervision.

Scope: on-demand backend service supervision and target validation. Tauri integration, managed upgrades, and packaging are later increments.

Changes and decisions:

- Added transient systemd user supervision to the shared supervisor and enabled the bridge's existing `--ensure-service` entry point on Linux. The service is scoped to a canonical private runtime root, uses a content-addressed helper, restarts on failure, and receives the caller's Secret Service bus address separately from the user manager connection.
- Reused the authenticated service health check and added a Linux peer PID and UID check against the loaded unit. Repeated ensure calls attach, and incompatibility is reported without switching a running helper. Linux managed upgrades remain separate work.
- Extended the isolated GNOME Keyring socket fixture with a systemd mode. It verifies that the same PID is reused on attach, an incompatible configuration is rejected, a killed helper is replaced automatically, retained output decrypts after restart, and the transient unit is removed on cleanup.

Verification on Ubuntu 24.04.4 LTS arm64, systemd 255.4, and GNOME Keyring 46.1:

| Command | Result |
| --- | --- |
| `./scripts/test-linux-secret-service.sh --supervised` | Passed. The first attempt rejected the default mode-0775 Cargo executable. The fixture now installs a private executable copy. The final run exited cleanly and the user manager listed no residual Hermetic unit. |
| `./scripts/test-linux-secret-service.sh` | Passed the foreground keyring restart regression. |
| `cargo clippy --locked -p hermetic-service-supervision --all-targets -- -D warnings` | Passed. |
| `make check` | Passed formatting, Clippy, and 77 regular tests. |
| `sh -n scripts/test-linux-secret-service.sh` and `git diff --check` | Passed. |

Evidence: [Linux supervision validation](docs/validation/linux-systemd-supervision.md).

Limitations: supervision was exercised on one systemd user session. Keyring daemon restart, login and logout behavior, macOS regression tests, managed upgrades, and Linux desktop and packaging validation were not run.

Next action: bring up the Linux Tauri desktop against the supervised bridge and verify the operator workflow in a disposable session.

### LINUX-TAURI-001 — 2026-12-03T07:12:33Z — Linux Tauri desktop

Objective: build the shared Tauri operator desktop on Ubuntu arm64, connect it to the systemd-supervised bridge, and exercise the review, approval, execution, and retained-output workflow in a disposable session.

Status: complete for the native, unpackaged Ubuntu arm64 desktop workflow.

Scope: local desktop integration and native WebKitGTK validation. Native release packaging and managed Linux helper upgrades remain separate work.

Changes and decisions:

- Enabled the shared typed Tauri operator adapter on Linux. The first operator request authenticates to the user-supervised bridge and caches its socket paths. A socket failure invalidates the attachment for the next request, without replaying an effect. The macOS managed-upgrade path still runs on macOS.
- Enabled Linux glibc sidecars in the existing build hook and explicitly selected both binaries. The initial clean build selected only `operator-bridge` because Cargo's binary filter applied across both packages.
- Made the shared select control render its themed background on WebKitGTK. Verified that the selected environment and open dropdown choices are legible.
- Added a local Tauri fixture sharing the isolated keyring setup with backend tests. An early desktop run left empty mount directories while WebKitGTK portals were exiting. The fixture now retries cleanup without crossing filesystem boundaries, and the final run exited 0 with its private root and unit removed.

Verification on Ubuntu 24.04.4 LTS arm64, WebKitGTK 2.52.6, systemd 255.4, and GNOME Keyring 46.1:

| Command or procedure | Result |
| --- | --- |
| `npm ci` and `npm run format:check` from `apps/tauri` | Passed. |
| `env CARGO_PROFILE_DEV_DEBUG=0 npm run tauri build -- --debug --no-bundle -- --locked` from `apps/tauri` | Passed. Vite and TypeScript, both native sidecars, and the local Tauri executable built successfully. |
| `./scripts/run-tauri-linux-fixture.sh` in Xvfb with the X11 GTK backend | Passed review and diff, approval of three exact steps, live xterm output, Finish, retained output after forced bridge replacement, and MCP pairing followed by a sidecar tool call for the granted project. [Desktop validation](docs/validation/linux-tauri-desktop.md) |
| `./scripts/test-linux-secret-service.sh --supervised` | Passed with the shared isolated keyring launcher. |
| Tauri Rust formatting check, shell syntax checks, and `git diff --check` | Passed. |

Limitations: this was an unpackaged development executable under Xvfb. Wayland, macOS regression checks, managed Linux upgrades, clean-target installs, and the complete acceptance matrix remain unverified.

Next action: build and verify a native Linux package on the supported target, including its sidecars, desktop launch, and association with the per-user service.

### LINUX-DEB-001 — 2026-12-03T07:53:02Z — native Linux package

Objective: build an Ubuntu arm64 Debian package, inspect its runtime dependencies and payload, and launch it from an isolated installation with its packaged sidecars and systemd user service.

Status: complete for the local unsigned Ubuntu arm64 Debian candidate.

Scope: an unsigned local package candidate and target validation. Publication, other distributions, and managed upgrades are separate work.

Changes and decisions:

- Used Tauri's native Debian bundler with Linux-only package metadata. The CLI tools require systemd 254 or later, and the executable symbol tables show a glibc 2.39 floor. The package declares both floors and recommends GNOME Keyring.
- Named the Linux bridge `hermetic-operator-bridge` in the package and development build, alongside `hermetic-desktop` and `hermetic-mcp`. This gives the globally installed helpers Hermetic-specific filenames.
- Added paired build and verification scripts. They emit and check a SHA-256 file, inspect Debian metadata and native executable architecture and modes, validate the desktop entry and icon, and reject binaries with a glibc ABI requirement above the package's declared floor.

Verification on Ubuntu 24.04.4 LTS arm64:

| Command or procedure | Result |
| --- | --- |
| `./scripts/package-tauri-linux-deb.sh` and `./scripts/verify-tauri-linux-deb.sh .build/tauri-release/Hermetic_0.1.0_arm64.deb` | Passed including checksum verification. |
| `apt-get -s install` on the staged package and `dpkg --root` unpack into an empty temporary package database | Passed. Unpacked executables had root ownership and mode 0755. |
| Launch installed `Hermetic.desktop` with `gio launch` under Xvfb using an isolated keyring and empty XDG data root | Passed. The app connected to the systemd user service. The running bridge bytes matched the installed sidecar. |
| Pair from the installed app and use its configured, root-owned MCP executable | Passed. Initialization and the empty paged project list were returned successfully. |
| Build with `--debug --no-bundle` and run `./scripts/run-tauri-linux-fixture.sh` | Passed. The developer fixture still connected and cleaned up after the sidecar rename. |
| Purge isolated dpkg root, shell syntax, Tauri Rust formatting, and `git diff --check` | Passed. No package remained in the host package database and no temporary Hermetic unit was left running. |

Artifact: `.build/tauri-release/Hermetic_0.1.0_arm64.deb`, SHA-256 `022abfc4b652a703577267847a7b06b03475e2f3e226530b6f5cc3dfefe92e0e`. See [Debian package validation](docs/validation/linux-tauri-deb.md).

Limitations: the isolated package root used the development host's system libraries and user manager. The candidate is unsigned. A separate clean-system APT install, other architectures, Wayland, and managed package upgrades were not exercised.

Next action: validate installation and the operator acceptance workflow on a separate Ubuntu 24.04 arm64 system.

### LINUX-SECRET-SMOKE — 2026-12-04T03:03:34Z — distinguish Bash values from masked output

Objective: investigate the smoke-test report that a secret-backed variable appeared as `***` and verify the saved value in Bash with the Linux Secret Service fixture.

Status: complete for local reproduction and regression coverage.

The Bash environment receives resolved secure-store bytes. Terminal masking is applied to output separately. Extended the existing socket fixture to approve a run using the edited environment revision, compare the synthetic secret inside Bash, and assert that retained output displays `***` without exposing the value.

Verification on Ubuntu arm64: the focused `authenticated_service_survives_frontend_disconnect_and_polls_run` socket test and `./scripts/test-linux-secret-service.sh` both passed. The latter used isolated GNOME Keyring. `git diff --check` passed. No runtime code changes were needed. The smoke-test machine and its specific command were not reproduced.

### TERMINAL-LATENCY — 2026-12-04T03:23:24Z — responsive manual terminal

Objective: reduce interactive typing and echo latency while preserving manual input gating, ordered delivery, and secret masking.

Status: implemented and smoke-tested on Ubuntu arm64.

Changes: terminal polls for output every 40 ms while manual input is enabled. Pending keyboard bytes are batched into ordered writes, still using the existing manual gate, request receipts, and delivery-failure handling. The streaming masker releases bytes as soon as they cannot match a secret and holds only a possible secret prefix.

Verification: masking unit tests, focused operator-socket regression, engine Clippy, isolated GNOME Keyring fixture, terminal recovery tests, frontend format and build, Debian package build and verification all passed. In the native Xvfb fixture, an injected typing burst appeared in xterm in order before Enter. The first screenshot taken about 250 ms after injection showed only the first character, so the smoke test establishes pre-Enter echo and ordered delivery but is not a latency benchmark.

Rebuilt `.build/tauri-release/Hermetic_0.1.0_arm64.deb` and checksum at the same version. Latency on the smoke-test machine remains unmeasured.

### LINUX-MANAGED-UPGRADE — 2026-12-04T03:47:00Z — automatically switch Linux helpers

Objective: upgrade the existing systemd helper on app launch when idle, defer while safely attached to an active helper, and restore it if the replacement fails.

Status: implemented and validated on Ubuntu 24.04 arm64.

Changes: the Tauri desktop attaches through the Linux managed supervisor. The supervisor checks the transient unit configuration, private executable, live command line, peer PID and UID, and authenticated service response. It holds a SQLite write reservation from the idle check through service stop. Active runs, incomplete effects, and unfinished cleanup defer the switch. The desktop keeps the old connection and rechecks pending updates automatically. Idle replacement follows a private backup. A failed startup restores the database and previous helper.

Verification: `make check` passed 78 tests. Supervisor and engine Clippy passed. `./scripts/test-linux-secret-service.sh --supervised` passed active-run deferral, automatic idle replacement, retained output after replacement, and rollback after a deliberately broken helper changed the disposable SQLite schema version. The rebuilt native desktop initiated an idle switch on Xvfb without a manual stop, and the temporary unit was cleaned up. Frontend format and build checks, Debian build and checksum verification, and `git diff --check` passed.

The candidate remains version 0.1.0. A real package-manager upgrade on a separate machine and macOS runtime regression checks were not run.

### SOURCE-REVIEW-NAV — 2026-12-04T04:17:18Z — open Steps after review

Objective: navigate from Source to Steps after the service confirms review of the selected version.

Status: complete.

The Source review action opens Steps only after a successful service response. It checks that the Source action is still mounted and selected before navigating, so a late reply cannot pull the operator away after changing context. Updated the Tauri app guide.

Verification: frontend formatting and build passed. In the native Ubuntu arm64 fixture under Xvfb, clicking Mark reviewed in Source displayed the Reviewed badge and automatically opened Steps with Prepare Run visible. Rebuilt and verified the same-version Debian candidate and checksum. `git diff --check` passed.

### NAV-REFRESH-001 — 2026-12-04T12:00:32Z — automatic navigation refresh

Objective: show new MCP submissions and other navigation changes in the Tauri app without repeatedly fetching the full project, session, runbook, and version lists.

Status: complete for implementation; macOS checks passed and Linux runtime validation remains open.

Scope: a committed database navigation revision, a bounded read-only service watch, and a Tauri refresh when the revision changes. Keep the selected immutable version stable while lists update.

Changes and decisions:

- `crates/hermetic-core/migrations/0013_navigation_revision.sql` and `repository.rs`: schema version 13 adds a single revision row and transactional triggers for project, session, runbook, version, and review changes. Replayed submissions do not advance it. All shared Rust schema guards and the managed-upgrade fixture expect version 13.
- `crates/hermetic-engine/src/operator_service.rs`: authenticated `navigation_revision` and bounded `watch_navigation` reads use a read-only connection worker. The watch reads one row each second for up to 20 seconds and never occupies the metadata owner thread.
- `apps/tauri/src-tauri/src/main.rs` and `apps/tauri/src/main.tsx`: the typed read API permits the watch with a 25-second socket timeout. The app reloads navigation lists on revision changes, checks on focus, and reconnects after helper replacement without repeatedly loading full lists during an outage. The existing selected version remains selected if still present.
- Updated the Tauri and operator-service guides for the new refresh behavior.

Verification on macOS: `cargo test -p hermetic-core`, `cargo test -p hermetic-engine navigation_watch_observes_committed_change_from_another_connection`, `cargo test -p hermetic-engine --test operator_socket`, `cargo check -p hermetic-engine`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml`, `cargo fmt --all -- --check`, `npm run format:check`, and `npm run build` passed. The new tests exercise committed submissions, receipt replay, an authenticated socket watch, and observing a separate connection's write. A native Tauri window with a real MCP submission and a managed helper upgrade was not exercised in this task.

Limitations and next action: one waiting app consumes one of the eight socket worker slots and makes one cheap SQLite row read per second. Verify automatic arrival of a new MCP runbook in the native macOS app and refresh across a real managed helper upgrade before treating the UI path as release validated.

### SERVICE-TIMING-001 — 2026-12-05T02:00:35Z — service install and upgrade timing

Objective: measure macOS service attachment, installation, and upgrade phases without logging credentials or run content, then use a disposable fixture to identify the first focused performance change.

Status: complete. The user supplied normal-account timings; the capture backup optimization is tracked in SERVICE-BACKUP-002 below.

Scope and decisions: `HERMETIC_SERVICE_TIMINGS=1` emits only phase names, durations in milliseconds, and outcome to stderr. It measures managed attach, helper verification, plist and launchctl work, readiness wait, quiescence, database/capture backup, and the authenticated probe. The launchd helper does not inherit this diagnostic flag, so `socket_ready_wait` aggregates its migration, secure-store, and startup work. A delayed neutral UI note keeps the startup state visible and suggests checking for a macOS Keychain prompt.

Changes: `crates/hermetic-service-supervision/src/lib.rs` and `upgrade.rs` add opt-in timing spans. `apps/tauri/src/main.tsx` and `sidebar.css` show the slow-start note after three seconds while the first project read is pending. `apps/tauri/README.md` documents collecting a private normal-account trace and filtering its timing lines.

Disposable macOS fixture evidence: the rebuilt `.app` and `HERMETIC_SERVICE_TIMINGS=1 sh scripts/test-tauri-managed-upgrade.sh` passed. A fresh fake-secret install took 604 ms, including 533 ms waiting for socket readiness. A healthy fake-secret upgrade took 688 ms, including 16 ms for backup, 317 ms for readiness, and 182 ms for the new service probe. A repeat attach took about 46–52 ms, of which helper verification took about 35–42 ms. A deliberately bad helper exercised the configured 30-second readiness timeout and rollback. These fixture timings do not measure the normal login Keychain path or a populated capture backup.

Verification: `cargo check -p hermetic-service-supervision`, `cargo test -p hermetic-service-supervision`, `cargo fmt --all -- --check`, `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed on macOS. The first sandboxed launchd fixture attempt failed at bootstrap; the same disposable fixture passed outside the sandbox. Native visual inspection of the delayed note was not run.

Follow-up: the user supplied normal-account timings. Capture backup dominated the delay and led to SERVICE-BACKUP-002. Helper readiness still took 5,573 ms and remains a separate measurement and UX topic.

### SERVICE-BACKUP-002 — 2026-12-05T02:14:28Z — capture backup speed

Objective: reduce the capture backup cost measured during a normal-account macOS upgrade while preserving a private, independent rollback copy and a safe fallback on volumes without cloning.

Status: complete for implementation and same-count disposable validation; a normal-account repeat timing remains open.

Evidence: the user-provided trace showed `backup_captures` at 34,113 ms within `managed_total` of 40,042 ms. `socket_ready_wait` was 5,573 ms, while the database backup and helper verification were small. Subsequent 40-second `upgrade_lock_wait` values were concurrent startup requests waiting behind the one upgrade. A read-only count found 5,884 capture files in 98 directories; per-file copying and syncing therefore appears to dominate. No capture contents were read.

Changes and decision: `crates/hermetic-service-supervision/src/upgrade_state.rs` uses macOS `clonefile` for private backup files on supporting volumes, with byte-copy fallback for `ENOTSUP` and `EXDEV`. Capture chunks already sync their bytes and containing directory when first written. The capture backup syncs each cloned directory and the backup root after cloning rather than syncing every cloned chunk. A clone with a nonprivate mode is corrected and individually synced. Other private backup files retain per-file syncing; fallback copies always sync their bytes. `upgrade.rs` selects this capture-specific path and syncs the backup root and parent. [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md) records the durability rationale. `scripts/test-tauri-managed-upgrade.sh` can seed 5,884 synthetic captures and verifies every backed-up file and its private mode.

Verification on macOS: `cargo test -p hermetic-service-supervision` passed the independent clone/fallback, mode, and symlink test. `cargo clippy -p hermetic-service-supervision -- -D warnings`, `cargo fmt --all -- --check`, `sh -n scripts/test-tauri-managed-upgrade.sh`, and `npm run tauri build -- --bundles app` passed. The final `HERMETIC_SERVICE_TIMINGS=1 HERMETIC_FIXTURE_CAPTURE_FILES=5884 sh scripts/test-tauri-managed-upgrade.sh` passed in a disposable launchd root, including the synthetic capture-byte and mode checks, active/pending deferral, successful upgrade, failed-helper database rollback, tamper refusal, and repeat attach. One earlier fixture run was invalidated by editing the running shell script; it was rerun to completion after the script was stable.

Measured fixture result: before batching clone sync, the same-count synthetic backup took 33,001 ms. After the change it took 1,235 ms, and the healthy managed upgrade took 1,845 ms. The user's prior normal-account backup took 34,113 ms and full upgrade took 40,042 ms. The fixture data is small and uses fake secrets; the next normal-account upgrade should be timed before claiming the same production speedup. On a volume without cloning, the conservative byte-copy path remains slower.

Normal-account follow-up: the user measured `backup_captures` at 1,565 ms and `managed_total` at 9,236 ms after rebuilding, versus 34,113 ms and 40,042 ms before. `socket_ready_wait` was 7,247 ms, and two other startup requests waited 9,236 and 9,294 ms for the upgrade lock. This validates the capture improvement on that account and identifies helper startup as the next phase to inspect.

### SERVICE-STARTUP-003 — 2026-12-05T02:29:42Z — helper startup timing

Objective: separate the remaining macOS helper readiness wait into storage migration, secure-store access, recovery, and socket startup phases without logging secrets or changing the LaunchAgent configuration.

Status: complete for instrumentation and disposable validation; normal-account phase attribution is pending the next measured upgrade.

Decision: the app places a one-launch diagnostic request in its private `ipc` directory when `HERMETIC_SERVICE_TIMINGS=1` and a new helper is bootstrapped. The helper returns only phase names, elapsed milliseconds, and outcome through a private, token-matched report. The supervisor emits those lines beside its existing timings and removes the request and report. This avoids changing the LaunchAgent environment or exposing secret values. An expected missing synthetic master key appears as `master_key_lookup outcome=error` followed by successful key creation.

Changes: `crates/hermetic-engine/src/startup_timing.rs`, `lib.rs`, `environment.rs`, and `operator_service.rs` measure repository migration/open, master-key lookup/creation, environment startup, run-store open/recovery, capture open/reconciliation, result recovery, and total bridge initialization. `crates/hermetic-service-supervision/src/lib.rs` creates and validates the private request/report around a new helper bootstrap. `apps/tauri/README.md` documents the combined service/helper timing filter and the limits of the disposable fixture. `crates/hermetic-core/src/repository.rs` adds a missing error-doc section required by the targeted Clippy check.

Verification on macOS: `HERMETIC_SERVICE_TIMINGS=1 sh scripts/test-tauri-managed-upgrade.sh` passed in a disposable launchd root, including fresh install, healthy upgrade, active-run deferral, bad-helper rollback, tamper refusal, and repeat attach. It emitted token-matched helper phases on new starts and no helper phases on a simple existing-service attach. One healthy fixture upgrade had `socket_ready_wait` of 265 ms and `bridge_open_total` of 11 ms; the fresh fixture used 263 ms and 21 ms respectively. The fixture uses fake secrets and cannot attribute the user's 7,247 ms normal-account wait. `cargo test -p hermetic-engine --test operator_socket` passed (2 tests), `cargo clippy -p hermetic-engine -p hermetic-service-supervision -- -D warnings`, `cargo fmt --all -- --check`, `git diff --check`, and `npm run tauri build -- --bundles app` passed. The final Clippy run followed a documentation-attribute placement fix.

Next action: start the rebuilt `Hermetic.app` with `HERMETIC_SERVICE_TIMINGS=1` and collect filtered `hermetic-(service|helper)-timing` lines for one real-account managed upgrade. Compare `bridge_open_total` and its child phases against `socket_ready_wait`. If the gap is outside bridge initialization, instrument launchd/process startup and socket setup next; if master-key lookup or capture reconciliation dominates, optimize that phase directly.

### SERVICE-STARTUP-004 — 2026-12-05T02:39:01Z — diagnose missing helper timing report

Objective: explain why the normal-account upgrade emitted service timings but no helper phase lines, while preserving the working service startup path.

Status: complete for diagnostic handoff; normal-account attribution awaits a measured upgrade with the rebuilt bundle.

Evidence: the user measured a 6,802 ms managed upgrade, including 1,645 ms capture backup and 4,725 ms socket readiness. No `hermetic-helper-timing` line appeared. The local bundled helper and the installed account helper both contain the request-handling code; the normal runtime root and `ipc` directory are owner-only. A disposable fake-secret upgrade still emits helper phases, so the 4,725 ms wait cannot yet be attributed to a helper phase.

Changes: `crates/hermetic-service-supervision/src/lib.rs` emits `helper_timing_request` and `helper_timing_report` status lines. A failed report read adds only a fixed reason code (`missing`, `invalid_metadata`, `unreadable`, or `token_mismatch`). Diagnostic failures remain nonfatal to service startup. `apps/tauri/README.md` explains these lines.

Verification on macOS: `npm run tauri build -- --bundles app` rebuilt the helper and `Hermetic.app`. `HERMETIC_SERVICE_TIMINGS=1 sh scripts/test-tauri-managed-upgrade.sh` then passed against that bundle in a disposable launchd root; both fresh install and healthy upgrade emitted `helper_timing_request outcome=ok`, helper phases, and `helper_timing_report outcome=ok`. The fixture also passed its deferral, rollback, tamper-refusal, and repeat-attach checks. `cargo clippy -p hermetic-engine -p hermetic-service-supervision -- -D warnings` passed. The normal-account request/report outcome is not yet measured.

Next action: collect one normal-account upgrade trace from the rebuilt bundle. If request or report fails, use the fixed outcome/reason to repair the handoff. If both succeed, compare helper phase timings with the readiness wait and optimize the measured phase or the unaccounted process-start/socket-setup gap.

Normal-account follow-up — 2026-12-05T02:43:14Z: the user measured `managed_total` 6,582 ms, `backup_captures` 1,613 ms, and `socket_ready_wait` 4,655 ms. The request and report both returned `ok`. A read-only search of the private timing log found the helper lines omitted from the pasted service-only output: `master_key_lookup` 4,223 ms, `engine_initialize_total` and `bridge_open_total` 4,316 ms, `capture_reconciliation` 62 ms, and other phases negligible. The installed active helper digest matches the bundled helper. The Keychain lookup therefore accounts for about 91% of socket readiness and 64% of the full upgrade. The trace does not distinguish macOS authorization, Keychain unlocking, or Security.framework overhead within that one call. No implementation change was made in this follow-up. Next performance work should validate the signed helper identity and a two-build Keychain upgrade on a clean target before changing secret storage; in the meantime, keep the startup UI progress cue visible during this wait.

### SERVICE-MESSAGE-005 — 2026-12-05T02:46:44Z — service startup progress in top notice

Objective: show the actual macOS service install/upgrade stage in the existing top notification while the app connects, without adding another UI surface or changing the service's security behavior.

Status: complete for implementation and disposable backend validation; native visual inspection remains to be done during a real update.

Decision: publish coarse phase names from the existing timed supervisor operations to the Tauri process, using an in-process callback that does not require the diagnostic timing flag. One caller owns the visible progress state so concurrent startup reads cannot replace the upgrade's stage with a lock-wait stage. The top notification shows the stage while the initial project read waits. A helper readiness wait longer than 1.5 seconds adds conditional Keychain guidance; it does not assert that macOS has displayed a prompt. Linux retains its generic delayed connection note, and the existing pending/failed notices stay separate.

Changes: `crates/hermetic-service-supervision/src/lib.rs` supports a scoped progress callback; `upgrade.rs` also reports install and rollback stages. `apps/tauri/src-tauri/src/service_lifecycle.rs` owns the current progress state across Tauri request threads, and `main.rs` exposes a read-only progress command. `apps/tauri/src/main.tsx` polls that command only while loading initial projects and maps phases to plain-language text in the existing top note. `apps/tauri/README.md` documents the behavior.

Verification on macOS: `npm run format`, `npm run format:check`, `npm run build`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml`, `cargo clippy -p hermetic-service-supervision -- -D warnings`, `cargo test -p hermetic-service-supervision`, `cargo fmt --all -- --check`, `git diff --check`, and `npm run tauri build -- --bundles app` passed. The disposable `HERMETIC_SERVICE_TIMINGS=1 sh scripts/test-tauri-managed-upgrade.sh` passed with the rebuilt bundle, including fresh install, deferred update, successful upgrade, failed-helper rollback, tamper refusal, and repeat attach. An initial sandboxed invocation without the approved fixture prefix could not register with launchd; the approved disposable invocation passed. The fixture validates service behavior but does not render the notification in a native window.

Limitations and next action: some checks and verification stages last less than the 150 ms UI progress sampling interval and may pass too quickly to appear. The backup and Keychain wait measured on the normal account last long enough to display. Inspect the rebuilt `Hermetic.app` during a real account update to confirm readability and prompt visibility; no further performance optimization is planned for this slice.

### SERVICE-CLEANUP-006 — 2026-12-05T02:54:52Z — service diagnostic and artifact audit

Objective: identify excess logging or accumulated upgrade artifacts after the service timing and notification work.

Status: complete as a read-only audit. No implementation changes.

Findings: `hermetic-service-timing` and `hermetic-helper-timing` output is gated by `HERMETIC_SERVICE_TIMINGS=1`; the normal progress callback only updates in-process state and emits no log. The helper timing request/report are removed on normal completion, while a process crash can leave them until a later diagnostic launch. The private `/private/tmp/hermetic-service-timings.log` was created by the explicit measurement command, not by ordinary app startup, and measured about 12 KiB. The normal-account runtime currently has 27 content-addressed helper binaries (`du` about 170 MiB) and 27 retained upgrade backup directories (`du` about 522 MiB). The managed upgrade code does not prune either collection. [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md) explicitly retains backups for recovery; deletion needs a documented recovery/retention policy and protection of the loaded and rollback helpers.

Verification: read-only `rg`, `find`, `du`, `stat`, and source/ADR inspection on macOS. No cleanup or personal-file mutation was run. Next action, if requested: design a bounded upgrade-artifact retention policy, decide which backups remain recoverable, and add a deliberate cleanup path with tests. Diagnostic timing code need not be removed for normal use.

### SERVICE-HELPERS-007 — 2026-12-05T02:58:00Z — prune superseded macOS helpers

Objective: keep only the configured macOS operator helper and the helper it replaced after a successful managed upgrade, and clear this account's accumulated older helper binaries. Leave recovery backups untouched.

Status: complete.

Decision: prune only after the new helper passes the authenticated service probe and launchctl reports that executable as loaded. Keep the configured new helper and the immediately previous helper; never prune on a deferred or failed update. Validate the private helper directory and each candidate's owner, mode, regular-file type, digest-shaped name, and actual SHA-256 prefix before removal. Skip unexpected files and make cleanup failure nonfatal to an otherwise healthy service switch. The retained recovery backups are a separate policy. [ADR 0029](docs/decisions/0029-app-managed-macos-helper-upgrade.md) records the policy and the limitation that an older backup plist can refer to a pruned helper.

Changes: `crates/hermetic-service-supervision/src/upgrade.rs` prunes older helpers after a verified successful update and includes a synthetic test for retention, unrelated files, an invalid digest, and a symlink. `scripts/test-tauri-managed-upgrade.sh` seeds a stale digest-matched helper, confirms it survives deferral, and checks it is removed after success while the old and new helpers remain. `apps/tauri/src/main.tsx` names the brief cleanup phase in the top notification. `apps/tauri/README.md` documents the retention rule.

Verification on macOS: `cargo test -p hermetic-service-supervision` passed (2 tests), `cargo clippy -p hermetic-service-supervision -- -D warnings`, `sh -n scripts/test-tauri-managed-upgrade.sh`, `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. `HERMETIC_SERVICE_TIMINGS=1 sh scripts/test-tauri-managed-upgrade.sh` passed against the final rebuilt bundle, including helper retention, deferral, healthy upgrade, failed-helper rollback, tamper refusal, and repeat attach.

Normal-account application — 2026-12-05T03:03:27Z: the user-authorized `env HERMETIC_OPERATOR_RUNTIME_ROOT='/Users/justin/Library/Application Support/Hermetic' apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app/Contents/MacOS/hermetic-desktop --ensure-service-managed` returned `operator service ready`. Read-only checks showed exactly two helper binaries afterward: the configured `operator-bridge-6ee4b308087c5da44a242472`, matching the rebuilt bundle digest, and the immediately previous `operator-bridge-667ec91b0a828b9f6e64688f`. The helper directory's `du` result fell from about 170 MiB for 27 binaries to about 12 MiB for 2. Recovery backups remained untouched (about 552 MiB after the new upgrade). No personal run or capture data was deleted.

Limitation and next action: old backup plists may require a separately supplied compatible helper for historical restore. If backup growth becomes an issue, design its own explicit retention and recovery policy; it was not changed in this task.

### CAPTURE-AUDIT-008 — 2026-12-05T03:09:44Z — normal-account capture count

Objective: determine whether the roughly 5,000 capture files indicate excessive transcript retention, orphaned files, or a cleanup need, without reading transcript contents or deleting user data.

Status: complete as a read-only audit. No implementation changes.

Evidence on macOS: the current account has 100 runs (50 finished, 49 interrupted, 1 created), 169 step attempts, and 97 runs with captured output. SQLite records 5,908 transcript chunks totaling 4,924,265 plaintext bytes; the captures directory has exactly 5,908 `.hcap` files, and a read-only path-set comparison found zero missing or orphaned files. `du` reports about 23 MiB for the live capture tree. Chunk size averages 833.5 bytes, never exceeds 1,024 bytes, and exactly 4,540 chunks are 1,024 bytes. The engine's configured maximum chunk size is 256 KiB, but it writes one encrypted file per `PtyOutput` event; the shell reader permits up to 8 KiB per event. Thus the high file count reflects small observed output events rather than a large transcript volume or an orphan leak. A future batching/storage change would need to preserve honest crash and durability semantics.

Retention assessment: current settings have no age limit, a 5 GiB transcript soft limit, 100 MiB per-run warning, and 1 GiB free-space warning. No run exceeds 100 MiB, aggregate transcript bytes are far below 5 GiB, and the filesystem reports ample free space. The app deliberately does not delete output automatically. The Cleanup tab can preview and confirm output-only or full-record deletion for a selected terminal run; the UI currently plans one run at a time, while the backend can plan up to 100. Cleanup does not remove retained service-upgrade backups, which are a separate and larger storage concern. No cleanup was required or performed in this audit.

Verification: read-only `sqlite3 -readonly` aggregate queries, `find`/`du`/`df` counts, Python path-set comparison using SQLite `mode=ro`, and source inspection of `capture.rs`, shell PTY drain, and disclosure retention. No raw transcript contents, filenames, project names, credentials, or run IDs were logged. Next action, if file-count or backup cost becomes material: prototype bounded capture batching and test crash windows, or add batch selection to confirmed Cleanup for disposable test runs.

### PROJECT-DELETE-009 — 2026-12-05T03:16:08Z — confirmed project deletion from sidebar

Objective: add an operator-only Delete project action to the project row's right-click menu, with a review of dependent data and safe deletion of the selected project and its local records.

Status: complete (2026-12-05T03:26:55Z).

Plan: replace the default WebView right-click menu on project rows with a small app menu, add a plan/confirm flow that identifies sessions, runbooks, versions, environments, runs, captures, disclosures, and MCP grants, reject active run or unfinished cleanup dependencies, and remove confirmed project data through the Rust service. Preserve the immutable version and run safety rules, existing receipt semantics, and client authorization boundaries. Use synthetic fixtures for destructive tests; do not touch the personal account.

Decision: use an operator-only project-row context menu with Reload and Delete project. The service returns a digest-bound dependency preview; confirmation requires the exact project name. Run removal reuses durable full-record cleanup jobs so encrypted capture files and frozen disclosures follow existing deletion semantics. A project with active/prepared runs or unfinished cleanup jobs is blocked. The final metadata removal enforces foreign keys and commits in one transaction. Existing service upgrade backups, external Keychain items, and deletion job/receipt audit metadata remain. If a multi-run cleanup fails midway, the project can remain partially cleaned and must be previewed again after resolving the cleanup job.

Changes: `crates/hermetic-engine/src/project_deletion.rs` implements planning, current-plan validation, batch run cleanup, ordered metadata deletion, and synthetic tests. `operator_service.rs` and the Tauri Rust boundary add owner-only plan and confirm commands. `apps/tauri/src/main.tsx` and `sidebar.css` add the row context menu and confirmation dialog. `apps/tauri/README.md` documents behavior and residual data. `crates/hermetic-engine/tests/execution_engine.rs` corrects a pre-existing stale schema assertion from 12 to the current 13.

Verification on macOS: `cargo test -p hermetic-engine` passed after correcting the stale schema assertion; new tests cover stale plans, active-run blocking, capture-file removal, foreign keys, navigation revision, and preservation of another project. `cargo clippy -p hermetic-engine -- -D warnings`, `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. The unsigned app bundle is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app`. No personal project or capture was deleted. Manual right-click interaction was not performed; the new action is covered by the successful Tauri build and backend synthetic tests.

### MCP-CWD-010 — 2026-12-05T03:32:15Z — grounded cwd suggestion guidance

Objective: guide MCP agents to supply `suggested_initial_cwd` when the user did not name a directory and the agent can verify that its current workspace is the intended execution directory on the operator's filesystem.

Status: complete (2026-12-05T03:33:02Z).

Plan: update the server-provided agent instructions and operator guide, keep the field optional and operator-controlled, and verify the instruction payload through the MCP round-trip test. No execution default or approval behavior changes.

Decision: include the workspace path only if it is absolute, verified as relevant to the runbook, and available on the operator's filesystem. Otherwise omit the optional field. This avoids using an incidental agent cwd or a remote/container path as a misleading default; the operator still chooses the approved cwd.

Changes: `crates/hermetic-mcp/src/main.rs` updates the server-provided agent workflow and field description; `docs/operator-guide-macos.md` explains the rule; `crates/hermetic-mcp/tests/round_trip.rs` asserts the instructions sent to an MCP client contain the condition and omission rule.

Verification on macOS: `cargo fmt --all -- --check`, `cargo test -p hermetic-mcp --test round_trip` (2 passed), `cargo clippy -p hermetic-mcp -- -D warnings`, `git diff --check`, and `npm run tauri build -- --bundles app` passed. The unsigned bundle at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app` contains the rebuilt MCP binary. No Tauri frontend or backend execution behavior changed. The next check for a live agent is to submit a runbook from a local shared workspace and inspect the operator's prefilled cwd, then repeat from a remote/container workspace and confirm no suggestion is supplied.

### MCP-EXTERNAL-ACTIONS-011 — 2026-12-05T03:47:13Z — general external-app guidance

Objective: document Hermetic's approved-command boundary and guide agents to make browser, URL, GUI, and authentication callback side effects visible in runbooks without assuming a specific CLI.

Status: complete (2026-12-05T03:48:13Z).

Plan: add a concise general authoring rule to the MCP instructions, explain the operator review responsibility in the guide, assert the instruction payload in the MCP round-trip test, and rebuild the bundled MCP binary. No runtime confinement or URL interception is intended.

Decision: the agent should prefer a documented option that leaves a URL or instructions in terminal output when it suits the requested workflow. If another app must open or an authentication callback is required, the runbook prose should state that effect and any known destination before the executable step. Do not claim a separate Hermetic browser prompt or containment; the operator reviews and approves the command with those effects in mind.

Changes: `crates/hermetic-mcp/src/main.rs` adds the general authoring instruction; `crates/hermetic-mcp/tests/round_trip.rs` checks that the connected client receives it; `docs/operator-guide-macos.md` explains the operator boundary and external effects.

Verification on macOS: `cargo test -p hermetic-mcp --test round_trip` passed (2 tests), `cargo clippy -p hermetic-mcp -- -D warnings`, `cargo fmt --all -- --check`, `git diff --check`, and `npm run tauri build -- --bundles app` passed. The unsigned bundle at `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app` includes the rebuilt MCP binary. No live authentication command or personal project was run. A live agent authoring check remains optional; this change supplies guidance rather than runtime enforcement.

### LINUX-CANDIDATE — 2026-12-05T03:51:32Z — validate latest desktop changes and rebuild

Objective: regress the current desktop and backend on Ubuntu arm64 and produce a verified Debian candidate for the testing host.

Status: complete for local Linux validation and package delivery.

Changes: scoped startup timing entry points to macOS to clear Linux's dead-code errors. The stock Debian desktop entry advertised the review scheme but omitted the URL argument. Added a Linux template and verifier checks for URL forwarding and scheme registration. Changed project-menu dismissal to an outside pointer press and used platform-neutral secure-store wording in the deletion preview. [Tauri desktop template configuration](https://v2.tauri.app/reference/config/#desktoptemplate)

Verification on Ubuntu 24.04 arm64: `make check` passed all 82 regular Rust tests. `./scripts/test-linux-secret-service.sh --supervised` passed with real GNOME Keyring, supervisor restart, and upgrade rollback. TypeScript formatting and production build, Debian payload and checksum verification, APT install simulation, and `git diff --check` passed.

Native smoke: extracted the final Debian package to a private fixture, launched its desktop entry in Xvfb, and opened a review URL for the older runbook version in the existing window. Opened the synthetic project deletion preview from the project row and canceled. Marked the current version reviewed, prepared its run, and approved all three Bash steps through Tauri. All three exited 0 and their output appeared in xterm. The fixture unit was removed on exit.

The unsigned candidate is `.build/tauri-release/Hermetic_0.1.0_arm64.deb` with an adjacent SHA-256 file. It remains version 0.1.0. Installation and acceptance on the separate testing host remain open.

### RELEASE-AUTOMATION-012 — 2026-12-05T04:38:06Z — tag-triggered desktop packages and source

Objective: build macOS DMGs, Linux DEBs, and a minimal buildable source tarball when a matching version tag is pushed; add the repository's MIT license text.

Status: complete for local implementation and macOS/source verification (2026-12-05T04:44:41Z). Linux and Intel macOS CI execution remain unverified until the first tag build.

Plan: validate tag versions against Rust, Tauri, and npm metadata; build each supported desktop architecture with existing package verifiers; archive only tracked build inputs; attach checksummed artifacts to a draft GitHub release. Validate the source archive and local macOS packaging without signing or publishing a release now.

Decision: use the linked just_write workflow's validate/build/release structure, with separate native runners for macOS arm64/x86_64 and Ubuntu 24.04 arm64/amd64. Because Hermetic has not completed signing, notarization, and clean-install gates, the workflow creates a draft prerelease containing unsigned artifacts; a tag push alone does not publish them publicly. A strict `vX.Y.Z` tag must match the workspace, desktop Cargo, Tauri, npm package, and npm lockfile versions. The source archive comes from the tagged Git tree and includes tracked build inputs only, excluding tests, examples, and generated output. The MIT notice is included in the source archive, DMG root, and Debian copyright path.

Changes: `.github/workflows/release.yml` builds, verifies, collects, checksums, and attaches the five artifacts; its narrow upload patterns explicitly include the hidden `.build` path because the upload action excludes hidden paths by default. `scripts/check-release-version.py` validates tag versions. `scripts/package-tauri-source.sh` creates the minimal source tarball. `LICENSE` supplies the MIT text. `scripts/package-tauri-macos-dmg.sh`, `scripts/verify-tauri-macos-dmg.sh`, `apps/tauri/src-tauri/tauri.linux.conf.json`, and `scripts/verify-tauri-linux-deb.sh` carry and verify the license in binary packages. `README.md` explains the workflow and source build procedure. An unrelated concurrent edit to `apps/tauri/src/main.tsx` was not changed by this task.

Verification on macOS: `python3 scripts/check-release-version.py v0.1.0` passed and `v0.1.1` correctly failed; `sh -n` passed for changed shell scripts; Prettier parsed and accepted the workflow YAML and Tauri Linux config; `git diff --check` passed. The sandboxed `hdiutil` attempt failed with `Device not configured`; rerunning `sh scripts/package-tauri-macos-dmg.sh --app apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app --output-dir /private/tmp/hermetic-release-ci-check` with approved unrestricted execution passed its DMG checksum, `hdiutil verify`, mount, payload, background, and license checks. For the source archive, a disposable Git snapshot of the current build inputs was committed under `/private/tmp/hermetic-source-check.aYwyQZ` solely for testing; `env PYTHON=python3.12 sh scripts/package-tauri-source.sh v0.1.0` passed, its checksum verified, and its 146 entries contained no test/example or generated build paths. An extracted copy passed `cargo check -p hermetic-engine -p hermetic-mcp --locked --offline`, `npm ci --offline`, and `npm run build`. No tag was pushed, GitHub release created, Linux package built, or Intel macOS job run here. The first tagged CI run must confirm hosted runner availability, Linux package license placement, and both untested architectures.

### REPOSITORY-AUDIT-013 — 2026-12-05T04:57:38Z — release preparation audit

Objective: audit agent instructions, public documentation, original Swift prototype removal, and consolidation opportunities in the current Tauri/Rust codebase.

Status: in progress. This is a cross-cutting review, not a new implementation stage.

Plan: compare current instructions and README claims with code and recent validation; trace Swift/AppKit dependencies from build, packaging, and tests; identify focused refactors and their verification boundaries. Record findings in a separate audit report. No implementation changes are planned during the review.

Status: complete (2026-12-05T04:58:29Z).

Decision and evidence: [repository audit](docs/validation/repository-audit-2026-12-05.md) ranks the active Swift-dependent default checks and old AppKit release scripts as the highest cleanup priorities. Current Tauri packaging does not depend on the Swift source/FFI crate; the Tauri icon source and one FFI boundary assertion need migration before removal. The report also identifies stale Linux status wording and targeted UI/service module seams. Historical ADRs and validation reports should remain available as evidence.

Changes: added `docs/validation/repository-audit-2026-12-05.md` and this worklog entry. No implementation changes or public-doc edits were made.

Verification: static repository inspection of manifests, scripts, source, instructions, recent worklog entries, and validation reports; a local-path check found all 78 Markdown links in `README.md`, `apps/tauri/README.md`, and `CODEX.md` resolve. No build, runtime, UI, packaging, signing, or clean-target test was run for this audit.

Risks and next action: the removal boundary is based on tracked call sites and manifests, so a platform build must confirm it after deletion. Start with current documentation corrections, then migrate the icon master and FFI test and remove the retired Swift paths in one reviewable change. Refactor the identified UI/service seams separately with boundary-specific regression checks. Existing release gates remain open.

### DEVELOPMENT-GATE-014 — 2026-12-05T05:20:15Z — current product checks

Objective: implement finding 1 of the repository audit by making ordinary Makefile and toolchain checks cover the Tauri/Rust product without requiring the deprecated Swift app.

Status: in progress.

Plan: move Swift/FFI checks and AppKit build targets under explicit archival names, keep their historical behavior available, add current frontend and Tauri shell checks to the general gate, update the current README command descriptions, and run the affected checks.

Status: complete (2026-12-05T05:53:02Z).

Decision: keep the historical Swift/FFI check and AppKit build paths available under `archive-*` targets until the separate prototype-removal task. The ordinary gate checks the current Rust core, shell, engine, agent/MCP, frontend formatting/build, and Tauri Rust shell. The default toolchain check verifies pinned Rust and available Node/npm; `--appkit` retains the historical Swift/Xcode exact-version checks.

Changes: `Makefile` removes Swift/FFI from ordinary targets, adds `check-desktop`, and renames historical targets. `scripts/check-toolchain.sh` separates current and archival requirements. `README.md` describes the new gate. `docs/validation/repository-audit-2026-12-05.md` records this follow-up. No Swift or runtime product code changed.

Verification on macOS: `make doctor`, `make -n check`, `make -n archive-build-macos archive-check-format archive-check-ffi`, `sh -n scripts/check-toolchain.sh`, `make check-desktop`, `git diff --check`, and full `make check` passed. The first sandboxed `make check` stopped at two operator socket subprocess tests because the bridge could not create its socket; the focused `cargo test -p hermetic-engine --test operator_socket --locked -- --test-threads=1` and the full `make check` both passed with approved unrestricted execution. Ignored Keychain and measured performance tests were not run.

Risk and next action: default `make check` now needs installed frontend dependencies (`npm ci` in `apps/tauri`) and Tauri native build prerequisites. The old AppKit signing/package scripts still have generic names and are covered by finding 2 of the audit; retire or archive them in that task. The broader Swift source removal remains finding 5.

### SWIFT-REMOVAL-015 — 2026-12-05T06:01:39Z — retire original Swift paths

Objective: complete step 2 of the repository audit's suggested order: migrate the Tauri icon master and FFI-specific test, then remove obsolete Swift/AppKit, terminal prototype, and FFI sources and scripts without changing current Tauri/Rust behavior.

Status: in progress.

Plan: retain historical ADRs and validation reports, move the icon master into Tauri assets, remove obsolete build and release targets and files, update manifests/lockfile and current instructions, then validate the current Rust/Tauri checks and macOS package. Linux package validation requires an Ubuntu host and will be recorded accurately if unavailable.

Status: complete for source removal and macOS validation (2026-12-05T06:12:37Z); Linux package regression remains not run on this host.

Decision: retain historical ADRs, stage prompts, and validation reports as evidence, but remove obsolete executable build paths. Move the exact icon master bytes from `apps/macos/Assets` to `apps/tauri/assets`; keep existing checked-in Tauri icon outputs because regeneration produced identical pixels and only changed PNG encoding metadata. The old FFI-specific engine assertion checked source text, while existing agent and operator socket tests exercise the current authority boundary, so remove the assertion without adding another source-text check. The Stage 00 `hermetic-core` probe API and JSON fixtures had no current callers after FFI removal and were removed as part of the same obsolete path. Leave the ignored local SwiftTerm `.build` cache untouched; it is not a tracked source or release input.

Changes: removed the tracked `apps/macos`, `prototypes/macos-terminal`, and `crates/hermetic-ffi` sources, root `Package.swift`, `.xcode-version`, Stage 00 protocol fixtures, and obsolete AppKit/prototype build, smoke, fixture, signing, notarization, and package scripts. `crates/hermetic-core/src/lib.rs` now exports only the portable runbook modules. `crates/hermetic-engine/tests/execution_engine.rs` keeps the schema migration test without the deleted FFI assertion. `Cargo.toml`, `Cargo.lock`, `Makefile`, `scripts/check-toolchain.sh`, and the two icon scripts no longer reference the retired paths. `README.md`, `apps/tauri/README.md`, `CODEX.md`, and the repository audit describe the current checkout and icon location. No Tauri UI, engine execution, or authorization behavior was changed.

Verification on arm64 macOS: `git show HEAD:apps/macos/Assets/HermeticIcon-paper-master.png | cmp - apps/tauri/assets/HermeticIcon-paper-master.png` confirmed identical master bytes. `sh scripts/sync-tauri-icon.sh` passed; `magick compare -metric AE` measured zero changed pixels in the PNG output, and the preexisting PNG bytes were retained. `cargo check -p hermetic-engine --offline` updated the lockfile only to remove `hermetic-ffi`. `cargo fmt --all`, full `make check` with approved unrestricted execution (needed for local Unix socket tests), `make doctor`, `sh -n scripts/check-toolchain.sh scripts/generate-app-icon.sh scripts/sync-tauri-icon.sh`, `git diff --check`, and a 78-link local Markdown check passed. The final-state `sh scripts/package-tauri-macos-dmg.sh --output-dir /private/tmp/hermetic-swift-removal-package` passed outside the sandbox: it rebuilt the frontend, both Rust sidecars, and Tauri app, then verified the DMG checksum, mounted contents, app identity, sidecar executables, and installer resources. The final artifact is `/private/tmp/hermetic-swift-removal-package/Hermetic-0.1.0-macos-arm64-20261205T061131Z.dmg`, a local unsigned test candidate. A static reference scan found no removed Swift/FFI paths in active manifests, scripts, or source.

Risks and next action: Linux DEB verification requires Ubuntu and was not run here. The release source archive script reads `HEAD`, so it cannot validate these uncommitted deletions until they are committed; check the first archive from a revision containing this change. Signing, notarization, clean-target testing, and other release gates remain open. Continue with the documentation corrections and focused refactors identified in the audit; do not infer Linux or signed release readiness from this macOS build.

### SECURITY-REVIEW-017 — 2026-12-05T07:47:48Z — non-execution exposure review

Objective: list plausible user security exposures outside the acknowledged lack of command containment, grounded in the current Tauri frontend, operator service, MCP boundary, local storage, deep links, and release path.

Status: in progress. This is a read-only review; no implementation changes are planned.

Plan: trace trust boundaries and sensitive data paths, distinguish observed gaps from unverified threats, and report possible impact and conditions without claiming a complete penetration test.

Status: complete for static review (2026-12-05T07:50:03Z).

Findings: the operator socket's owner-only credential and the legacy stdio bridge use the OS account as the trust boundary, so an untrusted process running under that same account could bypass MCP-only authority limits. Any script executing in the Tauri webview can invoke registered custom commands, including operator effects; no untrusted HTML injection was demonstrated, but a renderer or dependency compromise would be consequential. Runbook source and metadata are stored in plaintext SQLite; runbook export is intentionally unmasked, while transcript masking is best effort. Upgrade backups retain database, capture, and operator/MCP credential copies; retention does not erase backups or underlying SQLite/SSD data. The MCP socket handles connections serially with a ten-second read timeout and bounded request size, making same-user denial of service possible. Paired clients can submit bounded requests repeatedly while retention remains advisory, creating storage pressure. Deep links select a version but do not authorize actions; crafted links or terminal control output could still mislead an operator. Unsigned local artifacts and the open signed-helper/Keychain upgrade gate leave package tampering and clean-install behavior unvalidated for public distribution.

Evidence: read-only inspection of `apps/tauri/src-tauri` configuration and commands, frontend rendering and effect state, `crates/hermetic-engine` operator service/capture/disclosure, `crates/hermetic-agent` socket and grants, `crates/hermetic-mcp`, supervision/upgrade backup code, and release documentation. Tauri's current primary capability documentation confirms that registered custom commands are available to app webviews by default. No exploit, penetration test, dependency audit, live credential access, normal-account mutation, or build was performed. No implementation changes were made; this worklog entry is the only intended diff.

Next action: define whether locally running MCP clients and other same-user processes are trusted. If they are not, strengthen the operator boundary with OS process isolation or a distinct privileged broker before release. Independently complete signed distribution and two-build Keychain validation; then review backup retention and webview-origin defenses. Treat the other findings as risk cases to test and prioritize, not confirmed exploits.

### SECURITY-DOCS-018 — 2026-12-05T07:55:19Z — user-facing trust boundaries

Objective: document the security limits that follow from Hermetic's local approval-and-evidence design, while keeping app hardening and distribution requirements as release work rather than assigning them to the user.

Status: in progress.

Plan: add a short trust summary to the root README and practical operator guidance near the top of the current Tauri app guide. Qualify MCP authority claims as protocol boundaries, explain same-account trust, plaintext source, masking and disclosure copies, terminal/deep-link display trust, storage/backup retention, and unsigned test candidates. Check links and diff; no runtime code changes or broad test run are needed for this documentation task.

Status: complete (2026-12-05T07:56:32Z).

Decision: user guidance should state the limits that follow from local account and data handling without presenting app/webview compromise or unsigned distribution as the operator's responsibility. Scope MCP claims to the Hermetic API, since same-account filesystem and process access is outside that protocol boundary. Put the summary near the top of the public README and the practical detail near the top of the current Tauri guide.

Changes: `README.md` adds a short Security and trust section, links the Tauri guide, and clarifies that MCP lacks approval/execution operations through its API. `apps/tauri/README.md` explains same-account trust, sensitive source and exports, best-effort masking and recipient copies, untrusted review links/live terminal display, advisory retention and private backups, repeated-client resource use, and the unsigned release gate. No runtime code or accepted product behavior changed.

Verification: `git diff --check` passed; a local Markdown link-and-heading check found all 78 links in the two edited README files resolve. The changed text was reviewed against the security review and current implementation paths. No build, UI, or runtime test was run for this documentation-only task.

Risk and next action: these disclosures do not close the product-security findings or release gates. Decide and document the same-account trust model explicitly for the release, then complete signed distribution, webview hardening review, clean-target validation, and two-build Keychain upgrade checks before a public security claim.

### SERVICE-BACKUP-019 — 2026-12-05 — retain one previous data snapshot

Objective: cap service-upgrade data backups at the immediately previous snapshot, matching the user's retention decision.

Status: in progress.

Plan: prune older private upgrade snapshots after a verified service switch or successful rollback on macOS and Linux, preserve backups when rollback fails, cover the manual macOS switch, update operator documentation, and test the pruning rules with disposable fixtures.

Status: complete (2026-12-05T08:02:02Z).

Decision: retain the newest complete private upgrade snapshot; prune only recognized owner-private backup directories after a verified switch or a successful rollback. Preserve all recovery copies if rollback cannot complete. Treat pruning errors as visible diagnostics without reversing an otherwise healthy service switch. Existing account backups are not touched by this code change until a later upgrade.

Changes: `crates/hermetic-service-supervision/src/upgrade_state.rs` adds shared snapshot pruning and a disposable retention test. `upgrade.rs` and `linux.rs` invoke it on successful switches and rollbacks. `scripts/upgrade-tauri-macos-service.sh` applies the same policy to its legacy backup names. `apps/tauri/README.md` and ADR 0029 describe the one-snapshot rule and recovery exceptions. No personal runtime data was changed.

Verification: `cargo test -p hermetic-service-supervision --lib` passed (3 tests) on arm64 macOS; `sh -n scripts/upgrade-tauri-macos-service.sh` and `git diff --check` passed. A managed service-switch fixture and a Linux target run were not executed for this scoped change.

Risk and next action: backup removal is best effort; inaccessible or unexpected entries remain, and a failed rollback deliberately retains all copies. Existing backups will be pruned on the next successful service update. Recheck the one-snapshot count in a disposable managed-upgrade fixture before release packaging.

### SECURITY-NOTE-020 — 2026-12-05 — webview risk clarification

Objective: record the distinction between a compromised frontend dependency and content injection in the current Tauri UI.

Status: complete. A static pass found runbook source rendered as React text, terminal bytes sent to xterm with link activation disabled, review links reduced to a version UUID, and result previews shown as text. No current content-to-script path was identified. The Tauri guide now states that conclusion alongside the remaining risk from compromised bundled code or a future rendering flaw. No runtime code changed.

Verification: reviewed `source-highlight.tsx`, `terminal-view.tsx`, `review-links.ts`, `result-controls.tsx`, Tauri command registration, and the app CSP. This is source inspection, not a penetration test.

### README-HUMAN-021 — 2026-12-05 — concise public entry point

Objective: make the root README a short human-facing introduction with installation, core functionality, and caveats; preserve detailed material in another document.

Status: in progress.

Plan: move the existing detailed README to `docs/project-details.md` with corrected relative links, replace the root README with a short release-status and installation guide, then verify links and diff. This is documentation-only work.

Status: complete (2026-12-05).

Decision: keep the root entry point focused on a human reader: what Hermetic is, where the current unsigned test builds can be tried, what the operator can do, and the limits that affect safe use. Preserve technical history, build commands, architecture, troubleshooting, and development checks in a linked project-details document rather than dropping that material.

Changes: `README.md` is now a 238-word introduction with installation, functionality, and caveats. `docs/project-details.md` preserves the former detailed README and adjusts its relative links for the new location. No runtime code changed.

Verification: a local link check resolved all 48 local Markdown links in the two files; `git diff --check` passed. No build or runtime test was run for this documentation-only edit.

Risk and next action: the detailed project document retains historical and development information and should stay aligned with release status as packaging advances. A signed public installer and clean-machine validation remain open release work.

### RELEASE-UNSIGNED-022 — 2026-12-06 — unsigned release guidance and shared-install helper trust

Objective: align release guidance with the decision to distribute unsigned open-source builds, and allow a second macOS account to use a globally installed Hermetic app whose bundled helpers are owned by the installing account.

Status: in progress.

Plan: update current release guidance without rewriting historical validation; require clean-account install and two-build data/Keychain continuity checks for unsigned distribution. Replace the bundled operator and MCP helper owner checks with a shared rule that binds each helper to the running app executable's owner and rejects writable or symlinked files. Add focused policy tests and verify the current build and disposable service path. Do not change personal runtime data or the installed app during implementation.

Status: complete for guidance, code, and local packaged validation (2026-12-06); real second-account installation remains a release check.

Decision: [ADR 0035](docs/decisions/0035-unsigned-open-source-release.md) makes Apple Developer ID signing and notarization optional rather than public-release gates. Keep unsigned status prominent and test actual Gatekeeper, clean-target, two-build Keychain, and retained-data behavior. For macOS shared installs, trust a bundled helper only when it is a regular executable beside the running app executable, has the same owner, and neither file is group or world writable. The app owner may differ from the logged-in account; the copied helper in each account's private runtime still must belong to that account. Linux retains its existing current-user-or-root helper owner rule. This binds each sidecar to the app's own trust boundary without accepting an independently replaced helper.

Changes: `crates/hermetic-service-supervision/src/lib.rs` adds the shared bundled-executable check and focused owner/mode policy tests; `apps/tauri/src-tauri/src/main.rs` uses it for the MCP sidecar as well as the operator helper. `upgrade.rs` collapses two nested conditionals required by the current Clippy gate, with no behavior change. `README.md`, `apps/tauri/README.md`, `docs/project-details.md`, `docs/future/tauri-operator-backend.md`, and `CODEX.md` now describe the planned unsigned release and remaining functional gates. No personal runtime files, `/Applications` bundle, or Keychain items were changed.

Verification on arm64 macOS: `cargo test -p hermetic-service-supervision --lib` passed (5 tests, including shared-install and Linux owner-policy cases); `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, `cargo clippy -p hermetic-service-supervision -- -D warnings`, `cargo fmt --all -- --check`, `npm run format:check` from `apps/tauri`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. `./scripts/package-tauri-macos-zip.sh` rebuilt the app and both sidecars and passed checksum, archive, executable, signature-status, and disposable helper smoke verification. The ignored test artifact is `.build/tauri-release/Hermetic-Tauri-0.1.0-macos-arm64-unsigned-20261206T124421Z.zip` with adjacent checksum and manifest. The first Clippy run flagged two preexisting collapsible conditionals and the new function's missing `#[must_use]`; both were corrected before the passing run.
A local link check found no missing targets in the six changed current-guidance and decision files.

Limitations and next action: the owner mismatch is covered by policy tests, but no process was launched from the second macOS login in this task. Install the rebuilt bundle in `/Applications` and open it from that account to verify both operator connection and MCP client configuration. Then run the two-unsigned-build Keychain/capture upgrade and clean-target Gatekeeper checks before a public release claim. The historical Stage 08/AppKit acceptance matrix and signed-distribution validation reports remain historical evidence, not current release requirements.

Update — 2026-12-06T12:50:09Z: the user reports that the rebuilt app now works from the second account with Hermetic installed in the shared `/Applications` folder. This is user-observed validation of second-account app use on this Mac; the exact build identity, MCP client pairing, fresh-target Gatekeeper behavior, and two-build Keychain/data upgrade were not independently checked in this turn. No implementation changes were made for this status update. Keep the clean-target and upgrade gates open.

### RELEASE-BETA-023 — 2026-12-06 — prepare version 0.9.0 GitHub beta artifacts

Objective: record the decision to make an unsigned beta release at version 0.9.0 and prepare the repository's versioned build inputs for GitHub-hosted artifact builds.

Status: in progress.

Plan: update the Rust workspace, Tauri, npm, and lockfile versions together; align current release guidance with a beta and the existing draft prerelease workflow; verify the tag-version gate and relevant build checks. Preserve the open clean-target and two-build Keychain upgrade validation as beta limitations. Do not create or push a tag, publish a release, or use production credentials during preparation.

Status: complete for version and beta preparation (2026-12-06T12:58:06Z); GitHub artifact build and publication have not run.

Decision: use `0.9.0` for the Rust workspace, Tauri package/configuration, and npm package; the release workflow's strict `v0.9.0` tag will create unsigned macOS DMGs, Linux DEBs, and a source archive on GitHub runners and attach them to a draft prerelease. This is a beta with disclosed clean-target, two-build Keychain/capture, simultaneous UI-action and destructive-action lost-reply, and wider-platform validation gaps. The draft is not automatically published. The stable-release gate in the roadmap remains open; [ADR 0035](docs/decisions/0035-unsigned-open-source-release.md) clarifies the beta exception.

Changes: updated the root workspace and Tauri Rust manifests, Tauri configuration, npm manifest, and both Rust and npm lockfiles to 0.9.0. `README.md`, `apps/tauri/README.md`, `docs/project-details.md`, and `docs/future/tauri-operator-backend.md` now describe a planned unsigned beta and the draft GitHub build path. `.github/workflows/release.yml` labels the draft artifacts as unsigned beta candidates and lists the open validation in its release body. ADR 0035 distinguishes beta limitations from stable-release gates. No application behavior, tag, GitHub release, or installed artifact changed.

Verification on arm64 macOS: `python3 scripts/check-release-version.py v0.9.0` passed; `cargo check --workspace --locked --offline`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked --offline`, `npm run build`, `npm run format:check`, and `git diff --check` passed. Both Cargo lockfiles resolve the changed local package versions, and the npm lockfile matches the npm manifest. No GitHub Actions run or packaged 0.9.0 artifact was made locally; those are intended for the tagged CI build.

Next action: review and commit the 0.9.0 source, then push `v0.9.0` when ready to start the GitHub workflow. Inspect all draft artifacts, checksums, architecture results, and beta limitations before any separate publication action. Keep the clean-target and two-build unsigned upgrade checks open for stable-release claims.

### RELEASE-VERSION-028 — 2026-12-08T04:13:58Z — centralize release version updates

Objective: make the root Rust workspace version the one manually edited release version and synchronize the separate Tauri/npm manifests and lockfile records from it. Status: in progress.

Plan: add a deterministic sync command, extend the tag gate to check all generated version records, document the bump procedure, and verify with a disposable version-change exercise plus locked build checks. Preserve dependency versions and unrelated source files.

Status: complete for repository version tooling (2026-12-08). The root workspace was changed to 0.9.2 during this task; the sync command propagated that value to downstream build inputs.

Decision: use root `Cargo.toml` `[workspace.package].version` as the sole manually edited release number. The Tauri crate is a separate Cargo workspace and npm has its own manifest and lockfile, so a deterministic sync command updates their required version fields while preserving pinned dependency versions. The existing tag gate now checks the root value, all downstream manifests, both npm root records, and local package records in both Cargo lockfiles.

Changes: `scripts/release_version.py` implements version reading, sync, and drift checks; `scripts/sync-release-version.py` provides the bump command; `scripts/check-release-version.py` calls the shared checker. `scripts/package-tauri-source.sh` includes the version tooling in source archives. `apps/tauri/README.md` and `docs/project-details.md` explain the one-edit procedure; active guidance in those files and `README.md` no longer hardcodes the beta version. The root Cargo manifest and its lockfile changed to 0.9.2 during implementation; the sync command then updated the separate Tauri Rust/config and npm manifests and lockfiles to 0.9.2. Unrelated untracked site, media, and icon files were not edited.

Verification on arm64 macOS: `python3 scripts/check-release-version.py v0.9.0` and an idempotent sync passed before the concurrent root version edit. A disposable copy changed only the root version to 0.9.1, confirmed the pre-sync mismatch, synchronized all records, verified `v0.9.1`, verified a second sync was byte-for-byte idempotent, and confirmed mismatched tag and Tauri Cargo lockfile records were rejected. `python3 -m py_compile` passed for all three version scripts. After the root became 0.9.2, `python3 -B scripts/sync-release-version.py`, `python3 -B scripts/check-release-version.py v0.9.2`, `cargo check --workspace --locked --offline`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked --offline`, `npm run format:check`, `npm run build`, and `git diff --check` passed. No release tag, CI run, or publication was performed.

Next action: for the next release, edit the root workspace version, run the sync and tag check commands, review the generated diff, and commit the versioned inputs before tagging. The version tooling does not address the outstanding macOS Gatekeeper launch test.

### RELEASE-MACOS-SIGNATURE-027 — 2026-12-08T03:45:54Z — diagnose CI macOS damaged-app alert

Objective: investigate the reported macOS “Hermetic.app is damaged and can't be opened” alert for the GitHub Actions DMG and make the packaging check reject invalid bundle signatures. Status: in progress during diagnosis, complete for the local packaging correction; downloaded CI artifact and clean-target Gatekeeper behavior remain unverified.

Decision and evidence: the release workflow creates unsigned, unnotarized DMGs. The existing local Tauri bundle's main executable had a linker-generated ad hoc signature but no sealed app resources; `codesign --verify --deep --strict` failed with “code has no resources but signature indicates they must be present.” Explicitly signing both bundled helpers and then the copied app with an ad hoc identity produced a bundle that passed strict verification. This addresses a concrete bundle integrity fault without changing the unsigned distribution decision in ADR 0035. The exact downloaded GitHub artifact was not available for inspection, so its alert cannot be attributed solely to this fault; Gatekeeper can still block an unnotarized download.

Changes: `scripts/package-tauri-macos-dmg.sh` now seals an invalid ad hoc Tauri bundle in the staging copy, preserves a valid existing signature, refuses an invalid non-ad-hoc signature, and records successful signature verification in the manifest. `scripts/verify-tauri-macos-dmg.sh` checks the mounted app's complete signature. `apps/tauri/README.md` explains ad hoc integrity signing and the remaining Apple trust limitation. The source app, installed app, Keychain, and personal runtime data were not changed.

Verification on arm64 macOS: `sh -n scripts/package-tauri-macos-dmg.sh scripts/verify-tauri-macos-dmg.sh` passed. A temporary copied app passed `codesign --verify --deep --strict` after signing its helpers and bundle. `sh scripts/package-tauri-macos-dmg.sh --app apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app` passed outside the filesystem sandbox after its initial sandboxed `hdiutil` attempt failed with “Device not configured”; checksum, image integrity, mounted content, strict code signature, and the manifest verification field passed on the final rerun. The final local test artifact is ignored `.build/tauri-release/Hermetic-0.1.0-macos-arm64-20261208T034710Z.dmg`. The test app was the existing 0.1.0 local build, not a fresh 0.9.0 GitHub Actions artifact.

Next action: build a fresh 0.9.0 CI artifact from the corrected workflow and test its Gatekeeper alert on a clean macOS account or target. Keep unsigned/notarization limitations visible; do not infer that ad hoc signing alone makes Gatekeeper accept the download.

### RELEASE-INTEL-SIGNATURE-029 — 2026-12-08T04:40:49Z — diagnose silent Intel CI packaging failure

Objective: locate the macOS x86_64 release job's exit-1 path after the versioning/signature changes and correct packaging if the failure is reproducible. Status: in progress.

Evidence at start: public Actions run 47986002581 for tag `v0.9.2` shows the Intel “Build and verify DMG” step failed while arm64, source, and both Linux jobs passed. GitHub denies unauthenticated access to the full step log. The package script captures `codesign -dv` output under `set -e` after a failed strict signature check; a local x86_64 Mach-O produced by `xcrun clang -arch x86_64` is unsigned and makes `codesign -dv --verbose=2` return 1 with “code object is not signed at all.” This is a concrete silent-exit path to test and fix; the exact CI line is not yet confirmed from the log.

Status: complete for the reproducible silent-exit fix and local packaging check (2026-12-08T04:42:06Z). A new native Intel CI run remains to be observed.

Decision and changes: the user's last step lines end immediately after Tauri reports a completed `Hermetic.app`, narrowing the failure to the post-build shell script. `scripts/package-tauri-macos-dmg.sh` now tolerates `codesign -dv` returning 1 for an unsigned Intel executable, seals unsigned and incomplete ad hoc bundles in a staging copy, and prints the rejected signature details for other failures. It also names failed app metadata checks that previously exited silently. `apps/tauri/README.md` describes both input signature states. No release version, installed app, or personal runtime data changed.

Verification on arm64 macOS: `xcrun clang -arch x86_64` created a disposable unsigned Mach-O; `codesign -dv --verbose=2` returned 1 with “code object is not signed at all.” A copy of the local app with that x86_64 executable reproduced the unsigned app state, and `sh scripts/package-tauri-macos-dmg.sh --app /private/tmp/hermetic-intel-signature-fixture.xvFaL6/Hermetic.app` passed outside the sandbox. It sealed the staging app, then passed checksum, image, mounted-content, strict signature, and manifest verification for ignored `.build/tauri-release/Hermetic-0.1.0-macos-arm64-20261208T044131Z.dmg`. The filename reflects the arm64 test host, not the synthetic executable. `sh -n scripts/package-tauri-macos-dmg.sh scripts/verify-tauri-macos-dmg.sh` and `git diff --check` passed. Native Intel compilation/launch and a fresh GitHub Actions run were not performed locally.

Next action: commit this packaging fix and rerun the `v0.9.2` macOS x86_64 job. If it still fails, the newly explicit script output should identify the next condition; obtain the authenticated step log before attributing a different failure.

### RELEASE-GATEKEEPER-GUIDE-030 — 2026-12-08T05:03:08Z — document unsigned macOS first launch

Objective: add the observed macOS 26 unsigned-app approval steps to the public README and align the Tauri app guide. Status: in progress. Documentation only; no application implementation changes planned.

Status: complete for documentation (2026-12-08T05:03:37Z).

Decision and evidence: the user confirmed that System Settings → Privacy & Security → Open Anyway opened the GitHub-built 0.9.2 app on macOS 26 after the first Gatekeeper warning. The installed app previously passed `codesign --verify --deep --strict`; this approval is for an ad hoc signed, unnotarized artifact, not an Apple notarization claim. Apple documents the Settings route and the roughly one-hour availability window; Control-click is not the current override path.

Changes: `README.md` now gives the three first-launch steps, the timing if the button is absent, and the current Control-click limitation. `apps/tauri/README.md` links to those steps. No implementation changes.

Verification: `git diff --check` passed, and the app-guide relative link points to the new README heading. No build or runtime test was run for this documentation-only change. The user-observed first launch is the runtime evidence; broader clean-target and helper-upgrade validation remain open.

Next action: include this README change in the next source commit and keep the first-launch guidance aligned with future signing or notarization decisions.

### SWIFT-CLEANUP-031 — 2026-12-09T02:29:25Z — remove remaining prototype metadata

Objective: remove the orphaned Swift package resolution and ignore rules, and correct the active third-party notice after the Swift/AppKit source removal. Status: in progress.

Plan: verify current tracked consumers, remove only the unused Swift package metadata and ignore rules, update the notice to describe current Cargo/npm lockfiles and release packaging, then inspect the diff and reference scan. No product code or historical evidence changes are planned.

Status: complete (2026-12-09T02:29:55Z).

Decision and evidence: `Package.resolved` was the only tracked Swift package file; the current Tauri build and release paths do not consume it. The two Swift-specific ignore rules named paths removed in SWIFT-REMOVAL-015. The active notice still claimed a generated SwiftTerm/Cargo inventory that current packaging does not create, so it now identifies the actual Rust and npm lockfiles and current notable frontend components. Historical stage, ADR, validation, and worklog references remain intact.

Changes: deleted root `Package.resolved`; removed `/.swiftpm/` and `/prototypes/macos-terminal/.build/` from `.gitignore`; revised `THIRD-PARTY-NOTICES.md`. No product implementation changes. The unrelated untracked `apps/tauri/assets/HermeticIcon-large.png` was untouched.

Verification: `rg` found no SwiftTerm, SwiftPM, `Package.resolved`, or `ThirdPartyComponents` references outside historical material and this worklog. `apps/tauri/package-lock.json` records MIT licenses for React, React DOM, and xterm.js. `git diff --check` passed. No build or runtime test was run because the changes affect unused metadata and notice text.

Risk and next action: the notice remains a selective list, not a complete distribution-time license inventory. Review transitive licenses before public binary distribution.

