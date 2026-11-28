# Tauri review and approval validation

Date: 27 November 2026. Target: arm64 macOS development host. Fixtures used fake secrets and a disposable directory under `/private/tmp`.

| Procedure | Result |
| --- | --- |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests. The socket test rejected stale source and ordered-step bindings, mismatched run settings, missing/stale revision, and a competing approval; existing receipt coverage exercised duplicate keys, lost replies, restart replay, and pending uncertainty. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`; `npm run build` in `apps/tauri` | Passed. The Tauri Rust adapter accepts only three typed effects, and TypeScript builds the review/approval panel. |
| `cargo clippy -p hermetic-engine --locked -- -D warnings -A clippy::collapsible-if -A clippy::needless-pass-by-value -A clippy::unused-self -A clippy::too-many-lines`; `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings` | Passed. |
| `npm run tauri build -- --bundles app`; `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-observation-fixture.sh --approval` | Passed on the unsigned packaged app. In one window the synthetic immutable version was marked reviewed, a run was prepared with the displayed environment revision and temporary cwd, and its selected step was approved. Run history showed approval, shell readiness, dispatch, and successful attempt completion. A second window refreshed and showed the reviewed version and run. In a second fixture run, the first window reviewed and prepared; after it closed, the second window loaded and approved that same run. The attempt completed successfully, both fixture runs exited 0, and the temporary services were removed. |
| `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-observation-fixture.sh` with the rebuilt bundle | Passed. On an already completed synthetic step, the Review & approve panel omitted the attempted step, disabled whole-runbook approval, and disabled the approval button. Both windows closed and the fixture exited 0. |

The first packaged UI pass exposed a mistaken assumption that a prepared run has lifecycle `prepared`; the engine records it as `created` with advancement `awaiting_approval`. The button gate now follows those actual fields, and the rebuilt bundle passed the full review/prepare/approve path.

Limits: the two Tauri windows were inspected sequentially and handed off a prepared run, not clicked in a simultaneous approval race. The UI's lost-response and uncertain-state branches were not fault-injected in the packaged app; the socket tests establish receipt behavior. AppKit still owns a separate stdio child and was not exercised concurrently with Tauri effects. The bundle is unsigned, and clean-install/upgrade validation remains open.

## Right-inspector review action — 28 November 2026

On the same arm64 macOS host, `npm run format`, `npm run format:check`, `npm run build`, and `npm run tauri build -- --bundles app` passed after making the review-state badge actionable. `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run` passed, including rejection of a stale source binding and acceptance of the exact inspected binding.

The packaged `./scripts/run-tauri-observation-fixture.sh --approval` created an unreviewed synthetic version under `/private/tmp`. In its first window, the right inspector exposed **Mark inspected version reviewed** as a button. After inspecting Source and Steps, clicking the badge changed it to a disabled **Reviewed** state. Choosing **Refresh** left the badge reviewed and added the reviewed checkmark to the version pill, confirming the state was read back from the service. The fixture was then intentionally interrupted to close both windows; its temporary root was removed. This pass did not exercise a lost reply from the new badge path; the existing pending-request UI remains the recovery route.
