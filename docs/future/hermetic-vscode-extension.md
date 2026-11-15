# Future direction — Hermetic Visual Studio Code extension

Status: feasible with prerequisites; research recommendation, not yet an implementation commitment  
Recorded: 15 November 2026

## Intent

Investigate a Visual Studio Code extension as an additional Hermetic operator frontend. It should
bring project/runbook navigation, immutable review, approval, controlled execution, retained output,
and disclosure workflows into the editor without turning the VS Code extension host into the engine
or weakening the separation between agent actions and human authority.

The extension is not a replacement for the AppKit application, a transport for the existing MCP
authority, or evidence of cross-platform support. Like the proposed TUI, it should reuse a
frontend-neutral operator service and preserve every controller-side policy check.

## Feasibility conclusion

A desktop VS Code extension is technically feasible and maps well to supported extension surfaces.
The recommended first target is local VS Code Desktop on macOS, connected to a separately supervised
local Hermetic operator service.

It should not initially support vscode.dev, Codespaces, SSH, Dev Containers, WSL, or execution on a
remote workspace host. VS Code may run an extension in a local Node.js host, a browser worker, or a
remote Node.js host depending on product and configuration. Hermetic currently depends on local
macOS Keychain, Unix PTYs/process groups, encrypted local capture, and Bash execution, so treating
those locations as interchangeable would be incorrect.

The extension host must not own a live run. Extension hosts can activate lazily, restart during an
extension update or editor reload, and disappear when a window closes. Durable run state, the PTY,
capture, approval binding, manual-input generations, cleanup jobs, and MCP service therefore belong
in a process whose lifecycle is independent of the editor.

## Recommended architecture

```text
VS Code desktop
┌─────────────────────────────────────────────────────────────┐
│ Hermetic extension (TypeScript, local UI extension host)    │
│  ├── Activity Bar tree: projects / sessions / runbooks      │
│  ├── review editor: immutable source and diffs              │
│  ├── inspector views: settings, scope, lifecycle            │
│  ├── output/history views                                   │
│  └── explicit operator commands                             │
└──────────────────────────┬──────────────────────────────────┘
                           │ authenticated operator IPC
                           ▼
┌─────────────────────────────────────────────────────────────┐
│ separately supervised Hermetic operator service             │
│  ├── immutable runbooks and reviews                         │
│  ├── approval and execution engine                          │
│  ├── controller-owned shell / PTY                           │
│  ├── environment revisions and secure-store resolution      │
│  ├── encrypted capture, disclosure, export, and retention   │
│  └── agent-facing MCP socket with separate credentials      │
└─────────────────────────────────────────────────────────────┘
```

The operator IPC and MCP IPC must remain different authority surfaces. An MCP credential must never
be accepted for operator commands, and an extension message must never be translated into an MCP
request as a shortcut. The service remains the final authority for every intent.

The existing child-process JSON-lines operator bridge is a useful protocol prototype, but its
lifetime is currently owned by AppKit. Before building the extension, extract a versioned service
contract and run it in a separately supervised process. On macOS this could be an installed
LaunchAgent or another deliberately selected local service mechanism. Use an owner-only Unix socket
plus an installation-scoped frontend credential; store only its digest service-side and store the
credential using VS Code `SecretStorage` or another audited local secure-store handoff. Same-user
process compromise remains inside the documented local trust boundary.

## VS Code presentation mapping

### Navigation

Contribute a Hermetic Activity Bar container with native tree views for:

- review queue;
- projects, sessions, and runbooks;
- immutable versions; and
- active and recent runs.

`TreeDataProvider` and `TreeView` provide native selection, accessibility, context menus, refresh,
badges, and editor command integration. Tree items should carry opaque stable IDs, never configured
environment values or raw transcript content.

### Immutable review

Use an editor-area webview panel or read-only custom editor for source, full diff, command diff, and
history. The extension should request already parsed/versioned review models from the service rather
than reparsing Markdown in TypeScript. Exact execution text and version hashes must come from the
same stored parser result used by the engine.

