# ADR 0009: Local unsigned release candidate and explicit distribution gates

- Status: accepted for Stage 08
- Date: 31 October 2026

## Context

Hermetic needs a reproducible macOS artifact, but this checkout has no authorized Developer ID/notarization credentials, clean second target, x86_64 target, or publication authority. Treating an ad-hoc or unsigned artifact as publicly releasable would collapse build validation into distribution trust.

## Decision

Build one self-describing arm64 app and archive locally, with release-mode executables, exact renderer pin, component inventory, deployment target, source revision/state, license/notices, and deterministic helper layout. Verify Mach-O architecture/minimum OS/dynamic libraries/resources and smoke the bundled bridge. Keep signing and notarization as separate opt-in scripts that refuse absent credentials. Never weaken Gatekeeper or claim unavailable target coverage.

Call the artifact a local unsigned release candidate. Product criteria and P7 distribution gates are reported separately: passing behavior on the tested host does not pass signing, notarization, clean-machine, architecture, older-runtime, or publication gates.

## Consequences

- Developers can reproduce and inspect the local candidate without possessing release credentials.
- The archive cannot be presented as a public installable release.
- A clean committed-source rebuild, authorized signing/notarization, clean-target matrix, and legal/component review remain mandatory before publication.

## Evidence

See the Stage 08 release-candidate report, performance/fault report, acceptance matrix, and worklog.
