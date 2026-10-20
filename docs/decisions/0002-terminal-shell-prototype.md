# ADR 0002 — Controller-owned PTY with a replaceable SwiftTerm renderer

Date: 2026-10-19  
Status: accepted for the prototype contract  
Related stage: 01  
Supersedes: the Ghostty portion of proposed PLAN-01; the renderer remains replaceable

## Context

Hermetic must capture every PTY byte once, distinguish human input from terminal protocol replies, and decide completion without inspecting prompt text. The terminal renderer cannot own a second PTY or bypass the controller's write gate.

## Evidence and options

### Ghostty v1.3.1

The installed application and official `v1.3.1` source both resolve to commit `332b2aefc6e72d363aa93ab6ecfc86eeeeb5ed28`. `include/ghostty.h` configures commands, working directories, and environment values, while `Surface.zig` creates and owns each surface PTY. The public embedding API has no supported external-PTY byte-feed and raw-input split suitable for Hermetic. Building around an internal or unstable libghostty surface would create two competing PTY owners or make capture depend on private implementation details.

### SwiftTerm v1.99.0

Official tag `v1.99.0`, commit `2dad6a1e516f755bed77cf9bbd09455062f54758`, exposes `TerminalView.feed(byteArray:)`, resizing, selection/copy, Unicode and alternate-screen rendering, and delegate delivery for terminal replies. Human keyboard and paste input travels through `TerminalInputSender`. The prototype applies one access-level-only patch that makes `replaceDelivery` public, allowing human bytes to use the manual-input command while `TerminalViewDelegate.send` remains the protocol-reply path.

### Shell completion mechanisms

Prompt matching is ambiguous and forgeable. A Bash `PROMPT_COMMAND` record on inherited descriptor 9 provides an independently framed generation, attempt ID, status, and cwd. Closing or corrupting that channel makes the active attempt unknown. The reviewed step is written byte-for-byte to a mode-0600 file, SHA-256 checked immediately before dispatch, and sourced at interactive Bash top level; no function, conditional, or subshell wraps it.

## Decision

- A serialized Rust worker owns the PTY master, Bash child, control socket, process signalling, resize calls, and all writes.
- PTY output is a sequenced byte event and is never parsed for readiness or completion.
- Human writes carry the current manual-gate epoch and are rechecked at writer execution time. Closing manual mode invalidates queued human writes immediately.
- Protocol replies use a distinct command and bypass the human gate only while an attempt is active. Late replies are rejected instead of becoming idle-prompt input.
- Dispatch is never queued before readiness. Nonzero completion and manual mode both require an explicit resume before another dispatch.
- SIGINT targets the foreground PTY process group. SIGTERM and SIGKILL are separate explicit actions; the controller never escalates automatically or turns shell loss into success.
- Use SwiftTerm only behind this byte/input/resize adapter. Re-evaluate Ghostty when an official external-PTY API exists.

## Consequences

The Rust controller contract is suitable to carry into the execution-engine stage, but the JSON-lines bridge and AppKit window are disposable development transport/UI. Bash startup and controller dispatch lines may be echoed in the transcript because they enter through the terminal input queue. Terminal applications can also visibly echo device replies; the prototype records this rather than promising invisible protocol traffic.

The prototype is macOS-only and uses `/bin/bash` 3.2.57 with startup files disabled and a small allowlisted environment. It does not prove portability to another Bash version, shell, architecture, or operating system. SwiftTerm is patched and therefore remains a prototype dependency, not an irreversible product commitment.

Validation is recorded in [Stage 01 terminal and shell prototype](../validation/terminal-shell-prototype.md).
