# Hermetic

Hermetic is a desktop app for reviewing and running Markdown runbooks submitted by AI agents. An agent proposes a version; you inspect its commands, approve what runs, and decide which results to share.

## Installation

Hermetic 0.9.0 is being prepared as an **unsigned beta**. Its macOS and Ubuntu artifacts will be built by GitHub Actions and reviewed as a draft prerelease before publication. The available local packages are test candidates:

- **macOS:** follow the [Tauri app guide](apps/tauri/README.md) to build and try the app locally.
- **Ubuntu 24.04 arm64:** follow the [Debian package instructions](docs/validation/linux-tauri-deb.md).

Only install builds from a source you trust, and verify their published checksums. macOS may require an explicit [**Open Anyway** decision](https://support.apple.com/en-us/102445) in Privacy & Security for an unsigned download. Clean-account installation and helper-upgrade validation are still pending.

## What it does

Hermetic keeps immutable runbook versions and shows their source, changes, and executable steps before approval. Each run uses its own persistent shell. You can pause, inspect attempts and terminal output, provide manual input when explicitly enabled, and release selected results to a paired client. Environment values can come from the operating system’s secure store; retention cleanup requires confirmation.

## Important limits

Approved commands run with your account privileges: **Hermetic is not a sandbox**. Keep secrets out of runbook text. Output masking is best effort, and exported or disclosed copies cannot be recalled. A missing completion may mean an unknown outcome; Hermetic does not automatically retry it.

For the full workflow and security guidance, see the [Tauri app guide](apps/tauri/README.md). Architecture, development commands, and release status are in the [project details](docs/project-details.md).
