# Tauri Run history list — 29 November 2026

The Run history tab caps its run list at five 44-pixel rows only when the selected runbook has more than five runs. The list scrolls independently; selected-run details remain below it. The Cleanup tab continues to use its separate uncapped list.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed from `apps/tauri` on arm64 macOS. `sh -n scripts/run-tauri-result-fixture.sh` and `git diff --check` passed. The first sandboxed fixture launch could not register a temporary launch agent; an approved retry outside that restriction succeeded.

The disposable packaged `./scripts/run-tauri-result-fixture.sh --history` created seven synthetic run records for one version. In the app, Run history showed five rows and a vertical scrollbar. Scrolling revealed the final two rows; selecting the oldest visible run displayed its detail panel below the fixed-height list. The fixture was interrupted after observation (exit 130), removing its temporary root. No additional runbook steps were executed for this list check.

## First-row selection — 29 November 2026

Run history now selects its first row on tab entry. If runs arrive after entry, the displayed selection derives from the first available row; clicking another row still selects it until the next tab entry.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In a disposable packaged seven-run fixture, opening Run history immediately highlighted the first row and showed its matching details below the list. Selecting the second row changed the details. Leaving for Steps and reopening Run history selected the first row again. The fixture was interrupted after observation (exit 130), removing its temporary root. No additional runbook steps were executed for this check.
