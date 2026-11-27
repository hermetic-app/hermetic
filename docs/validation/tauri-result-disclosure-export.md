# Tauri result disclosure and export validation

Date: 27 November 2026. Target: arm64 macOS development host. `./scripts/run-tauri-result-fixture.sh` built the packaged Tauri app, started a disposable fake-secret supervised service, paired a synthetic client, and ran a harmless one-step shell command.

| Check | Result |
| --- | --- |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite build. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` and Tauri Clippy with `--all-targets -- -D warnings` | Passed typed Rust adapter checks. |
| `cargo test -p hermetic-engine --test disclosure_retention --locked` | Passed 2 tests, including fixed step and bundle payloads, other-client isolation, revocation, masking, export safety, and cleanup boundaries. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 tests for authenticated socket behavior and durable effect receipts. |
| Packaged result fixture and UI inspection | Passed. The completed attempt and project-granted client appeared in Tauri. The exact sanitized step preview showed destination, payload, and hash. Release produced a snapshot ID and available list entry; explicit revocation changed the entry to revoked. The run export preview displayed complete Markdown and SHA-256, and writing a new file succeeded. On-disk SHA-256 equalled the preview hash; file mode was `0600`. The fixture and temporary root exited cleanly. |
| `cargo fmt --all -- --check`, shell syntax, `git diff --check` | Passed. |

The first fixture waited for the run to become `finished`, but the one-step run remained active awaiting a further operator decision after its completed attempt. The fixture was corrected to wait for the completed attempt, which is the disclosure prerequisite. The first fixture removed its temporary root after that assertion failed; the corrected packaged fixture passed.

Limits: the UI fixture released only one complete attempt. It did not exercise an excerpt, bundle, stale preview, competing client, lost reply/reload, or export overwrite in the packaged UI. Existing engine tests cover bundle scope, client isolation, stale export hashes, and overwrite refusal. The fixture used fake secrets and a pre-paired client. Tauri still needs client pairing and a native destination picker for a standalone release workflow; real Keychain, clean-machine packaging, and confirmed retention remain open. This is not a beta release.
