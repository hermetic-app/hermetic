# Tauri MCP client management validation

Date: 27 November 2026. Target: arm64 macOS development host. The UI fixture used `./scripts/run-tauri-environment-fixture.sh` with a disposable fake-secret supervised service and synthetic project. It was removed when the window closed.

| Check | Result |
| --- | --- |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite build. |
| `./scripts/prepare-tauri-helper.sh` and packaged app build | Passed. The app's `Contents/MacOS` contained executable `operator-bridge`, `hermetic-mcp`, and the Tauri host. The first Tauri Rust check correctly failed while the new sidecar was absent; preparation then built it and the check passed. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and Tauri Clippy with `--all-targets -- -D warnings` | Passed. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests. The extended socket test pairs a client, verifies setup paths contain no credential bytes, saves an empty grant set, revokes the client, confirms the file is removed, and rejects setup for the revoked client. |
| `cargo test -p hermetic-mcp --test round_trip --locked` | Passed 2 official-SDK client tests for submission/reconnect/idempotent retry and cancellation independence. |
| Packaged Tauri UI and bundled MCP bridge | Passed. Paired a synthetic client to the fixture project. The displayed configuration contained only paths; its credential file had mode `0600`. Removing the grant yielded zero projects through the bundled MCP stdio bridge. Restoring it yielded one project. Revocation removed the client from the active UI list and removed its managed credential file. |
| `cargo fmt --all -- --check`, helper shell syntax, `git diff --check` | Passed. |

The first shell-side MCP probe was denied access to the temporary socket by the managed sandbox; an approved disposable probe completed the read-only round trip. No credential contents were printed. The fixture cleanup exited successfully.

Limits: the UI fixture used a synthetic project and fake secrets. It did not install the displayed JSON in an external MCP host, test two competing client-management windows or a lost response, or validate a clean signed installation and real Keychain. The bundled MCP helper was exercised directly over stdio; the existing official-SDK integration test covers broader tool behavior. This is not a beta release.
