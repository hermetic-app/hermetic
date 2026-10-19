# Hermetic — Application Specification

Status: Draft for review  
Version: 0.2  
Date: 18 October 2026

## 1. Purpose

Hermetic is a human-operated runbook application that executes shell commands supplied in Markdown and records their results.

An agent submits a runbook through the Model Context Protocol (MCP). A human operator examines the document, reviews changes from earlier versions, selects an execution environment, and decides which commands to execute. Hermetic retains the submitted document, execution history, and captured output.

Results may be returned to the agent through MCP, but this is optional. The operator can use Hermetic without returning results and can continue the conversation through another channel.

## 2. Goals

- Make agent-proposed shell operations easy for a human to inspect and execute.
- Keep explanations and executable commands together in a readable Markdown document.
- Support multiple named environments that supply initial shell environment variables.
- Preserve every accepted runbook version and associate executions with the exact version used.
- Show how commands change within the same project and session.
- Record what was executed, where, when, by whom, and with what result.
- Let the operator control whether execution details and output are exposed to an agent.

## 3. Scope and assumptions

The following product decisions apply to the first release:

- The first release executes commands on the machine running Hermetic.
- One operator uses a local application with an MCP interface and a human-facing review interface.
- Projects group related work; sessions group a particular task or conversation within a project. Each session can contain multiple independently versioned runbooks.
- Runbooks contain explicitly marked executable shell blocks.
- Commands run sequentially, with human control over advancement.
- Each run owns a persistent shell shared by its steps. Separate runs and runbooks do not automatically share a shell.
- macOS is the first supported platform, with platform-specific integrations isolated to support future Windows and Linux ports.
- The operator interface includes an embedded terminal. Ghostty is the preferred candidate, subject to an embedding prototype.
- Interactive commands are supported through an explicit manual-input gate.

Remote execution, implementation language, UI framework, database, MCP transport, and the initial supported shell set remain technical design decisions.

## 4. Core concepts

| Concept | Meaning |
| --- | --- |
| Project | A persistent grouping of related runbooks and sessions. |
| Session | A task or conversation within a project containing multiple runbooks. |
| Runbook | A logical Markdown document belonging to a session. |
| Runbook version | An immutable snapshot of submitted or operator-edited Markdown. |
| Step | An explicitly executable shell block with a stable identifier. |
| Environment | A named, versioned collection of initial environment variables. |
| Run | An execution attempt against one runbook version and initial environment revision, owning a persistent shell. |
| Step attempt | A single execution of one step within a run. |

Project, session, and runbook identity must use explicit identifiers. Similar titles or document contents must not silently merge unrelated work.

## 5. Main workflow

1. An agent creates or selects a project and session through MCP.
2. The agent submits Markdown, creating a runbook or a new version of an existing runbook.
3. Hermetic validates the document and returns its identifiers, validation findings, and a review reference.
4. The operator opens the runbook, reads its explanation and commands, and compares it with an earlier version where applicable.
5. The operator selects an environment and working directory.
6. Hermetic presents the exact commands and execution settings for review.
7. The operator approves one step, a selected sequential set, or the whole runbook.
   Hermetic starts a persistent shell for the run and advances within that approved unit.
8. Hermetic captures output and execution status while allowing cancellation.
9. The operator examines the results and may add notes.
10. If desired, the operator makes a summary or selected output available to the agent. Otherwise, results remain available only to the operator.

Submitting a document must never execute it. An MCP request must not substitute for the operator's execution approval.

## 6. Markdown runbook format

### 6.1 Document structure

A runbook is UTF-8 Markdown containing ordinary prose, headings, and fenced code blocks. Original source text must be preserved.

For the first release, executable blocks use the proposed info-string syntax:

````markdown
# Check application health

Confirm the target before inspecting the service.

```bash hermetic:step id=check-target
printf 'Target: %s\n' "$TARGET_NAME"
pwd
```

Inspect the application health endpoint.

```bash hermetic:step id=check-health
curl --fail --show-error "$BASE_URL/health"
```
````

Only blocks carrying the explicit `hermetic:step` marker are executable. Ordinary `bash`, `sh`, and other code examples remain reference material.

