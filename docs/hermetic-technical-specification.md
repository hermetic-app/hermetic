# Hermetic — Technical Specification and Validation

Status: Draft technical design; implementation and prototype gates outstanding  
Version: 0.1  
Date: 18 October 2026  
Product baseline: hermetic-specification.md v0.2

## 1. Outcome and design status

Hermetic is a local, macOS-first application that accepts Markdown runbooks through MCP, lets a human review and execute them in a persistent terminal shell, and records versioned results. It supports multiple runbooks per project session. Each run owns its shell; shell state does not transfer automatically between runbooks.

This document validates the product requirements, proposes an implementable architecture, and defines engineering experiments and acceptance checks to perform during development. “Proposed” choices are recommendations for review, not evidence of implemented functionality. No integrated prototype has been built as part of this specification.

## 2. Requirements validation

The product model is internally workable. The following details need explicit interpretation to avoid misleading execution or audit claims.

| Finding | Technical resolution | Validation required |
| --- | --- | --- |
| Persistent state versus execution isolation | Source each approved block inside one run shell. No subshell or function wrapper around the block. | Exports, cwd, functions, options, and failures across multiple blocks. |
| Mutable shell can damage its own integration | Treat shell reporting as cooperative, not a trusted execution attestation. Missing completion pauses advancement and yields an unknown outcome. | exit, exec, traps, redirection, closed descriptors, signals. |
| Block success is not every-command success | Record the block's reported final status; never silently enable errexit or pipefail. | Earlier failure followed by success, pipeline failure, explicit shell options. |
| PTY output does not preserve stdout/stderr separation | Capture an ordered terminal transcript and label it combined output. | Progress bars, alternate screen, UTF-8 split across reads. |
| Background output can cross step boundaries | Attribute output by observed intervals, not guaranteed causal ownership; identify background/manual uncertainty. | Background job writing during a later step. |
| Environment revisions do not freeze secrets | Store secure references and resolve once at startup. Never describe historical runs as exactly reproducible. | Rotation and inaccessible reference. |
| Manual mode changes more than input permission | Pause automatic advancement; retain an off-script interval; require explicit resume. | Toggle while executing and while idle; interactive program exit. |
| Checkbox cannot disable all terminal-generated input | Gate human keyboard/paste separately from protocol replies and controller dispatch. | Terminal device queries work with manual input disabled. |
| Raw output can contain secrets | Encrypt transcript storage; apply best-effort masking to views and disclosure snapshots. Do not claim guaranteed removal. | Secret split over capture chunks and secrets printed in transformed form. |
| Retention cannot silently delete history | Limits trigger a cleanup preview; approval is required for deletion. Storage exhaustion blocks advancement and records any capture gap. | Declined cleanup and simulated disk failure. |
| Approval of one step must not finish the shell | Keep the run paused and ready for a new approved unit until the operator finishes it. | Multiple separate approvals in a single run. |
| Immutable history still needs deletion | Immutability means no in-place content edits; confirmed retention deletion remains possible with dependency checks. | Referenced versions, released bundles, active runs. |

The product export requirement “secret values excluded” is interpreted as excluding configured secret fields and applying best-effort transcript redaction. It cannot guarantee that arbitrary encoded or transformed secrets are absent from command output. The UI must preview exports and disclosures with this limitation.

### 2.1 Engineering discretion

Reliable step tracking, terminal embedding, cancellation, and persistent-shell integration are engineering problems to resolve against working options. Their detailed mechanisms are not product decisions requiring further user approval. Engineers may replace the proposed source/hook strategy or terminal integration where experiments show a better approach, provided the accepted behavior remains: persistent state, exact command review, human execution authority, honest outcome reporting, and no silent replay. Record material implementation choices in short architecture decision records.

## 3. Proposed technology decisions

