# Tauri IPC, manual-input, and disclosure fault validation

Date: 27 November 2026. Target: arm64 macOS development host. Both modes used the unsigned packaged Tauri app, a disposable local operator socket, and fake secrets.

| Check | Result |
| --- | --- |
| `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-fault-fixture.sh --ui-reply-loss` | Passed after correcting the fixture's fake-secret runtime-root environment. In the first packaged window, **Preview dependencies** committed a plan at the service but received the injected adapter error. The UI showed an unresolved request and disabled new planning. After closing and reopening, the pending request remained. **Retry same request** restored the exact plan from the original key. **Keep everything** cancelled the preview; refreshed pressure still showed 191 transcript bytes. The fixture removed its root on exit. |
| `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-fault-fixture.sh` | Passed. Two packaged windows remained open while authenticated socket clients generated competing effects. A release racing client revocation produced one snapshot with the previewed hash and destination; further preview for the revoked client was denied. Two manual-gate requests from the same revision produced one winner. One input raced gate closure; subsequent off-gate input was rejected and no more than that one in-gate input was written. The existing approval, cleanup, receipt, and confirmed-job restart assertions also passed. Both windows refreshed to three durable runs after restart. The fixture removed its root after they closed. |
| `npm run build` in `apps/tauri` through the packaged build; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`; Tauri Clippy with `--all-targets -- -D warnings` | Passed. |
| `cargo test -p hermetic-engine --test operator_socket --locked` and `cargo test -p hermetic-engine --test disclosure_retention --locked` | Passed 2 tests each. |
| `cargo fmt --all -- --check`, shell syntax, Python AST syntax, and `git diff --check` | Passed. |

The first manual-race placement attempted to prepare a new run after a fake-secret service restart and failed decryption. The fixture now completes the manual race before the deliberate restart; this does not establish real Keychain restart behavior. The first UI reply-drop attempt omitted the runtime-root variable required by `fake_secrets_requested`, so it returned a normal plan. The corrected fixture produced and recovered the intended pending UI state.

Limits: the release and manual races were generated through two authenticated socket clients while packaged windows were open, not simultaneous UI clicks. The dropped reply was injected after a successful Tauri adapter service call, rather than by crashing the webview at an arbitrary instruction. The UI path exercised a read-only plan, not a destructive confirmation. Clean installation, real Keychain, signing, and other platforms remain open.
