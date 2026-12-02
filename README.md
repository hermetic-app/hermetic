# Hermetic

Hermetic is a human-operated runbook application for shell commands supplied in Markdown. Agents submit documents through MCP; an operator reviews changes, chooses an environment, approves execution, and decides which results to return.

**Current status:** The earlier AppKit implementation passed all 26 product criteria on one tested arm64 macOS host as a local unsigned candidate. It has never been publicly released. Tauri is now the sole planned release frontend; AppKit remains a macOS reference client for the shared Rust service. Tauri is still a prototype. An isolated real-Keychain and supervised-helper fixture passed on one development host, and an [unsigned Tauri ZIP](docs/validation/tauri-unsigned-zip.md) is ready for a clean-account installation test. Clean-target, signed distribution, remaining UI fault, and platform validation are still needed before beta. See [ADR 0018](docs/decisions/0018-tauri-release-appkit-reference.md) and the historical [acceptance matrix](docs/validation/acceptance-matrix.md).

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
| [macOS operator guide](docs/operator-guide-macos.md) | First launch, review and execution, MCP pairing, disclosure, retention, and troubleshooting. |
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

The tested development toolchain is Rust 1.100.1, Apple Swift 6.3.3, Xcode 26.6 with the macOS 26.5 SDK, and the bundled `swift format` 6.3.0. Rust is pinned by `rust-toolchain.toml`; the tested Xcode version is recorded in `.xcode-version`. Install prerequisites explicitly through their normal toolchain managers—the repository does not change global tools.

Run the portable checks independently of the macOS harness:

```sh
make check-portable
```

Run only the Stage 02 parser, history, and diff checks:

```sh
cargo clippy --locked --package hermetic-core --all-targets -- -D warnings
cargo test --locked --package hermetic-core
```

Build and exercise the Swift-to-Rust boundary on macOS:

```sh
make build-macos
make smoke-macos
```

Prepare the pinned SwiftTerm checkout once, build the locally ad hoc signed AppKit reference app, and run it:

```sh
make setup-terminal-prototype
make build-macos
make run-operator
```

The development app is assembled at `.build/Hermetic.app`. It uses `~/Library/Application Support/Hermetic` by default and the real macOS Keychain. For an isolated supervised fixture without Keychain writes, set `HERMETIC_OPERATOR_RUNTIME_ROOT` to a private temporary directory and `HERMETIC_OPERATOR_FAKE_SECRETS=1`. `HERMETIC_OPERATOR_BRIDGE` can override the local bridge executable. The prior `HERMETIC_DATABASE`, `HERMETIC_CAPTURE_ROOT`, and `HERMETIC_FAKE_SECRETS` AppKit launch overrides no longer select a separate child service.

For a repeatable AppKit terminal and MCP pairing check against disposable synthetic data, build the app and run `./scripts/run-appkit-reference-fixture.sh`. The fixture ends and removes its service when the window closes. See [reference-client validation](docs/validation/appkit-supervised-reference.md).

## Inspect the historical AppKit candidate

The tested release toolchain is listed above. Prepare SwiftTerm once, then build, inspect, and archive the candidate:

```sh
make setup-terminal-prototype
make package-release-macos
```

Outputs are local and ignored by Git:

- `.build/release/Hermetic.app`
- `.build/release/Hermetic-0.1.0-arm64.zip`
- adjacent `.sha256` and `.manifest.txt` files

`make verify-release-macos` checks the bundle layout, arm64 Mach-O executables, macOS 13.0 load-command minimum, system-only dynamic libraries, resources, renderer pin, and bundled bridge smoke path. The deployment target is a binary property, not proof that macOS 13–15 were exercised.

To try the local candidate on the build Mac, extract the archive and open `Hermetic.app` normally. Because it is unsigned and unnotarized, Gatekeeper may refuse it. Do not bypass or weaken macOS security controls; use a locally built candidate or complete the authorized signing/notarization process instead. The app executes approved commands with the current user's privileges and stores its default database/captures beneath `~/Library/Application Support/Hermetic` while secure values use the login Keychain.

Authorized release operators may use:

```sh
HERMETIC_SIGN_IDENTITY='Developer ID Application: …' scripts/sign-release-macos.sh
HERMETIC_NOTARY_PROFILE='notarytool-profile' scripts/notarize-release-macos.sh
```

The first variable must name an available authorized Developer ID Application identity. The second must name a pre-created `notarytool` Keychain profile. Both scripts refuse missing credentials; Stage 08 did not sign or submit anything. After signing/notarization, invoke `scripts/package-release-macos.sh` directly so the normal `make` prerequisite does not rebuild the app; then repeat verification and the clean-target matrix. Publication is a separate action and is not performed by these scripts.

