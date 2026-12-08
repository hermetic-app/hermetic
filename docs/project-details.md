# Hermetic project details

This document preserves the detailed project, operator, and development information formerly in the root README. For a short introduction, see the [root README](../README.md).

Hermetic is a human-operated runbook application for shell commands supplied in Markdown. Agents submit documents through MCP; an operator reviews changes, chooses an environment, approves execution, and decides which results to return.

**Current status:** Tauri is the only operator desktop app being developed for all supported platforms. The original Swift/AppKit app was never publicly released; its source has been removed from this checkout. An unsigned beta is being prepared with artifacts built by GitHub Actions; no beta has been published yet. An isolated real-Keychain and supervised-helper fixture passed on one development host, and an [unsigned Tauri ZIP](validation/tauri-unsigned-zip.md) supports clean-account installation testing. Clean-target installation, two-build helper/Keychain continuity, simultaneous UI actions and destructive-action lost-reply validation, and platform validation remain open beta limitations. An unsigned Ubuntu 24.04 arm64 Debian package has passed local installation and launch checks. Clean-machine validation and wider Linux and Windows distribution remain open. See [ADR 0034](decisions/0034-tauri-only-operator-app.md) and the historical AppKit [acceptance matrix](validation/acceptance-matrix.md).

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

## Security and trust

Hermetic separates agent submission from human approval and result disclosure. It is not a sandbox: approved commands run with the operator's account privileges. MCP project grants restrict what a paired client can do through Hermetic's MCP API; they do not isolate another process running under the same operating-system account. Use Hermetic with local software and an account you trust.

