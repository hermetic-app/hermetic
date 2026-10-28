# Future direction — Hermetic TUI

Status: accepted post-AppKit roadmap direction  
Recorded: 28 October 2026

## Intent

After the AppKit application has completed release validation, build `hermetic-tui` as an additional operator frontend whose interactive workflow runs entirely inside a terminal.

The TUI is not a replacement for, prerequisite of, or addition to the current macOS release scope. It follows the AppKit first release and reuses the same engine and authority boundaries.

## Agreed architecture

`hermetic-tui` should be a separate frontend over the existing operator service and portable engine:

```text
hermetic-tui
    │ operator commands and events
    ▼
operator service / bridge
    ├── immutable runbooks and review state
    ├── approvals and execution engine
    ├── shell/PTY controller
    ├── encrypted capture
    ├── disclosure and retention
    └── MCP service
```

Approval, execution, environment, capture, disclosure, and deletion policy must remain in shared services. The TUI must not reimplement or weaken those decisions in view state.

The application may continue to use platform-specific non-UI adapters where the operating system requires them, including:

- macOS Keychain;
- Linux Secret Service or another explicitly selected secure-store adapter;
- Windows Credential Manager/DPAPI;
- Unix PTYs and process groups; and
- Windows ConPTY and process/job APIs.

Removing native GUI libraries does not imply that shell execution, secure storage, packaging, or process control is automatically portable.

## Terminal presentation boundary

Child PTY bytes must not normally be forwarded raw into the outer terminal while the TUI is active. Untrusted output could otherwise clear or reconfigure the interface, activate terminal features, or escape its pane.

The preferred terminal pane is:

```text
child PTY bytes
    ↓
externally fed terminal-emulation state
    ↓
bounded rows, cells, styles, cursor, and scrollback
    ↓
TUI pane rendered through the outer terminal
```

`libghostty-vt` is a strong candidate for the terminal-state layer because it can consume a host-owned byte stream without taking PTY ownership. Selection must still be based on a fresh prototype and pinned API evidence when TUI work begins.

Raw full-terminal passthrough may be investigated as an explicit advanced fallback, but it must not become the default or silently bypass capture, input gating, system-request mediation, or UI recovery.

## Input and control invariants

- TUI navigation and child-terminal input are distinct modes.
- Human keyboard, text, paste, and mouse writes remain distinct from terminal protocol replies.
- Human writes carry the current manual-input gate generation and are rechecked by the controller.
- Closing manual mode invalidates queued human input and requires explicit automation resume.
- Interrupt, terminate, force-kill, retry, skip, continue, and restart remain separate operator actions.
- Resize flows from the outer terminal to the pane's terminal state and then to the child transport.
- Crash and panic handling must restore raw mode, cursor visibility, mouse reporting, and alternate-screen state.
- Child output cannot directly access the outer terminal's clipboard, links, notifications, or other system integrations without host policy.

## Intended workflow coverage

The TUI should eventually cover the complete operator workflow:

- project/session/runbook navigation;
- immutable source, Markdown, and diff review;
- exact step and settings review;
- environment selection and concealed secret entry;
- approval scope and run lifecycle controls;
- live terminal/captured output and manual-input state;
- history and annotations;
- MCP client pairing and grants;
- disclosure and export previews; and
- retention pressure, plans, and final confirmation.

Accessibility, keyboard discoverability, reduced-colour operation, small-terminal behavior, and operation over SSH require explicit validation. A TUI must not assume the outer terminal provides equivalent accessibility or security to AppKit.

## Suggested sequence

1. Complete the AppKit release-validation stage and preserve its acceptance evidence.
2. Formalize a frontend-neutral operator-service contract from the existing bridge.
3. Add a read-only TUI for navigation, review, diffs, and retained history.
4. Add environment editing and confirmation-bound operator actions.
5. Add safely neutralized captured-output presentation.
6. Prototype an externally fed terminal-state pane, with `libghostty-vt` as a candidate.
7. Connect manual input only after origin classification, gate invalidation, resize, and recovery tests pass.
8. Reach workflow parity on macOS before treating Linux or Windows adapters as implemented.
9. Add platform PTY/process and secure-store adapters with separate evidence for each supported OS.

## Scope boundary

No `hermetic-tui` implementation belongs in Stage 08. Stage 08 remains responsible for validating and distributing the AppKit-first macOS release. TUI implementation begins only through a separately authorized plan after that release work.
