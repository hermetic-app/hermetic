# Tauri Steps workflow validation

Date: 28 November 2026. Target: unsigned arm64 macOS bundle on the development host. All UI actions used disposable `--approval` fixtures with fake secrets and temporary data under `/private/tmp`.

| Procedure | Result |
| --- | --- |
| `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app` from `apps/tauri` | Passed. TypeScript, Vite, and the packaged macOS app built. |
| `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run` | Passed 1 test. The service rejected a stale review binding and accepted the exact inspected version before run preparation and approval. |
| `./scripts/run-tauri-observation-fixture.sh --approval`, packaged UI | Steps opened as the first runbook tab. With the one-step version, Select all checked its step; clearing the individual checkbox cleared Select all; the approval button stayed disabled before run preparation. |
| Same fixture, packaged UI | After marking the exact version reviewed and entering the fixture cwd, Prepare run created a run. **Approve selected steps and run** dispatched the selected step. The Steps tab showed the active run and then its awaiting-approval state. **Finish run** completed it without opening Run history, and the exact result disclosure/export controls appeared with the succeeded attempt available to select. |
| New `--approval` fixture, packaged UI, three-step prior version | Select all checked all three step cards and showed 3 of 3 selected. Clearing only the middle card left 2 of 3 selected and cleared Select all. |
| `git diff --check` | Passed. |

The fixture runs were intentionally interrupted after the UI observations (exit 130) to close both windows; their temporary roots were removed. The fixture did not contain an eligible paired MCP client, so a disclosure snapshot was not actually previewed or released in this pass. The Steps tab reuses the existing `ResultControls` preview-and-release path, whose client-bound behavior is covered by [result disclosure validation](tauri-result-disclosure-export.md). Failed runs, retries, and manual input continue through Run history.

## Default selection — 28 November 2026

After changing the Steps tab's initial selection, `npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed again. A new packaged `./scripts/run-tauri-observation-fixture.sh --approval` opened with Select all checked and 1 of 1 steps selected. Choosing the three-step prior version opened with Select all checked and 3 of 3 selected. The approval action remained disabled until the version was reviewed and a run was prepared. The fixture was intentionally interrupted after this read-only check (exit 130), and its temporary root was removed.

## Private home default — 28 November 2026

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. In a packaged `./scripts/run-tauri-observation-fixture.sh --approval`, Private home opened unchecked. After marking the synthetic version reviewed and preparing a run with the fixture cwd, the exact run settings showed `private home false`. The fixture was interrupted (exit 130) and its temporary root was removed.

## Single Steps approval flow — 28 November 2026

The Rust engine resolves `all` to every version step ID in document order. The Steps form now sends that scope when all version steps are selected before any attempt; after attempts it approves only selected remaining steps. The Review & approve tab and its separate approval form were removed.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed after the final edit. In a packaged `./scripts/run-tauri-observation-fixture.sh --approval`, the tab list showed Steps, Source, Changes, Run history, and Cleanup. Selecting a prior three-step version showed 3 of 3 selected. After review, preparation, and approval, the disposable SQLite approval had `scope=all` and ordered step IDs `["inspect","state","verify"]`. A first Restart check exposed the old run's exhausted selection, so Restart was changed to clear the selected run. In a second freshly built fixture, Restart opened Steps with Select all checked and 1 of 1 steps available for a new preparation. Both fixtures were deliberately interrupted (exit 130) and their temporary roots were removed; `git diff --check` passed.

## Live run in Steps — 28 November 2026

The Steps tab now mounts the same supervised run observation component used by Run history as soon as its selected run becomes active. It includes the live xterm view, service-confirmed manual-input gate, lifecycle controls, attempts, retained-output tail, result disclosure and export, and event timeline. The prior Steps-only Finish button and Run history link were removed, so controls use one durable snapshot and idempotent effect path.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed. The observation fixture now copies the packaged app under a distinct temporary bundle identity so UI inspection cannot attach to the normal-account app. In a packaged `./scripts/run-tauri-observation-fixture.sh --approval`, review and preparation occurred in Steps. Approval started the synthetic run; Steps showed the manual-input gate, Finish, Restart, Terminate, Force kill, attempts, and live terminal. The terminal visibly rendered `started` and `finished`. Finish completed the run without opening Run history, replaced the terminal with the retained-output notice, and kept disclosure/export in Steps. The fixture was interrupted after verification (exit 130), removing its temporary app and runtime root. The fixture had no paired client, so no snapshot release was attempted.
