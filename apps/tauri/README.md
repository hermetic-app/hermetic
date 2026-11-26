# Hermetic Tauri macOS prototype

This is a read-only React/Tauri operator frontend over the shared Rust operator service. It shows projects, sessions, runbooks, immutable source and diffs, extracted steps, version metadata, and run history. The Tauri Rust layer keeps the operator credential out of the webview and exposes only eight read requests. It does not approve or execute runs, edit environments, disclose results, send terminal input, or render live output.

## Local synthetic fixture

On the tested macOS development host, from the repository root:

```sh
cd apps/tauri
npm ci
cd ../..
./scripts/run-tauri-prototype.sh
```

The launcher builds the existing Rust bridge, creates a disposable synthetic fixture under `/private/tmp`, starts an operator socket with fake secrets, and opens the Tauri development window. Closing the launcher stops that fixture service and deletes its temporary data. It does not open the user's normal Hermetic database or Keychain.

For an unsigned local `.app` instead of the development window, use `./scripts/run-tauri-prototype.sh --bundle` from the repository root after `npm ci`. The bundle is kept under ignored `apps/tauri/src-tauri/target/release/bundle/macos/` and is still a development artifact.

For an independently started service, set `HERMETIC_OPERATOR_SOCKET` and `HERMETIC_OPERATOR_CREDENTIAL_FILE` to owner-only local paths before `npm run tauri dev`. The operator credential must remain in the Rust process environment and private file; the frontend receives only results from the read-only command allowlist. See [the socket protocol](../../docs/operator-service-prototype.md).

`npm run build` checks TypeScript and builds the frontend. `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` checks the Tauri Rust shell from the repository root. Dependencies are pinned in `package-lock.json` and `src-tauri/Cargo.lock`.

This is not a beta build. It is not supervised, bundled, signed, notarized, or tested on a clean Mac. [The backend roadmap](../../docs/future/tauri-operator-backend.md) lists the work required for live xterm.js output and operator controls.
