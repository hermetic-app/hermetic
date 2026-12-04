# Tauri Steps workflow validation

## Prepare button after Run again — 4 December 2026

Target: unsigned packaged arm64 macOS app with a disposable result fixture and fake secrets. The Steps form now disables Prepare Run whenever it has a selected run, including while the run snapshot loads, and the action handler also refuses a second preparation. After a finished run, Run again as new run clears that selection and enables preparation.

`npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In `HERMETIC_TAURI_SKIP_BUILD=1 ./scripts/run-tauri-result-fixture.sh`, the synthetic active run was finished, then Run again as new run was clicked. Prepare Run became enabled with the copied settings. After preparing, Prepare Run became disabled with the reason “This run is already prepared. Continue to approval below,” while Approve selected steps and run became enabled. The fixture was stopped with exit 130 and removed its temporary runtime. The second run was not approved or executed; the Rust service was unchanged.

## Active run banner removal — 2 December 2026

Target: unsigned packaged arm64 macOS app with a disposable result fixture and fake secrets. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

The fixture contained an active run. After opening Active and returning to Steps, the prepared/active run list showed that run as selected, and the right inspector showed its settings. The separate “Run … Active” banner was absent. The banner remains limited to finished or interrupted runs where it carries the Run again action; that terminal-run state was not exercised in this check. The fixture exited cleanly and removed its temporary runtime. No run lifecycle or Rust service behavior changed.

## Selected run settings in the inspector — 2 December 2026

Target: unsigned packaged arm64 macOS app with a disposable result fixture and fake secrets. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

For the fixture's selected run, the right inspector showed the exact run ID, status, environment revision, shell and observed version, working directory, timeout, private home, tool search paths, host passthrough names, host, and synthetic-disposable flag. The version ID remained in its existing inspector block and was not repeated in Run settings. The inline prepared-run settings block was absent from Prepare. Selecting a different version without a run removed the run-settings block. The fixture exited cleanly and removed its temporary runtime. No approval or Rust service behavior changed.

## Selection summary and approval placement — 2 December 2026

Target: unsigned packaged arm64 macOS app with a disposable result fixture and fake secrets. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

The prepared-run settings appeared ahead of the step cards. The single **Approve selected steps and run** button appeared at the bottom right of the Select steps section, with its disabled reason immediately below. On the unreviewed three-step fixture version, the right inspector showed 3 of 3 available steps selected and the whole-runbook note. Clearing the middle step changed the inspector to 2 of 3 and unchecked Select all. The selected count no longer appeared beside the checkbox or approval button. On an attempted-only run, the inspector showed 0 of 0 and approval remained disabled. The fixture app exited cleanly and its temporary runtime was removed. No approval was dispatched in this layout check; the existing exact-scope effect path was unchanged.

## Review, prepare, select, approve layout — 2 December 2026

Target: unsigned packaged arm64 macOS app with a disposable result fixture and temporary app home. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

The Steps tab displayed four sections in order: Review immutable version, Prepare run, Select steps, and Approve exact scope. On an unreviewed three-step version, all three checkboxes were selected by default. Clearing the middle step changed both the selection bar and approval summary from 3 to 2 selected, and cleared Select all. The disabled Approve button explained that the inspected version needed review. After marking that disposable version reviewed, Prepare explained that the initial working directory was missing, while Approve explained that a run must be prepared. On a run whose only step already had an attempt, the selection count showed 0 of 0 and Approve explained that no available steps remained. The fixture app was closed and its temporary data removed.

This check verified layout and guidance, not a new approval execution. The underlying review, preparation, and approval request code was unchanged.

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

## Attempted steps and a new run — 29 November 2026

Normal approval excludes steps with an attempt in the selected run. The engine permits retry of a failed step only in its failure pause. Steps now explains exhausted selection and offers **Prepare another run from this version**; finished and interrupted run controls offer **Run again as new run…**. Terminal runs display their lifecycle without the stale stored advancement label.

In a packaged `./scripts/run-tauri-result-fixture.sh` with a disposable app identity and synthetic one-step run, finishing the run left Steps at 0 of 0 available and showed the attempted-step explanation and new-run action. Choosing that action cleared the old run and restored 1 of 1 steps selected for a new preparation. No second run was prepared and no real runbook commands were executed. The fixture was interrupted (exit 130) and its temporary root was removed. `npm run format`, `npm run format:check`, and the packaged app build passed; `git diff --check` passed.

## Run again from Steps — 29 November 2026

Steps now selects the latest run of the inspected version when no run is explicitly selected. Its top summary offers **Run again as new run…** after finish or interruption, or **Start separate run…** while active. The action clears the old run, restores all step selections, copies the previous cwd, timeout, and private-home choices into the editable preparation form, and selects the same environment only if its revision is still current. Preparation and approval remain separate operator actions. The restart button was removed from Run history controls; their other active-run controls remain for a later UI slice.

In a disposable packaged result fixture, Steps displayed the synthetic active run immediately on opening the app, without opening Run history. After **Finish run**, the summary changed to **Run again as new run…**. Selecting it restored 1 of 1 available steps and removed the old run from Steps. Selecting the runbook again displayed the latest finished run on Steps. Run history showed the completed record without a restart button. A second packaged pass checked the copied settings in the preparation form. No new run was approved or executed. Both fixtures were interrupted (exit 130), removing their temporary roots. `npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.

