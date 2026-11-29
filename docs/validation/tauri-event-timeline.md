# Tauri event timeline — 29 November 2026

The shared run observation panel shows its event timeline in a native disclosure container. It starts closed in Steps and Run history. The summary keeps the latest event sequence visible, while expanding reveals the existing bounded event rows and any older-events notice.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed. In a packaged disposable result fixture, Steps initially showed a closed timeline through event #8. Expanding displayed events #1–8, and collapsing hid them. After finishing the fixture run, the closed summary advanced to #11. Opening Run history showed the finished run with its timeline closed through #11. The fixture was interrupted (exit 130), removing its temporary root. Only the fixture's known synthetic step executed; no normal-account runbook was touched.

The macOS bundle is unsigned. Linux and Windows UI were not tested.