Keep secret values out of runbook Markdown. Source and metadata are retained in the local database, while terminal capture is encrypted. Masking of live output, disclosures, and run exports is best effort, and a runbook-only export includes its source. Inspect every preview before sharing it; revocation cannot retract a copy already received. Review links can direct attention, and terminal output can alter the live display; neither is an approval from Hermetic. Retention cleanup is logical and may leave data in backups or storage remnants. See the [Tauri guide's security and trust section](../apps/tauri/README.md#security-and-trust) for practical details.

Current unsigned packages are local test candidates. The planned beta remains unsigned; its GitHub-built packages will first be attached to a draft prerelease. The user reports successful second-account app use on one Mac. Clean-target and two-build helper/Keychain upgrade checks remain open beta limitations.

## Read first

| File | Purpose |
| --- | --- |
| [Product specification](hermetic-specification.md) | Accepted product behavior and 26 acceptance criteria. |
| [Tauri app guide](../apps/tauri/README.md) | Current macOS candidate, operator workflow, local fixtures, and build checks. |
| [Archived AppKit operator guide](operator-guide-macos.md) | Historical workflow for the deprecated Swift app. |
| [Technical specification](hermetic-technical-specification.md) | Proposed architecture, data model, contracts, and validation plan. |
| [CODEX.md](../CODEX.md) | Engineering instructions and boundaries for implementation. |
| [Stage index](stages/README.md) | Historical original build prompts and completion criteria. |
| [WORKLOG.md](../WORKLOG.md) | Objectives, decisions, actual code changes, validation, and handoff state. |
| [Decision template](decisions/0000-template.md) | Record material implementation choices with evidence. |

## Development direction

Develop the Tauri/React/TypeScript/xterm.js operator app over the shared Rust service. Keep execution and authorization in Rust, with native adapters for each supported platform. The completed [stage prompts](stages/README.md) and [AppKit release-candidate report](validation/stage-08-release-candidate.md) record historical validation; they are not a Swift development or distribution plan. See [ADR 0034](decisions/0034-tauri-only-operator-app.md).

## Build and run on macOS

Rust is pinned by `rust-toolchain.toml`. Install the frontend dependencies and run the Tauri development fixture from the repository root:

```sh
cd apps/tauri
npm ci
cd ../..
./scripts/run-tauri-prototype.sh
```

For an unsigned local macOS app bundle, use `./scripts/run-tauri-prototype.sh --bundle`; the result is `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app`. For a checksummed unsigned ZIP intended for clean-account testing, use `./scripts/package-tauri-macos-zip.sh`. For a CI-buildable drag-to-Applications DMG, use `./scripts/package-tauri-macos-dmg.sh` on a macOS runner. See the [Tauri app guide](../apps/tauri/README.md) for the exact fixture, packaging, and verification workflow. These local artifacts are unreleased test candidates; [ADR 0035](decisions/0035-unsigned-open-source-release.md) records the planned unsigned public distribution.

Pushing a version tag such as `vX.Y.Z` after its versioned source is committed runs the [release candidate workflow](../.github/workflows/release.yml). It builds separate unsigned macOS arm64 and x86_64 DMGs, Ubuntu 24.04 arm64 and amd64 DEBs, and a source archive containing the tracked build inputs. Checksums and the packages are attached to a **draft prerelease** for review; the workflow does not sign, notarize, or publish it. The source archive includes the pinned Rust toolchain, Cargo manifests and lockfile, Tauri source and npm lockfile, assets, and packaging scripts. Extract it and run `npm ci` then `npm run tauri build -- --bundles app` from `apps/tauri` on macOS, or use `sh scripts/package-tauri-linux-deb.sh` from the archive root on Ubuntu 24.04. The code is licensed under [MIT](../LICENSE); third-party dependencies retain their own licenses.

To bump a future release, edit `[workspace.package].version` in the root `Cargo.toml`, run `python3 scripts/sync-release-version.py`, then check the intended tag with `python3 scripts/check-release-version.py vX.Y.Z`. The sync command updates the separate Tauri and npm manifests and both lockfiles; the GitHub release workflow rejects mismatches.

## Build and run on Linux

For the Ubuntu 24.04 arm64 local Debian candidate, use the [package build, verification, and install instructions](validation/linux-tauri-deb.md).

On Ubuntu arm64, build the desktop with its two sidecars and launch the disposable operator fixture using the [Linux Tauri development instructions](validation/linux-tauri-desktop.md).

## Operator workflow

Tauri frontend checks are `npm run format:check` and `npm run build` from `apps/tauri`; the Tauri Rust shell check is `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`.

Pair an MCP client in Tauri's **MCP clients** view by entering an installation name and choosing any existing-project grants. Hermetic writes an owner-only per-client credential file and displays a configuration containing paths—not the credential. A placeholder-only example is committed at [docs/examples/hermetic-mcp-config.json](examples/hermetic-mcp-config.json). Authorized clients can resolve explicit project IDs with `get_project`.

Runbook submissions may suggest an initial working directory. The macOS app visibly prefills that
path, but the operator can override it before approval; Hermetic's MCP API does not provide
prepare, approval, or execution commands.

Execution uses the macOS account home by default, a private per-run temporary directory, and
`/bin/bash --noprofile --norc`. **Project settings → Shell settings** accepts additional absolute tool-search
directories and selected host-variable names; their names and effective context are bound into the
run settings. Enable **Use a private HOME for this run** when reduced ambient configuration or
greater reproducibility is preferable. Hermetic is an approval and evidence boundary, not a process
sandbox or access-control boundary, and it never sources user shell startup files.

The current operator workflow is in the [Tauri app guide](../apps/tauri/README.md). After an operator releases a snapshot, the paired client can discover its complete ID with `list_run_disclosures` and retrieve its fixed content with `get_run_results`. The release confirmation also displays and can copy the complete ID for operator diagnostics.

The bundled `hermetic-mcp` exposes capabilities, bounded project/session/runbook/environment/run and client-bound disclosure lists, idempotent creation/submission, immutable retrieval/diffs, review status, public run status, and paginated retrieval of one named operator-released snapshot. Without an active snapshot released to that paired client it returns `results_withheld`; revocation and confirmed content deletion are explicit. Its MCP tools expose no approval, execution, terminal, environment-value mutation, deletion, generic file/SQL, raw-output, or disclosure-grant operation.

Use **Results: release and export** in Active or Run history to choose the receiving client and completed attempts. Hermetic shows the exact sanitized payload and hash before release. Snapshots never grow with later attempts or notes. Revocation blocks future retrieval but cannot retract copies already received, and best-effort masking cannot guarantee transformed secrets are absent.

Use **Results: release and export** to preview a revision-control-friendly Markdown artifact before selecting
a new destination file. Versioned YAML front matter records source and step hashes, provenance,
shell/cwd settings, and environment variable names/classifications—never values or secure-store
references. Configured literals and resolved secrets are masked, terminal controls and embedded
fences are made inert, and Hermetic refuses to overwrite an existing file.

Use **Management → Retention** to configure application-wide age/quota/per-run/free-space warnings. Limits only prompt: nothing is deleted automatically. Use a runbook's **Cleanup** tab to preview output-only or full-record cleanup. Every cleanup requires a current plan digest and final confirmation; active runs are protected, immutable versions and external Keychain entries are preserved, and confirmed jobs resume after restart. Deletion is not guaranteed physical erasure from SQLite/WAL pages, SSDs, caches, or backups.

## Troubleshooting

- **The unsigned app is blocked:** verify the download's origin and checksum first. If you trust the build, macOS may offer **Open Anyway** under System Settings → Privacy & Security after the first launch attempt. A managed Mac may prohibit this. Do not disable Gatekeeper globally.
- **MCP reports `service_unavailable`:** open Tauri to start the supervised helper, then use the exact executable/socket/credential-file paths produced by **MCP clients → Pair with selected grants**.
- **Pairing or IPC fails:** confirm the credential path still exists and was produced for that client. Hermetic expects owner-only directory/file/socket permissions; revoke and pair again rather than copying credential contents into logs.
- **A secure value is missing, denied, or the Keychain is locked:** execution fails closed before starting the shell. Resolve access in macOS and retry startup; Hermetic does not expose the value through agent APIs.
- **Capture/storage is unhealthy:** new dispatch pauses rather than silently discarding output. Use the visible capture/retention status, preserve evidence, and preview any cleanup before confirming it.
- **A command has an unknown outcome:** inspect retained attempts and external side effects. Hermetic never treats a missing completion as success and never automatically replays it.
- **Results remain withheld:** project access is not disclosure authority. The operator must preview and release a fixed snapshot to the exact paired client.
- **Cleanup did not reclaim expected disk space:** deletion is logical and estimates are conservative; SQLite/WAL pages, SSD behavior, caches, and backups may retain bytes.

For the historical AppKit packaging evidence, use the [Stage 08 report](validation/stage-08-release-candidate.md). See the [unsigned ZIP report](validation/tauri-unsigned-zip.md) and [DMG validation](validation/tauri-dmg-packaging.md) for current Tauri packaging evidence.

## Shared service and Tauri frontend

An [operator socket prototype](operator-service-prototype.md) exposes the Rust dispatcher through a versioned, authenticated local transport. Protocol 2 adds [concurrent bounded reads and durable effect receipts](decisions/0015-concurrent-operator-reads-effect-receipts.md). [ADR 0017](decisions/0017-shared-appkit-operator-service.md) records the historical migration to one supervised helper; AppKit is now deprecated. [ADR 0010](decisions/0010-shared-operator-service.md) records the shared Rust boundary and [ADR 0011](decisions/0011-macos-supervised-operator.md) records the initial prototype lifecycle.

The [macOS Tauri prototype](../apps/tauri/README.md) provides React navigation, immutable source inspection, a reconnecting run-event view, a [gated live terminal and lifecycle controls](decisions/0019-tauri-manual-input-lifecycle.md), [typed review and approval](decisions/0016-tauri-reviewed-approval.md), [environment editing](decisions/0020-tauri-environment-editing.md), [result disclosure and export](decisions/0021-tauri-result-disclosure-export.md), [MCP client pairing](decisions/0022-tauri-mcp-client-management.md), and [confirmed retention](decisions/0023-tauri-confirmed-retention.md) over the shared service. The service offers [independent event and live-output cursors](decisions/0012-operator-observation-cursors.md); a [two-window fault fixture](validation/tauri-concurrent-faults.md) covers competing effects and confirmed-job restart. The [backend roadmap](future/tauri-operator-backend.md) covers remaining fault-path and platform work.

The earlier [terminal-only TUI direction](future/hermetic-tui.md) remains exploratory. It is outside the current Tauri release plan.

## Development checks

Run the portable and real-PTY checks on macOS or Ubuntu 24.04 arm64. These targets use the pinned Rust toolchain, a native C toolchain for bundled SQLite, and `/bin/bash`.

```sh
make check-portable check-shell
```

After `npm ci` in `apps/tauri`, run `make check` on macOS or Ubuntu 24.04 arm64 for the combined Rust tests and Clippy checks, Tauri frontend formatting and build, and the Tauri Rust shell check. Run `make doctor` to check the pinned Rust toolchain and the presence of Node.js/npm. For focused checks, use `make check-engine check-agent` or `make check-desktop`. See the [Tauri app guide](../apps/tauri/README.md) for desktop validation and the [portability notes](portability.md#linux) for the Linux backend status. Run `./scripts/test-linux-secret-service.sh` separately to exercise retained capture against an isolated GNOME Keyring on Linux. Add `--supervised` to verify automatic restart with the running systemd user manager.

## Execution and data boundaries

Commands execute with the operator’s privileges. Hermetic does not promise a sandbox, rollback, exactly-once side effects, reconstruction of live shells after restart, causal ownership of background output, or guaranteed removal of secrets from transcripts. A missing completion is an unknown outcome, not success. A bridge disconnect must not cancel an approved run.

## Development record

Before working on a stage, record its objective and status in WORKLOG.md. After each coherent change or handoff, record concrete code paths, decisions and rationale, exact checks with outcomes, limitations, and the next action. Planned tasks and actual implementation must remain distinguishable.