| Area | Proposal | Rationale / boundary |
| --- | --- | --- |
| macOS interface | SwiftUI with AppKit terminal hosting | Native input, accessibility, windowing, and Keychain integration. |
| Portable engine | Rust library with a small C ABI for the macOS host | Shared validation, state transitions, storage, and MCP service across future ports. |
| Terminal | Ghostty adapter, pinned to a verified commit after prototype | Renderer integration is replaceable; do not expose Ghostty handles in domain APIs. |
| Shell v1 | Explicitly selected /bin/bash, no profile/rc loading; validate installed version | One initial dialect keeps completion integration testable. zsh and PowerShell are later adapters. |
| Persistent data | SQLite plus encrypted append-only transcript chunks | Transactions for metadata; bounded streaming for larger output. |
| MCP entry point | A bundled stdio bridge connecting to the local application service | Client process lifecycle is independent of a running shell. No network listener in v1. |
| Local bridge IPC | Owner-only Unix socket with installation-paired client credential | Windows port substitutes named pipes and suitable access controls. |
| Secure storage | macOS Keychain adapter | Store secret values and transcript encryption key outside SQLite. |

The Rust/Swift split is a proposed implementation choice. A fully Swift first release could be simpler initially but would require more engine work when porting. Keep the FFI narrow to control the cost of two languages.

Minimum macOS version, CPU architectures, dependency versions, and packaging entitlements are selected after the embedding prototype. Do not invent a supported-platform matrix before testing.

## 4. Architecture and ownership

```mermaid
flowchart TD
    A["Agent MCP client"] --> B["stdio bridge"]
    B --> C["Application service"]
    D["Native operator UI"] --> C
    C --> E["Runbook engine"]
    E --> F["SQLite and encrypted transcripts"]
    E --> G["Shell controller"]
    G --> H["PTY and run shell"]
    H --> I["Terminal adapter"]
    I --> D
    C --> J["Secure-store adapter"]
```

The application service is the only writer of application metadata. Each run has a serialized controller queue; independent runs can execute concurrently after explicit operator initiation. The UI renders state and submits intents, not direct database writes.

The shell controller owns the PTY and child lifecycle. The terminal adapter consumes output and routes permitted human input plus necessary terminal protocol responses. A Ghostty embedding path that insists on independently owning the shell must either expose all required control/capture hooks or be rejected by the prototype. Avoid two components competing to read the PTY.

The stdio bridge exposes only agent-authorized operations. Starting a run, changing environment values, granting disclosure, deleting records, and approving execution are absent from its API. Operator intents arrive over a distinct native interface and cannot be selected through an MCP tool parameter.

### 4.1 Boundary contracts

- Engine: validateDocument, submitVersion, compareVersions, applyOperatorIntent, queryAuthorizedView.
- ShellController: startRunShell, dispatchStep, setManualInput, interruptForeground, resize, finishRun.
- TerminalAdapter: consumeOutput, encodeHumanInput, produceProtocolReply, render, resetReplay.
- SecretStore: resolveReference, createOwnedSecret, updateOwnedSecret; requires local operator context.
- Repository: transactional writes, immutable content lookup, paginated queries, retention planning.

Use versioned request/response structs and opaque IDs across the FFI. Return owned buffers with explicit release functions; no cross-language pointers to database objects. Emit bounded event batches; terminal updates must not block UI rendering or metadata commits.

## 5. Domain data model

All identifiers are application-generated opaque UUIDs. Timestamps use UTC; durations use a monotonic clock during a process lifetime. Enable foreign keys on every SQLite connection. All mutable rows carry a revision counter for optimistic concurrency.

