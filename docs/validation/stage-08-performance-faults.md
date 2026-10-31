# Stage 08 performance and fault report

Date: 31 October 2026  
Target: arm64 macOS 26.3.1, release-optimized Rust 1.90.0

These are observations on one machine, not service-level promises or minimum hardware requirements.

## Measurements

| Workload | Command | Observed result |
| --- | --- | --- |
| Maximum document/diff | `cargo test --release --locked --package hermetic-engine --test release_performance maximum_document_and_five_hundred_step_diff_measurement -- --ignored --nocapture` under `/usr/bin/time -l` | Two exact 2 MiB documents with 500 reversed executable steps: parse pair 14 ms, diff reporting below 1 ms; test 0.07 s, wall 0.17 s, maximum RSS 51,396,608 bytes. |
| Sustained capture | `cargo test --release --locked --package hermetic-engine --test release_performance sustained_ten_mib_per_second_capture_measurement -- --ignored --nocapture` under `/usr/bin/time -l` | 629,145,600 bytes in 2,400 encrypted 256 KiB chunks over 60,004 ms: 9.99 MiB/s observed; wall 60.26 s, maximum RSS 51,527,680 bytes, zero swaps. SQLite totals matched bytes/chunks. |
| Four real runs | `cargo test --release --locked --package hermetic-engine --test release_validation four_independent_runs_keep_output_and_resources_isolated -- --nocapture` | Four concurrent controller-owned PTYs completed in 223 ms. Each encrypted transcript contained its own marker and none of the other three; one succeeded attempt per run. |
| Representative flow | `cargo test --release --locked --package hermetic-engine --test release_validation representative_agent_to_cleanup_release_flow -- --nocapture` | Agent-to-cleanup flow completed in 239 ms on the fixture. |

The capture workload intentionally paces writes for 60 seconds. It demonstrates the proposed input rate on this target; it does not promise sustained disk behavior, latency, or memory on other hardware.

## Fault and authorization regressions

`make check` is the final aggregate gate. Principal focused regressions include:

- `crash_windows_recover_unknown_without_automatic_replay`, plus real-PTY control-channel/shell-loss tests: incomplete effects remain unknown and are never replayed automatically.
- `capture_tampering_limits_faults_and_reconciliation_are_explicit`, `sustained_capture_is_ordered_and_memory_and_io_faults_are_bounded`, and `capture_failure_pauses_new_dispatch_without_claiming_the_active_job_stopped`: corrupted, memory-limited, and failed storage remain visible and bounded.
- `missing_or_denied_secure_store_values_fail_closed_before_shell_start` and `macos_keychain_adapter_round_trips_a_synthetic_item`: fake-store failure classes and a real synthetic login-Keychain create/read/delete round trip passed.
- `paired_identity_and_guessed_ids_are_uniformly_isolated`, socket reconnect/revocation, and both official-SDK MCP round trips: client/project boundaries, owner-only IPC, disconnect, and cancellation behavior remain enforced.
- Disclosure/retention tests: fixed snapshots cannot expand, guessed destinations cannot retrieve them, revocation/deletion states are explicit, and cleanup requires a current digest.

No fault-injection result is interpreted as proof against power loss, filesystem corruption, hostile same-user processes, or compromised operating systems.
