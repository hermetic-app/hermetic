# Combined Source review — 2 December 2026

Target: unsigned packaged arm64 macOS Tauri app, synthetic result fixture, fake secrets, and a disposable app home. No normal-account run or Keychain item was changed.

The runbook tabs are Source, Steps, Active, Run history, and Cleanup. Selecting the runbook opens Source. Its toolbar switches between Current source and Changes from parent; the review action sits at the top right. The right inspector retains its review state and shortcut. Steps keeps review gating for Prepare and Approve without repeating the review status.

## Steps review status removal — 2 December 2026

After removing the duplicate Steps status panel, `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In a packaged disposable result fixture, Steps began with “1. Prepare run” and had no review-status panel or Open Source button. The right inspector still showed the exact version's reviewed state. The fixture exited cleanly. This supersedes the earlier Steps-status observation below; the review gate remains in Prepare and Approve.

Validation:

1. `npm run format`, `npm run format:check`, `npm run build`, `npm run tauri build -- --bundles app`, and `git diff --check` passed.
2. The packaged fixture opened on Current source for its selected runbook. Switching to Changes from parent showed the existing unified diff and identified executable command changes.
3. Selecting another version while Changes was open returned to Current source. The first version's Changes view displayed “This is the first version of the runbook.”
4. The Source toolbar marked an unreviewed fixture version reviewed. The version pill and inspector updated, and Steps showed “Version reviewed” without a duplicate review button. Selecting the runbook again reopened Source.
5. The disposable fixture exited and removed its runtime root; the temporary app home was removed separately.

The review effect still binds the selected version's source hash and ordered step execution hashes. No Rust service or approval request was changed in this slice.
