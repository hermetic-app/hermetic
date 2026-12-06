# ADR 0035 — Unsigned open-source release

Status: accepted for the planned Tauri release, 6 December 2026.

## Decision

Publish macOS and Linux open-source packages without Apple Developer ID signing or notarization. Keep the macOS artifact clearly labelled unsigned. Provide checksums, source and build instructions, and guidance for the user-controlled Gatekeeper decision on a trusted download. Do not disable Gatekeeper globally or describe an unsigned artifact as Apple verified.

Signing and notarization are not release gates. Clean-target installation, a second-account shared `/Applications` installation, two-build helper upgrades with retained Keychain and capture access, visible permission-prompt handling, and platform-specific validation remain stable-release gates. A draft CI artifact is not published automatically; the 0.9.0 beta may be published with clearly disclosed open validation after artifact review and authorization.

## Rationale and limits

The project owner prefers an unsigned open-source distribution. An unsigned helper can acquire a different macOS Keychain identity when rebuilt, so successful local startup and protocol checks do not establish that old encrypted data remains readable. Exercise that behavior with two actual unsigned builds before release and preserve the existing guarded backup and rollback path. Users may need to choose **Open Anyway** in Privacy & Security for a trusted download; managed systems may disallow this. Checksums detect accidental changes against a trusted published value but do not replace a platform signature.