A normal text document is attractive for source display, but virtual documents and editor
decorations are better suited only when the content is strictly read-only and URI identity is bound
to a version. A webview is likely necessary for the combined diff/settings/approval workflow. It
must use a restrictive content security policy, a nonce for scripts, `localResourceRoots: []` unless
packaged assets are required, no remote resources, and schema-validated messages in both directions.
Never inject runbook text or terminal output into HTML.

### Commands and approval

Expose explicit commands for mark reviewed, approve selected step(s), approve whole runbook, cancel,
retry, skip, continue, restart, finish, terminate, and force-kill. Keep dangerous actions visually
and semantically distinct. VS Code `when` clauses may hide unavailable commands, but the extension
must also validate local state and the service must revalidate the intent.

Approval requests must contain stable version, environment-revision, initial-cwd, shell/settings,
and exact ordered step IDs. The service, not the webview, constructs or validates the approval
snapshot. Whole-runbook approval remains an explicit choice and must not become a default command.

### Environments and secrets

Environment discovery remains name-only plus secret-backed flags. A Quick Pick is suitable for
selecting an environment; revision editing requires a dedicated constrained form because secrets,
preserve-existing intent, validation findings, and destructive confirmation are too complex for a
sequence of loosely related input boxes.

Do not place environment values in workspace settings, `workspaceState`, `globalState`, logs,
telemetry, webview persistence, or virtual documents. VS Code `SecretStorage` may hold the
extension-to-service credential, but Hermetic runtime secrets should continue to use the service's
secure-store abstraction and immutable environment revisions.

### Output and terminal interaction

The safest first version shows bounded, captured output and retained history in a read-only view.
It does not connect manual input.

VS Code exposes `Pseudoterminal`, including input and resize callbacks, but writing child PTY bytes
directly into an integrated terminal would hand untrusted escape sequences to VS Code's terminal
renderer. It also makes it harder to distinguish human input from protocol replies and to ensure
that extension reloads cannot bypass input-generation checks.

For interactive parity, prototype one of these approaches after the read-only workflow works:

1. Parse controller-owned PTY output into terminal state and render bounded cells/styles in a
   sandboxed webview terminal component with links, clipboard, notifications, and host requests
   disabled unless explicitly mediated.
2. Emit a deliberately sanitized terminal stream through `Pseudoterminal`, accepting reduced
   terminal fidelity and proving that unsupported control sequences cannot reach host integrations.

In either design, keyboard, paste, mouse, protocol replies, and resize are separate typed messages.
Every human write carries a manual-input gate generation that the controller rechecks. Closing a
view or reloading VS Code cannot implicitly enable input, resume automation, cancel a run, or mark an
unknown outcome successful.

## Trust, lifecycle, and location rules

- Declare `extensionKind: ["ui"]` for the initial macOS desktop extension so it stays near the local
  service. Do not silently fall back to a remote or browser extension host.
- Declare limited untrusted-workspace support. Read-only service navigation may remain available,
  but importing workspace content, using workspace paths, preparing, approving, or executing must
  require `workspace.isTrusted` and service-side validation. A hidden command is not an access check.
- Never derive an executable or service path from workspace settings. Package and verify the helper,
  or connect to an independently installed service through a fixed, authenticated discovery path.
- Reconnect after activation/reload and rebuild presentation state from the service. Do not infer a
  run outcome from a lost subscription.
- Treat multiple VS Code windows as concurrent frontends. Service-side revisions, idempotency keys,
  optimistic versions, and event cursors prevent one window from overwriting another's state.
- Apply backpressure and bounded event batches. Large transcripts must not block the extension host
  or be retained wholesale in webview memory.
- Disable telemetry for source, commands, cwd, environment names/values, output, annotations,
  credentials, and disclosures. Product telemetry, if ever added, requires a separate privacy plan.

## Remote-workspace boundary

Remote support is a separate architecture, not a manifest flag. A local UI extension cannot assume
that a remote workspace path exists locally, while a workspace extension running remotely must not
assume access to the user's local Keychain or local service socket.

Choose and validate one model before claiming remote support:

- **Local execution:** preserve remote resource URIs for importing source, but explicitly execute on
  the local Mac and show that boundary before approval. This may surprise users and is unsuitable
  for runbooks intended for the remote host.
- **Remote Hermetic service:** install and authenticate a service on the workspace host, then provide
  platform-specific PTY, process, secure-store, capture, and packaging evidence there.
