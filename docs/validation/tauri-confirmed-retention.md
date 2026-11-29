# Tauri confirmed retention validation

Date: 27 November 2026. Target: arm64 macOS development host. `./scripts/run-tauri-retention-fixture.sh` builds the unsigned app and creates a disposable fake-secret service with one finished run containing a completed attempt and one active-protected run.

| Check | Result |
| --- | --- |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | Passed typed Rust adapter check. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings` | Passed. |
| `cargo test -p hermetic-engine --test disclosure_retention --locked` | Passed 2 tests. The cleanup test covers cancellation, stale digest rejection, active-run protection, and restart of confirmed jobs. |
| Packaged retention fixture and UI inspection | Passed after a fixture wait correction. Tauri listed both runs and policy pressure. The active run's exact preview showed `active_protected: yes` and disabled confirmation. The finished run preview showed 3 encrypted transcript chunks, 184 transcript bytes, a preserved runbook version, and a plan digest. **Keep everything** removed the preview with no deletion request. A direct authenticated fixture-socket confirmation of the finished run then completed a durable job and reduced stored transcript bytes from 184 to 0; the runbook version remained preserved. The temporary root was removed on exit. |
| `cargo fmt --all -- --check`, `sh -n scripts/run-tauri-retention-fixture.sh`, and `git diff --check` | Passed. |

The first fixture assumed `finish` returned after the lifecycle had reached `finished`; the service instead returned while it was `finishing`. The fixture now waits for the durable final state. The packaged UI was inspected before the small policy-form change that disables Save when no field differs; the subsequent TypeScript build passed.

Limits: the packaged UI did not click final cleanup confirmation, save a modified policy, or reopen a completed job. The direct disposable socket check and engine test exercised confirmed deletion. This is a local unsigned fake-secret prototype. Real Keychain, multiwindow cleanup races, uncertain reply and reload reconciliation, clean installation, and other supported platforms still need validation before beta.

## Cleanup run list — 29 November 2026

Cleanup now keeps all runs in the selected runbook but caps the visible list at five 44-pixel rows when the count exceeds five. The list scrolls independently from the cleanup panel. Entering the tab selects its first row, including when the run list arrives after entry; choosing another row updates the panel until the next entry. While the selected run is loading, the panel says so instead of briefly claiming it is absent.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS after the final loading-message edit. In a packaged disposable `./scripts/run-tauri-result-fixture.sh --history`, the Cleanup tab showed five of seven run rows and a vertical scrollbar. Its first row was selected and the matching cleanup panel loaded below. Scrolling exposed the last two runs; selecting the oldest changed the panel's run ID. Leaving for Steps and reopening Cleanup selected the first row again. The fixture was interrupted (exit 130), removing its temporary root. The final loading-message edit was build-checked but not separately repeated in a packaged UI fixture. No cleanup plan or deletion was submitted.
