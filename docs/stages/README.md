# Ordered build instructions

Read ../../CODEX.md and ../../WORKLOG.md before executing a stage. These stage prompts document the original implementation, including the now-deprecated Swift/AppKit app. They are historical evidence, not an instruction to continue Swift development. Current desktop direction is [ADR 0034](../decisions/0034-tauri-only-operator-app.md). Stage completion requires actual evidence, not merely a list of planned tests.

| Stage | Objective | Prerequisites |
| --- | --- | --- |
| [00 — Repository foundation](00-bootstrap.md) | Establish a reproducible development workspace and documentation conventions without pretending the application already exists. | None. |
| [01 — Persistent terminal and shell prototype](01-terminal-shell-prototype.md) | Resolve terminal embedding and persistent execution with real evidence; establish the contract the production engine can rely on. | 00 complete. A macOS environment is required for Ghostty rendering evidence. |
| [02 — Runbook parser, versioning, and differences](02-runbook-core.md) | Build the portable domain foundation and immutable runbook history without connecting agent submission to execution. | 00 complete; use 01 interface findings where relevant. |
| [03 — Run lifecycle, approvals, and controller integration](03-execution-engine.md) | Connect the proven shell adapter to an explicit operator-authorized execution state machine. | 01 and 02 complete for the actual execution path. |
| [04 — Environments, secure storage, capture, and recovery](04-secrets-capture-recovery.md) | Make real run configuration and transcript storage durable, bounded, and suitable for sensitive local use. | 03 complete; uses 01 PTY ownership and 02 repository. |
| [05 — Native macOS operator application](05-native-operator-ui.md) | Deliver the complete human review and execution workflow using the established service and controller. | 02–04 complete; prototype terminal adapter selected in 01. |
| [06 — MCP bridge, pairing, and agent workflow](06-mcp-integration.md) | Allow agents to submit and inspect runbooks without acquiring execution authority or environment values. | 02–05 complete; authorization domain can be built earlier without connecting execution. |
| [07 — Result bundles, exports, and confirmed retention](07-disclosure-retention.md) | Let operators deliberately release selected results and manage history without silent deletion or overbroad access. | 04–06 complete. |
| [08 — Release validation and distribution](08-release-validation.md) | Produce a reproducible macOS release candidate with honest acceptance evidence and a clear handoff. | 00–07 complete, or explicitly documented unresolved blockers prevent a release candidate. |

## Shared task prompt

> Read CODEX.md, WORKLOG.md, both specifications, and the selected stage file. Inspect the current repository and prerequisite evidence. Implement this stage, resolving engineering details with working experiments. Preserve accepted product behavior and unrelated changes. Add meaningful checks, run the applicable checks, record actual code changes/decisions/results in WORKLOG.md, and hand back the completed stage or a precise partial/blocker report. Do not claim a prototype, platform, or release was validated unless it was exercised.

The sequence deliberately brings disclosure-aware MCP retrieval after native operator controls. Stage 06 must withhold result content until stage 07 connects frozen releases. Early shell prototypes use synthetic data and are not production-ready secret-storage paths.

Stage 00–08 numbering is the implementation plan; P1–P7 are prototype/validation gates from the technical specification, not competing stage numbers.
