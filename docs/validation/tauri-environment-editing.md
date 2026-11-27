# Tauri environment editing validation

Date: 27 November 2026. Target: arm64 macOS development host. The packaged Tauri app used a disposable fake-secret service root and synthetic project created by `./scripts/run-tauri-environment-fixture.sh`.

| Check | Result |
| --- | --- |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests. The extended socket test created a secret-backed and literal environment, read only names and secret flags, saved a revision preserving the secret, rejected a stale revision, duplicated the current revision, and planned and confirmed deletion of an unreferenced duplicate. The receipt digest remained a 64-character HMAC without the supplied value. |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | Passed typed Tauri Rust adapter check. |
| `./scripts/run-tauri-environment-fixture.sh` and packaged UI inspection | Passed. Created a synthetic environment with a secret-backed variable; the input was masked and the saved list showed only its name and classification. Saved a new revision with a literal variable while keeping the secret-backed value. Duplicated the resulting revision, inspected a zero run-reference count, confirmed deletion, and saw the duplicate disappear. The fixture service and temporary root exited cleanly. |

Limits: the UI fixture used a fake secure store. It did not test real Keychain provisioning, competing editor windows, a lost reply, reload recovery, or a run-referenced deletion. Service-side revision and deletion checks cover stale edits and dependency enforcement. The UI's uncertain-reply marker and explicit inspection path are implemented but have not been fault-injected in the packaged app. This is a development prototype, not a beta release.
