# macOS Tauri read-only prototype validation

Date: 26 November 2026. Host: arm64 macOS development machine. This report covers a local unsigned prototype, not a release candidate or a new platform acceptance pass.

## Checks

| Procedure | Result |
| --- | --- |
| `npm ci --offline --no-audit --no-fund` in `apps/tauri`, then `npm run build` | Passed. Lockfile installed; TypeScript and Vite production frontend build passed. npm reported that optional `fsevents` install scripts were not allowed; the build still passed. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` | Passed for the macOS Tauri Rust shell and versioned operator client. |
| `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings` | Passed. |
| `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml -- --check`, `sh -n scripts/run-tauri-prototype.sh`, `git diff --check` | Passed after formatting. |
| `npm run tauri build -- --bundles app` | Passed. Produced a 9.63 MiB unsigned local `.app` under ignored `apps/tauri/src-tauri/target/release/bundle/macos/`. No signing, notarization, or clean-machine test. |
| Launch the bundle through `./scripts/run-tauri-prototype.sh --bundle` with the disposable fake-secret fixture; inspect through the macOS accessibility tree and screenshot | Passed. The window connected to the local operator service and displayed one project, one session, one runbook, two immutable versions, exact stored Markdown, version hashes, and three Rust-extracted executable steps. Switching to Changes showed the service-provided diff and the executable-command change. Switching versions updated the displayed source and metadata. |
| Launch the bundle without service environment paths | Passed failure presentation. The window displayed an unavailable-service state and a retry action, with no fabricated project data. |

## Limits

The prototype only exposes read requests. It does not exercise approval, execution, manual input, terminal rendering, disclosure, or retention through Tauri. The fixture contains no runs, so the run-history empty state was visible but populated history was not manually exercised. The earlier Rust operator socket integration test covers reconnect to a completed synthetic run; it is not a Tauri UI history test.

The service is started by a development launcher, not an installed supervisor. See [the backend roadmap](../future/tauri-operator-backend.md) before attempting live output or multi-window operator controls.
