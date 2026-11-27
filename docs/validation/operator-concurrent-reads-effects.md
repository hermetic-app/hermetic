# Concurrent operator reads and effect receipts validation

Date: 27 November 2026. Target: arm64 macOS development host. All runs and credentials below were synthetic and disposable.

| Procedure | Result |
| --- | --- |
| `cargo test -p hermetic-core --locked`; `cargo test -p hermetic-agent --locked` | Passed: 4 core unit and 12 repository tests; 5 agent service tests. Schema 9 did not change the agent authority boundary. |
| `cargo test -p hermetic-engine --test execution_engine --locked`; `cargo test -p hermetic-engine --test secure_capture --locked`; `cargo test -p hermetic-engine --test disclosure_retention --locked` | Passed: 13 lifecycle, 8 secure-capture, and 2 disclosure/retention tests against the migrated schema. |
| `cargo test -p hermetic-engine --test operator_socket --locked` | Passed 2 socket integration tests. They cover protocol rejection, a slow partial client beside a read and effect, bounded read projections, a missing/stale run revision, a competing approval, duplicate and conflicting keys, a lost reply with a completed receipt, replay after restart, and a pending receipt that remains uncertain after restart. |
| `npm run tauri build -- --bundles app` in `apps/tauri`; `./scripts/test-tauri-supervision.sh` | Passed. The unsigned bundle contained the protocol 2 helper; the supervised synthetic run completed after frontend exit, the helper restarted after a forced crash, and an insecure LaunchAgent configuration was rejected. |
| `./scripts/run-tauri-observation-fixture.sh`, then inspect the bundled Tauri run view in two windows | Passed. The app connected over protocol 2 and displayed the synthetic run snapshot, numbered event timeline through attempt completion, and live terminal. Both windows closed and the fixture exited 0. |
| `cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`; Tauri Clippy with `-D warnings`; engine Clippy with the existing four baseline allowances; shell syntax, Rust formatting, and `git diff --check` | Passed. |

The first supervision attempt used the previous protocol 1 bundle and was rejected with “unsupported operator protocol version”; rebuilding the bundle resolved it. An initial socket test used file existence as a readiness check and intermittently connected before the listener was ready; it now waits for a successful connection. New Clippy findings were corrected before the final pass.

Limits: the live-output ring, retained transcript tail, result previews, and other owner-state reads still use the serialized owner. No Tauri effect command exists yet. The tests cover two socket clients and two read-only Tauri windows, but not AppKit and Tauri competing over approval, manual input, disclosure, or cleanup. A pending receipt deliberately requires operator reconciliation; it does not prove exactly-once external shell effects. Existing installed helpers require a deliberate upgrade procedure before a protocol 2 frontend can use them.
