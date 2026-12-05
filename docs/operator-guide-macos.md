# Archived AppKit operator guide for macOS

This guide records the unreleased Swift/AppKit application's original workflow. That app is deprecated and frozen; its controls below are historical and are not instructions for the current product. Use the [Tauri app guide](../apps/tauri/README.md) for current macOS behavior. Tauri is the only operator desktop app being developed for supported platforms; see [ADR 0034](decisions/0034-tauri-only-operator-app.md).

> Hermetic separates four actions: **submission**, **review**, **execution approval**, and **result disclosure**. Pairing an MCP client authorizes submission and bounded metadata access. It never authorizes command execution.

## Current release status

The earlier AppKit 0.1.0 candidate was unsigned, unnotarized, and tested on one macOS 26.3.1 host. It was never publicly released. Its development build was locally ad hoc signed for validation; that did not establish a distributable release. It declared macOS 13.0 as its binary minimum, but macOS 13–15 and x86_64 were not exercised.

Hermetic executes approved commands with your macOS user privileges. It is an approval and evidence boundary, not a sandbox, rollback system, or guarantee that a command has no external side effects.

Review a step's documented effects as well as its command text. A command can make network requests,
start a local authentication callback, or ask the operating system to open a URL or another app
without a separate Hermetic prompt. Agents should prefer a tool's documented mode that prints a URL
or instructions for you to open manually when that mode suits the workflow. If an automatic launch
is necessary, the runbook should say so before the step. Approval remains your decision about the
command and its possible side effects; Hermetic does not confine the command after it starts.

By default, runs receive the macOS account home and identity, a private per-run temporary directory,
an explicit Bash shell without startup files, and a fixed system/common-tool PATH. Configure extra
absolute tool directories and selected host-variable passthrough under **Settings › Execution**.
Use **Use a private HOME for this run** for reduced ambient configuration. These choices are part of
the immutable approved run settings; they do not restrict what an approved process can access as the
current macOS user.

## First launch

1. Put `Hermetic.app` in its intended permanent location before pairing clients. Generated MCP configurations contain the app's absolute path.
2. Open the application normally. The status should change from **Starting local operator service…** to **Ready — select an immutable version to review**.
3. Confirm the demo project and environment are visible. The current build creates an idempotent local demo on startup; agent-created projects appear in the same Project menu.

Default local data lives under:

```text
~/Library/Application Support/Hermetic/
```

This includes the SQLite database, encrypted transcript files, the app-lifetime MCP socket, and owner-only MCP credential files. The wrapping key and Keychain-backed environment values use the macOS login Keychain. Fixed result snapshots are sanitized copies in the local database, not encrypted transcript chunks; protect the account and its backups accordingly.

## The operator window

| Area | Purpose |
| --- | --- |
| Project / Session / Runbook | Navigate the hierarchy visible to the operator. MCP grants are project-scoped. |
| Review queue | Select an immutable version. A checkmark means it was marked reviewed; it does not mean it was executed. |
| Source / Full diff / Command diff / History | Inspect exact Markdown, all textual changes, extracted-command changes, or retained run evidence and masked transcript. |
| Exact executable steps | Shows only explicitly marked executable blocks in document order. Prose and ordinary code fences are inert. |
| Environment / Initial cwd / settings line | Select the immutable environment revision and working directory that will be bound to a run. |
| Approval and recovery controls | Start an approved scope or act on a paused/live run. |
| Manual-input checkbox / terminal | Open the off-script human-input gate. Keyboard and paste are blocked while it is off. |
| History run / Annotation | Select retained evidence and add an operator note. Notes do not change the runbook version. |
| Settings → MCP Clients | Pair installations and manage their exact project grants. |
| Disclose / Clean Up Run and File → Export Run / Export Runbook / Import Runbook | Manage the selected run's information lifecycle and move reviewable runbooks through revision control. |

## Connect an MCP client

