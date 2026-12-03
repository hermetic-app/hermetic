# Portability boundaries and future adapters

Hermetic has an unsigned local macOS Tauri candidate; it has no public release or validated Linux or Windows desktop build. [ADR 0034](decisions/0034-tauri-only-operator-app.md) makes Tauri the sole operator desktop app on every supported platform. The Swift/AppKit candidate is deprecated historical work. Portable Rust owns runbook parsing/versioning/diffs, approvals, immutable execution evidence, disclosure/retention policy, storage contracts, and the MCP-facing authorization model. Native/process capabilities remain adapters.

## Linux

The Rust shell controller runs on Ubuntu 24.04.4 LTS arm64 with Rust 1.100.1 and Bash 5.2.21. It shares the macOS controller, including its separate Bash completion channel, serialized input gate, and foreground process-group signalling. On Linux the controlled child environment uses `C.UTF-8` and a baseline PATH without Homebrew directories.

`make check-shell` passed Clippy, one step-integrity test, and all 16 real-PTY tests. The suite covers 26 exact sourced Bash blocks, persistent and isolated shell state, resize, interrupt and escalation, unknown outcomes on shell or control-channel loss, and manual-input gating. `make check-portable` passed Clippy and 20 core/FFI tests. Both checks run without Swift or Xcode.

The foreground `operator-bridge` now runs on the same Ubuntu target with explicit `--fake-secrets` and owner-only fixture directories. On Linux, the operator socket checks the connection UID through `SO_PEERCRED` as well as requiring the application credential. A database sidecar lock prevents a second bridge from opening the same fixture database concurrently.

`make check-engine` exercises approval, real-PTY execution, encrypted capture with synthetic secrets, recovery without replay, and authenticated socket reconnect and receipt recovery. The fake store lives in process memory. Metadata and receipts survive a bridge restart, while decrypting captures from a previous bridge process requires a persistent secure store.

The next milestone is a Linux secure-store adapter such as Secret Service with defined locked, denied, and unavailable behavior, including retained-output decryption after a helper restart. The desktop port also needs per-user supervision, Tauri/xterm.js integration, and native packaging. Linux rendering, other distributions and architectures, and full acceptance remain unverified. Distribution must choose supported shells and reject incompatible runbooks.

Risks include terminal/locale variance, Secret Service availability in headless sessions, filesystem permission defaults, desktop packaging fragmentation, process-group behavior, and renderer/input/accessibility differences.

## Windows

A Windows port needs a ConPTY and job/process-tree controller, Tauri/xterm.js terminal input integration, DPAPI or Credential Manager secure storage, named-pipe ACLs, Windows-native path/permission semantics, signing/install packaging, and an explicitly supported shell contract. Bash runbooks are not automatically PowerShell or `cmd.exe` runbooks.

Risks include completion protocol design across shell families, signal/cancellation semantics, job containment, encoding/line-ending behavior, environment-name rules, secure-store identity scope, named-pipe authorization, and different filesystem deletion guarantees.

## Port acceptance

Each port must rerun the 26-criterion matrix and the fault/performance workloads on actual target systems. It must preserve controller ownership, separate human input from terminal protocol replies, fail closed on secure-store errors, keep agents value-free and execution-incapable, and report unknown outcomes honestly. Shared code is not evidence that an untested platform works.
