# Operator observation cursor validation

Date: 26 November 2026. Host: arm64 macOS development machine. Tests use synthetic local runs and fake secrets.

| Procedure | Result |
| --- | --- |
| `cargo test -p hermetic-engine observation::tests::clients_read_independently_and_eviction_is_explicit --locked` | Passed. A small ring proves independent cursors, legacy read compatibility, eviction gaps, stale stream rejection, and ahead-of-stream rejection. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed. Two socket clients read the same live frame, an AppKit-style read does not consume cursor output, event pages reproduce stored events, and prior events remain available after a forced service restart. Invalid page size and stale stream ID are rejected. |
| `cargo test -p hermetic-engine --test execution_engine --locked` | Passed all 13 existing execution lifecycle tests. |
| `cargo clippy -p hermetic-engine --locked -- -D warnings -A clippy::collapsible-if -A clippy::needless-pass-by-value -A clippy::unused-self -A clippy::too-many-lines` | Passed. The four allowances cover pre-existing warnings in unchanged core, agent, disclosure, and approval code; strict Clippy without them failed on those pre-existing warnings. |

The live ring is per active run and is lost on service restart. Event records are durable, but `run_detail`, project lists, version lists, and run lists remain unpaged. There is no push subscription, terminal-state reconstruction, or Tauri UI consumer of the new pages yet. The test verifies two independent socket clients, not two Tauri windows.
