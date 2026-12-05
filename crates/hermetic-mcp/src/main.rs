use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;

use hermetic_agent::{AgentCommand, AgentRequest, AgentResponse, DiffView, call_socket};
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::{Zeroize, Zeroizing};

const AGENT_INSTRUCTIONS: &str = r#"Hermetic is a human-supervised runbook handoff, not a command-execution server.

Recommended workflow:
1. Call `get_capabilities` once per connection to learn current limits and schema versions. Use `list_projects` and the hierarchy tools to resolve authorized IDs; create a project or session only when the user intends a new durable object. When the user explicitly requests a project by name and no authorized project with that exact name exists, you may call `create_project` and continue with its returned project ID. Do not silently create a project for an ambiguous name, approximate match, or uncertain lookup result; clarify with the user first to avoid duplicates caused by spelling or access differences.
2. Author reviewable Markdown and preflight it with `validate_runbook` before `submit_runbook`. Put executable Bash only in fences whose exact info string is `bash hermetic:step id=<identifier>`, use unique stable step IDs, keep steps in dependency order, and explain purpose, prerequisites, effects, and material risk in prose. Ordinary `bash` fences are inert. Never place secret values in Markdown; use variable names from `get_environment_schema`, whose values remain operator-only. If the user did not specify an execution directory, supply `suggested_initial_cwd` as an absolute path only when you have verified that your current workspace directory is the intended directory for the runbook and is available on the operator's filesystem. Otherwise omit it; do not guess from the agent process cwd or assume a remote or container path exists on the operator's host.
3. Treat submission as immutable handoff only. Report the returned version ID and review status. A human operator separately reviews the exact version, chooses environment/cwd and approval scope, and decides whether to execute. Never claim that submission or review means commands ran.
4. For an update, provide `runbook_id` and the exact current `expected_parent_version_id`; on conflict, re-read the head and reconcile rather than overwriting it. Supply a fresh, stable `idempotency_key` for each new logical create/submission and reuse that same key only when retrying that identical request.
5. Use `get_review_status`, `list_runs`, and `get_run_status` for bounded public state. No run can legitimately exist until the operator acts. Lifecycle metadata and result authorization are separate; withheld or absent output does not imply failure. When results are `available`, call `list_run_disclosures` for snapshots released specifically to this paired client. Do not poll indefinitely unless the user asks you to wait or monitor.
6. Call `get_run_results` only with the exact run ID and disclosure ID returned by `list_run_disclosures` after an operator deliberately releases a finite immutable snapshot to this paired client. Follow returned cursors until complete. Never infer access to live/raw output or adjacent transcript ranges.

Command execution hygiene:
- Author approved steps to terminate without interactive input by default. Avoid editors, prompts, watch/follow modes, and indefinite streams unless interaction or continuous output is the explicit reviewed purpose; prefer bounded output and machine-readable formats when they suit the task.
- Identify commands that may open a browser, URL, or GUI app, or start a local authentication callback. When the workflow permits, prefer a documented option that prints the URL or instructions without opening another app automatically. Check the installed tool's help or authoritative documentation for the exact option; do not invent one. If an external app launch or callback is required or cannot be disabled, describe that side effect and its known destination in the runbook prose before the step. Hermetic approval does not confine a command's external actions or insert a separate browser-open confirmation.
- Disable paging whenever a CLI has a known, documented mechanism. Prefer its native no-pager option, then its documented tool-specific pager environment variable, and use `PAGER=cat` only for a tool known to honor it. Examples include `git --no-pager diff`, `aws --no-cli-pager ...` or `AWS_PAGER=""`, `systemctl --no-pager ...`, `journalctl --no-pager ...`, `GH_PAGER=cat gh ...`, and `PSQL_PAGER=cat psql ...`. Option placement can matter.
- Never invent a no-pager flag. If uncertain, inspect the installed command's help or authoritative documentation before submission. Pager suppression changes presentation only: do not narrow requested data, and do not add `--yes`, `--force`, `CI=1`, `TERM=dumb`, or broad noninteractive environment changes merely to avoid a prompt.

