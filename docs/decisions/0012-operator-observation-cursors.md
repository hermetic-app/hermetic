# ADR 0012: Independent operator observation cursors

- Status: accepted for the macOS service prototype
- Date: 26 November 2026

## Context

Run metadata events already have durable per-run sequence numbers, but `run_detail` returns all events. Live masked terminal bytes were held in one destructive queue, so two clients could consume each other's output. A frontend disconnect is loss of observation, not an execution intent.

## Decision

Add `events_page` to the authenticated operator protocol. It returns a current run snapshot and at most 100 durable events after a per-run sequence, plus `next_sequence` and `has_more`. Event pages are independent of client connection lifetime and remain readable after the service restarts.

Keep live output as a bounded, best-effort view. Each active run has a random stream ID and monotonically numbered masked output frames. `live_output_page` reads at most 128 KiB without removing frames and returns the first retained sequence, next cursor, and an explicit `gap` when earlier frames were evicted. The ring retains at most 8 MiB; a page request must allow at least one 16 KiB frame. A client must send the stream ID on subsequent reads so a changed stream is rejected instead of silently reusing a stale cursor. Preserve the existing `live_output` response shape for AppKit using a separate legacy cursor.

The live ring is not durable. On a service restart or after a run leaves the active controller set, clients reconstruct state from the durable run snapshot/events and, where authorized and available, the retained masked transcript. A gap does not imply step success or failure. A future terminal renderer must reset or neutralize its state after a gap rather than blindly append later control bytes.

## Consequences

- Two operator clients can read the same live frame independently, including after the legacy AppKit read.
- Event pagination prevents a reconnect request from loading an unbounded event list, but the existing `run_detail` and other list endpoints remain unpaged for compatibility.
- This is bounded polling, not a push subscription. Service socket handling is still serialized; multi-client fairness, backpressure under slow clients, terminal reconstruction, and Tauri xterm.js integration remain open.
- Raw capture and masked live output remain separate operator surfaces; no MCP capability is added.

## Validation

See SERVICE-003 in `WORKLOG.md` and [observation cursor validation](../validation/operator-observation-cursors.md).