A step may contain a multi-line shell script. Hermetic executes the complete block as one unit and records one resulting exit status. It does not infer independent commands from shell syntax or terminal prompts.

### 6.2 Validation

- Every executable block must have a unique, non-empty step ID within the document.
- The shell language must be supported by the installed executor.
- Invalid or unsupported executable blocks must block execution of the affected runbook version and produce useful diagnostics.
- Documents without executable steps may be stored and reviewed but cannot start a run.
- Markdown rendering must not execute embedded HTML, scripts, or linked content.
- Command text must reach the shell without templating or application-level interpolation. Environment variables are expanded by the selected shell.

Step IDs should remain stable when a step is revised. Changing an ID is treated as removing one step and adding another.

### 6.3 Metadata

Project, session, runbook, parent version, and title are provided through the submission API. Markdown front matter is optional descriptive content in the first release and does not override execution settings or identity.

## 7. Environments

The operator can create, view, edit, duplicate, and delete named environments.

Each environment contains:

- A stable ID and display name.
- An optional description.
- Environment variable names mapped to literal values or operating-system secure-store references.
- A designation for sensitive values.
- An immutable revision identifier for each saved change.

The operator chooses an environment before execution. An agent may suggest an environment by ID or name, but cannot silently select or modify the effective environment.

### 7.1 Initial shell environment

Hermetic constructs the shell environment from a documented minimal host baseline plus the selected environment's variables. Selected variables override baseline values. It must not inherit the application's entire process environment implicitly.

The review interface shows the effective non-sensitive variables and names of sensitive variables. Secret values remain concealed by default.

The selected environment revision initializes the shell once, when the run starts. Exports, directory changes, shell variables, functions, and other shell state can carry into subsequent steps. For example, a step may export a discovered resource identifier for later commands to use. The initial environment revision remains unchanged; live shell state is distinct from stored environment configuration.

The initial working directory and shell executable are explicit run settings. Later steps use the current directory established by earlier steps. User shell startup files are disabled by default to avoid hidden initialization. A shell cannot change language midway through a run; incompatible step declarations must be rejected before execution.

### 7.2 Secrets

Variables may reference entries in the operating system secure store. On macOS this integration uses Keychain; later ports provide equivalent platform adapters. Sensitive values entered through Hermetic must be stored securely rather than as plaintext configuration.

Resolve secure-store references when starting the shell. Missing entries or denied access block startup with an operator-visible explanation. Record the reference and environment revision, never a plaintext secret snapshot. Changes to a secure-store value do not create an environment revision unless its reference changes; consequently an environment revision alone cannot reproduce historical secret values.

Environment APIs exposed to agents return names only, never literal or secure-store values. Values must not appear in Markdown exports or environment history displays. Commands can still print values, so this API restriction does not replace operator-controlled output disclosure.

Captured output may itself contain secrets. Hermetic should mask known sensitive values as a best effort, but must not present masking as a guarantee. Output disclosure remains an explicit operator choice.

Historical execution records retain environment revision identity and non-sensitive execution context; they must not duplicate plaintext secret values into logs.

### 7.3 Agent discovery

Authorized agents can discover environment IDs and names, configured variable names, and whether a variable is secret-backed. Secure-store entry identifiers and all variable values are excluded. Discovery describes stored configuration, not variables dynamically created inside a running shell.

## 8. Execution behavior

### 8.1 Approval and execution

Execution units are configurable: one step, a selected sequential set, or the whole runbook. The operator explicitly approves the chosen unit. The interface must clearly show its scope, order, and skipped steps. A nonzero status pauses advancement by default.

Approval is bound to the exact runbook version, selected steps, initial environment revision, shell, and initial working directory. Changing these configured settings requires renewed review and a new run where the shell must be reinitialized. Expected state changes made by approved steps do not invalidate the approval. Manual input pauses advancement and requires explicit resumption as described below.

Each run uses a fixed version and settings snapshot. New submissions do not replace commands in an active run.

### 8.2 Shell semantics

