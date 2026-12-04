# macOS regression check after the Linux port

Date: 4 December 2026. Host: arm64 macOS development account. Source reviewed: Linux-port changes from `27ea4d6` through `0e9dbf4` against their parent, plus the small macOS cleanup in this check. This is a local regression pass, not release or clean-target validation.

The scan covered the shared Unix PTY controller, platform-gated secure store and operator socket, the split helper-upgrade state, the Tauri service attachment, bundled helper preparation, and the frontend's terminal and review changes. macOS kept its Keychain store, LaunchAgent label and runtime root, `operator-bridge` sidecar name, and service-upgrade entry points. A macOS-only unused import in the refactored upgrade module was removed. The app still contained a stale prototype document title and two internal labels; those now say Hermetic.

| Check | Result |
| --- | --- |
| `cargo test --locked --package hermetic-shell --package hermetic-engine --package hermetic-service-supervision` | Passed. Includes 16 real-PTY tests, 14 execution-engine tests, socket recovery, secure capture, disclosure, and release-flow checks. The login-Keychain test and long release measurements remained explicitly ignored. The first build exposed one unused-import warning, fixed before the remaining checks. |
| `cargo clippy --locked --package hermetic-shell --package hermetic-engine --package hermetic-service-supervision --all-targets -- -D warnings` | Passed after the import fix. |
| `cargo fmt --all --check`, `npm run format:check`, `git diff --check` | Passed. |
| `npm run tauri build -- --bundles app` | Passed on macOS after the cleanup. Produced `Hermetic.app` with bundle ID `com.hermetic.operator`, `hermetic-desktop`, `operator-bridge`, and `hermetic-mcp`. The built frontend has `<title>Hermetic</title>`. |
| `./scripts/test-tauri-supervision.sh` | Passed with a disposable fake-secret LaunchAgent: a run completed after frontend exit, a killed helper restarted, and an insecure agent configuration was rejected. |
| `sh ./scripts/test-tauri-managed-upgrade.sh` | Passed outside the repository sandbox: disposable fresh install, upgrade, deferral, rollback, tamper refusal, and repeat attachment. |
| `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-result-fixture.sh` | Passed outside the repository sandbox. The packaged disposable app connected to its service, showed Source and Active, rendered the live terminal, and loaded the completed attempt and paired client. The fixture exited cleanly. |
| `./scripts/package-tauri-macos-dmg.sh --app apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app` | Passed outside the repository sandbox after the final rebuild. The DMG checksum, image integrity, app, sidecars, background, and Finder layout template verified. |

Final local artifact: `.build/tauri-release/Hermetic-0.1.0-macos-arm64-20261204T102921Z.dmg`, SHA-256 `e206f52594e8e46350135be60f93d3ada4c899b5a05fe46145d1c83cfaf01e7d`. It is unsigned for distribution and unnotarized. The normal-account app and real Keychain path were not exercised in this pass; clean-account installation, signed helper identity, and other macOS targets remain release gates.
