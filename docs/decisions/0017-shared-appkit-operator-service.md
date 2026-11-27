# ADR 0017 — AppKit on the shared macOS operator service

Status: accepted for the macOS prototype, 27 November 2026.

## Context

AppKit still launched a private stdio bridge while Tauri used a supervised socket helper. The two frontends could therefore own different controllers and write the same metadata independently. Protocol 2 already provides a single effect owner, durable receipts, run revisions, and bounded socket reads. AppKit also hosts MCP pairing and a writable terminal, so its move must preserve those paths.

## Decision

- Move the LaunchAgent installation and attachment code into `hermetic-service-supervision`. AppKit and Tauri use one runtime root, `~/Library/Application Support/Hermetic`, and one root-derived LaunchAgent label. The helper starts both the operator socket and the existing MCP socket. Both frontends carry the same Rust engine and helper binary; the service retains PTY, metadata, secure-store, and effect authority.
- AppKit starts or attaches through the bundled helper's `--ensure-service ROOT` command and then sends protocol 2 requests over the owner-only socket. Closing its window offers an explicit choice to keep live runs running or request cancellation. The cancellation choice waits for accepted service replies and keeps the window open if any reply is uncertain or rejected. Closing either frontend does not stop the supervised helper.
- AppKit persists a nonsecret digest, effect key, scope, and expected revision before sending an effect. Retrying the identical command reuses the key; a different command for the same pending scope waits for operator inspection. The socket receipt remains authoritative. Approval, retry, and lifecycle intents carry an expected run revision. Review and preparation carry the inspected source hash and ordered step hashes; approval carries the inspected version and complete settings.
- AppKit's history projection uses `run_snapshot` and up to 50 pages of 100 events. Its retained transcript view uses the masked, neutralized 64 KiB tail. These are bounded views, and the UI must treat truncation as partial history. The shared service treats legacy `live_output` as a read so AppKit polling creates no effect receipt.
- Before attaching, both frontends verify the installed helper and exact LaunchAgent configuration, even when a socket already answers. A changed helper or configuration fails closed with an explicit upgrade error. Opening a window never replaces or kills a running helper.

## Upgrade and ownership boundary

This change does not migrate a running older stdio AppKit process or an older Tauri app-local LaunchAgent. Before switching installations, close older frontends and stop their old helpers after active runs finish; preserve and back up their data before choosing the canonical root. A bundle with a changed helper cannot silently attach to or replace a loaded service. A production upgrade procedure still needs to stop the old agent deliberately, reconcile uncertain effects and active runs, migrate data if roots differ, and start the new agent. Login persistence, signing, clean-install credential provisioning, and other-platform supervision remain separate release gates.

## Consequences

AppKit and Tauri can inspect and act on the same prepared run through one Rust owner. MCP pairing remains on that owner. A response lost after an effect still requires the saved key and durable-state inspection; a pending receipt after a service crash is not replayed. This decision does not grant Tauri terminal input, lifecycle, disclosure, or retention controls.