- Execute each complete block in the existing run shell, without introducing a child-shell boundary that discards its exports or directory changes.
- Use explicit shell integration to identify step start, completion, and status; never infer completion from prompt appearance alone. If integration becomes unreliable, pause and mark the outcome unknown.
- Do not silently add shell flags that change script behavior.
- Record the shell executable and invocation flags.
- A step succeeds when shell integration reports a zero status for that block; this does not prove the intended operational outcome. Shell exit is distinct from step completion and ends the live shell session.
- Authors must express pipeline failure handling or early-exit behavior in their scripts when needed.
- A nonzero exit status pauses sequential execution by default. Continuing requires an operator action.
- Retrying creates a new step attempt in the current shell state and never overwrites the prior result. The interface distinguishes retrying from restarting the run in a fresh shell.
- Skipping or retrying steps does not establish that dependencies are satisfied.
- Interactive commands use the embedded terminal and the manual-input gate below.
- After a shell exits, remaining steps cannot continue in that shell. A new run is required; shell state must not be silently reconstructed.

### 8.3 Embedded terminal and manual input

The terminal displays the run shell and supports interactive applications. Keyboard and paste input are disabled until the operator checks **Allow manual terminal input — off script**, unchecked by default. Runbook-driven input and operator input are distinct execution sources.

When enabled:

- Automated advancement pauses; an already running interactive command remains available for operator input.
- A persistent off-script indicator identifies that manual interaction is permitted.
- The operator may answer prompts or enter shell commands outside the submitted runbook.
- Hermetic records the interval, affected step where applicable, and resulting terminal transcript without indiscriminately logging raw keystrokes or password input.

Disabling the checkbox blocks further manual input but does not undo changes or remove the run's manual-interaction history. Resuming scripted steps requires an explicit operator action and confirmation by shell integration that the shell is ready. If readiness cannot be established, execution remains paused.

Manual activity outside an active step is recorded separately rather than attributed to the preceding step. Disclosure bundles must identify included manual-interaction intervals so that recipients can distinguish script results from operator activity.

### 8.4 Control and interruption

The operator can cancel an executing step. Hermetic attempts to interrupt or terminate the foreground job, reports whether termination was confirmed, and distinguishes cancellation from ordinary failure. It must not assume the persistent shell remains usable: continuation requires verified shell readiness. If the shell is lost, a new run is required.

Timeouts are configurable and recorded. A timeout initiates termination; it does not imply that all side effects were undone.

If Hermetic crashes or loses track of a process, the attempt is marked interrupted or outcome unknown. It must not be automatically retried.

Hermetic does not provide transactional rollback, exactly-once side effects, or an isolation sandbox. Commands execute with the permissions of the configured executor.

## 9. Results and history

For every run, record:

- Project, session, runbook, and immutable version identifiers.
- Operator identity appropriate to the deployment.
- Selected steps, execution-unit scope, and their order.
- Manual-input intervals, off-script activity, and explicit resumption actions.
- Environment ID and revision.
- Shell executable, invocation flags, initial working directory, and execution host.
- Start and end timestamps and overall status.
- Operator notes and disclosure decisions.

For each step attempt, record:

- Step ID and exact executed script.
- Attempt number.
- Start time, end time, and duration.
- Captured terminal transcript and its step boundaries. A PTY normally combines stdout and stderr; separate stream identity is not guaranteed.
- Working directory at step start when available from shell integration.
- Exit status or termination reason when known.
- State: pending, running, succeeded, failed, skipped, cancelled, timed out, interrupted, or outcome unknown.

Output should be visible while a command runs and retained afterwards. Preserve transcript data and provide a readable representation; a final terminal screen alone is not a complete output record. Large output must be stored without exhausting application memory. Any capture limit or truncation must be explicit in both the UI and exported results.

Run summaries distinguish full success, partial execution, failure, cancellation, and uncertain outcomes. Operator annotations supplement the execution record rather than rewriting it.

## 10. Versioning and comparison

### 10.1 Immutable versions

Each submission creates an immutable version with its source Markdown, content hash, creation time, submitting source, and parent version where supplied. Repeated submission retries with the same idempotency key must not create duplicate versions.

Operator edits create another version and preserve the agent's original submission.

A submission updating an existing runbook must identify its expected parent version. A stale parent produces a conflict for explicit resolution instead of silently replacing the latest version.

### 10.2 Diff views

For versions of the same runbook within a project and session, provide:

