# Portability boundaries and future adapters

Hermetic has an unsigned local macOS Tauri candidate; it has a local Debian package candidate on Ubuntu arm64 and no public release. [ADR 0034](decisions/0034-tauri-only-operator-app.md) makes Tauri the sole operator desktop app on every supported platform. The Swift/AppKit candidate is deprecated historical work. Portable Rust owns runbook parsing/versioning/diffs, approvals, immutable execution evidence, disclosure/retention policy, storage contracts, and the MCP-facing authorization model. Native/process capabilities remain adapters.

## Linux

The Rust shell controller runs on Ubuntu 24.04.4 LTS arm64 with Rust 1.100.1 and Bash 5.2.21. It shares the macOS controller, including its separate Bash completion channel, serialized input gate, and foreground process-group signalling. On Linux the controlled child environment uses `C.UTF-8` and a baseline PATH without Homebrew directories.

`make check-shell` passed Clippy, one step-integrity test, and all 16 real-PTY tests. The suite covers 26 exact sourced Bash blocks, persistent and isolated shell state, resize, interrupt and escalation, unknown outcomes on shell or control-channel loss, and manual-input gating. `make check-portable` passed Clippy and 20 core/FFI tests. Both checks run without Swift or Xcode.

The foreground `operator-bridge` uses the unlocked persistent default Secret Service collection on Linux. It requires owner-only runtime directories, checks the operator socket's peer UID and application credential, and holds a database sidecar lock for the life of the bridge. Use explicit `--fake-secrets` only with a separate disposable fixture root.

On Ubuntu arm64, an isolated GNOME Keyring fixture exercised approval and execution through the operator socket, then decrypted the same retained transcript after killing and restarting the bridge. See the [Linux Secret Service validation](validation/linux-secret-service.md) for the command, startup failure cases, and tested scope.

The Linux bridge can also run under a transient systemd user unit. The isolated supervision fixture verified that systemd replaces a killed bridge and the replacement decrypts retained output using the same keyring. See the [Linux supervision validation](validation/linux-systemd-supervision.md). The native Tauri/xterm.js desktop has exercised review, approval, live output, retained capture after a bridge restart, and MCP pairing on [Ubuntu arm64](validation/linux-tauri-desktop.md). The [Ubuntu 24.04 arm64 Debian candidate](validation/linux-tauri-deb.md) has passed native desktop launch and sidecar checks. The Linux desktop manages compatible idle [helper upgrades](validation/linux-systemd-supervision.md#managed-helper-upgrades). Clean-machine installation and full target acceptance remain open. Distribution must choose supported shells and reject incompatible runbooks.

Risks include terminal/locale variance, Secret Service availability in headless sessions, filesystem permission defaults, desktop packaging fragmentation, process-group behavior, and renderer/input/accessibility differences.

## Windows

A Windows port needs a ConPTY and job/process-tree controller, Tauri/xterm.js terminal input integration, DPAPI or Credential Manager secure storage, named-pipe ACLs, Windows-native path/permission semantics, signing/install packaging, and an explicitly supported shell contract. Bash runbooks are not automatically PowerShell or `cmd.exe` runbooks.

Risks include completion protocol design across shell families, signal/cancellation semantics, job containment, encoding/line-ending behavior, environment-name rules, secure-store identity scope, named-pipe authorization, and different filesystem deletion guarantees.

## Port acceptance

Each port must rerun the 26-criterion matrix and the fault/performance workloads on actual target systems. It must preserve controller ownership, separate human input from terminal protocol replies, fail closed on secure-store errors, keep agents value-free and execution-incapable, and report unknown outcomes honestly. Shared code is not evidence that an untested platform works.
