# ADR 0026 — Isolated real-Keychain Tauri fixture

Status: accepted for macOS prototype validation, 27 November 2026.

## Context

The disposable Tauri fixtures use an in-memory fake secret store. That cannot prove first-run Keychain provisioning or decrypting capture after a supervised helper restart. The normal macOS store uses the fixed `com.hermetic.operator` service and `hermetic.master.v1` account. Pointing a disposable database at that store could share a master key with the developer's installation and make cleanup unsafe.

## Decision

- Give only the real-Keychain fixture a service name derived from its `/private/tmp/hermetic-tauri-keychain.*` runtime root. The supervisor requires the explicit fixture environment flag, the matching runtime-root override, that directory shape, and non-fake secrets before adding the service argument to its LaunchAgent. The helper accepts only `com.hermetic.operator.fixture.` followed by 16 hex characters and rejects that argument with fake secrets. Without the flag, the normal Keychain service name is unchanged.
- Build and run the packaged app and bundled helper against the disposable root. Check private directory, helper, credential, and LaunchAgent modes; provision a master key; execute a harmless run with encrypted capture; kill the helper; recover the transcript and prepare another run after launchd restart.
- Copy the unsigned app bundle into the disposable root with a root-derived bundle identifier and a fixture-only display name. Set `LSEnvironment` in that copy to the exact runtime root, socket, and credential-file paths so a Launch Services inspection window attaches to the fixture even if another prototype instance exists. Apple documents that [`LSEnvironment` applies to Launch Services launches](https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/LaunchServicesKeys.html); the script also exports those values for its direct executable launch. Leave the built source bundle unchanged.
- Remove only the derived fixture Keychain item and temporary runtime root during fixture cleanup. Never enumerate or delete the normal service's Keychain item.

## Consequences

The root-derived name isolates test material on one development host and gives cleanup an exact item to target. A uniquely identified copied bundle makes UI inspection distinguishable from the normal prototype. This copied bundle is an unsigned test artifact; modifying a signed bundle's `Info.plist` would invalidate its signature. The fixture path is intentionally guarded and is not a general secure-store selector for users. It establishes a real-Keychain helper flow on the tested host, not a clean-machine install, signed distribution, or another platform.
