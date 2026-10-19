# ADR 0001 — Rust core with a narrow Swift boundary

Date: 2026-10-19  
Status: accepted  
Related stage: 00  
Supersedes: none

## Context and objective

Hermetic needs a macOS-native operator experience while keeping parsing, state transitions, persistence rules, and future non-macOS services portable. Stage 00 must establish a compilable foundation without creating empty implementations of later-stage behavior or implying that command execution exists.

The boundary must also make ownership and failure behavior explicit. Swift and Rust cannot share language-managed objects, and a Rust panic must never unwind into Swift.

## Options and evidence

1. **Rust core plus Swift host through a C ABI.** This preserves the proposed portability boundary and lets later native UI work remain in SwiftUI/AppKit. It adds two toolchains, serialized messages, manual ABI evolution, and cross-language memory ownership.
2. **All Swift initially.** This removes the immediate FFI cost but moves portable engine work into an Apple-specific implementation or creates a larger later rewrite.
3. **Expose Rust objects directly.** This reduces serialization but couples Swift to Rust layout and lifetimes, making compatibility and ownership harder to audit.

Local evidence on arm64 macOS 26.3.1:

- rustc/cargo 1.90.0 with Rustfmt and Clippy are installed; Cargo's workspace and lockfile behavior were checked through the installed official command documentation.
- Apple Swift 6.3.3, Xcode 26.6, macOS SDK 26.5, and bundled `swift format` 6.3.0 are installed; SwiftPM build/cache/linker options were checked through the installed official command documentation.
- A SwiftPM executable successfully linked the Rust static archive, passed a versioned JSON command, decoded the correlated event, and released the opaque Rust response.

No terminal, shell, Ghostty, SQLite, Keychain, or MCP dependency was selected in this stage.

## Decision and rationale

Use a portable Rust workspace with a separate C ABI adapter and a Swift native-host package.

- `hermetic-core` owns versioned, serializable command/event types. Stage 00 implements only a stateless `probe` command.
- `hermetic-ffi` owns all C symbols, status mapping, panic containment, and opaque response allocation.
- Input is borrowed only for the duration of `hermetic_handle_command`. A successful call returns an opaque response whose byte view remains valid until exactly one call to `hermetic_response_free`.
- Swift communicates with Rust through JSON envelopes carrying `protocol_version` and `request_id`. No Rust database, domain object, or internal pointer crosses the boundary.
- The Swift harness is a command-line integration target. It proves the boundary but is not the product UI and establishes no minimum supported macOS release.

The planned repository structure is incremental:

- Portable engine behavior lives under `crates/`.
- The shell controller is added in Stage 01, application-service orchestration in Stage 03, and the MCP bridge in Stage 06 when each has working behavior.
- macOS host code lives under `apps/macos/`; shared fixtures and build entry points live under `fixtures/` and `scripts/`.

Unimplemented crates and placeholder abstractions are deliberately omitted.

## Consequences and validation

- Every ABI change must preserve or deliberately advance the protocol version and keep the public C header synchronized with Rust exports.
- Serialization and allocation add overhead, but keep event batches ownership-safe and allow independent Swift/Rust evolution.
- The adapter converts known protocol failures into stable status codes and contains panics as internal failures. Error diagnostics are not yet returned over the C boundary.
- The repository pins Rust 1.90.0, Swift tools 6.3, Xcode 26.6, and exact Cargo dependencies. `Cargo.lock` is committed.
- Swift build scripts use repository-local caches and disable SwiftPM's nested sandbox. The package has no remote dependencies or build plugins; this avoids nested-sandbox failure in managed development environments without expanding application behavior.
- Stage 01 must validate the independent terminal/shell boundary before Ghostty or a shell integration becomes a production dependency.

Validation is recorded in [Stage 00 foundation validation](../validation/stage-00-foundation.md).

## Implementation links

- `crates/hermetic-core`
- `crates/hermetic-ffi`
- `apps/macos/HermeticFoundationHarness`
- `WORKLOG.md`, entry STAGE-00-001

