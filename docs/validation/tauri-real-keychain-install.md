# Packaged Tauri real-Keychain fixture validation

Date: 27 November 2026. Target: arm64 macOS development host. The app bundle was locally built and unsigned. The runtime root was newly created under `/private/tmp`; the login Keychain was the host's existing one.

| Check | Observation |
| --- | --- |
| `./scripts/run-tauri-keychain-fixture.sh` | Built the packaged `.app` and bundled helper. The first sandboxed GUI launch aborted, so the host GUI run was repeated outside the sandbox with `HERMETIC_TAURI_SKIP_BUILD=1`. |
| Private fixture install | Root, IPC directory, and helper directory were owner mode `0700`; LaunchAgent and operator credential were `0600`; the installed helper was `0700`. The Unix socket existed. LaunchAgent arguments contained the derived fixture Keychain service and no fake-secret flag. |
| Real Keychain and encrypted run | A first service launch provisioned the fixture master item; the final fixture rerun asserted its exact service/account item exists in Keychain. A synthetic, approved one-step run exited 0. Its retained encrypted capture decrypted to `keychain fixture output`. |
| Supervised restart | `launchctl kill SIGKILL` stopped the helper. The supervisor recovered it; the same retained transcript decrypted and a separate run prepared using the existing environment revision. |
| Cleanup | Fixture root and its exact derived `hermetic.master.v1` Keychain item were absent after exit. The normal `com.hermetic.operator` service was not targeted. |
| UI | In an earlier packaged window, the finished run displayed a healthy capture and a succeeded attempt. During polling, duplicate retained-output cards accumulated. Two sibling components had the same React key; that duplicate key was removed and `npm run build` passed. A second visual check attached to the host's normal service configuration, so the card fix is not claimed as visually verified. |
| Code checks | `npm run build` in `apps/tauri`, `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`, Tauri Clippy with `--all-targets -- -D warnings`, `cargo test -p hermetic-engine --test operator_socket --locked` (2 tests), `cargo fmt --all -- --check`, fixture shell/Python syntax, and `git diff --check` passed. |

The fixture was rerun after explicitly setting the disposable socket and credential paths for the packaged window; the helper and Keychain checks passed again. The computer-use app binding still opened a window against the host's normal service configuration, so the window was not used to judge the isolated root. A final rerun also passed the direct Keychain-item assertion. The fixture process was interrupted in both reruns and exact-item/root cleanup was verified afterward.

Limits: this is a fresh disposable runtime on a development Mac, not a fresh user account or clean target. It does not establish Gatekeeper behavior, signing, notarization, installation or upgrade from a prior version, Keychain prompt behavior on another account, or x86_64 and older-runtime support. The retained-output UI fix needs a fixture-bound visual recheck.
