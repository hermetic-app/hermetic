# Tauri read-only run observations validation

Date: 26 November 2026. Host: arm64 macOS development machine. A disposable fake-secret runtime under `/private/tmp` was used; no normal Hermetic database or Keychain item was accessed.

| Procedure | Result |
| --- | --- |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite production build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and `cargo check -p hermetic-engine --locked` | Passed after the typed Tauri requests and `run_snapshot` service read were added. |
| `./scripts/run-tauri-observation-fixture.sh` | Built a 14.90 MiB unsigned local app, bootstrapped one temporary LaunchAgent, created a harmless synthetic run, and opened two Tauri processes. The sandboxed first attempt could not register with launchd; the approved unsandboxed run passed. |
| Inspect first Tauri window through macOS accessibility and screenshot | Passed. Run history showed the synthetic run, its attempt outcome, and durable events #1–9. The view showed no terminal bytes and no operator controls. |
| `launchctl kill SIGKILL` against the temporary service, then inspect the first window | Passed. Launchd restarted the helper. The selected run view updated to `interrupted`, `capture incomplete`, and appended durable recovery event #10. It did not show the attempt as a completed run. |
| Close the first window, select the run in the second process | Passed. The second process independently loaded the same run state and events #1–10 from the shared service. Closing both windows let the fixture clean up its temporary LaunchAgent. |
| Rebuild after synchronizing the run-list row, repeat the forced helper restart | Passed. Both the run-list row and selected-run heading changed from `active` to `interrupted`, while the timeline advanced to recovery event #10. |

The visible UI gap banner was not exercised with an 8 MiB overflow; the output-ring unit test covers eviction. The test did not inspect two windows concurrently in one accessibility snapshot, but process inspection showed two Tauri processes and one helper while the fixture ran, and each window was inspected in turn. The helper restart happened after the synthetic step succeeded but while its run was still active; recovery correctly reported the run as interrupted. This remains a read-only unsigned prototype, with no terminal reconstruction, operator actions, or clean-machine validation.
