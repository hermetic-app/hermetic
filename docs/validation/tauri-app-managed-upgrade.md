# App-managed Tauri helper upgrade validation

Date: 27 November 2026. Target: arm64 macOS development host. All service lifecycle cases used disposable `/private/tmp` roots and fake secrets; the normal Hermetic runtime and Keychain were not changed.

| Check | Result |
| --- | --- |
| `cargo check -p hermetic-service-supervision -p hermetic-engine` | Passed. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml` | Passed. |
| `npm run tauri build -- --bundles app` from `apps/tauri` | Passed; bundled helper digest changed from the installed app's `4b8841630590562a977312ff` to `22f99538eaeaa92520d4c20e8134f045995b0aa668d16d10456a2e0a36fffd91`. |
| `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run` | Passed; includes an authenticated `service_info` response assertion. |
| `sh scripts/test-tauri-managed-upgrade.sh` outside the repository sandbox | Passed after the final rebuild. A fresh root attached through the managed path. A synthetic nonterminal run and, separately, a pending effect receipt deferred an upgrade and kept the old helper. After clearing those fixture rows, the app switched to its bundled helper and left a private state backup. A second attach passed. A deliberately unhealthy next helper triggered rollback and the prior helper attached again. An edited plist was refused with manual-review status. The disposable agents, roots, backup, and bad bundle were removed. |

No normal-account upgrade or historical Keychain decryption was exercised. The app bundle built here is local and unsigned for distribution. Clean-account install, signing, notarization, and compatibility across a future database migration remain separate release checks.

## Schema 10 and same-account recovery — 28 November 2026

The normal account showed **Service update pending** because one run was `active` and `paused_unknown` after its first attempt was cancelled. Read-only inspection found zero unfinished effect receipts and cleanup jobs. Retry correctly kept deferring; it had no reconciliation action. The operator explicitly authorized finishing that run. Through the old authenticated operator socket, `resume` moved it to awaiting approval and `finish` made it terminal. The attempt count remained one, so the remaining approved step was not dispatched. The quiescence counts then became `0 / 0 / 0`.

`cargo fmt --all -- --check`, `cargo check -p hermetic-service-supervision -p hermetic-engine`, and `npm run tauri build -- --bundles app` passed. `sh scripts/test-tauri-managed-upgrade.sh` passed outside the sandbox with disposable fake-secret roots. Its deliberately bad helper changed the fixture database schema and exited; rollback restored schema 10, removed its marker table, and reattached the preceding helper. The deferred fixture cases still passed.

The rebuilt app's managed path upgraded the normal service from schema 9 to 10 after the real run was finished. Its LaunchAgent loaded the new content-addressed helper, a private backup was retained, the run remained finished with one attempt, and the packaged app showed **Local service connected** and the existing projects. No real runbook step was executed during this upgrade. This is same-account evidence on one arm64 macOS host, not signing or clean-account validation.

## Prepared run survives update — 29 November 2026

The development account again showed **Service update pending**, this time for run `790434c4` in `created/awaiting_approval` at revision 0. The normal runtime database had no approval or attempt for that run and no unfinished receipt or cleanup job. `create_run` persists this state before any controller shell exists; `create_approval` moves it to `starting` in the same transaction that inserts the approval and first attempt. The previous guard counted `created` as nonterminal and blocked the helper switch unnecessarily.

The guard now permits an untouched `created` run but still blocks a started run or a `created` run with approval/attempt rows. `sh scripts/test-tauri-managed-upgrade.sh` passed in disposable fake-secret roots: active-run and pending-receipt deferral, prepared-run preservation across the switch, failed-helper rollback, edited-plist refusal, and repeat attach. The fixture now generates its own prior-helper app copy when no old app path is supplied. `cargo fmt --all -- --check`, `cargo check -p hermetic-service-supervision -p hermetic-engine`, `sh -n` for both upgrade scripts, and `npm run tauri build -- --bundles app` passed.

The rebuilt bundle's managed path updated the normal LaunchAgent from helper digest `0f0ea2bdd83e979d9f33e0fa` to `d240c95d9ffbb7cfdcbdfc51`; a private backup remains. A read-only query afterward found run `790434c4` still `created/awaiting_approval`, revision 0, with zero approvals and attempts. Clicking **Retry** in the already open packaged app removed the pending banner and showed **Local service connected** with the existing projects. No runbook step was approved or executed. A direct development CLI attempt without its required explicit runtime-root variable exited before changing state; the corrected invocation completed the switch.

## Helper readiness and loading feedback — 29 November 2026

The schema 12 development helper initially reached Keychain access but did not become ready inside the previous eight-second window; the guarded updater restored the old helper and schema 11. A subsequent packaged app launch completed the schema 12 switch and loaded six existing projects. On first inspection the UI had shown zero projects and “Local service connected” while the projects read was still pending, making a transient startup look like an empty account.

The readiness window is now 30 seconds, and the Tauri reader shows “Connecting to operator service…” and “Loading projects…” until the first projects read settles. `cargo test -p hermetic-service-supervision --locked`, `cargo fmt --all`, `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. The disposable managed-upgrade fixture passed, including failed-helper rollback. The rebuilt bundle switched the development helper to digest `784c52ca9ee39415cd09f6fa` and reported ready. Read-only checks found schema 12, the 1 MiB default application disclosure limit, six projects, and prepared run `790434c4` still `created/awaiting_approval` at revision 0. Packaged UI inspection observed the loading state followed by six projects and “Local service connected.” The exact cause of the initial helper delay was not established.

## Recovery access during a deferred update — 2 December 2026

After rebuilding the app, the normal account had two active, idle runs: `790434c4` in `paused_unknown` after a cancelled attempt and `559a9a59` in `awaiting_approval` after five succeeded attempts. Both reported controller readiness `ready` and zero running attempts; all receipts and cleanup jobs were completed. The disposable termination fixture from the prior UI task had a separate root and had been removed. The upgrade guard correctly deferred because each active run still owns a persistent shell. Previously every app read and effect was blocked by that deferral, leaving no in-app way to Finish them.

The Tauri operator path now attaches to the old helper during this exact deferred state after checking the private digest-named helper, expected LaunchAgent bytes, loaded program, and authenticated protocol/upgrade contract. It keeps the pending banner visible and polls for clearance. The strict managed-upgrade CLI still reports deferral. The Steps controls require Continue automated run before Finish for the cancelled pause; this resume does not dispatch another step. No real run state was changed during validation.

`cargo check -p hermetic-service-supervision`, `npm run build`, `npm run format`, `npm run tauri build -- --bundles app`, and shell syntax checks passed. `sh scripts/test-tauri-managed-upgrade.sh` passed in disposable roots with fake secrets and launchd: the strict path deferred on an active run and a pending receipt, while the operator path attached to the old helper without switching it; the switch succeeded after the blockers were removed. The rebuilt app's read-only account check printed `operator service available; update pending`. Packaged UI inspection showed six projects, the pending banner, run `790434c4`, its cancelled attempt, and Continue automated run while connected to the old service. The user's two active runs were left untouched for deliberate Finish actions.
