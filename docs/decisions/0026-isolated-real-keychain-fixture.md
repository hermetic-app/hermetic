# ADR 0026 — Isolated real-Keychain Tauri fixture

Status: accepted for macOS prototype validation, 27 November 2026.

## Context

The disposable Tauri fixtures use an in-memory fake secret store. That cannot prove first-run Keychain provisioning or decrypting capture after a supervised helper restart. The normal macOS store uses the fixed `com.hermetic.operator` service and `hermetic.master.v1` account. Pointing a disposable database at that store could share a master key with the developer's installation and make cleanup unsafe.

## Decision

- Give only the real-Keychain fixture a service name derived from its `/private/tmp/hermetic-tauri-keychain.*` runtime root. The supervisor requires the explicit fixture environment flag, the matching runtime-root override, that directory shape, and non-fake secrets before adding the service argument to its LaunchAgent. The helper accepts only `com.hermetic.operator.fixture.` followed by 16 hex characters and rejects that argument with fake secrets. Without the flag, the normal Keychain service name is unchanged.
- Build and run the packaged app and bundled helper against the disposable root. Check private directory, helper, credential, and LaunchAgent modes; provision a master key; execute a harmless run with encrypted capture; kill the helper; recover the transcript and prepare another run after launchd restart.
- Remove only the derived fixture Keychain item and temporary runtime root during fixture cleanup. Never enumerate or delete the normal service's Keychain item.

## Consequences

The root-derived name isolates test material on one development host and gives cleanup an exact item to target. The fixture path is intentionally guarded and is not a general secure-store selector for users. It establishes a real-Keychain helper flow on the tested host, not a clean-machine install, signed distribution, or another platform.