| Entity | Principal fields and constraints |
| --- | --- |
| Project | id, name, created_at |
| Session | id, project_id, title, created_at |
| Runbook | id, session_id, title, head_version_id |
| RunbookVersion | id, runbook_id, parent_version_id, source_utf8, source_sha256, parser_version, author_kind, client_id, created_at; immutable |
| StepDefinition | version_id, step_id, ordinal, shell_dialect, source_span, execution_text, execution_sha256; unique ID and ordinal within version |
| ValidationFinding | version_id, code, severity, source_span, message |
| Environment | id, project_id, name, current_revision_id; names unique per project |
| EnvironmentRevision | id, environment_id, created_at; immutable |
| EnvironmentEntry | revision_id, name, kind=literal/secret_ref, literal_value or opaque secret_ref; unique name per revision |
| Run | id, version_id, environment_revision_id, host_id, shell_path/version/flags, initial_cwd, state, shell_health, capture_state, manual_enabled, started_at, finished_at |
| Approval | id, run_id, ordered_step_ids, settings_digest, operator_id, created_at; immutable |
| StepAttempt | id, run_id, step_id, attempt_number, approval_id, lifecycle, outcome, reported_status, cwd_at_start, start/end times; unique attempt number per run/step |
| RunEvent | run_id, increasing sequence, kind, timestamp, payload; append-only |
| TranscriptChunk | id, run_id, first/last byte sequence, time range, encrypted_blob_path, nonce, ciphertext_hash, durability_state |
| ManualInterval | id, run_id, start/end event sequence, affected_attempt_id if any |
| DisclosureSnapshot | id, client_id, run_id, selected attempt IDs/ranges, frozen payload, payload hash, created_at, revoked_at |
| ClientGrant | client_id, paired credential reference, allowed project IDs, operator-set metadata visibility |
| SubmissionReceipt | client_id, idempotency_key, canonical_request_hash, stored_response; unique client/key |
| RetentionPlan | id, selected object IDs, estimated bytes, dependency digest, state |

Literal environment values are operator-only local data. Marking a variable sensitive migrates its value to Keychain and stores only a reference in the new environment revision. Old plaintext revisions require an explicit history cleanup/migration policy: do not claim retroactive removal merely because a new revision is secure. Prefer declaring sensitivity at creation.

Store revisioned environment configuration in an encrypted payload or field store, using a Keychain-managed encryption key. Indexed names can remain plaintext; values and secret references must not leak into generic diagnostics. Source Markdown may itself contain literals the agent supplied: never claim it is secret-free.

## 6. Runbook parsing and validation

Use one CommonMark-compatible AST parser for rendering and execution extraction. Do not discover executable blocks using regular expressions independently of Markdown parsing.

Proposed grammar: an executable fenced-code info string has exactly three whitespace-separated fields: shell dialect, hermetic:step, id=<identifier>. IDs match [A-Za-z0-9][A-Za-z0-9_.-]{0,63}. Unknown extra attributes, duplicate IDs, missing IDs, and unknown executable dialects are validation errors. Marker-like malformed blocks produce errors rather than silently becoming prose. Ordinary unmarked code fences remain inert.

Preserve original UTF-8 source and hash its exact bytes. For execution, use the Markdown parser's code-block literal, with Markdown fence indentation removed and line endings normalized to LF. Store and display that exact execution text and its separate hash. Never execute raw source spans that still contain Markdown indentation or fence syntax. Require valid UTF-8 and reject NUL bytes in executable content.

Source ranges map diagnostics and diff selection back to the original document. Snapshot parser version and extracted steps so future parser upgrades cannot change historical commands. Existing versions must be revalidated into a new version before execution under incompatible parser rules.

Run a shell syntax check without execution in a clean process. It is a diagnostic, not proof that runtime execution is safe or successful. Version-level validation checks every step dialect against the intended supported adapter; selected-run validation enforces a single shell compatible with the whole version.

Render Markdown with raw HTML disabled and remote resources blocked by default. Links open only through an operator action. Rendered content and terminal escape sequences cannot invoke operator intents.

Default proposed request limits: 2 MiB Markdown, 500 executable steps, 256 KiB per block. Expose limits through an agent capabilities response; reject oversize input before expensive parsing. These are tunable implementation defaults, not product limits fixed permanently.

## 7. Persistent shell protocol

### 7.1 Initialization

1. Commit the run snapshot and approval before spawning anything.
2. Resolve secure-store references into a transient environment map. Do not log this map.
3. Construct an allowlisted baseline: account HOME/USER/LOGNAME, operator-reviewed PATH, chosen locale, private TMPDIR, and terminal metadata. Never inherit AWS credentials, application tokens, or arbitrary parent variables implicitly.
4. Protect controller names and descriptors; reject configuration that collides with the reserved HERMETIC_INTERNAL_ namespace or shell startup controls such as BASH_ENV/ENV. Show conflicts before launch.
5. Create a PTY, attach the shell as controlling terminal with job control, and create a separate completion/control channel. Use a private per-run directory for temporary integration and step files.
6. Start interactive Bash with --noprofile --norc and recorded integration settings. Establish a readiness handshake before enabling dispatch.

