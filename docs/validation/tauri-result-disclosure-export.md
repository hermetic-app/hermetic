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
