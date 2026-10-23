# Stage 04 validation — secure environments, capture, and recovery

Date: 2026-10-23

Platform: arm64 macOS; Bash 3.2.57; Rust 1.90.0

## Scope and evidence

The Stage 04 suite uses synthetic sentinel values only. It exercises schema-v3 migration, encrypted immutable environment revisions, literal and opaque secure-reference resolution, fixed-revision selection, secret rotation at new-shell resolution, explicit child environment construction, per-run encrypted transcript chunks, authenticated reads, byte ranges/order, resize manifests, bounded writer queues, capture limits, I/O faults, dispatch blocking, and restart reconciliation.

P5 passes for the tested host boundary: the shell launcher uses `execve` with a constructed environment, the parent sentinel test proves an unrelated credential name is absent, selected values are present, and reserved `PATH` is rejected. The reviewed baseline PATH is `/usr/bin:/bin`.

The secret/capture portion of P6 passes for the tested cases: SQLite/WAL/capture-tree inspection finds neither synthetic secret, ciphertext tampering fails authentication, missing/denied references block approval before shell creation, denied master-key access blocks secure-engine startup, temporary/orphan blobs reconcile, missing manifested blobs mark the run incomplete, and restart retains Stage 03's no-replay behavior.

## Automated procedures

- `cargo test --offline --locked --package hermetic-engine -- --test-threads=1`
  - Covers two named environments and immutable revision values, rotation only on new resolution, name/flag discovery, missing/denied/unavailable fake secure store, encrypted alternate-screen output, plaintext inspection, tamper rejection, sustained ordered chunks, byte/run bounds, I/O fault, orphan/temp cleanup, missing chunks, confirmed deletion reference checks, and restart state.
- `cargo test --offline --locked --package hermetic-engine --test a_keychain -- --ignored --test-threads=1` (run outside the managed sandbox)
  - Round-trips and immediately deletes one uniquely named synthetic generic-password item through the real Security.framework/login-Keychain adapter. The default suite ignores this one test because sandboxed Keychain authorization correctly fails closed.
- `cargo test --offline --locked --package hermetic-shell -- --test-threads=1`
  - Covers the real PTY suite plus parent-environment credential exclusion and explicit overlay/reserved-name behavior.
- `cargo clippy --offline --locked --package hermetic-engine --package hermetic-shell --all-targets -- -D warnings`
  - Compiles production and test targets with warnings denied.
- `make check`
  - Full repository regression including portable core/FFI, real shell and engine tests, and the Swift/Rust macOS smoke path.

Exact final outcomes are recorded in `WORKLOG.md` after the commands complete.

## Failure semantics and limits

- Capture files are committed atomically before their SQLite manifest. A crash in that window produces an orphan removed at reconciliation; a missing file for a committed manifest marks the run `incomplete` and `paused_storage`.
- A capture limit, full 64-message writer queue, writer loss, write failure, or missed five-second flush barrier marks capture failed and blocks subsequent dispatch. The active subprocess may continue until the operator uses interrupt, terminate, or force-kill; the system does not claim otherwise.
- Streaming masking replaces exact known byte sequences across arbitrary chunk, UTF-8, and control-sequence boundaries. It cannot guarantee removal of transformed or encoded values.
- Rotation changes future resolution and is not retroactive. Environment revision identity therefore does not assert historical secret-value reproducibility.
- The one authorized Keychain integration test briefly creates a uniquely named synthetic login-Keychain item and deletes it before asserting success. Routine sandboxed checks ignore it; deterministic denial/unavailable outcomes use the fake store so the default suite does not trigger user prompts.
- Backup orchestration and automatic master-key rotation/re-encryption are not implemented. A recovery set requires mutually consistent SQLite/WAL, capture blobs, and separately protected Keychain keys.