The baseline and flags are visible in execution settings. Do not pretend interactive-shell semantics equal a standalone noninteractive script.

### 7.2 Dispatch proposal

Write the approved execution text to a private, uniquely named step file, verify its hash, and dispatch one controller-generated source command to the live shell. Paths are generated by the controller and shell-quoted; never insert agent content into a wrapper command string. The source command executes at shell top level, outside a function, subshell, conditional, or pipeline.

Sourcing is the proposed semantic contract: exports, cwd changes, and function definitions persist. A top-level return ends that sourced step; exit ends the shell; exec may replace it. Bash-specific details such as positional parameters and traps must be documented and tested. Step authors should not depend on internal filenames or controller variables.

A completion hook reports run generation, attempt ID, final status, and cwd through the separate channel before the shell accepts another dispatch. The exact Bash hook implementation is a prototype deliverable. Do not mark this protocol validated based only on the feasibility of sourcing scripts.

Do not send start, body, and completion as buffered terminal keystrokes: an interactive child could consume pending controller text. The controller waits for readiness, submits one source command, then waits for a correlated completion/readiness transition. Never queue the next script behind an active interactive child.

Use bounded, length-prefixed records on the control channel. Reject wrong generation/attempt IDs, duplicate completion, malformed records, and unreasonable sizes. These checks prevent accidental confusion; executed code has the operator's privileges and can still tamper with inherited descriptors. This is not an adversarial sandbox or cryptographic attestation.

### 7.3 Completion and capture boundaries

Record both reported shell completion and independently observed shell exit. Completion requires a valid matching report and ready state. Lack of reports is not an automatic timeout failure unless a configured deadline actually expires.

PTY and control channels have no guaranteed global ordering. Timestamp and sequence observations at the controller, retain boundary uncertainty, and drain already-available terminal bytes before advancing. Late output from background jobs may appear between or during later attempts. The transcript interval is an observation window, not proof of which process produced every byte.

A background job returning immediately can yield block status zero while still running. Show that block completion does not imply all descendants finished. Do not silently wait for every background process or infer their success.

### 7.4 Manual input and automatic replies

Only the controller's serialized input gate may write human keyboard/paste bytes. Check permission at write time, not only when a UI event was queued. Toggle manual mode before allowing bytes; invalidate queued human input when disabling it. Record the toggle interval and explicit resume event, not raw input buffers.

Allow terminal protocol replies through a separate channel when required for interactive applications. Clipboard read requests, unsolicited file operations, and application command escape sequences are disabled. Clipboard writes and external links require an explicit operator gesture/policy, never an escape sequence acting as approval.

The controller never automatically replies to an application password prompt. Password characters can still appear in captured output if the application echoes them; manual mode does not provide a secret-proof transcript.

### 7.5 Cancellation and finish

Request interruption of the current foreground process group, then wait a configurable grace period (proposed two seconds). Offer escalation if the job persists. Signal the foreground group rather than the whole application group. An interrupt is not proof of termination; classify confirmation separately.

Escalation can destroy the shell or leave detached descendants. Mark uncertainty, do not silently continue. Timeout uses the same interruption path and records timeout as the initiating reason.

When all steps in an approved unit finish, pause the live run; a new approval can authorize additional steps. The operator explicitly finishes the run, ending its shell and documenting any termination uncertainty. Completing all planned steps may suggest Finish but must not make the terminal disappear unexpectedly. Closing the app with live runs requires an explicit lifecycle choice; v1 ends runs rather than providing detached reconnection.

## 8. State and approval model

Keep orthogonal state rather than combining every condition into one status string:

- Run lifecycle: created, starting, active, finishing, finished, interrupted.
- Controller readiness: starting, ready, executing, lost, exited.
- Advancement: awaiting_approval, automatic, paused_failure, paused_manual, paused_storage, paused_unknown.
- Capture: healthy, limited, failed, incomplete.
- Attempt lifecycle: prepared, dispatched, running, ended.
- Attempt outcome: succeeded, failed, cancelled, timed_out, interrupted, unknown; unset before ending.

```mermaid
stateDiagram-v2
    [*] --> Prepared
    Prepared --> Dispatched: durable record and approval
    Dispatched --> Running: start observed
    Running --> Ended: completion or termination
    Dispatched --> Unknown: launch window or tracking lost
    Running --> Unknown: tracking lost
    Unknown --> [*]
    Ended --> [*]
```

Commit prepared before dispatch. A crash between recording and sending may leave an attempt that never executed; a crash after sending may leave one that did. Both recover conservatively as unknown unless durable evidence establishes a narrower outcome. Never auto-retry.

Approval settings_digest covers version ID, execution hashes in approved order, environment revision, shell adapter/version/flags, initial cwd, and timeout policy. Runtime exports and cwd changes remain legitimate state changes. Manual input pauses the remaining approval; explicit resume records an operator decision against that remaining scope. Version/settings changes require a new run; changing remaining step selection requires a new approval.

Execution selections contain distinct IDs in document order; retries are explicit attempts outside the automatic list. Failure pauses by default. Skip and continue are separate operator actions. Review status is attached to a version and is independent of execution and disclosure.

## 9. Storage, transcript protection, and recovery

Use SQLite transactions with one application writer, foreign keys, migrations, and WAL on a local filesystem. Configure durability explicitly and test crash recovery; WAL is not a substitute for a backup strategy. Keep database reads paginated.

Persist terminal output in bounded chunks, proposed 256 KiB or one second, whichever occurs first. Assign a monotonic byte sequence and timestamp; include terminal resize events for replay. Encrypt chunks with authenticated encryption using a run data key wrapped by the Keychain-managed application key. Use a vetted cryptography implementation and unique nonces; never design custom encryption.

Write chunk bytes to a temporary file, flush, atomically rename, then commit its manifest. Recovery discards uncommitted temporary chunks and reconciles finalized orphan chunks. A committed manifest referring to missing bytes sets capture incomplete; do not fabricate output. Durability checkpoints may lose the last in-flight buffer on crash, and the record must expose that limitation.

Bound the memory queue (proposed 8 MiB per run); rendering can drop frames, storage cannot silently drop bytes. If capture fails, stop dispatching further steps, record a capture error, and notify the operator immediately. An already running process may continue while the PTY backs up; do not claim that pausing advancement stops it. Offer interruption and mark possible transcript gaps. Reserve metadata capacity where feasible, but disk exhaustion can also prevent recording the final diagnostic.

Apply streaming best-effort masking for known secret values to rendered/exported views, retaining overlap across chunk boundaries. The encrypted raw transcript remains sensitive and operator-only. Released content is a sanitized, frozen copy, never an unprotected link to raw chunks. Clear secret matching state when the run finishes; avoid plaintext temporary exports unless deliberately requested by the operator.

For backup, use a consistent SQLite backup mechanism plus referenced transcript blobs; do not copy a live database file alone. A restore without the corresponding encryption keys cannot restore readable output. Key export/backup policy is a separate operator-visible design decision, not an automatic cloud service.

## 10. MCP and local authorization

### 10.1 Transport and identity

A client launches hermetic-mcp over stdio. Protocol output contains MCP messages only; diagnostics go to stderr with sensitive data excluded. Pin and negotiate supported MCP revisions through a conformant SDK. The official latest documentation resolves to revision 2026-07-28 at research time; do not hardcode an older initialization model or assume every target agent supports the latest revision.

The bridge connects to the application service over an owner-restricted socket. Pair a client installation through the native UI and issue a per-client credential. Bind grants and disclosures to that authenticated identity, not clientInfo.name or a caller-supplied client_id. Same-user processes remain inside the local trust boundary; this does not defend against a fully compromised operator account.