- A full Markdown source diff.
- A command-focused diff that omits prose-only changes.
- Added, removed, modified, and reordered steps.
- Line-level changes within modified scripts.
- Changes to the declared shell.
- Clear indications when only explanations changed and executable content stayed identical.

Use stable step IDs for matching. Preserve whitespace changes in script diffs because whitespace can affect shell behavior. Do not claim semantic equivalence based on textual similarity.

The default comparison is against the preceding version, with the option to choose an earlier version. The interface also identifies the last executed version so the operator can compare against what actually ran.

Because a session can contain multiple runbooks, the submitting agent or operator must select which runbook is being revised. Cross-session comparisons may be offered manually, but must not imply shared lineage.

Previous execution results remain attached to their original version. Unchanged steps in a newer version are not marked as already executed.

## 11. MCP interface

The MCP interface is primarily for submission, inspection, and optional result retrieval. The following are conceptual tool names, pending the technical specification.

| Operation | Purpose |
| --- | --- |
| `list_projects` / `create_project` | Discover or establish a project. |
| `list_sessions` / `create_session` | Discover or establish a task session. |
| `submit_runbook` | Create a runbook or submit a new immutable version. |
| `list_runbooks` | Discover runbooks within an authorized session. |
| `list_environments` / `get_environment_schema` | Discover environment and variable names without values. |
| `get_runbook` | Retrieve an authorized document version and validation state. |
| `compare_versions` | Retrieve a document or command diff. |
| `get_review_status` | Check whether review is pending, accepted, or declined. |
| `list_runs` / `get_run_status` | Retrieve operator-authorized execution metadata. |
| `get_run_results` | Retrieve only the result content released by the operator. |

### 11.1 Submission contract

A submission includes project and session IDs, Markdown, a title for a new runbook, and a runbook ID plus expected parent version for an update. It may include an idempotency key and a short explanation of the revision.

The response includes runbook/version IDs, validation findings, review status, and a reference the operator can open.

Submission calls return promptly. They do not wait for an operator to finish reviewing or executing the document.

### 11.2 Operator authority and disclosure

MCP clients cannot approve or start execution in the first release. Approval occurs through the operator interface.

Result sharing is disabled by default. The operator can release a status summary, individual step results, selected output excerpts, or a bundle of selected results. Bundles can include multiple steps or the whole run and must preserve run, version, step, and attempt provenance. A preview shows exactly what the receiving agent will obtain, including any selected manual-interaction transcript. Disclosure is recorded against the run and receiving client.

Bundles are fixed snapshots of the approved content; later output or attempts are not added automatically. Both bundle retrieval and individual-step retrieval enforce the corresponding disclosure authorization. Any explicitly released output may contain environment values printed by commands; environment discovery APIs themselves never return values.

When results are withheld, the MCP interface returns a clear authorization state without revealing output or secret-bearing metadata. Operational state and result access are separate: missing output must not be interpreted as a failed run.

Once a client has retrieved information, later revocation cannot retract its copy.

MCP access must be authenticated and limited to authorized projects and sessions. A local transport may use operating-system access controls; a network transport requires explicit client authentication.

## 12. Human interface

The application provides:

- A project and session browser.
- A queue of submitted runbooks awaiting review.
- A Markdown reader with clearly marked executable blocks.
- Version history and full-document or command-focused diff views.
- Environment management and a pre-execution settings review.
- Configurable execution-unit controls and an embedded terminal with live output.
- An unchecked manual-input checkbox, persistent off-script indicator, and explicit resume control.
- Configurable retention limits and a cleanup preview with a deletion confirmation dialog.
- Run history with step attempts and operator notes.
- Disclosure previews and controls for releasing individual step results or result bundles to an agent, or exporting them manually.

The selected environment, execution host, working directory, and runbook version remain visible during execution.

Submitting, reviewing, approving, running, and sharing are distinct recorded actions. A document marked reviewed does not imply that it was executed.

## 13. Persistence and reliability

