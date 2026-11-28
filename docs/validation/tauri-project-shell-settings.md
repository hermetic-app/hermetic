# Tauri project Shell settings validation

Date: 28 November 2026. Target: unsigned arm64 macOS bundle and disposable fake-secret service.

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo check -p hermetic-engine -p hermetic-agent` | Passed. |
| `cargo test -p hermetic-engine project_shell_settings_tests --lib` | Passed. Project settings persisted at revision 1, a second project remained at revision 0, and stale revision and reserved-name updates were rejected. |
| `cargo test -p hermetic-engine --test operator_socket` | Passed 2 socket tests, including receipt recovery and authenticated preparation/approval. |
| `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app` from `apps/tauri` | Passed. TypeScript, Vite, Rust shell, and macOS app bundle built. |
| `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-observation-fixture.sh --approval` | The packaged app showed **Shell settings** under Project settings. The empty fields showed `/opt/homebrew/bin` and `/usr/local/bin` for paths, and `SDKROOT` and `DEVELOPER_DIR` for names. Saved the disposable fixture directory and `SDKROOT`; Steps then displayed both saved entries. After review and preparation, the exact run settings showed the same tool path and host name. The editor was absent from preparation. |
| `git diff --check` | Passed. |

The fixture was deliberately interrupted (exit 130), and its temporary root was removed. The UI did not exercise a concurrent stale revision; the Rust test covers stale settings updates, while the service preparation path compares the expected revision before copying settings. No real host variable value was displayed or recorded.
