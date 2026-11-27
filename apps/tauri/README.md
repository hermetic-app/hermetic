# Hermetic Tauri macOS prototype

This React/Tauri operator frontend uses the shared Rust operator service. It shows projects, sessions, runbooks, immutable source and diffs, extracted steps, version metadata, a reconnecting run view with paged events, a gated live terminal, and an on-demand retained-output tail. A separate **Review & approve** tab can mark the inspected version reviewed, prepare a run with visible settings, and approve selected steps or the whole runbook. Run history offers manual input and explicit run lifecycle actions. The **Environments** view can create, revise, duplicate, and confirm deletion of local environments without reading stored values. The Tauri Rust layer keeps the operator credential out of the webview and exposes narrow typed read and effect requests. Result disclosure remains outside this prototype.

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

To exercise the supervised service with a disposable synthetic fixture, use `./scripts/run-tauri-prototype.sh --supervised`. This builds a bundle containing `operator-bridge`; the Tauri Rust layer registers an on-demand per-user LaunchAgent under the temporary runtime root on first read. The service survives window exit, and the launcher removes this test agent and fixture when it stops. `./scripts/test-tauri-supervision.sh` checks run completion after frontend exit, launchd restart after a forced helper crash, and rejection of an insecure agent configuration.

A bundle launched without fixture environment variables uses the shared `~/Library/Application Support/Hermetic` root, starts or attaches to the same per-user helper as AppKit, and uses the normal macOS secure store. This normal installation path has not been validated on a clean machine. An older Tauri app-local root requires a deliberate data and service migration. The development launcher above still uses its independently started fixture service.

For a populated run-history fixture in two windows, run `./scripts/run-tauri-observation-fixture.sh` from the repository root after `npm ci`. It builds the unsigned app, creates a disposable synthetic run, opens two Tauri processes against one supervised helper, and removes the temporary service after both windows close. Select **Run history** and then the run to inspect its current state, attempts, numbered events, and live terminal. The terminal reads bounded masked frames; after a gap it clears and resumes from new output with a persistent partial-view warning. **Show last 64 KiB** loads a neutral-text tail from encrypted capture, including after the run ends. The terminal accepts keyboard and paste only when the service-confirmed manual gate is on; link activation and terminal-generated protocol replies remain disabled. `./scripts/run-tauri-observation-fixture.sh --stress` uses a smaller ring only in the fake-secret fixture to exercise an eviction and synthetic control sequences. See [run-view validation](../../docs/validation/tauri-run-observations.md), [terminal validation](../../docs/validation/tauri-read-only-terminal.md), and [retained-output validation](../../docs/validation/tauri-retained-terminal-hardening.md).

For environment editing, run `./scripts/run-tauri-environment-fixture.sh` from the repository root. It builds the unsigned bundle, creates a disposable fake-secret project, and opens one window. Choose **Environments** in the sidebar. Saving an edit creates a new immutable revision; existing entries can keep their current values without exposing them. Deletion requires dependency inspection and a separate confirmation. See [environment validation](../../docs/validation/tauri-environment-editing.md).

For the manual-input and lifecycle fixture, run `./scripts/run-tauri-manual-fixture.sh`. It prepares an interactive synthetic step, a deliberate failed step, and a final step under a disposable supervised service. The gate, resume, retry/continue/skip, and Finish controls are in **Run history**. Intent and retry requests keep a nonsecret pending key for uncertain-reply recovery; keyboard and paste bytes are never saved in webview storage or retried automatically. See [ADR 0019](../../docs/decisions/0019-tauri-manual-input-lifecycle.md) and [validation](../../docs/validation/tauri-manual-lifecycle.md).

`./scripts/run-tauri-observation-fixture.sh --approval` instead opens two windows on an unreviewed disposable version. Inspect Source and Steps, use **Review & approve**, and enter the printed temporary fixture directory as the initial working directory. The UI stores each pending effect key and exact request in local webview storage before sending it. A lost reply can be retried with the same key; an uncertain receipt requires durable-state inspection before clearing it. The Rust service checks the displayed source and ordered step hashes for review/preparation, and the displayed run settings plus revision for approval. See [approval validation](../../docs/validation/tauri-review-approval.md).

For an independently started service, set `HERMETIC_OPERATOR_SOCKET` and `HERMETIC_OPERATOR_CREDENTIAL_FILE` to owner-only local paths before `npm run tauri dev`. The operator credential must remain in the Rust process environment and private file; the frontend receives only results from the narrow typed command allowlists. See [the socket protocol](../../docs/operator-service-prototype.md).

`npm run build` checks TypeScript and builds the frontend. `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked` checks the Tauri Rust shell from the repository root. Dependencies are pinned in `package-lock.json` and `src-tauri/Cargo.lock`.

This is not a beta build. Tauri is the sole planned release frontend; the local unsigned bundle and on-demand LaunchAgent still need the remaining operator workflows, signing, notarization, and clean-machine validation. AppKit remains a macOS reference client on the same supervised helper; see [ADR 0018](../../docs/decisions/0018-tauri-release-appkit-reference.md) and [reference-client validation](../../docs/validation/appkit-supervised-reference.md). Upgrade procedures become necessary once beta users hold real data. [The backend roadmap](../../docs/future/tauri-operator-backend.md) lists the remaining work.