Hermetic uses a local stdio MCP executable. That executable authenticates to an owner-only Unix socket owned by the running application. The client receives paths to a credential file; Hermetic never displays or embeds the credential value itself.

### Pair the installation

1. Launch Hermetic and open **Hermetic → Settings… → Clients**.
2. Enter a descriptive installation name such as `Workstation agent` or `Local Codex`.
3. Choose the initial project that the client may access, then choose **Pair Client**.
4. Copy the entire generated JSON configuration into the MCP server settings of the intended client. Merge the `hermetic` entry with any existing `mcpServers` entries instead of replacing unrelated configuration.

The generated values are installation-specific and resemble:

```json
{
  "mcpServers": {
    "hermetic": {
      "command": "/Applications/Hermetic.app/Contents/Helpers/hermetic-mcp",
      "args": [
        "--socket",
        "/Users/YOU/Library/Application Support/Hermetic/agent-service.sock",
        "--credential-file",
        "/Users/YOU/Library/Application Support/Hermetic/mcp-clients/CLIENT-ID.credential"
      ]
    }
  }
}
```

Use the exact configuration produced by the app. Do not copy the illustrative paths above, open the credential file, paste its contents into configuration, relax its permissions, or share it between client installations. The generic placeholder example is also available at [hermetic-mcp-config.json](examples/hermetic-mcp-config.json).

The MCP host's configuration file and reload procedure are host-specific. After adding the entry, restart or reload that host so it launches the stdio command. Keep Hermetic running: the socket exists only while the app-owned service is available.

### Verify the connection

Ask the client to call `get_capabilities`, then `list_projects`. The selected project should appear. A newly created project is automatically granted to the creating paired installation.

During MCP initialization, Hermetic also sends agent instructions that describe the recommended
submission/inspection workflow, marked-step authoring rules, idempotency and conflict handling,
pagination and retry behavior, result-disclosure semantics, sensitive-data cautions, and the hard
operator/agent authority boundary. Compatible clients can use these instructions automatically;
the tool schemas remain authoritative for individual arguments and response fields.

The MCP server exposes these bounded tools:

- `get_capabilities`
- `list_projects`, `get_project`, `create_project`
- `list_sessions`, `create_session`
- `list_runbooks`, `submit_runbook`, `get_runbook`, `compare_versions`
- `list_environments`, `get_environment_schema`
- `get_review_status`
- `list_runs`, `get_run_status`, `get_run_results`
- `list_run_disclosures` for complete IDs of active snapshots released to this paired client

Mutation tools use caller-supplied idempotency keys. A client should reuse the same key when retrying the same logical create or submission request. Updating a runbook requires its current parent version; a stale parent returns an explicit conflict rather than overwriting another submission.

`submit_runbook` may include `suggested_initial_cwd`. Hermetic stores that suggestion with the
immutable version and prefills **Initial cwd** when the operator selects it. This is a convenience,
not execution authority: the operator can replace it, and only the visible value at approval time is
bound to and used by the run. When the user has not named an execution directory, the agent should
suggest its current workspace only if it has verified that the absolute path is appropriate for the
runbook and available on the operator's filesystem. Otherwise it should omit the suggestion; a
remote or container cwd may not exist on the operator's host.

MCP cannot approve or execute commands, send terminal input, create or edit environments, retrieve environment values or secure-store identifiers, add operator notes, grant disclosures, export files, delete evidence, or access raw/live terminal output. Public run status also omits cwd, host, shell settings, exit status, notes, and transcript bytes.

### Manage or revoke clients

Open **Hermetic → Settings… → Clients** to see active installations, abbreviated IDs, and
project-grant counts. Select a client, check its exact project grant set, and choose **Save Project
Access**, or revoke the selected client separately.

- **Revoke Client…** rejects future requests and removes that client's local credential file. It does not cancel an operator-approved run or retract information the client already received.
- Pair each installation separately. Do not duplicate a credential file to another computer or application.

If the app is moved after pairing, update the `command` path in the client configuration or pair again from the app's permanent location.

