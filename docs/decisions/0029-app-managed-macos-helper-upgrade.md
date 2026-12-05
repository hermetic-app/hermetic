# ADR 0029 — App-managed macOS helper upgrade

Status: accepted for the unreleased Tauri beta path, 27 November 2026.

## Context

The first same-account ZIP test found a LaunchAgent pinned to an older content-addressed helper. An external development script could switch it safely, but every later app build with a changed helper would require another manual operation. The Tauri app should own this lifecycle while retaining the Rust operator service as the only controller and data authority.

## Decision

- Keep exact configuration matching. On a helper mismatch, the shared Rust supervisor serializes app windows with an owner-only lock and accepts only the old, private, digest-matched helper with otherwise identical generated LaunchAgent settings. Any other edit requires manual review.
- Defer the switch while any run has started or has anomalous approval/attempt state, an effect receipt is pending, or a deletion job is unfinished. An untouched prepared run may survive the switch. Recheck after stopping the old agent. The app shows an update-pending status and leaves the old helper in service.
- Once idle, stop the old agent and make a private SQLite online backup plus copies of captures, MCP client files, the operator credential, and the old plist. Keep the runtime root and Keychain item. Stage and atomically replace the plist, start the bundled helper, and require an authenticated protocol/capability response. On failure, restore and restart the old plist. Keep the newest complete backup for recovery under the retention policy below.
- Keep the strict attach API and development switch script as diagnostic fallbacks. Tauri's normal typed calls use the managed path. The helper reports `service_info` with operator protocol 2 and upgrade contract 1 through the existing authenticated socket.

## Limits

This upgrades a helper whose only configuration change is its path and whose existing data is understood by the new helper. The contract response verifies that the new helper started and speaks the expected operator protocol; it does not prove every historical datum decrypts. Future incompatible schema changes need their own compatibility validation. A failed update restores the agent configuration and database from the private backup after stopping the new helper. No clean-account, signing, notarization, or multi-platform claim follows from this decision.

## 28 November 2026 amendment

Migration 0010 adds project Shell settings and changes the database schema from 9 to 10. A deferred update now identifies the number of nonterminal runs, unfinished receipts, and unfinished cleanup jobs, plus the first blocking run's short ID and advancement state. Retry rechecks these facts; it does not reconcile work.

If a new helper fails after the private backup is made, the supervisor stops it, restores the old LaunchAgent configuration and the database from the SQLite backup, then restarts the old helper. It refuses database rollback while the new helper remains loaded. The disposable managed-upgrade fixture simulates a helper that changes the schema and then fails; it verifies the old schema and data are restored before the prior helper reattaches. This covers the local 9-to-10 migration path; later migrations need their own compatibility checks.

## 29 November 2026 amendment

An untouched prepared run has lifecycle `created`, no approval or attempt, and no controller shell. It remains durable across a helper restart and can be approved later. The managed switch now permits that state while still deferring for starting, active, finishing, or anomalous `created` runs with approval or attempt rows. Pending effect receipts and cleanup jobs continue to defer the switch. The development diagnostic script uses the same predicate.

## 2 December 2026 amendment

An active run can have no step executing while its persistent shell remains open. That is not quiescence for a helper replacement: restarting the helper would lose shell state and could change the meaning of later approved steps. The strict managed upgrade still defers. The Tauri operator path may instead attach to the existing helper after verifying its digest-named private executable, exact LaunchAgent configuration, loaded program, and authenticated protocol 2/upgrade-contract 1 response. The app shows the pending reason while it reads and controls the old service. The operator can Finish idle runs in Steps; a cancelled attempt may first need Continue automated run to clear its pause without dispatching another step. The next status check switches helpers only after the original quiescence guard passes. This does not silently finish or interrupt a run and does not weaken the diagnostic `--ensure-service-managed` command's deferral result.

## 5 December 2026 amendment

A normal-account timing trace found 5,884 capture files made a pre-upgrade capture backup take 34.1 seconds, compared with 38 ms for the SQLite backup. On macOS, capture backup now prefers APFS copy-on-write file clones and syncs the completed private directories. Capture chunks are individually synced when first written, so cloning reuses already durable data blocks. A volume that does not support clones falls back to the previous byte copy and per-file sync. Other private backup files retain per-file sync. Clones have separate inodes and later writes are independent; hard links are never used. [Apple describes clone independence and same-volume behavior](https://developer.apple.com/documentation/foundation/about-apple-file-system).

The disposable fixture can seed synthetic capture files to compare backup cost without touching an operator's data. The same-count fixture benchmark is recorded in WORKLOG.md; a normal-account repeat remains to be measured.

## 5 December 2026 helper retention amendment

After a replacement helper passes the authenticated service probe, retain only the configured helper and the immediately previous helper executable. Remove older private, digest-matched helper files from the helpers directory; leave unexpected names, symlinks, and files with invalid digests untouched. Pruning is best effort and never turns a successful service switch into a rollback. Deferred and failed upgrades do not prune helpers. Upgrade data backups follow a separate one-snapshot policy: after a verified switch or successful rollback, keep the newest complete private backup and remove older recognized upgrade snapshots. Backup pruning failure is reported without rolling back a healthy service; failed rollback keeps recovery copies. The retained backup plist may name the immediately previous helper, which remains available for direct local rollback until another successful switch.