- **Split service/runner:** keep approval and records local while delegating execution to an attested
  remote runner. This is a new distributed trust and failure model and is well beyond a first
  extension.

The recommended prototype rejects remote windows with a clear explanation rather than guessing.
VS Code for the Web is also out of scope because a browser extension host cannot start the required
local processes or access the macOS service directly.

## Suggested implementation sequence

1. Formalize and version the frontend-neutral operator-service protocol, including event cursors,
   reconnect snapshots, typed errors, capability negotiation, and operator authentication.
2. Extract the AppKit-owned bridge into a separately supervised macOS service; reconnect AppKit to
   it and rerun all existing operator-boundary tests before adding another frontend.
3. Create an unpublished desktop-only TypeScript extension with service health and a read-only tree
   for projects, sessions, runbooks, versions, and retained runs.
4. Add immutable source and diff review using service-provided models; test large documents,
   accessibility, theme/high-contrast behavior, and webview injection resistance.
5. Add mark-reviewed and approval commands with exact confirmation summaries, stale-version tests,
   multiple-window races, and workspace-trust gating.
6. Add environment selection/editing, lifecycle controls, history, annotations, disclosure/export,
   and retention confirmations one authority group at a time.
7. Add bounded live captured output and reconnect behavior without manual input.
8. Prototype neutralized interactive terminal presentation; enable manual input only after gate
   generation, paste race, resize, protocol-reply separation, reload, and crash tests pass.
9. Package a local VSIX and test VS Code Stable on a clean macOS account. Marketplace publication,
   auto-installing helpers, signing, remote execution, and other operating systems remain separate
   release decisions.

## Prototype gates

- **V1 — lifecycle:** a live run survives extension-host reload and VS Code window closure; reconnect
  reports its honest current/unknown state.
- **V2 — authority:** no webview message, command URI, MCP credential, workspace setting, or stale
  UI state can approve, execute, disclose, delete, or enable manual input without service validation.
- **V3 — immutable review:** displayed source, diffs, exact commands, and approval IDs derive from the
  same immutable parser result; switching versions invalidates stale approval UI.
- **V4 — hostile content:** Markdown, annotations, paths, and output cannot inject HTML/scripts,
  load remote resources, activate commands, open links, or access clipboard/system integrations.
- **V5 — concurrency:** two windows and AppKit can observe and act without lost updates, duplicate
  effects, or authority confusion.
- **V6 — bounded output:** high-volume output remains responsive and recoverable without dropping
  encrypted capture evidence or pretending the live view is complete.
- **V7 — input gate:** manual keyboard/paste/mouse writes are generation-bound, invalidated on close,
  separate from protocol replies, and require explicit automation resume.
- **V8 — packaging:** an unpublished VSIX connects only to the expected signed/local service, stores
  no plaintext credential or environment value, and fails closed when components are unavailable.

## Recommendation

Proceed, but begin with the shared operator service rather than extension UI. A read-only VS Code
prototype is low risk once that service exists and is the best way to validate navigation, review,
reconnect, and editor ergonomics. Approval and execution should follow only after V1–V5 pass;
interactive terminal input should remain last.

## Official API references reviewed

- [Extension host locations and runtimes](https://code.visualstudio.com/api/advanced-topics/extension-host)
- [Remote extension architecture](https://code.visualstudio.com/api/advanced-topics/remote-extensions)
- [Tree View API](https://code.visualstudio.com/api/extension-guides/tree-view)
- [Webview API and security guidance](https://code.visualstudio.com/api/extension-guides/webview)
- [Custom Editor API](https://code.visualstudio.com/api/extension-guides/custom-editors)
- [Workspace Trust extension guide](https://code.visualstudio.com/api/extension-guides/workspace-trust)
- [Common capabilities and SecretStorage](https://code.visualstudio.com/api/extension-capabilities/common-capabilities)
- [VS Code API reference, including terminal and pseudoterminal APIs](https://code.visualstudio.com/api/references/vscode-api)

## Scope boundary

No VS Code extension implementation is authorized by this research. The AppKit application remains
the validated operator frontend. Service extraction, extension prototyping, Marketplace publication,
remote execution, and non-macOS support each require a separately authorized plan and evidence.
