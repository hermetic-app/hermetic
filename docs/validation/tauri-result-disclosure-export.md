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

## Full-attempt selection — 29 November 2026

Tauri disclosure no longer offers start/end byte inputs. It sends null offsets for each selected completed attempt, so the engine selects its entire available capture. The backend retains explicit-range support for other operator frontends and retains the one MiB per-selection and two MiB snapshot limits; it rejects an oversized full capture rather than silently truncating it. The UI states this limit before preview, and the service's size error now refers to selected attempt output.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed for the UI change. In the packaged, isolated result fixture, the selected attempt showed no byte inputs. Its preview reported `complete: true` and matching `selected_raw_range` and `available_attempt_range` (`18..164`); releasing it created an available client-bound step snapshot. The fixture was interrupted and its temporary app and runtime root removed. The final service error-wording edit was rebuilt and checked separately; the packaged UI was not reopened after that text-only backend change.
