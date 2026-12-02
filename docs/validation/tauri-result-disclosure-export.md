# Tauri result disclosure and export validation

Date: 27 November 2026. Target: arm64 macOS development host. `./scripts/run-tauri-result-fixture.sh` built the packaged Tauri app, started a disposable fake-secret supervised service, paired a synthetic client, and ran a harmless one-step shell command.

| Check | Result |
| --- | --- |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and Tauri Clippy with `--all-targets -- -D warnings` | Passed typed Rust adapter checks. |
| `cargo test -p hermetic-engine --test disclosure_retention --locked` | Passed 2 tests, including fixed step and bundle payloads, other-client isolation, revocation, masking, export safety, and cleanup boundaries. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests for authenticated socket behavior and durable effect receipts. |
| Packaged result fixture and UI inspection | Passed. The completed attempt and project-granted client appeared in Tauri. The exact sanitized step preview showed destination, payload, and hash. Release produced a snapshot ID and available list entry; explicit revocation changed the entry to revoked. The run export preview displayed complete Markdown and SHA-256, and writing a new file succeeded. On-disk SHA-256 equalled the preview hash; file mode was `0600`. The fixture and temporary root exited cleanly. |
| `cargo fmt --all -- --check`, shell syntax, `git diff --check` | Passed. |

The first fixture waited for the run to become `finished`, but the one-step run remained active awaiting a further operator decision after its completed attempt. The fixture was corrected to wait for the completed attempt, which is the disclosure prerequisite. The first fixture removed its temporary root after that assertion failed; the corrected packaged fixture passed.

Limits: the UI fixture released only one complete attempt. It did not exercise an excerpt, bundle, stale preview, competing client, lost reply/reload, or export overwrite in the packaged UI. Existing engine tests cover bundle scope, client isolation, stale export hashes, and overwrite refusal. The fixture used fake secrets and a pre-paired client. Tauri still needs client pairing and a native destination picker for a standalone release workflow; real Keychain, clean-machine packaging, and confirmed retention remain open. This is not a beta release.

## Full-attempt selection — 29 November 2026

Tauri disclosure no longer offers start/end byte inputs. It sends null offsets for each selected completed attempt, so the engine selects its entire available capture. The backend retains explicit-range support for other operator frontends and retains the one MiB per-selection and two MiB snapshot limits; it rejects an oversized full capture rather than silently truncating it. The UI states this limit before preview, and the service's size error now refers to selected attempt output.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed for the UI change. In the packaged, isolated result fixture, the selected attempt showed no byte inputs. Its preview reported `complete: true` and matching `selected_raw_range` and `available_attempt_range` (`18..164`); releasing it created an available client-bound step snapshot. The fixture was interrupted and its temporary app and runtime root removed. The final service error-wording edit was rebuilt and checked separately; the packaged UI was not reopened after that text-only backend change.

## Project disclosure limit — 29 November 2026

Schema 11 adds revisioned project result settings. The default is 1 MiB per selected attempt, editable from 1 to 4 MiB in whole increments. The engine checks the saved limit for preview and release, includes it in the preview digest, and keeps a 6 MiB complete-snapshot bound under the 8 MiB operator response limit. This is distinct from the encrypted capture store's 1 GiB per-run default.

`cargo test -p hermetic-core -p hermetic-engine --lib --locked` passed 4 core and 5 engine tests, including project scoping, revision and value bounds, and exact per-attempt boundaries. `cargo test -p hermetic-engine --test disclosure_retention --locked` passed 2 tests; changing the project limit made an earlier preview stale before release. `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. In the isolated packaged result fixture, **Project settings → Result settings** loaded 1 MiB, saved 2 MiB, reloaded 2 MiB, and the selected run's disclosure panel displayed the saved 2 MiB limit. The fixture app and runtime root were removed. A first stress test that emitted more than one MiB through a live PTY triggered the capture queue's fail-closed behavior before enough bytes were durably retained; it was replaced with an exact-bound test and a stale-preview integration assertion. The stress fixture did not establish large-output capture throughput.

The wider `cargo test -p hermetic-core -p hermetic-engine -p hermetic-agent --locked` regression pass also passed after updating a stale schema-version assertion in the execution-engine migration test. The disposable `sh scripts/test-tauri-managed-upgrade.sh` passed with schema 11, including deferral, prepared-run preservation, rollback, and repeat attach. The current-account managed switch migrated the database from schema 10 to 11 and loaded helper `3fba96f84a3c596299fad7f8`; the untouched prepared run `790434c4` remained `created/awaiting_approval` at revision 0 with no approvals or attempts. The rebuilt app showed **Local service connected** and the new Result settings view at its default 1 MiB for an existing project. No real project setting was changed.

## Application-wide correction (TAURI-043)

[ADR 0032](../decisions/0032-application-disclosure-limit.md) supersedes the project-scoped setting above. Schema 12 moves `max_attempt_output_bytes` to the singleton retention policy, defaults it to 1 MiB, and drops the development-only project setting table. The Tauri editor is under **Management → Retention** and the disclosure panel reads the same application value. The Rust service validates whole MiB values from 1 to 4, applies the value to every project, and invalidates old preview digests after a change. The six MiB snapshot ceiling and encrypted capture behavior are unchanged. Existing project-specific rows are deliberately not promoted to a global value.

The full `cargo test -p hermetic-core -p hermetic-engine -p hermetic-agent --locked` suite passed, as did the repeated disclosure/retention integration test with invalid and stale-preview cases. `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. The isolated managed-upgrade fixture passed against schema 12. In the packaged result fixture, Retention loaded 1 MiB, saved 2 MiB, and the selected run's disclosure panel displayed 2 MiB; the fixture root was removed.

