# Stage 06 MCP integration validation

Date: 24 October 2026  
Target: arm64 macOS 26.3.1, Rust 1.90.0, `rmcp` 3.7.0, stable MCP 2026-07-28 with compatible earlier negotiation

## Automated coverage

- Agent-service integration tests cover authenticated project grants, cross-client and cross-project guessed IDs, uniform `not_found_or_forbidden`, opaque bounded pagination, idempotent project/session creation, idempotent immutable submission, stale-parent conflict, review state, shared-parser command diffs, request-size rejection, value-free environment schemas, owner-only socket mode, reconnect, service unavailability, and revocation.
- The official `rmcp` client launches the real bundled-style stdio executable, successfully lists the constrained tool schema, creates a project and session, submits Markdown, disconnects, reconnects, and retries the same idempotency key. The retry returns the original version and the database contains one version and zero runs.
- A real persistent Bash PTY run is approved through the operator engine. An MCP client polls its public status and requests results, receiving `results_withheld`; cancelling the MCP service leaves the run active until the operator test explicitly terminates it.
- Workspace source assertions and tool-list inspection confirm there are no approve, execute, terminal-input, environment-mutation, deletion, generic SQL/filesystem, raw-transcript, or disclosure-grant tools.

## Native pairing

The final unsigned `.app` exposes `Pair MCP…` and `Clients…`. An accessibility walkthrough against an isolated fake-secret database paired `Stage 06 verification` to the displayed `Hermetic Demo` project. The resulting configuration contained only the bundled executable, socket, and credential-file paths. The management dialog displayed the label, an abbreviated client ID, and one project grant. Filesystem inspection without reading the credential observed directory/file/socket modes of 0700/0600/0600.

## Protocol and process boundaries

- MCP stdout is owned by `rmcp` stdio framing. The real SDK client parses initialization, tool listing, and calls without stray output. Diagnostics use stderr.
- IPC requests are capped slightly above the 2 MiB Markdown limit; Markdown, step, block, and page limits are advertised by `get_capabilities` and rechecked by the service.
- The stdio process reads an owner-only credential file, authenticates every application IPC request, and has no direct database or engine access.
- Environment responses contain only IDs/names and variable names/`secret_backed` flags. Tests insert sentinel encrypted payload/key identifiers and prove they are absent from serialized responses.
- Run status omits cwd, host, shell/settings, exit status, notes, terminal bytes, and transcript data. Result retrieval remains withheld independently of lifecycle state.

## Limitations

- The Unix socket and credential file protect against other OS users, not compromise of the logged-in operator account.
- Credentials are local files rather than Keychain items so external MCP hosts can read them without prompting. They are random, stored owner-only, hashed in metadata, individually revocable, and never printed by either bridge.
- Pairing configuration is deliberately local and path-based. Signed bundle installation paths and clean-machine client configuration remain Stage 08.
- Fixed disclosure snapshots and result pagination remain Stage 07; Stage 06 cannot return output.

## Final checks

- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` passed.
- `cargo test --workspace --locked --offline -- --test-threads=1` passed: 62 tests, 0 failures, and one intentionally ignored login-Keychain test.
- `make smoke-macos` passed: bundled app/helpers built, six Swift state tests passed, and the isolated operator bridge smoke passed.
- The final regression run also exposed and corrected an older shell-controller teardown hazard: post-`SIGKILL` reaping is now bounded instead of waiting indefinitely.
