# Tauri review-link validation

## Fresh submission in an already-open app — 4 December 2026

Target: rebuilt unsigned arm64 macOS `Hermetic.app` with a disposable fake-secret result fixture. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

The app opened on synthetic version v3 and showed three versions. A new synthetic v4 was submitted directly through the disposable service while the app remained open; its navigation still showed three versions. Opening `hermetic://review/version/<new-v4-id>` with `open -a <disposable fixture app>` selected v4, refreshed the version list to four entries, showed v4 Source and its review action, and displayed no not-found message. The link resolver now reads the fresh project, session, runbook, and version lists before it selects the target and triggers the regular view refresh. The fixture was stopped with exit 130 and removed its temporary runtime. This checked a new version in an existing runbook; a newly created runbook in another project was not exercised in this pass.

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