Bridge disconnection never cancels an approved run. Agent request cancellation applies to that request only. If the application is unavailable, return service_unavailable without losing an accepted submission receipt or spawning an execution daemon automatically.

### 10.2 Tool contracts

All list responses use opaque cursors and bounded page sizes. IDs are checked for both existence and authorized project/session membership. All errors are structured, with stable codes and no secret values in messages.

| Tool | Required input | Principal response |
| --- | --- | --- |
| get_capabilities | none | supported dialects, limits, tool schema version; no local paths or credentials |
| list_projects | cursor optional | permitted project IDs/names |
| create_project | name, idempotency_key | project_id |
| list_sessions | project_id, cursor optional | session IDs/titles |
| create_session | project_id, title, idempotency_key | session_id |
| list_runbooks | session_id, cursor optional | runbook IDs/titles/head version IDs |
| submit_runbook | project_id, session_id, markdown, idempotency_key; create title OR update runbook_id + expected_parent_version_id | runbook_id, version_id, validation, review_status, review_uri |
| get_runbook | version_id | source and validation for authorized runbook |
| compare_versions | runbook_id, before_version_id, after_version_id, view | document or command diff |
| list_environments | project_id | IDs/names only |
| get_environment_schema | environment_id | variable names and secret-backed flags; no values or secure-store references |
| get_review_status | version_id | pending/reviewed/declined and approved public notes |
| list_runs | version_id, cursor optional | authorized public run metadata or withheld state |
| get_run_status | run_id | authorized status summary; no implicit cwd/host/output disclosure |
| get_run_results | run_id, disclosure_id, cursor optional | frozen released payload, provenance, pagination |

An individual step release also has a disclosure_id; a bundle is the same mechanism containing multiple selections. Require authorized access even when the caller already knows all IDs. No MCP tool exposes a generic SQL query, filesystem read, terminal send, execution approval, environment-value mutation, or arbitrary native intent.

Proposed errors: invalid_request, invalid_markdown, unsupported_shell, version_conflict, idempotency_conflict, not_found_or_forbidden, results_withheld, disclosure_revoked, content_deleted, service_unavailable, limit_exceeded. Avoid confirming unauthorized objects through distinguishable existence errors.

### 10.3 Submission example

