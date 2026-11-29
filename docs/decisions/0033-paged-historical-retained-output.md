# ADR 0033 — Paged historical retained output

Status: accepted for the Tauri beta path, 29 November 2026. Extends ADR 0014.

## Context

The Tauri retained-output view used a fixed 64 KiB tail in both Steps and Run history. A tail remains useful beside a live run, but it hides earlier captured bytes when inspecting a finished or interrupted run. The encrypted capture limit can reach one GiB, so the former unbounded operator read cannot safely back a webview control.

## Decision

- Add a local-operator-only `masked_transcript_page` read with a raw-byte cursor and a fixed 32 KiB page. The service returns the next raw offset and current retained byte total. Tauri allowlists this read separately from the existing tail.
- Decrypt only chunks intersecting the requested page plus at most 64 KiB of context on each side. Verify ciphertext hash and authentication tag as before. Apply known-value masking across page boundaries before returning the page. Reject offsets past the retained end and masking values that exceed the context bound.
- Return bounded masked bytes as base64. The webview decodes them incrementally as text and renders control characters visibly in a `pre` element; it never feeds retained bytes to xterm. Run history loads the next page near the bottom of the 400-pixel scroll view. A native disclosure starts closed and clears its local text when closed. Steps retains the tail control for active-run inspection.
- Keep result disclosure separate: viewing operator-retained output does not release a result to an MCP client or alter the disclosure limit.

## Limits

The view can accumulate decoded text in webview memory during very long browsing sessions. A future large-capture UI can window or virtualize pages while keeping the same bounded operator read. Known-value masking is best effort; arbitrary output is not guaranteed secret-free.
