# Portability boundaries and future adapters

Hermetic has an unsigned local macOS Tauri candidate; it has no public release or validated Linux/Windows build. [ADR 0034](decisions/0034-tauri-only-operator-app.md) makes Tauri the sole operator desktop app on every supported platform. The Swift/AppKit candidate is deprecated historical work. Portable Rust owns runbook parsing/versioning/diffs, approvals, immutable execution evidence, disclosure/retention policy, storage contracts, and the MCP-facing authorization model. Native/process capabilities remain adapters.

## Linux

A Linux port needs a Unix PTY/process-group shell controller with the same explicit completion channel; the Tauri/xterm.js terminal view; a secure-store adapter such as Secret Service with well-defined locked/denied/unavailable states; owner-only runtime socket and credential paths; native packaging; and target validation. Distribution must choose supported shells and reject incompatible runbooks rather than translate them.

Risks include terminal/locale variance, Secret Service availability in headless sessions, filesystem permission defaults, desktop packaging fragmentation, process-group behavior, and renderer/input/accessibility differences.

## Windows

A Windows port needs a ConPTY and job/process-tree controller, Tauri/xterm.js terminal input integration, DPAPI or Credential Manager secure storage, named-pipe ACLs, Windows-native path/permission semantics, signing/install packaging, and an explicitly supported shell contract. Bash runbooks are not automatically PowerShell or `cmd.exe` runbooks.

Risks include completion protocol design across shell families, signal/cancellation semantics, job containment, encoding/line-ending behavior, environment-name rules, secure-store identity scope, named-pipe authorization, and different filesystem deletion guarantees.

## Port acceptance

Each port must rerun the 26-criterion matrix and the fault/performance workloads on actual target systems. It must preserve controller ownership, separate human input from terminal protocol replies, fail closed on secure-store errors, keep agents value-free and execution-incapable, and report unknown outcomes honestly. Shared code is not evidence that an untested platform works.
