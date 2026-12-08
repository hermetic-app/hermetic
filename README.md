# Hermetic

Hermetic is a desktop app for reviewing and running Markdown runbooks submitted by AI agents. An agent proposes a version; you inspect its commands, approve what runs, and decide which results to share.

## Installation

Hermetic is currently in beta. Check releases for pre-built binaries.

- **macOS:** follow the [Tauri app guide](apps/tauri/README.md) to build and try the app locally.
- **Ubuntu 24.04 arm64:** follow the [Debian package instructions](docs/validation/linux-tauri-deb.md).

Only install builds from a source you trust, and verify their published checksums. Clean-account installation and helper-upgrade validation are still pending.

### Opening an unsigned macOS build

The macOS beta is not notarized by Apple. After copying `Hermetic.app` to `/Applications`, macOS may say it cannot verify that the app is free of malware. If you trust the verified download:

1. Try to open `/Applications/Hermetic.app` and dismiss the warning.
2. Open **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway**.
3. Authenticate if prompted, then click **Open** when the warning returns.

**Open Anyway** is available for about an hour after the failed launch; if it is absent, try opening the app again and check Privacy & Security immediately. On macOS 15 and later, Control-click does not override this Gatekeeper warning. Use the [Apple first-launch instructions](https://support.apple.com/en-us/102445); do not disable Gatekeeper globally.

## What it does

Hermetic keeps immutable runbook versions and shows their source, changes, and executable steps before approval. Each run uses its own persistent shell. You can pause, inspect attempts and terminal output, provide manual input when explicitly enabled, and release selected results to a paired client. Environment values can come from the operating system’s secure store; retention cleanup requires confirmation.

## Important limits

Approved commands run with your account privileges: **Hermetic is not a sandbox**. Keep secrets out of runbook text. Output masking is best effort, and exported or disclosed copies cannot be recalled.

For the full workflow and security guidance, see the [Tauri app guide](apps/tauri/README.md). Architecture, development commands, and release status are in the [project details](docs/project-details.md).
