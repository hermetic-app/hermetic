# Tauri concurrent and crash-window validation

Date: 27 November 2026. Target: arm64 macOS development host. `./scripts/run-tauri-fault-fixture.sh` built the unsigned packaged app and launched two windows over one disposable fake-secret operator service. Its two independent authenticated socket clients exercised competing effects while the windows remained open.

| Check | Result |
| --- | --- |
| Competing approval of one prepared run revision | Passed: exactly one approval accepted, the other reported stale state, and exactly one attempt executed. |
| Dropped pairing reply and same-key recovery | Passed after matching the established socket test's brief write-side shutdown window: one client was created; retry with the same key returned its receipt; a changed command with that key was rejected. |
| Competing confirmation of one cleanup plan | Passed: one durable job completed and the other confirmation required plan regeneration. `deletion_jobs_for_plan` found exactly that completed job. |
| Restart from a durably confirmed, not yet executed deletion job | Passed: the fixture inserted the same confirmed-job records written by the service while it was stopped, restarted the bundled helper, and observed the job complete. Transcript bytes fell from 191 to 0. The digest lookup found the resumed job. |
| Two packaged Tauri windows after restart | Passed: each window refreshed to show two durable runs; the Retention view showed 0 stored transcript bytes and the completed runs. |
| `npm run build` in `apps/tauri`; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`; `cargo test -p hermetic-engine --test disclosure_retention --locked` | Passed. The Rust retention test additionally checks digest job lookup and invalid-digest rejection. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings` | Passed. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests, including durable receipt replay and pending-receipt uncertainty. |
| `cargo fmt --all -- --check`, `sh -n scripts/run-tauri-fault-fixture.sh`, Python syntax, and `git diff --check` | Passed. |

The first sandboxed fixture run could not start the local socket; the same packaged fixture passed with the required process/socket permission. The first dropped-reply attempt closed its client immediately and was not received by the service. The fixture was corrected to shut down its write side and leave a short receive window, matching the existing socket regression. Both failed attempts removed their disposable roots. The successful fixture also removed its root after both windows closed.

Limits: socket clients, rather than simultaneous UI button presses, generated the competing effects. The crash window was injected by writing the service's confirmed-job rows while it was stopped; it did not kill the helper at the precise commit instruction. The packaged UI was refreshed after restart, but a lost Tauri IPC reply and the new pending-plan reconciliation controls were not driven through accessibility automation. Real Keychain, clean installation, signed packaging, and other platforms remain unverified.
