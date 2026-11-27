# Same-account Tauri service switch validation

Date: 27 November 2026. Target: arm64 macOS development account with the unsigned Tauri ZIP installed at `/Applications/Hermetic Operator Prototype.app`.

## Observed failure

The installed app showed `launch agent configuration changed; explicit service upgrade is required`. The loaded LaunchAgent selected `operator-bridge-a3fde9d7158151af1711fb5a`; the installed app bundled helper digest prefix `4b8841630590562a977312ff`. The agent remained running. The runtime database had 67 runs (18 finished, 49 interrupted), six projects, eight environments, no nonterminal runs, no pending operator-effect receipts, and no pending deletion jobs.

## Switch and verification

| Check | Result |
| --- | --- |
| `./scripts/upgrade-tauri-macos-service.sh --check` | Passed; reported the old/new helper names and idle preconditions without changing the service. |
| `./scripts/test-tauri-service-upgrade.sh` | Passed outside the repository sandbox. A disposable fake-secret LaunchAgent with an intentionally older helper path was backed up and switched to the current bundled helper. The fixture root and its test backup were removed. |
| `./scripts/upgrade-tauri-macos-service.sh` | Passed outside the sandbox. It stopped the old agent, backed up the database, captures, MCP clients, credential, and plist under owner-only `~/Library/Application Support/Hermetic-service-backups/upgrade.stA6he`, retired the old plist, and started the new helper. |
| Post-switch service | `launchctl print` showed the new `operator-bridge-4b8841630590562a977312ff` running. The database still had 67 runs, six projects, and eight environments; run lifecycle counts were unchanged. |
| Installed Tauri UI | Clicking **Retry** changed **Service unavailable** to **Local service connected** and listed the six existing projects. |

No run was executed and no result was disclosed as part of this check. The existing Keychain item was not enumerated, replaced, or deleted. The backup contains sensitive local state and remains private for recovery. An older AppKit reference bundle that pins its prior helper may now reject this newer agent until rebuilt. This is an unreleased same-account development switch; it does not validate a fresh account or a signed installation.