## Review an agent submission

1. Select the Project, Session, and Runbook.
2. Select the newest item in **Review queue / immutable versions**.
3. Read **Source** in full. Source is inert in the viewer.
4. If the version has a parent, inspect both **Full diff** and **Command diff**. A prose-only change should not appear as a command change.
5. Read all parser findings. Do not execute a version with findings you do not understand.
6. Inspect every row in **Exact executable steps**. These are the exact command bodies Hermetic will source into Bash.
7. Choose **Mark reviewed** only after reconciling the explanation, diffs, commands, and intended effect.

Marking reviewed acknowledges one immutable version. A later submission is a new version and must be reviewed separately. An already-running execution continues to use its original version.

## Prepare the execution environment

Select an environment and confirm the settings line before approval. It shows the version, environment revision, variable names and literal/Keychain classification, shell, initial/current cwd, and approval scope. Agents can discover environment and variable names, but not their values.

### Create or revise an environment

- **New…** creates an environment and its first immutable revision.
- **Edit…** creates a new revision; existing values are never revealed. The current dialog accepts a replacement variable/value entry.
- **Duplicate…** creates a separately named environment from the selected configuration.
- **Delete…** first shows dependency references. The service refuses deletion while retained records depend on it.

Check **Store as Keychain-backed secret** for sensitive values. Hermetic immediately stores the value through the secure-store adapter and retains an opaque reference in configuration. A missing, locked, or denied Keychain item blocks run startup without returning its value. Editing or rotating an environment does not alter the revision already selected by a live run.

Set **Initial cwd** to an existing directory appropriate for the commands. A selected version may
prefill a **Client suggestion**; editing it changes the label to **Operator override**. Confirm the
visible path before approval. Hermetic starts `/bin/bash --noprofile --norc -i` with a fixed reviewed
baseline plus the selected environment; it does not inherit arbitrary application credentials.

## Approve and operate a run

Approval binds the selected immutable version, environment revision, initial cwd, shell, and exact ordered scope.

- **Approve one** starts a run containing the selected step.
- **Approve selection** starts a run for the selected step rows in document order. Use standard macOS multi-selection in the steps table.
- **Approve whole runbook** starts a run for all extracted steps.

Selected sequences advance automatically while steps succeed. Exports, cwd changes, functions, shell variables, and other live Bash state carry between steps of that run. Separate runs start separate shells.

Watch the terminal and status line. The terminal is a live, best-effort masked view; retained encrypted capture is authoritative. If the live display reports that older bytes were dropped, history remains retained unless capture itself reports failed or incomplete.

### Failure and recovery controls

- A nonzero exit pauses the selected sequence and preserves the failed attempt.
- **Retry step** creates another attempt in the same shell, so it sees current shell state and prior side effects.
- **Skip** marks a selected queued step skipped; **Continue** separately resumes advancement.
- **Restart run** creates a new run and fresh shell using the last approval scope. It does not roll back filesystem, network, or other external effects.
- **Cancel** requests interruption of current work. **Terminate** and **Force kill** are escalating explicit process actions; none is reported as success.
- **Finish Run** closes the run without disclosing results. Once finished, **Disclose…** replaces it
  in the Live Terminal toolbar so the fixed-snapshot workflow can start without navigating to
  History.

After a crash, lost completion channel, shell exit, or unconfirmed interruption, inspect **History** and external side effects. Hermetic records an unknown/incomplete outcome and does not rerun commands automatically.

### Interactive commands

Terminal keyboard and paste input are rejected by default.

1. Wait until the command actually requires interaction.
2. Enable **Allow manual terminal input — off script**. Automation pauses and input is now outside the reviewed runbook.
3. Type only the required input.
4. Clear the checkbox when finished. Hermetic retains the interval, not raw keystrokes.
5. Choose **Resume automation** explicitly.

Disabling the checkbox does not undo anything entered. Password keystrokes are not retained as raw input, but the target program may print or echo sensitive content into its own output.

