# Stage 02 runbook core validation

Date: 20 October 2026  
Target: portable Rust core, exercised on arm64 macOS

## Implemented contract

- A single `pulldown-cmark` 0.13.4 offset event stream supplies rendering nodes, source spans, marked-fence validation, and executable literals.
- Exact source bytes and source SHA-256 remain separate from LF-normalized execution text and its SHA-256. Every immutable version records parser version `hermetic-commonmark-1`.
- Embedded SQLite migration 1 stores projects, sessions, multiple runbooks, immutable versions, step definitions, findings, author metadata, idempotency receipts, and partial execution references with foreign keys enabled per connection.
- Immediate transactions combine idempotency lookup, version append, compare-and-swap head/revision advance, and receipt storage. File repositories use WAL and a bounded busy timeout.
- Full-source and stable-ID command comparisons report additions, removals, textual changes, relative reorder, shell-label changes, prose-only changes, parser-version mismatch warnings, and explicit cross-lineage scope.

## Automated checks

| Command | Outcome | Evidence |
| --- | --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo clippy --offline --locked --package hermetic-core --all-targets -- -D warnings` | Passed | Core library and all test targets compiled without warnings. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-core` | Passed | 4 foundation tests and 12 runbook-core integration tests passed. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin make check` | Passed | Formatting/toolchain checks, 35 Rust tests across the core/FFI/shell crates, strict Clippy, Swift build, and correlated macOS foundation smoke all passed. |
| `git diff --check` | Passed | No whitespace errors. |

The integration suite covers inert fences, nested/list-indented fences, literal backticks, CRLF preservation/LF extraction, duplicate and missing IDs, malformed marker-like fences, unknown dialects, invalid UTF-8, executable NUL, and all configured limits. It verifies exact hashes for prose-only, Markdown-indentation-only, script-whitespace, and reorder cases.

Repository tests store invalid documents without making them executable, distinguish request failures, replay identical idempotency keys without duplicate versions, reject changed reuse, reject stale parents without appending, and retain detached historical snapshots after the head changes. A two-connection barrier test races two updates from one parent and observes exactly one head advance and one explicit conflict.

Baseline tests keep preceding-version and last-executed-version lookup separate and preserve partial executed-step IDs. Cross-lineage comparisons fail unless explicitly selected. A source-surface assertion guards the parser, repository, and diff modules against `std::process`/`Command::new`; no test executes submitted Markdown.

## Boundaries and remaining work

- The core records execution-reference metadata but does not create runs, approve work, or execute commands. Those are Stage 03 responsibilities.
- No clean-process Bash syntax diagnostic is present because parser/submission/diff operations are process-free. Add the diagnostic at the shell-adapter validation boundary without changing historical execution text.
- Rendering nodes and spans are available, but raw-HTML suppression, remote-resource blocking, and operator-only link opening must be enforced by the future renderer.
- The bounded line diff preserves exact content but intentionally makes no minimal-edit or semantic-equivalence claim.
