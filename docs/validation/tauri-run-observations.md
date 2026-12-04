# Tauri read-only run observations validation

## Quiet Continue and Finish — 4 December 2026

Target: rebuilt unsigned arm64 macOS `Hermetic.app` with a disposable synthetic result fixture and fake secrets. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

In Active, manual input was enabled and disabled to pause the run. Continue automated run then advanced the durable event timeline from #12 to #14 and removed its own button without a progress or accepted notice. Finish run moved the same run to Run History as `finished` with event timeline through #17, without a progress, accepted, or Run finished notice. The fixture was stopped with exit 130 and removed its temporary runtime. Rejected and uncertain-response paths were unchanged and were not injected in this pass.

## Quiet manual-input toggles — 4 December 2026

Target: rebuilt unsigned arm64 macOS `Hermetic.app` with a disposable synthetic result fixture and fake secrets. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

In Active, enabling off-script keyboard and paste input changed the service-confirmed checkbox to checked and the terminal label to “Manual input enabled” without a progress or accepted notification. Disabling it changed the checkbox to unchecked and the terminal label to “Manual input off” without either notification. The paused run then offered Continue automated run. The fixture was stopped with exit 130 and removed its temporary runtime. This UI check did not inject an uncertain reply; the error and pending-request paths remain unchanged.

## Active terminal controls placement — 3 December 2026

Target: unsigned packaged arm64 macOS app with a disposable result fixture and fake secrets. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

The packaged fixture opened an active run. In the Active view's accessibility tree, the live terminal preceded a **Live terminal controls** group containing the off-script keyboard checkbox and Finish run button. The old **Operator controls** heading was absent. The same RunControls effect and confirmation handlers are used, and Run History still omits controls. The first fixture's screenshot request timed out in the computer-use service while the terminal was loading. A second packaged disposable fixture loaded fully and its screenshot showed the controls as an attached footer directly below the terminal, with Event timeline beneath the combined panel. Both fixtures exited cleanly and removed their temporary runtimes. No control action was sent.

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