The guarded development-account update timed out waiting for the new helper socket and rolled back to the old helper and schema 11. The prepared run `790434c4` remains `created/awaiting_approval`. Launchd logs show the new helper reached a Keychain lookup, but do not establish why it failed to become ready. This account is not yet migrated to schema 12.

Subsequent TAURI-044 validation completed the development-account migration to schema 12; see [helper readiness validation](tauri-app-managed-upgrade.md#helper-readiness-and-loading-feedback--29-november-2026). The prepared run remained unapproved.

## Result actions in Run history — 29 November 2026

Run history now mounts the existing `ResultControls` for its selected finished or interrupted run. The **Open in Steps** callout was removed. Steps keeps its current result controls, including on completed runs; no Rust result or service contract changed.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed on arm64 macOS. In a packaged disposable result fixture, Steps still showed the result controls. After finishing the synthetic run, Run history showed the completed attempt, paired destination, existing-snapshot controls, and portable Markdown export without an Open in Steps button. From Run history, the operator previewed and released a fixed step snapshot to the fixture client; the new record appeared as available. Selecting that record, checking the exact revocation box, and revoking it changed the record to revoked. The Markdown preview showed SHA-256 `242af538eb96dd3ec984834ca42d243b893e76ef4d7c6b67ab731cba475d367e`; writing to a new path under the fixture root produced a file with the same SHA-256 and mode `0600`. The fixture exited with code 130, removing the temporary app and root. Only its known synthetic step executed; no normal-account runbook or client was touched.

## Adjacent observations above result actions — 29 November 2026

The shared run detail now places Retained output immediately before Event timeline, followed by the result disclosure and export panel. This order applies in Steps and Run history. No result or observation behavior changed.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, the finished run's Run history accessibility tree showed the closed Retained output summary, then the closed Event timeline summary, then the Results: release and export panel. The fixture exited with code 130 and removed its temporary root. Only its known synthetic step executed.

## Separate results section — 29 November 2026

The result panel is now a sibling section below the run-detail card in Steps and Run history. It has its own border, background, and padding. Retained output and Event timeline remain together inside run details. The result actions and service requests are unchanged.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, the finished Run history view showed both closed observation disclosures in the upper card and a visually separate **Results: release and export** card immediately below. The fixture exited with code 130 and removed its temporary root. Only its known synthetic step executed.

## Compact attempt selection — 29 November 2026

The Disclose selected attempts section groups completed attempts under a **Select all** checkbox with a selected count. Selecting all chooses every completed attempt for the run; clearing it removes the selection. Individual checkboxes remain available, and a partial selection gives Select all an indeterminate state. Changing any selection invalidates a prior disclosure preview. Rows use a compact bordered group rather than separate wide-spaced labels.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable one-attempt result fixture, Select all began unchecked at 0 of 1, selecting it checked the attempt and enabled **Preview exact snapshot**, and clearing it unchecked the attempt and disabled preview. Visual inspection showed the compact grouped rows. The fixture exited with code 130 and removed its temporary root. The packaged UI check did not cover a multi-attempt partial selection; the indeterminate state follows the same computed selection count. Only the fixture's known synthetic step executed.

## Snapshot revocation confirmation — 29 November 2026

The **Revoke this exact snapshot** checkbox was removed. With an active snapshot selected, **Revoke selected snapshot** opens the same in-app dialog pattern used for MCP client revocation. The dialog identifies the full snapshot and client IDs, explains that future retrieval is blocked without retracting previously received content, and offers Cancel and Revoke snapshot. The existing idempotent result effect path remains in use.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged disposable result fixture, a synthetic step snapshot was released to the paired fixture client. Selecting it exposed the Revoke button without a checkbox. The dialog displayed the exact snapshot and client IDs. Cancel left the snapshot available; reopening and confirming changed it to revoked and reset the selector to **Choose an active snapshot**. The fixture exited with code 130 and its temporary root was removed. The check covered Run history; Steps uses the same `ResultControls` component. No normal-account snapshot or client was changed.

## Existing snapshots in Run history — 29 November 2026

The shared result panel now renders **Existing snapshots**, its refresh action, and its revocation dialog only in Run history. Steps retains completed-attempt disclosure and portable Markdown export. No result service request or revocation rule changed.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, Steps showed **Disclose selected attempts** and **Portable run export** without **Existing snapshots**, first while the run was active and again after Finish run. Run history displayed **Existing snapshots**, **Refresh result state**, and **Snapshot to revoke** for the finished run. The fixture exited with code 130 and removed its temporary root. No snapshot was released or revoked in this UI check.
