# ADR 0034 — Tauri is the only operator desktop app

Status: accepted product direction, 3 December 2026. Supersedes the AppKit reference-client maintenance decision in [ADR 0018](0018-tauri-release-appkit-reference.md).

## Context

The Swift/AppKit app established and validated the original macOS workflow, but it has never had a public release. The Tauri app now exercises the shared Rust operator service and provides the operator workflow. Continuing to develop two desktop apps would split work across user interfaces and release paths.

## Decision

- Tauri with React, TypeScript, and xterm.js is the only operator desktop app to develop and release on every supported platform. This is the product direction, not a claim that every platform already has a working build.
- Keep runbook parsing, execution authority, PTY control, persistence, disclosure, retention, and MCP authorization in the shared Rust backend. Add narrow native adapters for platform-specific process, secure-store, IPC, supervision, and packaging needs. Do not duplicate this logic in the webview.
- Deprecate and freeze the Swift/AppKit app. Do not add features, fix UI defects, maintain service compatibility, or require its build or fixtures as ongoing development or release gates. Its source, stage records, and local acceptance evidence may remain as historical material until removed separately.
- Direct new desktop UI work and validation to Tauri. Validate each platform's Rust adapters, Tauri integration, packaging, and acceptance behavior on that actual target before calling it supported.

## Consequences

The previous AppKit reference-client maintenance plan in ADR 0018 no longer applies. Existing AppKit scripts and documentation record the unreleased candidate; they are not a current distribution path. No public AppKit migration path is required. macOS Tauri is the current implementation and remains an unsigned local candidate; Linux and Windows require platform adapters and validation before support can be claimed. A future VS Code frontend can use the same Rust service boundary without sharing Tauri UI code.
