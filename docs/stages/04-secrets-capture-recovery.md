# Stage 04 — Environments, secure storage, capture, and recovery

## Task for Codex

Implement this stage under CODEX.md. Read WORKLOG.md and verify the prerequisites in the current code before changing it. Update the worklog at the start, at material decisions, and before handoff.

## Objective

Make real run configuration and transcript storage durable, bounded, and suitable for sensitive local use.

## Prerequisites and specification references

03 complete; uses 01 PTY ownership and 02 repository.

Technical sections 5, 7.1, 9 and P5/P6; product criteria 4–7, 9, 16, 20–21.

## Implementation instructions

1. Implement named revisioned environments with literal entries and opaque secure-store references; variable discovery exposes names and secret-backed flags only. Support operator creation, edit, duplicate, and confirmed deletion with reference checks.

2. Add a macOS Keychain adapter and fake store for deterministic tests. Missing/denied references block startup. Resolve once into transient process environment; never persist a plaintext secret snapshot.

3. Construct an explicit allowlisted host baseline and documented PATH policy; reject reserved names/startup controls. Verify unrelated application credentials cannot leak through inherited environment.

4. Encrypt environment values/references and transcript chunks using vetted authenticated-encryption libraries and Keychain-protected keys. Document nonce/key ownership, rotation implications, unavailable-key behavior, and consistent-backup requirements.

5. Capture ordered PTY output, timestamps, byte ranges, and resize events with bounded queues. Implement atomic chunk writes and manifest reconciliation. Keep raw encrypted capture operator-only.

6. Add best-effort streaming masking across chunk boundaries for views and future exports. Handle UTF-8 and terminal control sequences without claiming guaranteed removal of transformed secrets.

7. Handle capture limits, disk full, stalled writers, missing chunks, and restart recovery visibly. Stop new dispatch if capture fails; do not claim this stops the active job. Provide explicit interruption controls.

8. Record P5 and the secret/capture portions of P6. Keep credential material out of tests, reports, generic diagnostics, temporary files, and the worklog.

## Required verification

- Two environments vary a command; stored revisions remain fixed during execution; secret rotation affects only new resolution, without false reproducibility claims.

- Denied/missing Keychain access prevents startup; a parent-process sentinel credential is absent in the child.

- Storage inspection with synthetic sentinel secrets finds no plaintext secret snapshots; encrypted chunk tampering fails authentication.

- Capture tests cover split secrets/UTF-8, alternate screen, sustained output, bounded memory, disk faults, orphan chunks, and missing manifests.

- Restart does not replay commands or resurrect shell state; capture gaps and unavailable keys are explicit.

## Deliverables

Environment and secret-store APIs, encrypted capture, masking, reconciliation and backup notes, fault-injection evidence.

## Exit and handoff

Sensitive data and transcript recovery boundaries hold under tested failures; unresolved storage faults block production dispatch.

Record actual files changed, decisions/ADRs, exact checks and outcomes, remaining limitations, and the next ready stage in WORKLOG.md. If a requirement is unverified, mark it not run or blocked rather than complete. No implementation commit or publication is required merely to finish this prompt.
