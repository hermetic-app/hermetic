# ADR 0006: Native operator boundary

- Status: accepted for Stage 05
- Date: 24 October 2026

## Context

The macOS application must expose review, secure environment management, approval, PTY interaction, and retained history without granting those powers to the agent-facing C ABI. The Rust execution engine already owns approval binding, persistence-before-effects, manual-input gating, environment resolution, and encrypted capture. The selected Stage 01 renderer is a pinned SwiftTerm checkout with a narrow input-delivery patch.

## Decision

Run a stateful, local, child-process JSON-lines bridge owned by the AppKit application. It exposes only operator workflows and keeps the engine out of `hermetic-ffi`. The view sends intents; it does not decide whether an intent is authorized. Every human-input write is checked first by the Swift state model and again by the Rust controller. Terminal protocol replies and terminal resizing use separate messages.

Render immutable source as plain text, and render full and command-focused differences from the shared Rust comparison model. Never interpret remote HTML or load Markdown assets. Show environment variable names and secret-backed flags, but send a newly typed secret directly to the environment service and never return stored values. Present masked live output with a bounded in-memory queue; retain the encrypted raw capture behind the operator-only engine.

Ship an unsigned local `.app` assembly for development. SwiftTerm remains replaceable and is not allowed to own the PTY or approval state.

## Consequences

- A compromised or buggy view still cannot dispatch an unapproved step or bypass the controller's manual gate.
- The bridge is local process IPC, not a network service or agent protocol. Unexpected bridge exit is visible and disables controls.
- The app can be built and exercised before release signing and packaging, but Stage 08 still owns distribution claims.
- Best-effort masking cannot guarantee removal of transformed or encoded secrets; the UI labels capture failures and bounded live-view loss honestly.
- The development bridge currently shares the app lifetime. A release architecture may move it to an XPC service without changing the operator intent contract.

## Evidence

See [Stage 05 validation](../validation/stage-05-native-operator-ui.md) and the Stage 05 worklog entry.
