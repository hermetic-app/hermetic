# ADR 0028 — Explicit switch for an unreleased macOS service

Status: accepted for local development installations, 27 November 2026.

## Context

The unsigned Tauri ZIP was installed into an account with an existing Hermetic LaunchAgent. The agent's plist pinned an older helper by content hash. Opening the new app installed its bundled helper but correctly refused to attach because the loaded plist still selected the old binary. The account had retained runs and captures, so resetting the runtime root would discard useful local data. No Hermetic app has been publicly released.

## Decision

- Keep the exact-plist compatibility check. Do not let a frontend silently replace a loaded helper.
- Provide an explicit local switch script for the installed Tauri app. It checks that the old agent uses this runtime root, the bundled helper differs, all runs are terminal, and there are no pending effect receipts or deletion jobs. A `--check` mode reports those preconditions without mutation.
- Stop the old per-user agent, make a private consistent SQLite backup plus copies of captures, MCP client files, the operator credential, and the old plist, then retire that plist. Ask the installed Tauri executable to provision its normal real-Keychain supervised service at the same root. Keep the backup. On failure, stop a new agent if present and restore/rebootstrap the old plist.
- Do not change the database root, credential, or Keychain item. Treat any schema migration by the new helper as a separate reason to retain the backup. A future public beta requires a versioned upgrade and recovery design beyond this development script.

## Consequences

The same-account unsigned test can continue without deleting prior runs. The script has a short service interruption and requires an idle service. Its rollback restores agent configuration, while the backup is the recovery point for data if a later compatibility problem appears. It is not an unattended update policy or evidence of a clean install.
