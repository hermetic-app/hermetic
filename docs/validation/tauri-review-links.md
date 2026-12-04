# Tauri review-link validation

Date: 4 December 2026. Target: unsigned arm64 macOS `Hermetic.app` built locally, with disposable app identities and the synthetic result fixture. No personal runbooks or credentials were used.

The MCP `submit_runbook` response already emits `hermetic://review/version/<version-id>`. Tauri now registers the `hermetic` scheme in the bundled app. The frontend accepts that exact form and the single-slash `hermetic:/review/version/<version-id>` form, validates a UUID path without query or fragment, resolves the version through existing operator reads, and opens its runbook's Source view. The link does not review, prepare, approve, or run anything. The Rust app brings its existing window forward when another URL arrives. The Linux build also registers a single-instance handler to forward installed-app links; its package behavior was not tested in this macOS pass.

## Checks

| Check | Result |
| --- | --- |
| `npm run format`, `npm run format:check`, `npm run build` from `apps/tauri` | Passed; TypeScript and Vite built. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml` from repository root | Passed on arm64 macOS with Tauri deep-link 2.6.3. |
| `npm run tauri build -- --bundles app` from `apps/tauri` | Passed; rebuilt unsigned `Hermetic.app`. |
| Inspect `CFBundleURLTypes` in bundled `Info.plist` | `hermetic` scheme present. |
| Node assertions against `reviewVersionId` | Canonical and single-slash links accepted; wrong scheme/host, malformed UUID, extra path, and query rejected. |
| Running app: `open -a <disposable fixture app> hermetic://review/version/<synthetic prior version>` | Passed; the selected version changed from fixture v3 to v2, Source displayed v2, and its review action remained available. |
| Cold app: `open -a <separate disposable app identity> hermetic://review/version/<synthetic prior version>` | Passed; first window opened directly on v2 Source, not the fixture's v3 head. |
| Malformed link sent to running fixture | Passed; the existing selection stayed put and the app displayed an invalid review-link message. |
| `git diff --check` | Passed. |

The result fixture was stopped with exit 130 after the checks; both disposable app processes were closed and its temporary runtime was removed. The cold test used an explicit `open -a` app path, so it proves bundled URL delivery and startup handling without asserting which app macOS would choose as the default handler in an account with multiple Hermetic copies. On macOS, the installed app in `/Applications` is the supported registration path. Linux and Windows URL delivery and a signed clean-account installation were not tested here.
