# ADR 0029 — App-managed macOS helper upgrade

Status: accepted for the unreleased Tauri beta path, 27 November 2026.

## Context

The first same-account ZIP test found a LaunchAgent pinned to an older content-addressed helper. An external development script could switch it safely, but every later app build with a changed helper would require another manual operation. The Tauri app should own this lifecycle while retaining the Rust operator service as the only controller and data authority.

## Decision

- Keep exact configuration matching. On a helper mismatch, the shared Rust supervisor serializes app windows with an owner-only lock and accepts only the old, private, digest-matched helper with otherwise identical generated LaunchAgent settings. Any other edit requires manual review.
- Defer the switch while any run is nonterminal, an effect receipt is pending, or a deletion job is unfinished. Recheck after stopping the old agent. The app shows an update-pending status and leaves the old helper in service.
- Once idle, stop the old agent and make a private SQLite online backup plus copies of captures, MCP client files, the operator credential, and the old plist. Keep the runtime root and Keychain item. Stage and atomically replace the plist, start the bundled helper, and require an authenticated protocol/capability response. On failure, restore and restart the old plist. Backups are retained for recovery.
- Keep the strict attach API and development switch script as diagnostic fallbacks. Tauri's normal typed calls use the managed path. The helper reports `service_info` with operator protocol 2 and upgrade contract 1 through the existing authenticated socket.

## Limits

This upgrades a helper whose only configuration change is its path and whose existing data is understood by the new helper. The contract response verifies that the new helper started and speaks the expected operator protocol; it does not prove every historical datum decrypts or that a future schema migration can be rolled back. Future incompatible schema changes need an explicit migration version and recovery policy before shipping. A failed update restores the agent configuration, while the private backup is the recovery point for any changed data. No clean-account, signing, notarization, or multi-platform claim follows from this decision.