## Active-run summary shortcut — 29 November 2026

The Steps summary for an active run retains its run ID and lifecycle but no longer shows **Start separate run…** or copy-settings guidance. The completed and interrupted states keep **Run again as new run…**. This is a UI-only change; the preparation form and Rust service contract are unchanged.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, Steps displayed the active synthetic run and its controls without a separate-run button. After **Finish run**, the summary displayed **Run again as new run…**. The fixture exited with code 130 and removed its temporary root. No second run was prepared or approved.

## Finished-run retained output in Steps — 29 November 2026

Steps now shows its live terminal during the run without a Retained output control. When **Finish run** closes the terminal, the lifecycle reaches `finished`, and `finished_at` is set, Steps mounts the same initially closed, paged Retained output disclosure as Run history. Run history retains its disclosure for finished and interrupted runs. The Steps-only 64 KiB tail control was removed. No backend capture or read contract changed.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged disposable result fixture, the active Steps view showed the live terminal and no Retained output control. After **Finish run**, the terminal was gone and the closed **Retained output · View capture** summary appeared. Opening it displayed all 184 retained bytes, including the known fixture line; closing it removed the output body. The fixture exited with code 130 and removed its temporary root. The final `finished_at` guard was rebuilt but not reopened in the fixture; its finished snapshot had a timestamp. An interrupted run was not exercised in this UI pass; the unchanged Run history disclosure remains available there.

## Run ending controls — 2 December 2026

The prior Steps UI offered **Terminate shell** and **Force kill** between steps, although both engine intents require a running attempt. **Finish run** was limited to awaiting approval and could fail at the shell controller after a nonzero step. The controls now offer Finish whenever an active run has no running attempt and its controller reports ready. A confirmed idle shell can finish after a failed step, leaving later steps unattempted. Manual input must be off. Terminate and Force kill appear only during an active attempt, with in-app confirmation dialogs. Terminate is labeled **Terminate foreground job** to match its SIGTERM target. A rejected idle termination or force kill request no longer records a misleading request event.

The full macOS execution engine test target passed, including a new two-step failure case that rejected idle termination without appending events, finished the run, and left the second step unattempted. In a packaged disposable result fixture, Finish completed an idle run. In a packaged disposable `--termination` observation fixture, the active-step controls and both confirmation dialogs appeared; Cancel left the step running. Confirmed SIGTERM was accepted but the fixture's waiting command remained running. Confirmed Force kill interrupted the run and closed the live terminal. Both fixtures were stopped and their temporary roots removed. The only commands executed were the fixtures' synthetic steps.

## Active tab after approval — 2 December 2026

The runbook tabs now place **Active** immediately after **Steps**. Steps retains review, step selection, preparation, approval, and the prepared/nonterminal run selector for later approvals. A successful approval response selects the approved run and opens Active; a rejected or unavailable response does not navigate. Active owns the selected run's controls, live terminal, attempts, timeline, disclosure/export, and retained output after Finish. Run history remains the terminal-run list with snapshot management. On app entry, Active can show an already active run without requiring a new approval.

`npm run format`, `npm run build`, and `npm run tauri build -- --bundles app` passed on arm64 macOS. In a packaged disposable `--approval` observation fixture, Active appeared after Steps. Reviewing and preparing stayed on Steps; approving the synthetic step opened Active automatically. It showed the run selector, succeeded attempt, Finish control, live terminal, event timeline, and result controls. Returning to Steps showed the review/approval form without a live terminal or Operator controls. Returning to Active and choosing Finish kept the completed run visible there, replaced the terminal with the closed Retained output disclosure, and added it to Run history. The fixture exited and removed its temporary root. No normal-account run was touched.

## Completed run handoff to Run History — 2 December 2026

When the run selected on Active reaches `finished` or `interrupted`, the UI moves to Run History and selects that run ID. The navigation is driven by the durable lifecycle from the existing observation poll, only while Active is open. Manually opening Run History continues to select its first row. The Rust lifecycle and history queries are unchanged.

`npm run format`, `npm run build`, and `npm run tauri build -- --bundles app` passed on arm64 macOS. In a packaged disposable result fixture, Active displayed the known synthetic run with its Finish control. Choosing Finish changed its lifecycle to `finished`; the UI opened Run History, showed the same run ID as the selected historical row, dropped the Active count to zero, and offered the closed Retained output disclosure and historical result controls. The fixture was stopped and its temporary root removed. This fixture had one historical row, so distinct-row selection among multiple completed runs was not exercised in the UI pass.