## Inspect history and add notes

Use **Session History** in the Run History sidebar to inspect runs belonging to the currently selected session, or switch to **All History** for every retained run in the selected project. Choose a run, then select the **History** reader mode. Hermetic shows retained run/attempt/event evidence followed by a best-effort masked transcript. The viewer is bounded at 2 MiB; the underlying retained evidence is not truncated by that display limit.

Selecting a retained run also replaces the terminal surface with a clearly labelled, read-only
**Historical Transcript**. This view displays the best-effort masked chronological transcript with
terminal controls made visible rather than interpreted. It cannot accept input. Selecting the
active run restores the real Live Terminal, while **Disclose…** in the terminal toolbar always
targets the run named in the terminal title.

Enter a note in **Annotation** and choose **Add** to attach operator context to the run history. Notes are operator evidence; they do not change source, approval, or agent-visible public status.

## Release, export, and retain results

Results remain operator-only unless you take a separate action.

### Release a fixed snapshot to MCP

1. For a just-finished run, choose **Disclose…** in the Live Terminal toolbar. Alternatively,
   select any retained run in History and choose **Disclose…** there.
2. Select the exact paired client.
3. Select one completed attempt or **Bundle all completed attempts**.
4. Inspect the complete sanitized preview and SHA-256.
5. Choose **Release Snapshot** only if every displayed byte and the destination are acceptable.

The snapshot is immutable and client-bound. Later attempts, output, or notes cannot expand it. Revocation stops future fetches but cannot retract a copy already received. Masking covers configured known values on a best-effort basis; transformed, encoded, or otherwise unrecognized secrets can remain.

After release, the confirmation displays the complete disclosure ID and offers **Copy Disclosure ID** for diagnostics. The paired client normally needs no manual handoff: `get_run_status` reports results as `available`, `list_run_disclosures` returns complete IDs only for active snapshots released to that authenticated client, and `get_run_results` retrieves the selected fixed snapshot.

Use **Disclose… → Manage Existing** to revoke a snapshot for future retrieval.

### Export sanitized Markdown

Choose **File › Export Run…**, inspect the complete preview, then choose a new destination. Hermetic
refuses to overwrite an existing file and writes the export owner-only. The document begins with
versioned YAML front matter containing the project/session/runbook title, origin IDs, parser and
runnable-source hashes, exact step IDs/hashes, original shell/cwd/timeout settings, capture state,
and environment variable names plus literal/Keychain classification. It contains no environment
values or secure-store identifiers.

The runnable Hermetic Markdown follows the front matter. A fixed, length- and hash-checked boundary
separates it from the sanitized terminal transcript, so transcript text cannot become executable on
import. Terminal controls and Markdown fences are neutralized, while configured literals and
resolved secrets are masked on a best-effort basis. Review the preview as if transformed or encoded
secrets may still remain.

### Export only the runbook

Choose **File › Export Runbook…** to export the currently selected immutable version without any
run evidence. The `hermetic_runbook` YAML front matter contains project/session/title provenance,
version and parser identity, the exact runnable-source length and hash, the ordered step manifest,
and the optional cwd suggestion. It omits run IDs and settings, environment metadata, capture state,
attempts, terminal output, and the transcript section.

This artifact contains the exact reviewed Markdown rather than the run export's environment-aware
masked view. It may therefore contain sensitive literals authored directly into the runbook. Inspect
the complete preview before storing it in revision control. Hermetic writes a new owner-only file and
refuses to overwrite an existing destination.

### Import and execute without MCP

Select the destination project and session, then choose **File › Import Runbook…**. Hermetic accepts
only its supported export format, verifies the runnable-source length/SHA-256 and every extracted
step ID, shell, and execution hash, and creates a new immutable runbook with review pending. The
exported initial cwd is restored as a visible, overridable suggestion.

Import never carries environment values or credentials. Select or create a compatible local
environment using the variable-name schema shown in the YAML, inspect the source, mark it reviewed,
and approve it through the normal operator workflow. No MCP client needs to be configured or
connected for import, review, or execution.