Authority and safety boundaries:
- This server cannot approve or start execution, send terminal input, retry/skip/cancel/finish runs, change environments, reveal environment values or secure-store references, grant disclosures, export files, add operator notes, delete evidence, or read live/raw transcripts. Do not ask the user to work around these boundaries; they exist so agent submission, human approval, execution, and disclosure remain distinct authorities.
- `suggested_initial_cwd` is an operator-visible convenience, not authority; the operator may replace it and the approved visible value wins.
- Project grants and returned IDs are client-scoped. Treat opaque cursors as opaque, use them only with the operation that issued them, and do not fabricate or probe IDs. `not_found_or_forbidden` intentionally does not distinguish absence from denied access.
- If a call returns `service_unavailable`, ask the operator to launch or keep Hermetic open, then retry the identical request with the same idempotency key. Do not launch an alternate engine, access local storage directly, loosen credential-file permissions, or expose credentials.
- Operator-released results may contain sensitive content even after best-effort masking. Use them only for the user's requested task and do not describe masking as a secrecy guarantee.

Tool schemas are authoritative for arguments and response fields. Check `ok`; on failure, use the structured error code/message rather than guessing success."#;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct PageInput {
    /// Opaque cursor returned by a previous page.
    cursor: Option<String>,
    /// Requested page size, from 1 through 50.
    page_size: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct CreateProjectInput {
    name: String,
    idempotency_key: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct ProjectInput {
    project_id: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct ProjectPageInput {
    project_id: String,
    cursor: Option<String>,
    page_size: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct CreateSessionInput {
    project_id: String,
    title: String,
    idempotency_key: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct SessionPageInput {
    session_id: String,
    cursor: Option<String>,
    page_size: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct SubmitRunbookInput {
    project_id: String,
    session_id: String,
    markdown: String,
    idempotency_key: String,
    /// Required only when creating a new runbook.
    title: Option<String>,
    /// Required only when updating a runbook.
    runbook_id: Option<String>,
    /// Required only when updating a runbook.
    expected_parent_version_id: Option<String>,
    revision_explanation: Option<String>,
    /// Optional absolute execution-directory suggestion. Use a verified, relevant workspace path on the operator's filesystem; otherwise omit it. The operator may override it before approval.
    suggested_initial_cwd: Option<String>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct ValidateRunbookInput {
    markdown: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct VersionInput {
    version_id: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct CompareInput {
    runbook_id: String,
    before_version_id: String,
    after_version_id: String,
    /// `document` for the complete source diff or `commands` for extracted-step changes.
    view: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct EnvironmentInput {
    environment_id: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct VersionPageInput {
    version_id: String,
    cursor: Option<String>,
    page_size: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct RunInput {
    run_id: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct RunDisclosurePageInput {
    run_id: String,
    cursor: Option<String>,
    page_size: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
struct ResultsInput {
    run_id: String,
    disclosure_id: String,
    cursor: Option<String>,
}

#[derive(Clone)]
struct HermeticMcp {
    socket: PathBuf,
    credential: Arc<Zeroizing<String>>,
    tool_router: ToolRouter<Self>,
}

// The rmcp macro generates a trait method that is async without an await.
#[allow(clippy::unused_async_trait_impl)]
#[tool_handler(router = self.tool_router)]
impl ServerHandler for HermeticMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "hermetic-mcp",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(AGENT_INSTRUCTIONS)
    }
}

#[tool_router(router = tool_router)]
impl HermeticMcp {
    fn new(socket: PathBuf, credential: Zeroizing<String>) -> Self {
        Self {
            socket,
            credential: Arc::new(credential),
            tool_router: Self::tool_router(),
        }
    }

    async fn invoke(&self, command: AgentCommand) -> Json<Value> {
        let socket = self.socket.clone();
        let mut credential = self.credential.as_str().to_owned();
        let result = tokio::task::spawn_blocking(move || {
            let mut request = AgentRequest {
                credential: credential.clone(),
                command,
            };
            let result = call_socket(socket, &request);
            request.credential.zeroize();
            credential.zeroize();
            result
        })
        .await;
        match result {
            Ok(Ok(response)) => Json(serde_json::to_value(response).unwrap_or_else(|_| {
                json!({"ok": false, "error": {"code": "service_unavailable", "message": "response encoding failed"}})
            })),
            Ok(Err(error)) => Json(serde_json::to_value(AgentResponse::failure(&error)).unwrap()),
            Err(_) => Json(json!({"ok": false, "error": {"code": "service_unavailable", "message": "local request task failed"}})),
        }
    }

    #[tool(
        name = "get_capabilities",
        description = "Return Hermetic's bounded agent tool capabilities and protocol limits; never returns local paths or credentials."
    )]
    async fn get_capabilities(&self) -> Json<Value> {
        self.invoke(AgentCommand::GetCapabilities).await
    }

    #[tool(
        name = "validate_runbook",
        description = "Validate Markdown without creating durable objects. Uses the same bounded parser as submission and returns findings plus extracted step metadata. Executable fences must use the exact info string `bash hermetic:step id=<identifier>` with a unique ID; ordinary `bash` fences are inert. Example: ```bash hermetic:step id=list-files\nls -la\n```."
    )]
    async fn validate_runbook(
        &self,
        Parameters(input): Parameters<ValidateRunbookInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::ValidateRunbook {
            markdown: input.markdown,
        })
        .await
    }

    #[tool(
        name = "list_projects",
        description = "List only projects granted to this paired client."
    )]
    async fn list_projects(&self, Parameters(input): Parameters<PageInput>) -> Json<Value> {
        self.invoke(AgentCommand::ListProjects {
            cursor: input.cursor,
            page_size: input.page_size,
        })
        .await
    }

    #[tool(
        name = "get_project",
        description = "Return bounded metadata for one explicitly identified project granted to this paired client."
    )]
    async fn get_project(&self, Parameters(input): Parameters<ProjectInput>) -> Json<Value> {
        self.invoke(AgentCommand::GetProject {
            project_id: input.project_id,
        })
        .await
    }

    #[tool(
        name = "create_project",
        description = "Idempotently create a project and grant it to this paired client. This never executes commands."
    )]
    async fn create_project(
        &self,
        Parameters(input): Parameters<CreateProjectInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::CreateProject {
            name: input.name,
            idempotency_key: input.idempotency_key,
        })
        .await
    }

    #[tool(
        name = "list_sessions",
        description = "List bounded session metadata within an authorized project."
    )]
    async fn list_sessions(&self, Parameters(input): Parameters<ProjectPageInput>) -> Json<Value> {
        self.invoke(AgentCommand::ListSessions {
            project_id: input.project_id,
            cursor: input.cursor,
            page_size: input.page_size,
        })
        .await
    }

    #[tool(
        name = "create_session",
        description = "Idempotently create a session inside an authorized project. This never executes commands."
    )]
    async fn create_session(
        &self,
        Parameters(input): Parameters<CreateSessionInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::CreateSession {
            project_id: input.project_id,
            title: input.title,
            idempotency_key: input.idempotency_key,
        })
        .await
    }

    #[tool(
        name = "list_runbooks",
        description = "List runbooks and immutable head IDs within an authorized session."
    )]
    async fn list_runbooks(&self, Parameters(input): Parameters<SessionPageInput>) -> Json<Value> {
        self.invoke(AgentCommand::ListRunbooks {
            session_id: input.session_id,
            cursor: input.cursor,
            page_size: input.page_size,
        })
        .await
    }

    #[tool(
        name = "submit_runbook",
        description = "Idempotently submit Markdown as a new immutable runbook version. Executable steps require the exact fence info string `bash hermetic:step id=<identifier>` and unique IDs matching `[A-Za-z0-9][A-Za-z0-9_.-]{0,63}`; ordinary `bash` fences are inert. Example: ```bash hermetic:step id=list-files\nls -la\n```. Submission does not approve or start execution."
    )]
    async fn submit_runbook(
        &self,
        Parameters(input): Parameters<SubmitRunbookInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::SubmitRunbook {
            project_id: input.project_id,
            session_id: input.session_id,
            markdown: input.markdown,
            idempotency_key: input.idempotency_key,
            title: input.title,
            runbook_id: input.runbook_id,
            expected_parent_version_id: input.expected_parent_version_id,
            revision_explanation: input.revision_explanation,
            suggested_initial_cwd: input.suggested_initial_cwd,
        })
        .await
    }

    #[tool(
        name = "get_runbook",
        description = "Retrieve one authorized immutable source document and its parser validation findings."
    )]
    async fn get_runbook(&self, Parameters(input): Parameters<VersionInput>) -> Json<Value> {
        self.invoke(AgentCommand::GetRunbook {
            version_id: input.version_id,
        })
        .await
    }

    #[tool(
        name = "compare_versions",
        description = "Compare two authorized versions from one runbook using the shared parser extraction model."
    )]
    async fn compare_versions(&self, Parameters(input): Parameters<CompareInput>) -> Json<Value> {
        let view = match input.view.as_str() {
            "document" => DiffView::Document,
            "commands" => DiffView::Commands,
            _ => {
                return Json(
                    json!({"ok": false, "error": {"code": "invalid_request", "message": "view must be document or commands"}}),
                );
            }
        };
        self.invoke(AgentCommand::CompareVersions {
            runbook_id: input.runbook_id,
            before_version_id: input.before_version_id,
            after_version_id: input.after_version_id,
            view,
        })
        .await
    }

    #[tool(
        name = "list_environments",
        description = "List authorized environment IDs and names only; values and secure-store references are never returned."
    )]
    async fn list_environments(
        &self,
        Parameters(input): Parameters<ProjectPageInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::ListEnvironments {
            project_id: input.project_id,
            cursor: input.cursor,
            page_size: input.page_size,
        })
        .await
    }

    #[tool(
        name = "get_environment_schema",
        description = "Return variable names and secret-backed flags only; never values or secure-store identifiers."
    )]
    async fn get_environment_schema(
        &self,
        Parameters(input): Parameters<EnvironmentInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::GetEnvironmentSchema {
            environment_id: input.environment_id,
        })
        .await
    }

    #[tool(
        name = "get_review_status",
        description = "Return pending or reviewed status for an authorized immutable version."
    )]
    async fn get_review_status(&self, Parameters(input): Parameters<VersionInput>) -> Json<Value> {
        self.invoke(AgentCommand::GetReviewStatus {
            version_id: input.version_id,
        })
        .await
    }

    #[tool(
        name = "list_runs",
        description = "List bounded public run metadata for an authorized version without cwd, host, exit status, notes, or output."
    )]
    async fn list_runs(&self, Parameters(input): Parameters<VersionPageInput>) -> Json<Value> {
        self.invoke(AgentCommand::ListRuns {
            version_id: input.version_id,
            cursor: input.cursor,
            page_size: input.page_size,
        })
        .await
    }

    #[tool(
        name = "get_run_status",
        description = "Return authorized public lifecycle metadata without terminal output or sensitive settings."
    )]
    async fn get_run_status(&self, Parameters(input): Parameters<RunInput>) -> Json<Value> {
        self.invoke(AgentCommand::GetRunStatus {
            run_id: input.run_id,
        })
        .await
    }

    #[tool(
        name = "list_run_disclosures",
        description = "List bounded metadata and complete IDs for active immutable snapshots that the operator released for this exact run specifically to this authenticated paired client. Returns no result content."
    )]
    async fn list_run_disclosures(
        &self,
        Parameters(input): Parameters<RunDisclosurePageInput>,
    ) -> Json<Value> {
        self.invoke(AgentCommand::ListRunDisclosures {
            run_id: input.run_id,
            cursor: input.cursor,
            page_size: input.page_size,
        })
        .await
    }

    #[tool(
        name = "get_run_results",
        description = "Retrieve one immutable operator-approved disclosure snapshot in bounded pages. Requires its disclosure ID; never returns live/raw output or adjacent transcript ranges."
    )]
    async fn get_run_results(&self, Parameters(input): Parameters<ResultsInput>) -> Json<Value> {
        self.invoke(AgentCommand::GetRunResults {
            run_id: input.run_id,
            disclosure_id: input.disclosure_id,
            cursor: input.cursor,
        })
        .await
    }
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("hermetic-mcp: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let mut socket = None;
    let mut credential_file = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--socket" => socket = arguments.next().map(PathBuf::from),
            "--credential-file" => credential_file = arguments.next().map(PathBuf::from),
            _ => return Err("usage: hermetic-mcp --socket PATH --credential-file PATH".into()),
        }
    }
    let socket = socket.ok_or_else(|| "--socket is required".to_string())?;
    let credential_file =
        credential_file.ok_or_else(|| "--credential-file is required".to_string())?;
    let metadata = fs::metadata(&credential_file).map_err(|_| "credential file is unavailable")?;
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err("credential file must be owner-only (mode 0600)".into());
    }
    if metadata.len() > 256 {
        return Err("credential file is invalid".into());
    }
    let mut credential =
        fs::read_to_string(&credential_file).map_err(|_| "credential file is unreadable")?;
    let trimmed = credential.trim().to_owned();
    credential.zeroize();
    if !trimmed.starts_with("hmcp_") {
        return Err("credential file is invalid".into());
    }
    let server = HermeticMcp::new(socket, Zeroizing::new(trimmed))
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|error| format!("stdio transport failed: {error}"))?;
    server
        .waiting()
        .await
        .map_err(|error| format!("MCP service failed: {error}"))?;
    Ok(())
}
