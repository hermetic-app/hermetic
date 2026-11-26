# macOS Tauri service supervision validation

Date: 26 November 2026. Host: arm64 macOS development machine. This report covers a local unsigned Tauri prototype and a disposable fake-secret service root under `/private/tmp`.

## Checks

| Procedure | Result |
| --- | --- |
| `npm run tauri build -- --bundles app` in `apps/tauri` | Passed. The unsigned 14.72 MiB `.app` contains the Tauri executable and `operator-bridge` helper under `Contents/MacOS`. |
| `./scripts/test-tauri-supervision.sh` | Passed. A Tauri CLI process bootstrapped the LaunchAgent and exited. A synthetic approved one-second step completed with no frontend or socket client connected; a new client read its durable result. After `launchctl kill SIGKILL`, launchd restarted the service and a new Tauri CLI process reattached. After bootout, a world-readable agent plist was rejected. |
| `./scripts/run-tauri-prototype.sh --supervised` and macOS accessibility inspection | Passed. The bundled window displayed “Local service connected,” a synthetic project/session/runbook, two versions, and exact stored Markdown through the supervised helper. Launcher cleanup removed the temporary LaunchAgent. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings` | Passed for the Tauri Rust shell and lifecycle code. |

## Limits

The test uses a temporary runtime root and fake secrets. It does not validate the normal app-local data directory, Keychain provisioning, a signed or notarized install, login persistence, or service upgrade across bundle versions. The LaunchAgent is registered on first use for the current login session. Its stable installed helper path is deliberately not replaced while loaded. An existing agent plist with different contents fails closed until an explicit upgrade procedure is implemented.

The Tauri interface remains read-only. AppKit still uses its stdio child. Event/output cursors, multi-client fairness, operator actions, and live xterm.js remain open. See [ADR 0011](../decisions/0011-macos-supervised-operator.md) and the [backend roadmap](../future/tauri-operator-backend.md).
