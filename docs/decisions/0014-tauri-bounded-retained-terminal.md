# ADR 0014 — Bounded retained output in the Tauri prototype

Status: accepted for the read-only macOS prototype, 26 November 2026.

## Context

The live xterm view is ephemeral. Its 8 MiB ring can evict bytes and disappears when a run ends or the service restarts. The existing operator transcript read decrypts the whole run, which can reach 1 GiB and is unsuitable for a frequent webview read. The controller starts Bash at 80 columns and 24 rows; the prototype xterm previously relied on defaults and clipped its height.

## Decision

- Add an operator-only `masked_transcript_tail` service read fixed at 64 KiB, allowed through a typed Tauri read. The capture store selects only encrypted chunks intersecting the requested raw suffix. It still verifies each selected chunk's ciphertext hash and authentication tag.
- Read extra prefix bytes equal to the longest known masking value minus one, capped at 64 KiB; reject the read if the overlap would exceed that bound. Apply the existing byte-oriented masker before cutting the response to the last 64 KiB of masked bytes. Return whether earlier bytes were omitted. The result is a bounded observation, not a complete run record.
- Replace terminal control characters with visible Unicode escape notation and render the result as React text in a `pre` element. Do not feed retained bytes to xterm, since a suffix cannot reconstruct terminal state. Known-value masking remains best effort; neither view promises to hide arbitrary secrets.
- Fix the xterm display to 80×24 and provide enough vertical space for those rows. This matches the controller's initial PTY size. A later effect-capable frontend must negotiate resize through a distinct typed operator action and handle multiple windows deliberately.
- Let the disposable fake-secret service opt into a smaller live ring with `HERMETIC_FIXTURE_LIVE_RING_BYTES`. Production service startup retains the 8 MiB capacity. This exercises the real eviction and UI reset code without waiting for many MiB to cross the deliberately serialized PTY/capture path.

## Consequences

The UI can inspect recent retained output after run completion or a live gap without decrypting an entire large capture or treating terminal escapes as commands. The tail may begin mid-line or mid-UTF-8 sequence; lossy decoding marks malformed boundaries. A user must request the tail explicitly. Reads remain serialized by the current operator service, so concurrent-client fairness is still a backend task. The fixed grid does not track later resize actions from another frontend. The reduced-ring fixture proves the eviction branch, while full-capacity throughput and sustained high-rate output require separate validation.
