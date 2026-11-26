#![cfg(target_os = "macos")]

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use hermetic_agent::{AgentService, serve_socket};
use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use hermetic_engine::{
    CleanupRequest, DisclosureRequest, EnvironmentEntry, EnvironmentService, EnvironmentValue,
    ExecutionEngine, FakeSecretStore, KeychainSecretStore, OperatorIntent, ResultService,
    RetentionSettings, RunSettings, SecretStore, StepSelection,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Deserialize)]
struct Request {
    request_id: String,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Command {
    BootstrapDemo,
    Projects,
    CreateProject {
        name: String,
    },
    Sessions {
        project_id: String,
    },
    Runbooks {
        session_id: String,
    },
    Versions {
        runbook_id: String,
    },
    Version {
        version_id: String,
    },
    Compare {
        before_id: String,
        after_id: String,
    },
    MarkReviewed {
        version_id: String,
        operator_id: String,
    },
    SubmitOperatorVersion {
        project_id: String,
        session_id: String,
        runbook_id: String,
        markdown: String,
        explanation: String,
        operator_id: String,
    },
    ImportRunbook {
        project_id: String,
        session_id: String,
        content: String,
        operator_id: String,
    },
    Environments {
        project_id: String,
    },
    CreateEnvironment {
        project_id: String,
        name: String,
        entries: Vec<EnvironmentInput>,
    },
    EditEnvironment {
        environment_id: String,
        entries: Vec<EnvironmentInput>,
    },
    DuplicateEnvironment {
        environment_id: String,
        name: String,
    },
    PlanDeleteEnvironment {
        environment_id: String,
    },
    ConfirmDeleteEnvironment {
        confirmation_token: String,
    },
    PrepareRun {
        version_id: String,
        environment_revision_id: String,
        initial_cwd: String,
        timeout_ms: Option<u64>,
        #[serde(default)]
        private_home: bool,
        #[serde(default)]
        tool_search_paths: Vec<String>,
        #[serde(default)]
        host_passthrough_names: Vec<String>,
    },
    Approve {
        run_id: String,
        operator_id: String,
        scope: ApprovalInput,
    },
    Retry {
        run_id: String,
        operator_id: String,
        step_id: String,
    },
    Intent {
        run_id: String,
        action: IntentAction,
    },
    HumanInput {
        run_id: String,
        bytes_base64: String,
    },
    ProtocolReply {
        run_id: String,
        bytes_base64: String,
    },
    Resize {
        run_id: String,
        rows: u16,
        columns: u16,
    },
    Poll {
        milliseconds: u64,
    },
    Runs {
        project_id: String,
        session_id: Option<String>,
    },
    RunDetail {
        run_id: String,
    },
    LiveOutput {
        run_id: String,
    },
    MaskedTranscript {
        run_id: String,
    },
    AddAnnotation {
        run_id: String,
        operator_id: String,
        body: String,
    },
    LiveRuns,
    PairClient {
        display_name: String,
        project_ids: Vec<String>,
    },
    Clients,
    UpdateClientGrants {
        client_id: String,
        project_ids: Vec<String>,
    },
    RevokeClient {
        client_id: String,
    },
    PreviewDisclosure {
        request: DisclosureRequest,
    },
    ReleaseDisclosure {
        request: DisclosureRequest,
        preview_digest: String,
    },
    Disclosures {
        run_id: String,
    },
    RevokeDisclosure {
        disclosure_id: String,
    },
    PreviewExport {
        run_id: String,
    },
    WriteExport {
        run_id: String,
        path: String,
        preview_sha256: String,
    },
    PreviewRunbookExport {
        version_id: String,
    },
    WriteRunbookExport {
        version_id: String,
        path: String,
        preview_sha256: String,
    },
    RetentionSettings,
    UpdateRetentionSettings {
        settings: RetentionSettings,
    },
    RetentionPressure,
    PlanCleanup {
        request: CleanupRequest,
    },
    ConfirmCleanup {
        request: CleanupRequest,
        plan_digest: String,
    },
    DeletionJob {
        job_id: String,
    },
}

#[derive(Deserialize)]
struct EnvironmentInput {
    name: String,
    value: String,
    secret: bool,
    #[serde(default)]
    preserve_existing: bool,
}

#[derive(Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
enum ApprovalInput {
    One { step_id: String },
    Selected { step_ids: Vec<String> },
    All,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum IntentAction {
    Skip,
    Continue,
    ManualOn,
    ManualOff,
    Resume,
    Cancel,
    Finish,
    Terminate,
    ForceKill,
}

struct Bridge {
    database: PathBuf,
    capture_root: PathBuf,
    secrets: Arc<dyn SecretStore>,
    engine: ExecutionEngine,
    delete_confirmations: HashMap<String, hermetic_engine::DeletionConfirmation>,
    credential_root: PathBuf,
    mcp_socket: Option<PathBuf>,
}

impl Bridge {
    fn open(
        database: PathBuf,
        capture_root: PathBuf,
        credential_root: PathBuf,
        mcp_socket: Option<PathBuf>,
        fake: bool,
    ) -> Result<Self, String> {
        let secrets: Arc<dyn SecretStore> = if fake {
            Arc::new(FakeSecretStore::new())
        } else {
            Arc::new(KeychainSecretStore::new("com.hermetic.operator"))
        };
        let engine =
            ExecutionEngine::initialize_secure(&database, &capture_root, Arc::clone(&secrets))
                .map_err(|error| error.to_string())?;
        ResultService::open(&database, &capture_root, Arc::clone(&secrets))
            .and_then(|service| service.resume_confirmed_jobs().map(|_| ()))
            .map_err(display)?;
        Ok(Self {
            database,
            capture_root,
            secrets,
            engine,
            delete_confirmations: HashMap::new(),
            credential_root,
            mcp_socket,
        })
    }

