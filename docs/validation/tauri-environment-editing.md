# Tauri environment editing validation

## Empty default environment in Tauri — 4 December 2026

Target: arm64 macOS shared service and unsigned packaged `Hermetic.app`, with disposable fake-secret fixtures. `cargo test --locked -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run`, `cargo test --locked -p hermetic-engine --test secure_capture default_environment_is_empty_revisioned_and_idempotent`, `cargo fmt --all --check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

The service-socket test created fresh projects and requested `environment_choices` first for one and `environment_descriptors` first for another. Both returned a single revisioned `default` environment with zero variables; repeated reads kept its revision ID. The existing Demo project retained its sole custom environment. In a packaged disposable result fixture, a fresh project selected in Tauri's Project settings → Environments showed `default`, zero variables, and its current revision without manually creating an environment. The fixture was stopped with exit 130 and removed its temporary runtime. A Steps view for that new project was not opened because it had no runbook; the socket check directly covered the `environment_choices` request used by Steps. No real Keychain data was used.

Date: 27 November 2026. Target: arm64 macOS development host. The packaged Tauri app used a disposable fake-secret service root and synthetic project created by `./scripts/run-tauri-environment-fixture.sh`.

| Check | Result |
| --- | --- |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests. The extended socket test created a secret-backed and literal environment, read only names and secret flags, saved a revision preserving the secret, rejected a stale revision, duplicated the current revision, and planned and confirmed deletion of an unreferenced duplicate. The receipt digest remained a 64-character HMAC without the supplied value. |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | Passed typed Tauri Rust adapter check. |
| `./scripts/run-tauri-environment-fixture.sh` and packaged UI inspection | Passed. Created a synthetic environment with a secret-backed variable; the input was masked and the saved list showed only its name and classification. Saved a new revision with a literal variable while keeping the secret-backed value. Duplicated the resulting revision, inspected a zero run-reference count, confirmed deletion, and saw the duplicate disappear. The fixture service and temporary root exited cleanly. |

Limits: the UI fixture used a fake secure store. It did not test real Keychain provisioning, competing editor windows, a lost reply, reload recovery, or a run-referenced deletion. Service-side revision and deletion checks cover stale edits and dependency enforcement. The UI's uncertain-reply marker and explicit inspection path are implemented but have not been fault-injected in the packaged app. This is a development prototype, not a beta release.
