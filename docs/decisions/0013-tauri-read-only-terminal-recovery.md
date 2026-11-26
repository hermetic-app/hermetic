# ADR 0013: Read-only Tauri terminal and recovery after output gaps

- Status: accepted for the macOS prototype
- Date: 26 November 2026

## Context

The operator service now offers independently numbered, best-effort masked live frames from an 8 MiB ring. A Tauri window can disconnect or fall behind that ring. Terminal control sequences depend on prior screen state, so appending frames after a gap could present an apparently coherent but false screen. A service restart can also change the stream identity while the run's durable state changes independently.

## Decision

Render active-run live frames with pinned `@xterm/xterm` 6.0.0 in a read-only, lazily loaded Tauri view. The Tauri Rust adapter permits only a typed `live_terminal_page` read and keeps the operator credential outside JavaScript. The controller remains the only PTY writer. The renderer has disabled stdin, no `onData`/resize/effect path, no link addon, a no-op OSC 8 link handler, and a 1000-line scrollback limit. It writes at most one 128 KiB page at a time and waits for xterm's write callback before requesting more.

Add `latest_sequence` to the live page. A view with contiguous frames on the same stream appends them. If a frame is missing, the ring reports a gap, the stream changes, or a frame cannot be processed, clear the terminal and skip to the latest sequence. Mark the view **partial** and display a persistent explanation. Only output produced after that tail point may be rendered. Do not inject warning text into the terminal emulator or treat later control bytes as a reconstructed historical screen. On a temporary connection loss, freeze the current screen as unconfirmed; if the same stream remains contiguous, append missed frames on reconnect. When the run is no longer live, remove the emulator and show durable run state and events instead of replaying saved control bytes into xterm.

This is a diagnostic view, not an approval, input, or disclosure surface. Best-effort masking does not guarantee that arbitrary terminal output contains no secrets. The webview receives these operator-authorized live frames only while the read-only terminal is open. Raw capture, masked retained transcript, and released result snapshots remain distinct.

## Consequences

- A gap is visibly honest: the next rendered screen is explicitly partial, and missing bytes are never silently spliced into prior state.
- The frontend can display live output from the shared Rust service without owning the PTY or changing run lifecycle on close.
- Terminal rows/columns are not yet negotiated with the PTY, so this prototype cannot claim faithful full-screen program rendering. The service still uses serialized polling; high-rate output can cause a gap.
- Historical neutralized transcript viewing, controlled human input, protocol replies, resize, terminal isolation review, multi-window stress, and clean signed installation remain later gates.

## Validation

See TAURI-003 in `WORKLOG.md` and [terminal prototype validation](../validation/tauri-read-only-terminal.md). The xterm API and security choices were checked against the [official terminal API](https://xtermjs.org/docs/api/terminal/classes/terminal/), [terminal options](https://xtermjs.org/docs/api/terminal/interfaces/iterminaloptions/), and [security guide](https://xtermjs.org/docs/guides/security/).
