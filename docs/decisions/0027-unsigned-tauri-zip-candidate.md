# ADR 0027 — Unsigned Tauri ZIP candidate

Status: accepted for local macOS installation testing, 27 November 2026.

## Context

The Tauri prototype built an unsigned `.app` inside Cargo's ignored target directory, while the existing release ZIP scripts package the AppKit reference app. A clean-account test needs a named, portable artifact with a checksum and a check of what is actually inside it. The Tauri bundle advertised macOS 10.13, although its bundled `hermetic-mcp` binary required 13.0.

## Decision

- Set the Tauri bundle's `minimumSystemVersion` to 13.0 and build all three macOS executables with `MACOSX_DEPLOYMENT_TARGET=13.0`. Verify the bundle plist and each Mach-O minimum rather than inferring support from the build host.
- Make a local ZIP of the unchanged Tauri `.app` using `ditto --keepParent`, with a UTC-stamped name, SHA-256 sidecar, and manifest recording architecture, bundle ID, version, source state, and unsigned/not-submitted status. Preserve the prototype identity for this test; release naming and identity can be decided before signing.
- Verify the archive by checksum and ZIP integrity, extract it into a disposable root, check the app identity, three executable architectures/minimums and system-library dependencies, then smoke the extracted operator bridge with fake secrets. Do not launch the extracted app as part of packaging; the operator will install and test the exact ZIP separately.

## Consequences

The ZIP can test copying and first launch on another macOS account or machine. It is unsigned for distribution and unnotarized, so a successful local run does not establish Gatekeeper behavior for a release. The ZIP is a local handoff artifact, not a published beta. Signed and notarized packaging requires a separate build and clean-target validation.
