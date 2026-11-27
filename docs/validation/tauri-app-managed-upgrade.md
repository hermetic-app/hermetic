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
