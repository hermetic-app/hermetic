# ADR 0019 — Tauri manual input and lifecycle authority

Status: accepted for the macOS Tauri prototype, 27 November 2026.

## Context

Tauri could inspect live terminal output and approve runs, but AppKit remained the only frontend for gated off-script input and run lifecycle actions. The shared Rust service already implements these operations and owns the controller's input gate. xterm's general data event can also contain terminal-generated replies, so forwarding it as human input would erase the origin boundary.

## Decision

- Expose only typed `intent`, `retry`, and `human_input` requests in Tauri's Rust effect allowlist. Intent and retry requests carry the inspected run revision; the service keeps the effect receipt and controller authority. The React UI never receives the operator credential.
- Persist intent and retry request identity in the existing nonsecret local effect journal before sending. Retain uncertain requests for exact-key retry or inspection. Do not persist keyboard or paste bytes in webview storage, and do not retry uncertain input automatically.
- Send direct xterm keyboard events and explicit paste events through `human_input` only while a fresh run snapshot says the manual gate is on. Do not forward xterm's general data or binary events; terminal-generated protocol replies remain disabled in this slice. The controller checks the gate again when processing queued input.
- Keep manual-off and resume separate. A successful manual-off reply updates the view from the next durable snapshot; it never automatically resumes approved steps. Expose cancel, retry, continue, skip, finish, terminate, and force-kill as distinct operator actions when their run state permits them. Restart navigates to preparation of a separate run.
- Make accepted operator socket workers blocking before setting timeouts. On the tested macOS host a large read response stopped at 8192 bytes otherwise, preventing the Tauri event timeline from recovering after several lifecycle events.

## Consequences

Manual input can reach an approved shell from Tauri without broadening MCP authority or placing the credential in JavaScript. A lost input reply is deliberately reported as uncertain; the operator inspects terminal state and toggles the gate before typing again. This prototype does not support terminal-driven protocol replies, IME validation, or dynamic terminal resize. The service's effect receipts still hash command fields, including human-input fields; this pre-existing receipt behavior needs a privacy review before beta.
