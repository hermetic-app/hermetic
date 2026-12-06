# Codex engineering instructions — Hermetic

## Scope and starting point

Build the application described by docs/hermetic-specification.md and docs/hermetic-technical-specification.md. The ordered prompts in docs/stages/ document the completed original implementation; their Swift/AppKit direction is historical.

The desktop product direction is [ADR 0034](docs/decisions/0034-tauri-only-operator-app.md): develop and release only the Tauri operator app on supported platforms. The original Swift/AppKit source has been removed from this checkout; its history and validation reports remain. Do not plan new Swift/AppKit features, fixes, compatibility work, or validation gates. Keep product authority and platform-independent logic in the shared Rust backend. Linux and Windows remain future ports until their adapters and target validation are complete.

At the start of every task:

1. Read applicable AGENTS.md files, this file, WORKLOG.md, and a selected stage prompt when working on a stage.
2. Inspect the repository and uncommitted changes; do not overwrite or revert unrelated work.
3. Check prerequisite stage evidence against actual code. A worklog checkbox is not proof that an interface exists or a test passed.
4. Record the task objective and mark only a stage being started as in progress.
5. Implement the authorized scope; keep the worklog current as decisions and outcomes become concrete.

## Source of decisions

Follow explicit user instructions first. The product specification defines accepted behavior; the technical specification proposes an engineering design. Resolve implementation mechanisms autonomously using experiments and current primary documentation. Record material departures in an ADR and link them from WORKLOG.md. Do not repeatedly ask for approval over shell hooks, dependency choices, module layout, or terminal embedding details that preserve the product behavior.

If implementation would change a product requirement, explain the concrete conflict and propose an alternative before treating it as accepted. Continue independent authorized work. Missing platform tooling is a recorded blocker for that check, not permission to fabricate evidence or abandon all other work.

## Behavior that must survive every refactor

- Submission, review, execution approval, and disclosure are distinct actions. MCP cannot execute commands or approve them.
- One immutable Markdown version and initial settings snapshot per run; later submissions cannot replace live commands.
- One persistent shell per run. Exports/cwd/functions persist between steps; different runs do not silently share state.
- Execute exactly the reviewed extracted text, using the same Markdown parse model for display and extraction. Unmarked fences are inert.
- Configurable execution units, nonzero-status pause, explicit retry/skip/continue, and new attempts rather than overwritten results.
- Shell exits, unconfirmed interruption, missing completion, lost capture, and crash windows must remain honest unknown/incomplete states; never auto-retry.
- Manual input is disabled by default. Gate at the controller writer, pause advancement, preserve off-script history, and require explicit resume. Protocol replies are separate from human input.
- Environment discovery returns names and secret-backed flags only. Resolve secure references at startup; avoid inherited application credentials and plaintext secret snapshots.
- Raw transcript data is sensitive. Encrypt storage, bound queues, mask known secrets as a best effort, and never promise secret-free arbitrary output.
- Result snapshots are operator-approved, client-bound, fixed in scope, and separate from raw/live transcript access.
- Retention limits cannot silently delete. Destructive cleanup requires a current confirmed plan; protect active-run dependencies.
- macOS is first. Keep engine logic independent of native UI, terminal renderer, secure store, and process/IPC adapters. Script portability is not automatic.

## Engineering workflow

For a staged task, follow the applicable prompt in docs/stages/README.md. The completed AppKit stages are historical evidence, not a queue of new Swift work. A single-stage task stops after its completion/handoff; do not begin an unrequested later stage.

Use minimal vertical slices and real working paths. Prototype terminal/shell behavior before committing to unstable APIs. Verify current official documentation when selecting dependencies or using unfamiliar APIs. Pin tested versions, commit hashes, and lockfiles. Do not invent flags or advertise commands not actually run.

Do not introduce a large plugin system, remote execution, cross-runbook shell reuse, multiple shell dialects, automatic risk scoring, cloud sync, or unrelated features into the first release. Avoid empty frameworks justified only by future ports. Narrow platform interfaces are sufficient.

Keep source Markdown, execution text, schema/parser versions, and content hashes distinct. Use transactional version-head updates and idempotency receipts. Use a single application metadata writer and serialized per-run controller commands. Contain panics and exceptions at process and IPC boundaries.

Use synthetic credentials and harmless temporary fixtures. Tests must not modify personal files, contact production systems, submit real external actions, or run unknown command content. Never print local environment dumps, Keychain contents, tokens, or raw password input into logs/worklogs.

## Validation

Run checks appropriate to the change: parser and state tests for core behavior; real PTY tests for shell semantics; fault injection for persistence/capture; client/range isolation for authorization; targeted native UI tests for operator boundaries. Do not use mocks as evidence that Keychain, terminal embedding, process groups, or packaging works on macOS.

After editing Tauri TS or TSX, run `npm run format` from `apps/tauri`; before handoff, run `npm run format:check` and the relevant build check.

Check both happy paths and the material failure paths named by the stage. Once relevant checks pass, avoid repeating broad unrelated suites without a reason. Record failures and not-run checks with the exact limitation. Work on other authorized independent tasks when a toolchain or credential is unavailable.

Prototype gates P1–P7 and product criteria 1–26 must have evidence in docs/validation/ before release claims. The planned open-source distribution is unsigned under [ADR 0035](docs/decisions/0035-unsigned-open-source-release.md); label artifacts accordingly and validate clean-target installation and helper/Keychain continuity. Publishing, production interactions, or use of real credentials needs actual authorization; local reversible implementation does not need an extra approval ceremony.

## WORKLOG.md contract

Update the existing file; do not replace it with a summary that loses prior entries. Each stage must have:

- Objective and planned scope, stated before work begins.
- Status: not started, in progress, blocked, partial, or complete.
- Decisions with rationale, evidence, and links to ADRs where material.
- Actual changes grouped by concrete file/module and behavior.
- Verification with exact command or manual procedure, target/platform, result, and report location.
- Risks/limitations, prerequisite failures, and the next actionable task.

Use UTC timestamps and an entry ID. Do not record secrets. “No implementation changes” is the correct entry for documentation-only work. Do not invent commit SHAs. A completion entry may cite a real commit if one exists, but do not commit or push solely to populate the worklog unless requested or required by repository instructions.

Before ending a task, reconcile stage statuses, actual diffs, acceptance evidence, README commands, and ADRs. If a stage is partial, identify what is complete and what remains. Summarize outcome and blockers for the user; WORKLOG.md remains the persistent detailed record.
