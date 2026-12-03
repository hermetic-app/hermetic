# ADR 0018 — Tauri as the release frontend

Status: superseded by [ADR 0034](0034-tauri-only-operator-app.md) on 3 December 2026. Historical decision accepted 27 November 2026.

## Context

The AppKit application established the macOS operator workflow and remains useful for checking the shared Rust engine, terminal control, and MCP pairing. There has been no public AppKit release. The Tauri frontend now uses the same supervised Rust service, and maintaining two shipped desktop applications would duplicate operator UI and distribution work.

## Decision

- Tauri is the only planned released desktop frontend on supported platforms. The Rust engine, service protocol, controller, and platform adapters remain the shared product backend.
- Keep AppKit as a macOS development and validation reference client. Maintain its ability to exercise service boundaries, terminal input, MCP pairing, and other established workflows, but do not require UI parity or a public AppKit distribution path.
- Treat the earlier unsigned AppKit Stage 08 candidate and acceptance evidence as historical local validation. They do not imply a current plan to ship AppKit. Before Tauri beta, verify its own complete operator workflow and target-specific packaging on each supported platform.
- Defer automated migration from unreleased AppKit and older local Tauri development installations. Preserve fail-closed helper compatibility checks and document manual fixture reset for development use. Once beta users hold real data, define an upgrade path before changing their installed service or storage layout.

## Consequences

New operator features should normally be implemented in the shared Rust service and Tauri UI. AppKit work should target concrete regressions or reference tests that reveal backend behavior. Tauri still lacks several AppKit authority groups, including manual terminal input, lifecycle controls, environment editing, disclosure, export, and retention; those remain release work.
