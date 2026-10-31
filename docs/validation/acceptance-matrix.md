# First-release acceptance matrix

Date: 31 October 2026  
Tested target: arm64 macOS 26.3.1 (25D771280a), Rust 1.90.0, Swift 6.3.3, Xcode 26.6  
Candidate: Hermetic Operator 0.1.0 build 1, minimum macOS 13.0, unsigned

`Pass` means the criterion has executable evidence on the tested target. It does not imply signed distribution, another architecture, or another operating system. The common final gate was `make check`; focused commands and principal evidence are listed below.

| # | Status | Criterion and evidence | Known gap |
| --- | --- | --- | --- |
| 1 | Pass | MCP submission returns a durable version without execution: `idempotent_creation_and_submission_never_start_a_run`, `official_client_submits_disconnects_reconnects_and_replays`, and `representative_agent_to_cleanup_release_flow`. | MCP host interoperability beyond the official SDK fixture was not tested. |
| 2 | Pass | Operator review and execution of a marked step: `dispatch_requires_current_approval_and_selection_is_document_ordered` plus the packaged walkthrough. | Tested with Bash on arm64 macOS. |
| 3 | Pass | Only explicitly marked blocks execute: `commonmark_stream_drives_nodes_and_exact_step_extraction` and the parser fixtures. | None on the supported syntax. |
| 4 | Pass | Distinct initial values: `immutable_environments_resolve_rotation_only_for_new_shells_and_capture_is_encrypted`. | Values are deliberately absent from agent APIs. |
| 5 | Pass | Environment revisions remain immutable for active runs: the same secure-capture test and Stage 08 representative flow. | None observed. |
| 6 | Pass | Export/cwd persist within one run and separate shells remain isolated: `separate_approval_units_share_exact_shell_state_and_cwd`, `separate_runs_do_not_share_shell_state`, and the representative flow. | Background jobs are observed, not causally attributed. |
| 7 | Pass | Per-attempt combined PTY transcript, timestamps, and statuses are retained: secure-capture and release-validation tests. | stdout/stderr are intentionally not separated. |
| 8 | Pass | Failure pauses and retry preserves attempts: `failure_pause_retry_uses_current_state_while_restart_is_fresh` and the representative flow. | Side effects are not rolled back. |
| 9 | Pass | Cancellation, timeout, interruption, shell loss, termination, and success are distinct: `cancellation_timeout_shell_exit_and_finish_remain_distinct`, real-PTY loss tests. | A missing completion remains unknown. |
| 10 | Pass | Command additions/removals/edits/reordering: `diffs_distinguish_prose_indent_whitespace_and_reorder_changes`. | Diff is semantic to Hermetic's parsed model, not a shell equivalence proof. |
| 11 | Pass | Prose-only revision reports no command change: core diff test and `representative_agent_to_cleanup_release_flow`. | None observed. |
| 12 | Pass | Active run retains its immutable version: `active_run_keeps_version_snapshot_and_independent_runs_do_not_cross_route`. | None observed. |
| 13 | Pass | Results remain denied until an exact client-bound release: disclosure tests and representative flow. | Already-received copies cannot be retracted. |
| 14 | Pass | A run can finish with no release: execution-engine tests and packaged walkthrough (finished before any disclosure). | Operator-local history remains retained. |
| 15 | Pass | Stale parent is an explicit conflict with no append: `stale_parent_appends_nothing_and_snapshots_remain_immutable` and agent contract tests. | None observed. |
| 16 | Pass | Recovery marks incomplete work unknown and does not replay: `crash_windows_recover_unknown_without_automatic_replay`. | Live shells are not reconstructed. |
| 17 | Pass | Multiple runbooks in a session version independently and do not share shells: core repository and separate-run tests. | Cross-run sharing is intentionally unsupported. |
| 18 | Pass | Human input is disabled by default; closing the gate pauses and resume is explicit: real-PTY manual-input tests and representative flow. | Input remains operator-authorized, not script-authorized. |
| 19 | Pass | Manual intervals persist without raw keystrokes, including no-echo input: `manual_gate_records_interval_without_keystrokes_and_requires_resume` and `no_echo_read_accepts_only_enabled_human_input`. | Terminal output may still echo data produced by the target application. |
| 20 | Pass | Agent environment discovery is name/schema only: `stale_parent_diff_review_and_value_free_environment_contracts_hold`. | Same-user compromise is outside this API boundary. |
| 21 | Pass | Secure references resolve at start and fail closed for missing/denied access: `missing_or_denied_secure_store_values_fail_closed_before_shell_start`; the opt-in real Keychain round trip also passed. | Keychain prompts/policy vary by host configuration. |
| 22 | Pass | One-step, sequential selection, and whole-runbook approvals: execution-engine selection tests and eight native state tests. | Packaged manual walkthrough exercised whole-runbook approval. |
| 23 | Pass | Retention pressure only previews; digest confirmation precedes deletion: `cleanup_requires_current_confirmation_protects_active_runs_and_resumes_jobs` and native Stage 07 walkthrough. | Logical deletion is not physical media erasure. |
| 24 | Pass | Exact-step and fixed bundle releases are scoped, frozen, client-bound, and provenance-bearing: disclosure tests and representative flow. | Best-effort masking cannot recognize every transformed secret. |
| 25 | Pass | Retry uses current state; restart uses a fresh shell: `failure_pause_retry_uses_current_state_while_restart_is_fresh`. | External side effects may differ on restart. |
| 26 | Pass | The macOS terminal prototype validated controller ownership, protocol/human-input separation, persistent Bash, resize, cancellation, and renderer replacement before the production choice; see `docs/validation/terminal-shell-prototype.md`. | SwiftTerm is pinned and patched; Ghostty rendered-surface embedding was not selected. |

## Release-distribution gates

All 26 product criteria pass on the tested target. P7 distribution readiness is **partial**, not passed: the arm64 archive was built, extracted, verified, and exercised on the build Mac, but no Developer ID/notarization credentials, clean second machine/VM, x86_64 machine, or publication authorization were available. Those facts are not product-criterion failures, but they prevent describing this candidate as a public macOS release.