### Retention and confirmed cleanup

Choose **Settings → Storage** to set application-wide optional age, transcript quota, per-run, and free-space warning thresholds directly in the settings view. These thresholds only prompt; they never delete automatically.

Select a retained run and choose **Clean Up Run…** in its History actions to choose output-only or
full-record cleanup and whether frozen snapshot content is included. Retention-policy changes and
selected-run cleanup are separate actions.

For the selected run, choose **Output only** or **Full run record**, decide whether frozen snapshot content is included, and inspect the exact dependency/space plan. Active runs are protected. Final deletion requires the current plan digest and resumes after interruption only because that exact job was already confirmed.

Cleanup is logical deletion, not assured physical erasure from SQLite/WAL pages, SSD media, caches, or backups. External Keychain entries and referenced immutable versions are preserved.

## Closing the application

With no live runs, closing the last window terminates the app and its MCP socket. If runs are live, Hermetic presents **Keep Open** or **End Runs and Quit**. Keep the application open unless you deliberately intend to end those runs. Closing or disconnecting an MCP client does not cancel approved execution.

## Troubleshooting

| Symptom | Operator action |
| --- | --- |
| **Operator service unavailable** | Stop and preserve the displayed error. Confirm the app bundle still contains `Contents/Helpers/operator-bridge` and that the Application Support directory is writable. Do not edit the database manually. |
| MCP reports `service_unavailable` | Launch Hermetic first. Confirm the client uses the exact generated socket and executable paths. Reload the MCP host after changing its configuration. |
| MCP executable will not start | Confirm the app has not moved and the credential file still exists with owner-only mode 0600. Pair again instead of copying credential contents or loosening permissions. |
| Project is absent from `list_projects` | Open **Settings… → Clients**, select the client, check the project, and choose **Save Project Access**. |
| Requests return `not_found_or_forbidden` | The ID is absent or outside this client's project grant, or the client was revoked. Hermetic deliberately does not distinguish those cases. |
| Submission reports a stale parent | Refresh the runbook head, compare the intervening version, and submit a deliberate new revision. Do not retry with a fabricated parent ID. |
| Keychain value is missing/denied | Unlock or correct access in macOS, then start a new run. Hermetic fails closed before starting the shell. |
| Input does nothing in the terminal | Enable the off-script checkbox. After disabling it, use **Resume automation**; paste and typing remain blocked otherwise. |
| Run is paused after failure | Inspect the attempt and external side effects before choosing retry, skip/continue, restart, or finish. Retry is same-shell; restart is fresh-shell. |
| Capture is failed or incomplete | Stop approving further work, preserve the evidence, and resolve storage health. Do not interpret missing output as success. |
| Results remain withheld | Project access is not result authority. The operator must preview and release an exact snapshot to the same paired client. Then have the client call `list_run_disclosures` for the run before `get_run_results`. |
| Cleanup does not reclaim the displayed amount | Estimates are conservative and logical deletion may leave SQLite/WAL, filesystem, SSD, cache, or backup copies. |

## Operator checklist

Before approval:

- Verify the immutable version, full diff, command diff, parser findings, and exact steps.
- Verify the selected environment revision, variable classifications, initial cwd, shell, and scope.
- Understand external side effects and how you will recognize partial completion.

During execution:

- Watch lifecycle, advancement, capture health, attempts, and current cwd.
- Open manual input only when necessary and close it immediately afterward.
- Treat cancel/timeout/crash uncertainty as unknown until independently reconciled.

Before disclosure or deletion:

- Verify the exact destination, preview, provenance, scope, and digest.
- Assume best-effort masking can miss transformed secrets.
- Remember that revocation cannot retract received data and cleanup is not secure physical erasure.

For implementation evidence and release constraints, see the [acceptance matrix](validation/acceptance-matrix.md) and [Stage 08 release-candidate report](validation/stage-08-release-candidate.md).
