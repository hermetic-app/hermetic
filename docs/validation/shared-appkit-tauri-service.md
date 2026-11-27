# Shared AppKit and Tauri service validation

Date: 27 November 2026. Host: arm64 macOS development machine. All UI checks used one disposable fake-secret root under `/private/tmp`; no normal Hermetic data or Keychain item was used.

| Check | Result |
| --- | --- |
| `./scripts/build-macos.sh`; `npm run tauri build -- --bundles app` | Both frontends built with the shared Rust supervision crate and bundled helper. |
| `cargo test -p hermetic-engine --test operator_socket --locked`; engine/supervision and Tauri Clippy | Passed. The socket tests cover lost replies, duplicate/conflicting keys, pending receipts after restart, stale run revisions, and concurrent reads/effects. |
| `./scripts/smoke-macos.sh` | Passed foundation smoke, 24 Swift state tests, and legacy stdio bridge smoke. |
| `./scripts/test-tauri-supervision.sh` | Passed run completion after frontend exit, helper restart after a forced crash, and insecure plist rejection. The fixture confirmed the MCP socket exists beside the operator socket and rejects an insecure plist even while its service socket is reachable. |
| `run-tauri-observation-fixture.sh --approval` with two Tauri windows plus the rebuilt AppKit bundle pointed at the same root | AppKit displayed the same immutable fixture version. AppKit marked it reviewed and Tauri saw the review after refresh. Tauri prepared run `70a0720f…` at revision 0; AppKit selected that same run and displayed its version, environment, cwd, shell, and one-step scope in an approval dialog. AppKit approved it; Tauri refreshed to the same run at revision 4, active. AppKit chose “Quit; Keep Runs Running”; its process exited while the run remained active in the service. Both Tauri windows then closed, and the disposable launcher exited 0 and removed its service. |

The GUI checks prove a sequential cross-frontend handoff through one helper. They do not prove a simultaneous click race, AppKit journal recovery after an injected lost reply, or AppKit terminal input and MCP pairing through the supervised helper. The existing Rust socket tests cover competing approval revisions and receipt replay at the service boundary; frontend-specific fault injection and a native terminal/pairing pass remain useful before beta. The UI fixture used an unsigned local bundle and fake secrets. Normal-root migration from an older AppKit stdio child or Tauri app-local service, real Keychain provisioning, login persistence, clean-machine installation, signing, and notarization remain open. See [ADR 0017](../decisions/0017-shared-appkit-operator-service.md).
