# Tauri read-only terminal validation

Date: 26 November 2026. Host: arm64 macOS development machine. The app and service used a disposable fake-secret fixture under `/private/tmp`.

| Procedure | Result |
| --- | --- |
| `npm view @xterm/xterm version`, then `npm install --save-exact @xterm/xterm@6.0.0` | Pinned xterm.js 6.0.0 and updated the npm lockfile. The registry lookup required approved network access. |
| `node --experimental-strip-types --test scripts/test-tauri-terminal-recovery.mjs` | Passed 3 cursor-plan cases: contiguous append, eviction reset to tail, and changed/missing stream rejection. |
| `npm run build` in `apps/tauri` | Passed TypeScript and Vite. The terminal code and CSS are lazily built as a separate chunk. |
| `cargo test -p hermetic-engine observation::tests::clients_read_independently_and_eviction_is_explicit --locked` and `cargo test -p hermetic-engine --test operator_socket --locked` | Passed, including the page's latest-sequence marker and existing two-client behavior. |
| `./scripts/run-tauri-observation-fixture.sh`, then open the synthetic run in the bundled Tauri window | Passed. The read-only xterm view displayed the script output (`started`, `finished`) while the durable event timeline remained separate. The local unsigned bundle was 15.00 MiB. |
| Focus the terminal accessibility text area and type a harmless `READ_ONLY_CHECK` marker | Passed for this fixture. The marker did not appear in the emulator, and no input/effect command is exposed through Tauri. |
| Rebuild and inspect after extracting the cursor plan | Passed. The lazy terminal chunk rendered the same synthetic output and reported “Live · read only.” The final local unsigned bundle was 14.97 MiB. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings`; engine Clippy with the four previously recorded baseline allowances; `cargo fmt --all -- --check`; `git diff --check` | Passed. The engine allowances are `collapsible-if`, `needless-pass-by-value`, `unused-self`, and `too-many-lines` in unchanged code. |

The UI was not forced through an 8 MiB eviction; the pure recovery-plan test and Rust ring test cover the gap decision. A changed-stream UI path, full-screen terminal dimensions, high-rate backpressure, malicious control-sequence behavior, secret masking effectiveness, input, resize, and historical transcript rendering were not validated here. This is an unsigned read-only prototype, not a release claim.