Pair an MCP client in Tauri's **MCP clients** view by entering an installation name and checking its exact project grants. Hermetic writes an owner-only per-client credential file and displays a configuration containing paths—not the credential. The AppKit reference client also exposes pairing in **Hermetic → Settings… → Clients**. A placeholder-only example is committed at [docs/examples/hermetic-mcp-config.json](docs/examples/hermetic-mcp-config.json). Both clients can review and save an exact grant set or revoke an installation. Authorized clients can resolve explicit project IDs with `get_project`.

Runbook submissions may suggest an initial working directory. The macOS app visibly prefills that
path, but the operator can override it before approval; MCP clients still cannot prepare, approve,
or execute a run.

Execution uses the macOS account home by default, a private per-run temporary directory, and
`/bin/bash --noprofile --norc`. Settings › Execution accepts additional absolute tool-search
directories and selected host-variable names; their names and effective context are bound into the
run settings. Enable **Use a private HOME for this run** when reduced ambient configuration or
greater reproducibility is preferable. Hermetic is an approval and evidence boundary, not a process
sandbox or access-control boundary, and it never sources user shell startup files.

The complete task-oriented procedure is in the [macOS operator guide](docs/operator-guide-macos.md). After an operator releases a snapshot, the paired client can discover its complete ID with `list_run_disclosures` and retrieve its fixed content with `get_run_results`. The release confirmation also displays and can copy the complete ID for operator diagnostics.

The bundled `hermetic-mcp` exposes capabilities, bounded project/session/runbook/environment/run and client-bound disclosure lists, idempotent creation/submission, immutable retrieval/diffs, review status, public run status, and paginated retrieval of one named operator-released snapshot. Without an active snapshot released to that paired client it returns `results_withheld`; revocation and confirmed content deletion are explicit. It exposes no approval, execution, terminal, environment-value mutation, deletion, generic file/SQL, raw-output, or disclosure-grant tool.

Use `Disclose…` on a retained run to choose the receiving client and one attempt or a multi-attempt bundle. Hermetic shows the exact sanitized payload and hash before release. Snapshots never grow with later attempts or notes. Revocation blocks future retrieval but cannot retract copies already received, and best-effort masking cannot guarantee transformed secrets are absent.

Use **File › Export Run…** to preview a revision-control-friendly Markdown artifact before selecting
a new destination file. Versioned YAML front matter records source and step hashes, provenance,
shell/cwd settings, and environment variable names/classifications—never values or secure-store
references. Configured literals and resolved secrets are masked, terminal controls and embedded
fences are made inert, and Hermetic refuses to overwrite an existing file.

Use **File › Export Runbook…** when only the selected immutable Markdown version is wanted. Its
`hermetic_runbook` YAML metadata retains provenance and source/step integrity, but the artifact has
no transcript, attempts, capture state, environment schema, or other run results. Unlike a run
export, this is the exact reviewed source and may itself contain sensitive literals; inspect it
before committing it to revision control.

Use **File › Import Runbook…** with a project and session selected to verify the artifact's runnable
source and step manifest and create a new pending immutable runbook locally. Import requires normal
review, environment selection, and approval, but no MCP connection. Environment values are
deliberately not portable; configure or select a compatible local environment before execution.

Use **Settings → Storage** to configure application-wide age/quota/per-run/free-space warnings directly in the settings view. Limits only prompt: nothing is deleted automatically. Use **Clean Up Run…** in a selected run's History actions to preview output-only or full-record cleanup. Every cleanup requires a current plan digest and final confirmation; active runs are protected, immutable versions and external Keychain entries are preserved, and confirmed jobs resume after restart. Deletion is not guaranteed physical erasure from SQLite/WAL pages, SSDs, caches, or backups.

## Troubleshooting

