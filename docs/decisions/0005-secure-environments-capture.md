# ADR 0005 — Keychain-wrapped AES-GCM storage and explicit child environments

Status: accepted for Stage 04

Date: 2026-10-23

## Context

Stage 03 deliberately retained no terminal bytes and admitted only disposable synthetic runs. Production runs need immutable environment selection, secure-reference resolution, raw transcript recovery, and honest failure behavior without exposing values through discovery, SQLite, diagnostics, or inherited process state.

## Decision

- Store environment names and `secret_backed` flags as discovery metadata. Serialize literal values and opaque Keychain account identifiers together and encrypt the entire revision payload with AES-256-GCM from `ring` 0.17.14.
- Keep the version-one 256-bit application master key under the opaque account `hermetic.master.v1`. The macOS implementation uses Security.framework through `security-framework` 3.7.0; deterministic tests use the same narrow `SecretStore` contract with a fake.
- Generate each 96-bit nonce with `SystemRandom` and never reuse one deliberately. Environment revision IDs, run IDs, chunk sequences, and byte ranges are authenticated as associated data. The nonce is public manifest data; the Keychain item owns key confidentiality.
- Generate a distinct 256-bit data key per run, wrap it under the application master key with independent nonce/AAD, and encrypt each raw transcript chunk with its own independent nonce/AAD. Chunks are mode 0600 below a mode 0700 root and become visible through write, `fsync`, rename, directory `fsync`, then manifest insertion.
- Build the child environment explicitly with account `HOME` by default, derived `USER`/`LOGNAME`, `/bin/bash`, a private per-run `TMPDIR`, a fixed macOS/common-tool PATH plus operator-approved tool directories, terminal/locale metadata, disabled history, selected host-variable passthrough, and selected revision values. An operator may instead approve a private per-run `HOME`. Use `execve`; never source shell startup files or copy the parent environment wholesale. Reject baseline names and Bash startup controls in environment revisions and passthrough selections.
- Resolve an immutable revision once at shell startup. A missing, denied, or unavailable master key or secure reference blocks startup. The resolved values live only in zeroizing process memory and the child environment; no plaintext resolution snapshot is written.
- Reconciliation deletes interrupted temporary writes and unmanifested final chunks, and marks manifest/file gaps incomplete. Capture write/limit failure moves advancement to `paused_storage`; this blocks new dispatch but is not represented as stopping an already active command.
- Masking is byte-oriented, exact-match, and streaming across chunk boundaries. It preserves arbitrary UTF-8/control bytes but is only a best effort: transformed, encoded, fragmented, or terminal-generated representations may remain visible.

## Rotation and recovery consequences

Rotating the value behind an opaque secure reference changes only a later resolution. An existing live shell retains the value it resolved; an old revision identifies configuration structure, not the historical secret value, so it does not imply secret-value reproducibility.

The version-one master key is not rotated automatically. Losing or denying it makes environment revisions and wrapped run keys explicitly unavailable. Copying only SQLite or only capture blobs is not a usable backup: a consistent backup needs SQLite (including a checkpointed WAL state), the capture tree, and separately protected Keychain material. Restoring Keychain material has separate security implications and is not implemented by repository copy operations.

## Alternatives considered

- SQLite plaintext or application-level obfuscation was rejected because local storage inspection would reveal values.
- Inheriting then deleting selected variables was rejected because omission lists are unsafe and parent credentials can change without this application knowing.
- One global transcript encryption key was rejected because per-run keys narrow key lifetime and allow future run-scoped destruction/rotation designs.
- Persisting resolved secret snapshots was rejected. It would improve historical replay but violate the product boundary and create a second secret store.

## Limits

The capture path uses a per-run 64-message bounded writer queue fed only by the controller's at-most-8-KiB PTY events (512 KiB queued), a 256-KiB store-level chunk limit, a one-GiB default run limit, and a five-second completion flush barrier. Queue exhaustion, writer loss, or a missed barrier becomes capture failure; none claims that capture interruption terminates a command. Keychain behavior is implemented against the real macOS API, while denial/missing paths use the deterministic fake in routine tests. Key rotation/re-encryption and backup orchestration remain explicit future operations.