    #[allow(clippy::too_many_lines)]
    fn handle(&mut self, command: Command) -> Result<Value, String> {
        match command {
            Command::BootstrapDemo => self.bootstrap_demo(),
            Command::Projects => value(self.engine.list_projects()),
            Command::CreateProject { name } => value(
                Repository::open(&self.database)
                    .and_then(|repository| repository.create_project(&name)),
            ),
            Command::Sessions { project_id } => value(self.engine.list_sessions(&project_id)),
            Command::Runbooks { session_id } => value(self.engine.list_runbooks(&session_id)),
            Command::Versions { runbook_id } => value(self.engine.list_versions(&runbook_id)),
            Command::Version { version_id } => value(self.engine.load_version(&version_id)),
            Command::Compare {
                before_id,
                after_id,
            } => value(self.engine.compare_versions(&before_id, &after_id)),
            Command::MarkReviewed {
                version_id,
                operator_id,
            } => value(self.engine.mark_reviewed(&version_id, &operator_id)),
            Command::SubmitOperatorVersion {
                project_id,
                session_id,
                runbook_id,
                markdown,
                explanation,
                operator_id,
            } => {
                let repository = Repository::open(&self.database).map_err(display)?;
                let runbook = repository.get_runbook(&runbook_id).map_err(display)?;
                value(repository.submit_version(&SubmitVersionRequest {
                    project_id,
                    session_id,
                    target: SubmissionTarget::Update {
                        runbook_id,
                        expected_parent_version_id: runbook.head_version_id,
                    },
                    markdown: markdown.into_bytes(),
                    client_id: format!("operator:{operator_id}"),
                    idempotency_key: Uuid::new_v4().to_string(),
                    author: AuthorMetadata {
                        kind: AuthorKind::Operator,
                        client_id: None,
                        display_name: Some(operator_id),
                    },
                    revision_explanation: (!explanation.trim().is_empty()).then_some(explanation),
                    suggested_initial_cwd: None,
                }))
            }
            Command::ImportRunbook {
                project_id,
                session_id,
                content,
                operator_id,
            } => {
                let artifact = hermetic_engine::parse_runbook_export(&content).map_err(display)?;
                let repository = Repository::open(&self.database).map_err(display)?;
                value(repository.submit_version(&SubmitVersionRequest {
                    project_id,
                    session_id,
                    target: SubmissionTarget::New {
                        title: artifact.title,
                    },
                    markdown: artifact.markdown.into_bytes(),
                    client_id: format!("import:{operator_id}"),
                    idempotency_key: Uuid::new_v4().to_string(),
                    author: AuthorMetadata {
                        kind: AuthorKind::Import,
                        client_id: None,
                        display_name: Some(operator_id),
                    },
                    revision_explanation: Some(format!(
                        "Imported from run {} version {}",
                        artifact.origin_run_id, artifact.origin_version_id
                    )),
                    suggested_initial_cwd: artifact.suggested_initial_cwd,
                }))
            }
            Command::Environments { project_id } => {
                let mut service = self.environments()?;
                service.ensure_default(&project_id).map_err(display)?;
                let environments = service.list(&project_id).map_err(display)?;
                let data = environments
                    .into_iter()
                    .map(|environment| {
                        let variables = service
                            .describe_for_operator_edit(&environment.current_revision_id)
                            .map_err(display)?;
                        Ok(json!({"environment": environment, "variables": variables}))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok(json!(data))
            }
            Command::CreateEnvironment {
                project_id,
                name,
                entries,
            } => {
                let converted = self.convert_entries(entries)?;
                value(self.environments()?.create(&project_id, &name, &converted))
            }
            Command::EditEnvironment {
                environment_id,
                entries,
            } => {
                let (converted, preserved_names) = self.convert_edit_entries(entries)?;
                value(self.environments()?.edit_preserving(
                    &environment_id,
                    &converted,
                    &preserved_names,
                ))
            }
            Command::DuplicateEnvironment {
                environment_id,
                name,
            } => value(self.environments()?.duplicate(&environment_id, &name)),
            Command::PlanDeleteEnvironment { environment_id } => {
                let confirmation = self
                    .environments()?
                    .plan_delete(&environment_id)
                    .map_err(display)?;
                let reference_count = confirmation.reference_count();
                let token = Uuid::new_v4().to_string();
                self.delete_confirmations
                    .insert(token.clone(), confirmation);
                Ok(json!({"confirmation_token": token, "reference_count": reference_count}))
            }
            Command::ConfirmDeleteEnvironment { confirmation_token } => {
                let confirmation = self
                    .delete_confirmations
                    .remove(&confirmation_token)
                    .ok_or_else(|| {
                        "deletion confirmation is absent or already consumed".to_string()
                    })?;
                self.environments()?
                    .confirm_delete(&confirmation)
                    .map_err(display)?;
                Ok(json!({"deleted": true}))
            }
            Command::PrepareRun {
                version_id,
                environment_revision_id,
                initial_cwd,
                timeout_ms,
                private_home,
                tool_search_paths,
                host_passthrough_names,
            } => {
                let mut settings = RunSettings::synthetic(initial_cwd);
                settings.synthetic_disposable = false;
                settings.environment_revision_id = environment_revision_id;
                settings.timeout_ms = timeout_ms;
                settings.private_home = private_home;
                settings.tool_search_paths = tool_search_paths;
                settings.host_passthrough_names = host_passthrough_names;
                value(self.engine.prepare_run(&version_id, settings))
            }
            Command::Approve {
                run_id,
                operator_id,
                scope,
            } => {
                let selection = match scope {
                    ApprovalInput::One { step_id } => StepSelection::One(step_id),
                    ApprovalInput::Selected { step_ids } => StepSelection::Selected(step_ids),
                    ApprovalInput::All => StepSelection::All,
                };
                value(self.engine.apply(OperatorIntent::Approve {
                    run_id,
                    operator_id,
                    selection,
                }))
            }
            Command::Retry {
                run_id,
                operator_id,
                step_id,
            } => value(self.engine.apply(OperatorIntent::Retry {
                run_id,
                operator_id,
                step_id,
            })),
            Command::Intent { run_id, action } => self.intent(run_id, action),
            Command::HumanInput {
                run_id,
                bytes_base64,
            } => {
                let bytes = decode(&bytes_base64)?;
                value(
                    self.engine
                        .apply(OperatorIntent::HumanInput { run_id, bytes }),
                )
            }
            Command::ProtocolReply {
                run_id,
                bytes_base64,
            } => {
                let bytes = decode(&bytes_base64)?;
                value(
                    self.engine
                        .apply(OperatorIntent::ProtocolReply { run_id, bytes }),
                )
            }
            Command::Resize {
                run_id,
                rows,
                columns,
            } => value(self.engine.apply(OperatorIntent::Resize {
                run_id,
                rows,
                columns,
            })),
            Command::Poll { milliseconds } => value(
                self.engine
                    .poll(Duration::from_millis(milliseconds.min(100))),
            ),
            Command::Runs {
                project_id,
                session_id,
            } => match session_id {
                Some(session_id) => value(self.engine.list_runs_for_session(&session_id)),
                None => value(self.engine.list_runs_for_project(&project_id)),
            },
            Command::RunDetail { run_id } => Ok(json!({
                "run": self.engine.get_run(&run_id).map_err(display)?,
                "attempts": self.engine.list_attempts(&run_id).map_err(display)?,
                "events": self.engine.list_events(&run_id).map_err(display)?,
                "manual_intervals": self.engine.list_manual_intervals(&run_id).map_err(display)?,
                "annotations": self.engine.list_annotations(&run_id).map_err(display)?,
            })),
            Command::LiveOutput { run_id } => {
                let batch = self.engine.take_live_output(&run_id).map_err(display)?;
                Ok(json!({
                    "bytes_base64": base64::engine::general_purpose::STANDARD.encode(batch.bytes),
                    "older_bytes_dropped_from_live_view": batch.older_bytes_dropped_from_live_view,
                }))
            }
            Command::MaskedTranscript { run_id } => {
                let bytes = self
                    .engine
                    .read_masked_transcript(&run_id)
                    .map_err(display)?;
                Ok(json!({
                    "bytes_base64": base64::engine::general_purpose::STANDARD.encode(bytes),
                    "masking": "best_effort_exact_known_values",
                }))
            }
            Command::AddAnnotation {
                run_id,
                operator_id,
                body,
            } => value(self.engine.add_annotation(&run_id, &operator_id, &body)),
            Command::LiveRuns => Ok(json!(self.engine.live_run_ids())),
            Command::PairClient {
                display_name,
                project_ids,
            } => {
                let paired = AgentService::open(&self.database)
                    .map_err(display)?
                    .pair_client_to_file(&self.credential_root, &display_name, &project_ids)
                    .map_err(display)?;
                Ok(json!({
                    "client": paired.client,
                    "credential_file": paired.path,
                    "mcp_socket": self.mcp_socket,
                }))
            }
            Command::Clients => {
                value(AgentService::open(&self.database).and_then(|service| service.list_clients()))
            }
            Command::UpdateClientGrants {
                client_id,
                project_ids,
            } => {
                AgentService::open(&self.database)
                    .and_then(|service| service.update_grants(&client_id, &project_ids))
                    .map_err(display)?;
                Ok(json!({"updated": true}))
            }
            Command::RevokeClient { client_id } => {
                AgentService::open(&self.database)
                    .and_then(|service| service.revoke_client(&client_id))
                    .map_err(display)?;
                let credential_file = self.credential_root.join(format!("{client_id}.credential"));
                match std::fs::remove_file(credential_file) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(_) => {
                        return Err(
                            "client revoked, but its credential file could not be removed".into(),
                        );
                    }
                }
                Ok(json!({"revoked": true}))
            }
            Command::PreviewDisclosure { request } => {
                value(self.results()?.preview_disclosure(&request))
            }
            Command::ReleaseDisclosure {
                request,
                preview_digest,
            } => value(
                self.results()?
                    .release_disclosure(&request, &preview_digest),
            ),
            Command::Disclosures { run_id } => value(self.results()?.list_disclosures(&run_id)),
            Command::RevokeDisclosure { disclosure_id } => {
                self.results()?
                    .revoke_disclosure(&disclosure_id)
                    .map_err(display)?;
                Ok(json!({"revoked": true}))
            }
            Command::PreviewExport { run_id } => {
                let content = self
                    .results()?
                    .preview_markdown_export(&run_id)
                    .map_err(display)?;
                Ok(json!({
                    "content": content,
                    "sha256": sha256(content.as_bytes()),
                    "limitation": "configured values are masked best effort; transformed or encoded values may remain",
                }))
            }
            Command::WriteExport {
                run_id,
                path,
                preview_sha256,
            } => value(self.results()?.write_markdown_export(
                &run_id,
                PathBuf::from(path),
                &preview_sha256,
            )),
            Command::PreviewRunbookExport { version_id } => {
                let content = self
                    .results()?
                    .preview_runbook_export(&version_id)
                    .map_err(display)?;
                Ok(json!({
                    "content": content,
                    "sha256": sha256(content.as_bytes()),
                    "limitation": "runbook source may contain sensitive literals; inspect before committing to revision control",
                }))
            }
            Command::WriteRunbookExport {
                version_id,
                path,
                preview_sha256,
            } => value(self.results()?.write_runbook_export(
                &version_id,
                PathBuf::from(path),
                &preview_sha256,
            )),
            Command::RetentionSettings => value(self.results()?.retention_settings()),
            Command::UpdateRetentionSettings { settings } => {
                self.results()?
                    .update_retention_settings(&settings)
                    .map_err(display)?;
                Ok(json!({"updated": true}))
            }
            Command::RetentionPressure => value(self.results()?.retention_pressure()),
            Command::PlanCleanup { request } => value(self.results()?.plan_cleanup(&request)),
            Command::ConfirmCleanup {
                request,
                plan_digest,
            } => value(self.results()?.confirm_cleanup(&request, &plan_digest)),
            Command::DeletionJob { job_id } => value(self.results()?.get_job(&job_id)),
        }
    }

    fn intent(&mut self, run_id: String, action: IntentAction) -> Result<Value, String> {
        let intent = match action {
            IntentAction::Skip => {
                let run = self.engine.get_run(&run_id).map_err(display)?;
                let version = self.engine.load_version(&run.version_id).map_err(display)?;
                let attempts = self.engine.list_attempts(&run_id).map_err(display)?;
                let attempted: std::collections::HashSet<_> = attempts
                    .iter()
                    .map(|attempt| attempt.step_id.as_str())
                    .collect();
                let step_id = version
                    .steps
                    .iter()
                    .find(|step| !attempted.contains(step.step_id.as_str()))
                    .ok_or_else(|| "no remaining step can be skipped".to_string())?
                    .step_id
                    .clone();
                OperatorIntent::Skip { run_id, step_id }
            }
            IntentAction::Continue => OperatorIntent::Continue { run_id },
            IntentAction::ManualOn => OperatorIntent::SetManualInput {
                run_id,
                enabled: true,
            },
            IntentAction::ManualOff => OperatorIntent::SetManualInput {
                run_id,
                enabled: false,
            },
            IntentAction::Resume => OperatorIntent::Resume { run_id },
            IntentAction::Cancel => OperatorIntent::Cancel { run_id },
            IntentAction::Finish => OperatorIntent::Finish { run_id },
            IntentAction::Terminate => OperatorIntent::Terminate { run_id },
            IntentAction::ForceKill => OperatorIntent::ForceKill { run_id },
        };
        value(self.engine.apply(intent))
    }

    fn environments(&self) -> Result<EnvironmentService, String> {
        EnvironmentService::open(&self.database, Arc::clone(&self.secrets)).map_err(display)
    }

    fn results(&self) -> Result<ResultService, String> {
        ResultService::open(
            &self.database,
            &self.capture_root,
            Arc::clone(&self.secrets),
        )
        .map_err(display)
    }

    fn convert_entries(
        &self,
        entries: Vec<EnvironmentInput>,
    ) -> Result<Vec<EnvironmentEntry>, String> {
        let service = self.environments()?;
        entries
            .into_iter()
            .map(|entry| {
                let value = if entry.secret {
                    EnvironmentValue::SecureReference {
                        account: service
                            .store_secret(entry.value.as_bytes())
                            .map_err(display)?,
                    }
                } else {
                    EnvironmentValue::Literal {
                        value: entry.value.into_bytes(),
                    }
                };
                Ok(EnvironmentEntry {
                    name: entry.name,
                    value,
                })
            })
            .collect()
    }

    fn convert_edit_entries(
        &self,
        entries: Vec<EnvironmentInput>,
    ) -> Result<(Vec<EnvironmentEntry>, HashSet<String>), String> {
        let mut preserved_names = HashSet::new();
        let converted = entries
            .into_iter()
            .map(|entry| {
                if entry.preserve_existing {
                    preserved_names.insert(entry.name.clone());
                    return Ok(EnvironmentEntry {
                        name: entry.name,
                        value: EnvironmentValue::Literal { value: Vec::new() },
                    });
                }
                let service = self.environments()?;
                let value = if entry.secret {
                    EnvironmentValue::SecureReference {
                        account: service
                            .store_secret(entry.value.as_bytes())
                            .map_err(display)?,
                    }
                } else {
                    EnvironmentValue::Literal {
                        value: entry.value.into_bytes(),
                    }
                };
                Ok(EnvironmentEntry {
                    name: entry.name,
                    value,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok((converted, preserved_names))
    }

    fn bootstrap_demo(&mut self) -> Result<Value, String> {
        if !self.engine.list_projects().map_err(display)?.is_empty() {
            return Ok(json!({"created": false}));
        }
        let repository = Repository::open(&self.database).map_err(display)?;
        let project = repository
            .create_project("Hermetic Demo")
            .map_err(display)?;
        let session = repository
            .create_session(&project.id, "Local review")
            .map_err(display)?;
        let first = repository
            .submit_version(&SubmitVersionRequest {
                project_id: project.id.clone(),
                session_id: session.id.clone(),
                target: SubmissionTarget::New { title: "Operator walkthrough".into() },
                markdown: b"# Operator walkthrough\n\n```bash hermetic:step id=inspect\nprintf 'mode=%s\\n' \"$DEMO_MODE\"\n```\n\n```bash hermetic:step id=state\nexport DEMO_STATE=preserved\ncd /tmp\nprintf 'state ready\\n'\n```\n\n```bash hermetic:step id=verify\ntest \"$DEMO_STATE\" = preserved\nprintf 'cwd=%s\\n' \"$PWD\"\n```\n".to_vec(),
                client_id: "local-demo".into(),
                idempotency_key: "demo-v1".into(),
                author: AuthorMetadata { kind: AuthorKind::Import, client_id: None, display_name: Some("Bundled fixture".into()) },
                revision_explanation: Some("Safe local fixture with three explicit Bash steps.".into()),
                suggested_initial_cwd: None,
            })
            .map_err(display)?
            .receipt()
            .clone();
        let second = repository
            .submit_version(&SubmitVersionRequest {
                project_id: project.id.clone(),
                session_id: session.id.clone(),
                target: SubmissionTarget::Update { runbook_id: first.runbook_id.clone(), expected_parent_version_id: first.version_id.clone() },
                markdown: b"# Operator walkthrough\n\nThe explanation changed and the final command was clarified.\n\n```bash hermetic:step id=inspect\nprintf 'mode=%s\\n' \"$DEMO_MODE\"\n```\n\n```bash hermetic:step id=state\nexport DEMO_STATE=preserved\ncd /tmp\nprintf 'state ready\\n'\n```\n\n```bash hermetic:step id=verify\ntest \"$DEMO_STATE\" = preserved\nprintf 'verified cwd=%s\\n' \"$PWD\"\n```\n".to_vec(),
                client_id: "local-demo".into(),
                idempotency_key: "demo-v2".into(),
                author: AuthorMetadata { kind: AuthorKind::Import, client_id: None, display_name: Some("Bundled fixture".into()) },
                revision_explanation: Some("Changes one executable line for command-diff review.".into()),
                suggested_initial_cwd: None,
            })
            .map_err(display)?
            .receipt()
            .clone();
        let mut environments = self.environments()?;
        let (_, environment_revision) = environments
            .create(
                &project.id,
                "Demo local",
                &[EnvironmentEntry {
                    name: "DEMO_MODE".into(),
                    value: EnvironmentValue::Literal {
                        value: b"reviewed".to_vec(),
                    },
                }],
            )
            .map_err(display)?;
        Ok(json!({
            "created": true,
            "project_id": project.id,
            "session_id": session.id,
            "runbook_id": first.runbook_id,
            "version_id": second.version_id,
            "environment_revision_id": environment_revision.id,
            "capture_root": self.capture_root,
        }))
    }
}

fn value<T: serde::Serialize, E: std::fmt::Display>(result: Result<T, E>) -> Result<Value, String> {
    serde_json::to_value(result.map_err(display)?).map_err(display)
}

#[allow(clippy::format_collect)]
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn display(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn decode(encoded: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| "invalid base64 input".into())
}

fn main() {
    if let Err(error) = run() {
        let _ = writeln!(io::stderr(), "operator bridge: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let database = arguments.next().map(PathBuf::from).ok_or_else(|| {
        "usage: operator-bridge <database> <capture-root> [--fake-secrets] [--mcp-socket PATH] [--credential-root PATH]".to_string()
    })?;
    let capture_root = arguments
        .next()
        .map(PathBuf::from)
        .ok_or_else(|| "capture root is required".to_string())?;
    let mut fake = false;
    let mut mcp_socket = None;
    let mut credential_root = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--fake-secrets" => fake = true,
            "--mcp-socket" => {
                mcp_socket = Some(
                    arguments
                        .next()
                        .map(PathBuf::from)
                        .ok_or_else(|| "--mcp-socket requires a path".to_string())?,
                );
            }
            "--credential-root" => {
                credential_root = Some(
                    arguments
                        .next()
                        .map(PathBuf::from)
                        .ok_or_else(|| "--credential-root requires a path".to_string())?,
                );
            }
            _ => return Err(format!("unknown operator bridge argument: {argument}")),
        }
    }
    let credential_root = credential_root.unwrap_or_else(|| {
        database
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("mcp-clients")
    });
    let mut bridge = Bridge::open(
        database.clone(),
        capture_root,
        credential_root,
        mcp_socket.clone(),
        fake,
    )?;
    if let Some(socket) = mcp_socket {
        std::thread::Builder::new()
            .name("hermetic-agent-ipc".into())
            .spawn(move || {
                if let Err(error) = serve_socket(database, socket) {
                    let _ = writeln!(io::stderr(), "operator bridge agent IPC: {error}");
                }
            })
            .map_err(display)?;
    }
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.map_err(display)?;
        let response = match serde_json::from_str::<Request>(&line) {
            Ok(request) => {
                let request_id = request.request_id;
                match bridge.handle(request.command) {
                    Ok(data) => json!({"request_id": request_id, "ok": true, "data": data}),
                    Err(error) => json!({"request_id": request_id, "ok": false, "error": error}),
                }
            }
            Err(error) => {
                json!({"request_id": null, "ok": false, "error": format!("invalid operator request: {error}")})
            }
        };
        serde_json::to_writer(&mut stdout, &response).map_err(display)?;
        stdout.write_all(b"\n").map_err(display)?;
        stdout.flush().map_err(display)?;
    }
    Ok(())
}