- **SwiftTerm is not prepared:** run `make setup-terminal-prototype`. The release build intentionally refuses any commit or patch state other than the recorded pin.
- **The unsigned app is blocked:** do not disable Gatekeeper. Build it locally, or have an authorized release operator sign and notarize it, then validate on a clean Mac.
- **MCP reports `service_unavailable`:** start the shared Hermetic service by opening AppKit or Tauri, then use the exact executable/socket/credential-file paths produced by **Settings… → Clients → Pair Client** in AppKit. The supervised helper owns the local socket lifecycle.
- **Pairing or IPC fails:** confirm the credential path still exists and was produced for that client. Hermetic expects owner-only directory/file/socket permissions; revoke and pair again rather than copying credential contents into logs.
- **A secure value is missing, denied, or the Keychain is locked:** execution fails closed before starting the shell. Resolve access in macOS and retry startup; Hermetic does not expose the value through agent APIs.
- **Capture/storage is unhealthy:** new dispatch pauses rather than silently discarding output. Use the visible capture/retention status, preserve evidence, and preview any cleanup before confirming it.
- **A command has an unknown outcome:** inspect retained attempts and external side effects. Hermetic never treats a missing completion as success and never automatically replays it.
- **Results remain withheld:** project access is not disclosure authority. The operator must preview and release a fixed snapshot to the exact paired client.
- **Cleanup did not reclaim expected disk space:** deletion is logical and estimates are conservative; SQLite/WAL pages, SSD behavior, caches, and backups may retain bytes.

For packaging inspection, target coverage, and known release blockers, use the [Stage 08 report](docs/validation/stage-08-release-candidate.md). Future platform work is bounded in [portability notes](docs/portability.md); Linux and Windows builds do not exist yet.

## Shared service and planned release frontend

An [operator socket prototype](docs/operator-service-prototype.md) exposes the Rust dispatcher through a versioned, authenticated local transport. Protocol 2 adds [concurrent bounded reads and durable effect receipts](docs/decisions/0015-concurrent-operator-reads-effect-receipts.md). AppKit and Tauri now use one supervised helper and runtime root; [ADR 0017](docs/decisions/0017-shared-appkit-operator-service.md) records that migration and its explicit upgrade boundary. [ADR 0010](docs/decisions/0010-shared-operator-service.md) records the shared Rust boundary and [ADR 0011](docs/decisions/0011-macos-supervised-operator.md) records the initial prototype lifecycle.

The [macOS Tauri prototype](apps/tauri/README.md) provides React navigation, immutable source inspection, a reconnecting run-event view, a [gated live terminal and lifecycle controls](docs/decisions/0019-tauri-manual-input-lifecycle.md), [typed review and approval](docs/decisions/0016-tauri-reviewed-approval.md), [environment editing](docs/decisions/0020-tauri-environment-editing.md), [result disclosure and export](docs/decisions/0021-tauri-result-disclosure-export.md), [MCP client pairing](docs/decisions/0022-tauri-mcp-client-management.md), and [confirmed retention](docs/decisions/0023-tauri-confirmed-retention.md) over the shared service. The service offers [independent event and live-output cursors](docs/decisions/0012-operator-observation-cursors.md); a [two-window fault fixture](docs/validation/tauri-concurrent-faults.md) covers competing effects and confirmed-job restart. The [backend roadmap](docs/future/tauri-operator-backend.md) covers remaining fault-path and platform work.

The earlier [terminal-only TUI direction](docs/future/hermetic-tui.md) remains exploratory. It is outside the current Tauri release plan.

Run the paired agent checks independently:

```sh
make check-agent
```

Run all implemented checks:

```sh
make check
```

Run the Stage 01 real-PTY checks on macOS:

```sh
make check-shell
cargo run --locked --package hermetic-shell --example validate
```

Run the Stage 04 operator-engine and secure-capture checks on macOS:

```sh
make check-engine
```

Build and manually exercise the disposable terminal renderer:

```sh
make setup-terminal-prototype
make build-terminal-prototype
make run-terminal-prototype
```

The setup target clones SwiftTerm at the exact tested commit and applies the committed one-line adapter patch. The build emits an unsigned local `.app` under ignored prototype build output. The Demo, Restore, Pager, Manual input, Resume, and Interrupt controls exercise the Stage 01 boundary; this harness must not be treated as production UI.

`make format` rewrites Rust and Swift sources; `make check-format` only verifies formatting. The Stage 00 macOS harness sends a non-executing foundation probe through the C ABI. The Stage 01 shell harness executes only the committed harmless fixtures or text deliberately entered into the local prototype.

## Execution and data boundaries

Commands execute with the operator’s privileges. Hermetic does not promise a sandbox, rollback, exactly-once side effects, reconstruction of live shells after restart, causal ownership of background output, or guaranteed removal of secrets from transcripts. A missing completion is an unknown outcome, not success. A bridge disconnect must not cancel an approved run.

## Development record

Before working on a stage, record its objective and status in WORKLOG.md. After each coherent change or handoff, record concrete code paths, decisions and rationale, exact checks with outcomes, limitations, and the next action. Planned tasks and actual implementation must remain distinguishable.
