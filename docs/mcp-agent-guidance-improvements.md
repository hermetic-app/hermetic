# MCP agent-guidance improvements

## Problem observed

An MCP client asked Hermetic to create a simple executable runbook. The client first submitted
ordinary `bash` fences, then tried `hermetic:step` fences without identifiers. Hermetic's validation
findings were precise enough to correct both mistakes, but each finding arrived only after an
immutable version had been created.

Hermetic already supplies initialization-level agent instructions that mention marked Bash fences
and stable identifiers. However, the `submit_runbook` tool description says only that it submits
Markdown. A client that relies primarily on the tool schema can therefore reasonably infer that an
ordinary fenced Bash block is executable. The exact required grammar is currently discoverable from
the product documentation or a failed submission, rather than at the point of tool use.

## Recommended changes

### 1. Put the exact grammar in `submit_runbook`

Expand the tool description to state the complete executable-fence syntax and distinguish executable
steps from inert examples. Suggested wording:

> Idempotently submit Markdown as a new immutable runbook version. Executable steps must use a fence
> whose info string is exactly `bash hermetic:step id=<identifier>`, for example:
>
> ````markdown
> ```bash hermetic:step id=list-files
> ls -la
> ```
> ````
>
> Ordinary `bash` fences are documentation only and are not executable. Step identifiers are required
> and must be unique within the document. Submission returns promptly and can never approve or start
> execution.

This information should be present in the tool description even though it is also sent during MCP
initialization. Clients vary in whether and how reliably they surface server-level instructions to
the model making an individual tool call.

### 2. Return a minimal valid example from `get_capabilities`

Add a machine-readable authoring section alongside the existing limits, for example:

```json
{
  "runbook_authoring": {
    "executable_fence_info": "bash hermetic:step id=<identifier>",
    "step_id_pattern": "[A-Za-z0-9][A-Za-z0-9_.-]{0,63}",
    "unmarked_fences_executable": false,
    "example": "```bash hermetic:step id=list-files\nls -la\n```"
  }
}
```

This keeps syntax discovery aligned with the recommended first call on every connection and makes
the contract usable without parsing prose.

### 3. Consider non-mutating preflight validation

Add a bounded `validate_runbook` tool that accepts Markdown and returns the same parser findings and
extracted-step metadata as submission, but does not create a project object, runbook, or immutable
version. A client could then validate locally authored content before submitting it for review.

This is especially useful because immutable history is a deliberate product property: basic syntax
discovery should not require leaving malformed versions in that history. The validator must use the
same parser and limits as `submit_runbook`; it must not approve, execute, resolve environment values,
or otherwise weaken the agent/operator authority boundary.

If adding a tool is undesirable, an explicit `validate_only` mode could provide similar behavior,
although a separate read-only tool communicates the non-mutating boundary more clearly.

## What should remain unchanged

- Keep immutable submission and optimistic parent-version checks.
- Keep ordinary unmarked fences inert.
- Keep validation findings structured and precise; the existing `malformed_step_marker` message was
  actionable and identified the exact required syntax.
- Keep submission, human review, execution approval, and result disclosure as separate authorities.
- Do not let validation create execution authority or expose environment values, credentials, local
  storage, or raw results.

## Suggested verification

- Assert that the generated `submit_runbook` tool metadata contains the exact executable-fence
  grammar and a valid example.
- Assert that `get_capabilities` advertises the grammar, identifier constraints, and inert-unmarked-
  fence behavior.
- If preflight validation is implemented, feed the same valid and invalid fixtures to validation and
  submission and assert identical findings and extracted steps.
- Confirm that validation creates no runbook/version records and exposes no operator-only data.

