# Tauri Run history list — 29 November 2026

The Run history tab caps its run list at five 44-pixel rows only when the selected runbook has more than five runs. The list scrolls independently; selected-run details remain below it. The Cleanup tab continues to use its separate uncapped list.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS. `sh -n scripts/run-tauri-result-fixture.sh` and `git diff --check` passed. The first sandboxed fixture launch could not register a temporary launch agent; an approved retry outside that restriction succeeded.

The disposable packaged `./scripts/run-tauri-result-fixture.sh --history` created seven synthetic run records for one version. In the app, Run history showed five rows and a vertical scrollbar. Scrolling revealed the final two rows; selecting the oldest visible run displayed its detail panel below the fixed-height list. The fixture was interrupted after observation (exit 130), removing its temporary root. No additional runbook steps were executed for this list check.

## First-row selection — 29 November 2026

Run history now selects its first row on tab entry. If runs arrive after entry, the displayed selection derives from the first available row; clicking another row still selects it until the next tab entry.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In a disposable packaged seven-run fixture, opening Run history immediately highlighted the first row and showed its matching details below the list. Selecting the second row changed the details. Leaving for Steps and reopening Run history selected the first row again. The fixture was interrupted after observation (exit 130), removing its temporary root. No additional runbook steps were executed for this check.

## Operator controls on Steps — 29 November 2026

Shared run observations now render Operator controls only in Steps. Run history keeps run state, attempts, output, results, and timeline, and shows **Open in Steps** for a nonterminal run. The terminal remains visible there but does not enable manual input. This does not yet make the entire Run history view passive: result disclosure and export remain available for a later UI slice.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In a disposable packaged result fixture with one active synthetic run, Run history showed its record and **Open in Steps** without the Operator controls section. The navigation opened that same run on Steps, where the Operator controls and Finish action remained visible. The fixture was interrupted after observation (exit 130), removing its temporary root. No new runbook commands were executed for this check.

## Terminal runs only in History — 29 November 2026

Steps now lists every prepared, active, or finishing run for the runbook, including runs tied to other immutable versions. Active and finishing runs appear before prepared runs. Run history lists only finished and interrupted runs; its selected detail is read-only state, attempts, retained output, and timeline. **Open in Steps** selects that exact run for result disclosure and export. Cleanup continues to list all runs because it plans against their actual dependencies.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In a packaged disposable result fixture with one active synthetic run and six additional prepared runs, Steps listed all seven, while Run history showed 0 and explained that nonterminal runs are on Steps. Choosing the active row exposed its Operator controls and live terminal. Finishing that run changed Run history to 1; its historical detail showed status, attempt, retained-output access, and timeline without live terminal or result actions. **Open in Steps** showed result disclosure and export for that finished run. A second packaged pass after correcting chooser priority showed the active run first and selected on Steps ahead of the six newer prepared runs. Both fixtures were interrupted (exit 130) and their temporary roots were removed. Only the fixture's known synthetic step executed; no normal-account runbook was touched.