```json
{
  "project_id": "<existing-project-id>",
  "session_id": "<existing-session-id>",
  "runbook_id": "<existing-runbook-id>",
  "expected_parent_version_id": "<current-version-id>",
  "idempotency_key": "<client-generated-request-key>",
  "markdown": "# Inspect target\n\n```bash hermetic:step id=target\nprintf '%s\\n' \"$TARGET_NAME\"\n```\n"
}
```

Atomically check the current head and append a new immutable version. Store invalid documents with findings for review but never execute them. An update with a stale parent returns version_conflict without appending. Reusing a client/key with identical canonical request bytes returns the original receipt; a different request returns idempotency_conflict. Read authorization is evaluated again before returning a receipt.

## 11. Version comparison

Store exact source hashes separately from command hashes. Match steps by stable ID, compare dialect and exact execution text, and report order changes independently of textual changes. Do not normalize whitespace inside scripts beyond the documented Markdown extraction rules.

The full diff compares source lines; command diff compares extracted executable blocks. An indentation-only Markdown edit may alter source without altering execution text, and must be displayed accordingly. Parser-version mismatch requires a clear warning rather than an equivalence claim.

Default baseline is the prior version; the UI offers the most recent executed version with the associated run and partial/full execution context. “Last executed” must not imply all its steps ran. Cross-runbook or cross-session manual comparisons never alter lineage.

## 12. Disclosure and export

The operator selects completed attempts, bounded transcript ranges, summary fields, and optional manual intervals. Show exact sanitized content and destination client before release. Materialize a snapshot with a hash in one local transaction; subsequent retries and live output cannot grow it. For running attempts, permit only an explicitly selected finite transcript prefix and label it incomplete.

Do not expose directory paths, hostnames, exit statuses, source annotations, or manual notes through a status endpoint unless the corresponding metadata grant allows them. Project/runbook read access and environment-schema discovery are separate from result disclosure.

Frozen snapshot pages contain run/version/step/attempt IDs, capture completeness, observation-window limitations, and selected off-script annotations. Revocation denies future fetches but cannot retract copies. A step-result release does not authorize the full run transcript or adjacent byte ranges.

Markdown export uses fence lengths greater than embedded fence sequences, neutralizes active terminal control characters in its readable representation, and contains no secure-store identifiers or configured environment values. Output is masked on a best-effort basis and previewed; transformed secrets may survive masking. The operator explicitly decides where an export is written.

## 13. Retention and deletion

Proposed defaults: disabled age-based expiry, 5 GiB soft transcript quota, 100 MiB per-run capture warning, and a 1 GiB free-space warning. All are configurable and visible; per-run warnings do not silently truncate. Defaults require workload validation before release.

A cleanup planner identifies output-only versus full-record deletion, dependencies, included disclosure snapshots, and estimated space. Active-run dependencies cannot be selected. Deleting a version referenced by retained runs requires deleting those runs too or preserving the version. Existing bundles must either retain their frozen content intentionally or be included in deletion; the dialog explains which.

Show a confirmation dialog for every deletion action. Approval is bound to a plan digest; if dependencies change, regenerate the plan and ask again. Defer running the mutation until the final confirmation. Use a durable deletion job that can finish after restart; this is completion of a previously confirmed action, not a new automatic retention deletion.

Remove files and manifests in a recoverable order and report partial failures. Deleted output returns content_deleted. Do not claim secure physical erasure from SQLite pages, WAL, SSD storage, operating-system caches, or backups. Hermetic-owned secret deletion must check other environment references; external Keychain entries are never removed as a side effect of deleting a run.

## 14. Validation performed for this draft

### 14.1 Document review

Reviewed the current product specification v0.2, including all 26 acceptance criteria. No accepted capability was intentionally removed. The table in section 2 resolves implementation ambiguities; remaining prototypes below are release blockers for the associated capabilities.

### 14.2 Small shell feasibility check

Executed /bin/bash --noprofile --norc with a sourced temporary file that exported HERMETIC_TEST_PARAM=ready, changed directory to /tmp, and returned false. Observed:

```text
status=1 parameter=ready cwd=/tmp
child_parameter=ready
```

This confirms the narrow premise that sourcing preserves an export and cwd and makes the export available to child processes while retaining a nonzero block status. It does not validate interactive job control, step-boundary integration, cancellation, Bash-version coverage, or Ghostty. Temporary test files were removed.

### 14.3 Primary-source review

Checked official Ghostty architecture/API material, GNU Bash source semantics, MCP transports, SQLite WAL, and Apple Keychain documentation. Dependency and SDK versions must still be pinned and tested during implementation. Reference links appear in section 18.

## 15. Prototype gates and acceptance evidence

| Gate | Experiment | Pass condition / evidence |
| --- | --- | --- |
| P1: Terminal ownership | Embed Ghostty in a minimal macOS window with controller-owned PTY or verified equivalent hooks. | Single PTY reader; streaming capture, resize, copy, Unicode, keyboard gating, full-screen application, and protocol replies work. Record exact dependency commit and API surface. |
| P2: Persistent execution | Dispatch at least 20 steps through source integration, including exports, cwd, function, options, heredoc, quoting, multiline input. | Exact approved text executed; state persists; no wrapper changes errexit/return behavior; one completion per attempt. |
| P3: Adverse shell behavior | exit, exec, trap changes, set -e, set -u, global redirection, closed control descriptor, fake prompt/control text, stopped job. | No false automatic advancement; unknown/exited states visible; no command replay. |
| P4: Interactive control | read, password-style no-echo input, pager/editor, Ctrl-C, foreground/background jobs; toggle mode under load. | No human bytes while disabled; no buffered dispatch consumed by a child; explicit resume required; interruption uncertainty retained. |
| P5: Capture and crash | Continuous output, partial UTF-8, resize, alternate screen, kill app before/after dispatch and chunk commit, disk full. | Bounded memory; transcript gaps visible; no auto-retry; complete provenance without invented status. |
| P6: Secrets and disclosure | Keychain deny/rotate/missing, inherited credential sentinel, printed secret across chunks, bundle preview and revocation. | API value leakage absent; no plaintext secret snapshots; unauthorized ranges denied; frozen bundle stable. |
| P7: macOS distribution | Signed packaged app with bridge and dependencies on target clean machines. | Keychain access, PTY job control, renderer loading, paired IPC, and launch paths work outside development tools. |

If P1 fails, preserve the terminal adapter and evaluate another embedding path before application UI implementation. If P2/P3 expose unreliable boundaries, iterate on shell adapters, control channels, or dispatch mechanisms until the execution guarantees hold. Do not ship false success reporting or silent automatic advancement while resolving these engineering details.

## 16. Acceptance traceability and implementation checks

| Product acceptance criteria | Verification focus |
| --- | --- |
| 1–3, 15 | AST fixtures, inert code blocks, malformed fences, idempotency, concurrent head updates; no process launch on submission. |
| 4–6, 20–21 | Environment isolation, revision snapshots, secure-store access failures, value-free discovery, persistent state. |
| 7–9, 16, 25 | PTY capture, known/unknown completion, interruption, restart fault injection, retry versus restart. |
| 10–12, 17 | Stable-ID diff fixtures, reorder/prose-only/source-only edits, new submission during active run, multiple runbooks. |
| 13–14, 24 | Operator-authorized step release, bundle snapshots, client isolation, revoked/deleted data, no output by default. |
| 18–19, 22 | Input-gate races, secret input handling, selected-unit boundaries, manual pause/resume. |
| 23 | Confirmation-bound deletion plans, quota warning, dependency changes, active-run protection. |
| 26 | P1 prototype artifact and recorded portability boundary assessment. |

Implementation testing prioritizes parser interpretation, authorization boundaries, shell integration, and crash windows. Use fake executors for engine state tests and actual PTY integration tests for process semantics. Native UI tests cover only material operator boundaries: exact approval scope, manual input, disclosure preview, and deletion confirmation. A fully implemented product must pass these checks; this document does not report them as already passing.

Proposed performance workloads: 2 MiB document at the submission limit; 500-step diff; 10 MiB/s terminal output for 60 seconds on a development machine; four independent runs. Measure responsiveness, queue limits, capture completeness, and CPU/memory. These are benchmark scenarios, not guaranteed throughput figures before measurement.

## 17. Implementation sequence

1. Prove P1–P4 in a throwaway terminal/shell harness and document the exact shell semantics and integration limitations.
2. Implement the portable parser, domain model, migrations, immutable versioning, and state transitions.
3. Add encrypted capture, recovery, Keychain integration, and run approvals; pass P5/P6.
4. Build the native review, diff, environment, terminal, and history interfaces.
5. Add stdio MCP bridge, pairing, project grants, idempotent submission, and value-free discovery.
6. Add disclosure snapshots, exports, retention planning, and confirmed deletion.
7. Package/sign and pass P7 plus the acceptance matrix on the selected macOS/CPU targets.

Linux and Windows follow after the first stable release by implementing native UI/terminal, PTY or ConPTY, secure-store, and local IPC adapters. Supporting those platforms does not translate Bash commands into PowerShell or guarantee that third-party tools exist.

## 18. References

Primary sources checked on 18 October 2026. Summaries in this document are limited to the capabilities relevant to the design; proposed behavior is Hermetic's design rather than a claim that dependencies supply it automatically.

- [Ghostty architecture](https://ghostty.org/docs/about)
- [Ghostty current repository and library status](https://github.com/ghostty-org/ghostty/blob/main/README.md)
- [Ghostty embedding header](https://github.com/ghostty-org/ghostty/blob/main/include/ghostty.h)
- [Bash source/return semantics](https://www.gnu.org/software/bash/manual/html_node/Bourne-Shell-Builtins.html)
- [MCP transport specification](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports)
- [SQLite WAL](https://www.sqlite.org/wal.html)
- [Apple Keychain Services](https://developer.apple.com/documentation/security/keychain-services)