- Persist accepted versions and execution settings before starting commands.
- Persist a step attempt before launching its process, then update it with observed results.
- Recover incomplete attempts conservatively after restart.
- Keep original Markdown separate from execution records.
- Serialize execution within a run; concurrent independent runs require explicit operator initiation.
- Provide configurable retention age and storage-size limits, with a preview of affected records and output.
- Reaching a retention limit prompts cleanup; it must not silently delete history. Every deletion, including retention-driven cleanup, requires a confirmation dialog.
- Explain whether a deletion removes output only or complete run/version records; prevent deletion of records used by an active run.
- If storage cannot accept further capture while cleanup is deferred, pause new execution and visibly report any capture interruption; never silently discard output.
- Restart recovery preserves records, not live shell state. Environment variables alone cannot restore functions, jobs, connections, or other process state.
- Export a runbook version and associated results as a readable Markdown report, with output fenced safely and secret values excluded.
- Do not promise full reproducibility: external systems, filesystem state, installed programs, and rotated secrets may differ between runs.

### 13.1 Portability boundaries

Keep runbook parsing, versioning, diffing, approvals, retention, disclosure, and MCP contracts independent of the native UI and terminal implementation.

Provide separate interfaces for terminal rendering, shell/process control, and secure-store access. The shell controller owns process lifecycle, step submission, completion tracking, and interruption; the terminal view displays output and routes permitted input. Platform adapters handle macOS/Linux PTYs and a future Windows terminal-process implementation.

macOS is the first delivery target. Evaluate Ghostty embedding with a small prototype covering rendering, keyboard input, interactive applications, persistent exports, step completion, and cancellation before committing to a particular API. Distinguish terminal emulation/state libraries from a complete rendering and process-hosting solution. Ghostty API and renderer availability must not become assumptions in the portable runbook engine.

Platform portability does not imply script portability. Runbooks declare their shell requirements; future Windows and Linux versions reject unsupported scripts rather than silently translate them.

## 14. First-release acceptance criteria

1. An agent can submit Markdown through MCP and receive a durable version ID without any command executing.
2. An operator can inspect a runbook and execute an explicitly marked shell step.
3. Unmarked code blocks and document prose never execute.
4. Two environments can supply different initial values to the same command.
5. Environment changes create revisions; a running execution retains its selected revision.
6. An export and directory change in one step remain available in the next step of the same run; a separate run starts with its own shell.
7. Terminal transcript, timestamps, and reported completion status are retained for each attempt without falsely promising separate stdout/stderr capture.
8. Failure pauses a selected sequence; retries preserve earlier attempts.
9. Cancellation, timeout, and interrupted execution are distinguishable from success.
10. A second version of a runbook shows command additions, removals, edits, and reordering.
11. A prose-only change is identified without implying that commands changed.
12. An active run continues to use its original version after a new submission.
13. Agent result retrieval is denied until the operator releases the relevant information.
14. The operator can finish a run without returning any results to the agent.
15. A stale version update produces an explicit conflict.
16. Restarting after an incomplete attempt does not automatically rerun commands.

17. A session contains multiple independently versioned runbooks without sharing live shells automatically.
18. Interactive input is blocked until the operator enables the off-script checkbox; advancement pauses and resumption is explicit.
19. Disabling manual input preserves its recorded history, and terminal password input is not stored as raw keystrokes.
20. Agents can discover configured environment and variable names but cannot retrieve their values through environment APIs.
21. A secure-store reference resolves at run startup; a missing or inaccessible secret blocks startup without leaking its value.
22. The operator can approve one step, a selected sequence, or an entire runbook.
23. Configured retention limits produce a cleanup preview and confirmation dialog before any deletion.
24. Individual-step disclosure and fixed result bundles expose only operator-approved content with its provenance.
25. A retry uses current shell state; restarting creates a new run with a newly initialized shell.
26. The macOS embedding prototype verifies the terminal and controller boundaries before implementation choices are finalized.

## 15. Remaining technical decisions

- Initial supported shells and the shell integration protocol for reliable step boundaries and completion status.
- The specific Ghostty embedding API, rendering approach, and dependency version after prototype validation.
- Implementation language, native UI framework, database, and MCP transport.
- Default retention ages and sizes, output capture limits, and the detailed cleanup interface.
- Secure-store reference format and platform-specific implementations for future ports.
- Whether a future release should offer an explicit cross-runbook “continue in this shell” action. This is outside the first-release model; separate runs start separate shells.
