# Tauri manual input and lifecycle validation

Date: 27 November 2026. Target: arm64 macOS development host. The UI fixture used a disposable fake-secret LaunchAgent root under `/private/tmp` and a synthetic three-step runbook: interactive `read`, deliberate `false`, and a final `printf`.

| Check | Result |
| --- | --- |
| `npm run build` in `apps/tauri` | Passed TypeScript checking and Vite build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and Tauri Clippy with `--all-targets -- -D warnings` | Passed for the typed effect allowlist. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed both socket tests. The extended test rejects a stale manual-gate revision, observes controller rejection of off-gate input, and reads a response larger than 8192 bytes. |
| `cargo clippy -p hermetic-engine --all-targets --locked -- -D warnings` | Did not reach this crate: existing `collapsible_if` warnings in `hermetic-core/src/repository.rs` and `hermetic-service-supervision/src/lib.rs` fail the strict dependency check. Neither file changed in this slice. |
| `./scripts/run-tauri-manual-fixture.sh` and Tauri UI inspection | Passed. The first fixture blocked an off-gate key. After service acknowledgement, pasted `HELLO_TAURI` plus Return reached the synthetic shell and showed `RECEIVED:HELLO_TAURI`. Manual-off produced a separate resume action. A failed step was retried as attempt 2; Continue dispatched the final step. |
| Rebuilt fixture after the socket fix | Passed. The same manual-gate and input path reached the deliberate failure; Continue dispatched the final step; the timeline stayed connected through event 31, Finish became available, and the run reached durable `finished` with 34 events. No truncated response occurred. |

The first fixture exposed a repeatable incomplete read after the event response grew past the socket's first 8192-byte write. The blocking accepted-socket fix and oversized-response regression test resolved it. The fixtures removed their service and data after closing the Tauri window.

Limits: keyboard Return and pasted text were exercised; IME input, terminal resize, terminal-generated protocol replies, and high-rate paste while switching the gate were not. The UI exposed Cancel, Skip, Terminate, Force Kill, and restart navigation, but this fixture did not invoke those actions. Service and controller tests cover their underlying intent boundaries. This remains a development prototype, not a beta release.
