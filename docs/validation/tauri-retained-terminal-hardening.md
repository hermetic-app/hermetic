# Tauri retained terminal hardening validation

Date: 26 November 2026. Target: arm64 macOS development host, unsigned local bundle, disposable fake-secret operator service and synthetic run.

| Procedure | Result |
| --- | --- |
| `npm run build` in `apps/tauri`; `cargo check -p hermetic-engine --locked`; `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | Passed TypeScript, Vite, engine, and Tauri Rust compilation. |
| `cargo test -p hermetic-engine --test secure_capture --locked` | Passed 8 tests. New assertions cover a tail crossing an encrypted chunk boundary, known-value masking, and visible control escapes. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed authenticated socket regression. |
| `./scripts/run-tauri-observation-fixture.sh --stress`, bundled app inspection, and a synthetic `finish` intent | Passed with a fake-secret 64 KiB live ring. The service reported an eviction gap. The live xterm showed a persistent partial-view warning and resumed with new bytes. It displayed an OSC 8 hyperlink label and literal `<script>` text without navigation or HTML execution. The retained panel showed a truncation notice, visible `\u{001B}`/`\u{0007}` escapes, and literal HTML text. After the service finished the run, the live emulator disappeared and the retained panel remained. Two app windows were closed; the fixture exited 0 and removed its temporary service. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings`; `cargo clippy -p hermetic-engine --locked -- -D warnings -A clippy::collapsible-if -A clippy::needless-pass-by-value -A clippy::unused-self -A clippy::too-many-lines`; `sh -n scripts/run-tauri-observation-fixture.sh`; `cargo fmt --all -- --check`; `git diff --check` | Passed after correcting new lint findings. The four engine allowances cover existing unrelated warnings. |

The first attempt to emit 9 MiB without pacing closed a service socket response under load, so it did not validate the UI. A paced attempt with the production 8 MiB ring kept the helper running but did not reach eviction within 45 seconds; the PTY/capture path was too slow for that fixture. The reduced-ring run exercised the same production eviction code and UI reset logic, not sustained full-capacity throughput. No production multi-window fairness, resize negotiation, link-click behavior, signing, clean-machine installation, or other-platform validation is claimed. Known-value masking is best effort and cannot guarantee removal of arbitrary secret output.
