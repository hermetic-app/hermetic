# ADR 0007: Paired MCP boundary

- Status: accepted for Stage 06
- Date: 24 October 2026

## Context

Agent installations need durable submission and metadata inspection without access to operator intents, terminal input, environment values, raw capture, deletion, or unreleased results. MCP clients launch local servers over stdio, but client names in protocol initialization are assertions rather than credentials. Direct database access from the stdio process would also couple client lifetime to storage authority and bypass application availability.

The official Rust SDK, [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), is maintained by the Model Context Protocol project. Version 3.7.0 supports the stable 2026-07-28 specification and compatible earlier negotiation, provides stdio transport, generated JSON Schema 2020-12 tool definitions, and a real client implementation for conformance tests.

## Decision

Pin `rmcp` 3.7.0 and expose the agent tool set through a bundled `hermetic-mcp` stdio executable. Its stdout belongs exclusively to the SDK transport. Startup and non-sensitive diagnostics use stderr.

The native application's existing operator service additionally binds an owner-only Unix socket. `hermetic-mcp` has no database or execution-engine dependency at runtime; it sends one authenticated bounded request per socket connection. If the app service is unavailable, the tool returns `service_unavailable` and does not launch an engine or daemon.

Pairing occurs in the native UI. The operator chooses a display label and granted project. The service creates a high-entropy per-installation credential, stores only its SHA-256 digest in SQLite, and writes the credential once to an owner-only file. Client configuration contains the bridge/socket/credential-file paths, never credential material. Protocol `clientInfo`, display labels, and caller-supplied IDs never select identity.

All authorization checks join the authenticated client to project membership before returning an object. Unauthorized and absent guessed IDs share `not_found_or_forbidden`. Lists are bounded and use client-bound opaque cursors. New project/session operations and runbook submissions use authenticated-client-scoped idempotency receipts.

The MCP tool router contains submission and inspection only. Run metadata omits cwd, host, exit status, annotations, settings, and output. Environment discovery returns environment IDs/names and variable names/secret-backed flags only. Stage 06 `get_run_results` authenticates the run and always returns `results_withheld`; Stage 07 will add fixed disclosure snapshots.

## Consequences

- Disconnecting or cancelling the stdio bridge cannot cancel an operator-owned run because the MCP process has no controller handle or operator intent.
- Same-user processes remain within the local trust boundary; socket/file modes do not defend against a fully compromised operator account.
- Revocation blocks future requests and removes the managed credential file, but cannot retract previously received metadata.
- The application process currently owns the socket service. Moving it to a separately supervised XPC service would require a lifecycle decision but not a tool-contract change.
- Result content remains unavailable until Stage 07.

## Evidence

See [Stage 06 validation](../validation/stage-06-mcp-integration.md) and the Stage 06 worklog entry.
