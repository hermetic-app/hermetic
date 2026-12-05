//! Frontend-neutral operator dispatcher and local transports.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, BufRead, Read, Write};
#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::time::Duration;

#[cfg(target_os = "macos")]
use crate::KeychainSecretStore;
#[cfg(target_os = "linux")]
use crate::SecretServiceStore;
use crate::operator_receipts::{BeginReceipt, OperatorReceipts};
use crate::store::ExecutionStore;
use crate::{
    CleanupRequest, DisclosureRequest, EnvironmentEntry, EnvironmentService, EnvironmentValue,
    ExecutionEngine, FakeSecretStore, OperatorIntent, ResultService, RetentionSettings,
    RunSettings, SecretStore, StepSelection,
};
use base64::Engine as _;
use hermetic_agent::{AgentService, serve_socket};
use hermetic_core::diff::ComparisonScope;
use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const OPERATOR_PROTOCOL_VERSION: u32 = 2;
const MAX_OPERATOR_REQUEST_BYTES: u64 = 4 * 1024 * 1024;
const MAX_OPERATOR_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SOCKET_WORKERS: usize = 8;
const MAX_OWNER_QUEUE: usize = 32;

#[derive(Deserialize)]
struct OperatorRequest {
    request_id: String,
    #[serde(default)]
    protocol_version: Option<u32>,
    #[serde(default)]
    credential: Option<String>,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_run_revision: Option<u64>,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Command {
    BootstrapDemo,
    ServiceInfo,
    NavigationRevision,
    WatchNavigation {
        after_revision: u64,
    },
    Projects,
    ProjectShellSettings {
        project_id: String,
    },
    UpdateProjectShellSettings {
        project_id: String,
        expected_revision: u64,
        tool_search_paths: Vec<String>,
        host_passthrough_names: Vec<String>,
    },
    CreateProject {
        name: String,
    },
    PlanDeleteProject {
        project_id: String,
    },
    ConfirmDeleteProject {
        project_id: String,
        plan_digest: String,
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
        #[serde(default)]
        expected_version: Option<VersionBinding>,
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
    EnvironmentChoices {
        project_id: String,
    },
    EnvironmentDescriptors {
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
        #[serde(default)]
        expected_current_revision_id: Option<String>,
    },
    DuplicateEnvironment {
        environment_id: String,
        name: String,
        #[serde(default)]
        expected_current_revision_id: Option<String>,
    },
    PlanDeleteEnvironment {
        environment_id: String,
        #[serde(default)]
        expected_current_revision_id: Option<String>,
    },
    ConfirmDeleteEnvironment {
        confirmation_token: String,
    },
    PrepareRun {
        version_id: String,
        #[serde(default)]
        expected_version: Option<VersionBinding>,
        environment_revision_id: String,
        initial_cwd: String,
        timeout_ms: Option<u64>,
        #[serde(default)]
        private_home: bool,
        #[serde(default)]
        tool_search_paths: Vec<String>,
        #[serde(default)]
        host_passthrough_names: Vec<String>,
        #[serde(default)]
        expected_shell_settings_revision: Option<u64>,
    },
    Approve {
        run_id: String,
        operator_id: String,
        scope: ApprovalInput,
        #[serde(default)]
        expected_version_id: Option<String>,
        #[serde(default)]
        expected_settings: Option<RunSettings>,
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
    RunSnapshot {
        run_id: String,
    },
    EventsPage {
        run_id: String,
        #[serde(default)]
        after_sequence: u64,
        limit: u32,
    },
    LiveOutput {
        run_id: String,
    },
    LiveOutputPage {
        run_id: String,
        stream_id: Option<String>,
        #[serde(default)]
        after_sequence: u64,
        max_bytes: u32,
    },
    MaskedTranscript {
        run_id: String,
    },
    MaskedTranscriptTail {
        run_id: String,
    },
    MaskedTranscriptPage {
        run_id: String,
        #[serde(default)]
        after_byte: u64,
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
    ClientConfiguration {
        client_id: String,
    },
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
    DeletionJobsForPlan {
        plan_digest: String,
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

#[derive(Deserialize)]
struct VersionBinding {
    source_sha256: String,
    ordered_steps: Vec<StepBinding>,
}

#[derive(Deserialize)]
struct StepBinding {
    step_id: String,
    execution_sha256: String,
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

struct ReadBridge {
    versions: Repository,
    store: ExecutionStore,
}

impl ReadBridge {
    fn supports(command: &Command) -> bool {
        matches!(
            command,
            Command::ServiceInfo
                | Command::NavigationRevision
                | Command::Projects
                | Command::Sessions { .. }
                | Command::Runbooks { .. }
                | Command::Versions { .. }
                | Command::Version { .. }
                | Command::Compare { .. }
                | Command::Runs { .. }
                | Command::RunSnapshot { .. }
                | Command::EventsPage { .. }
        )
    }

    fn open(database: &std::path::Path) -> Result<Self, String> {
        Ok(Self {
            versions: Repository::open_read_only(database).map_err(display)?,
            store: ExecutionStore::open_read_only(database).map_err(display)?,
        })
    }

    fn handle(&mut self, command: Command) -> Result<Value, String> {
        match command {
            Command::ServiceInfo => Ok(json!({
                "protocol_version": OPERATOR_PROTOCOL_VERSION,
                "upgrade_contract_version": 1,
                "helper_version": env!("CARGO_PKG_VERSION"),
            })),
            Command::NavigationRevision => Ok(json!({
                "revision": self.versions.navigation_revision().map_err(display)?
            })),
            Command::Projects => value(self.versions.list_projects()),
            Command::Sessions { project_id } => value(self.versions.list_sessions(&project_id)),
            Command::Runbooks { session_id } => value(self.versions.list_runbooks(&session_id)),
            Command::Versions { runbook_id } => value(self.versions.list_versions(&runbook_id)),
            Command::Version { version_id } => value(self.versions.load_version(&version_id)),
            Command::Compare {
                before_id,
                after_id,
            } => value(
                self.versions
                    .compare(&before_id, &after_id, ComparisonScope::SameRunbook),
            ),
            Command::Runs {
                project_id,
                session_id,
            } => match session_id {
                Some(session_id) => value(self.store.list_runs_for_session(&session_id)),
                None => value(self.store.list_runs_for_project(&project_id)),
            },
            Command::RunSnapshot { run_id } => {
                self.store.begin_read_snapshot().map_err(display)?;
                let result = (|| {
                    Ok(json!({
                        "run": self.store.get_run(&run_id).map_err(display)?,
                        "attempts": self.store.list_attempts(&run_id).map_err(display)?,
                        "manual_intervals": self.store.list_manual_intervals(&run_id).map_err(display)?,
                        "annotations": self.store.list_annotations(&run_id).map_err(display)?,
                    }))
                })();
                if result.is_ok() {
                    self.store.end_read_snapshot().map_err(display)?;
                }
                result
            }
            Command::EventsPage {
                run_id,
                after_sequence,
                limit,
            } => {
                if !(1..=100).contains(&limit) {
                    return Err("event page limit must be between 1 and 100".into());
                }
                self.store.begin_read_snapshot().map_err(display)?;
                let result = (|| {
                    let run = self.store.get_run(&run_id).map_err(display)?;
                    let mut events = self
                        .store
                        .list_events_after(&run_id, after_sequence, limit + 1)
                        .map_err(display)?;
                    let has_more = events.len() > limit as usize;
                    events.truncate(limit as usize);
                    let next_sequence =
                        events.last().map_or(after_sequence, |event| event.sequence);
                    Ok(
                        json!({ "run": run, "events": events, "next_sequence": next_sequence, "has_more": has_more }),
                    )
                })();
                if result.is_ok() {
                    self.store.end_read_snapshot().map_err(display)?;
                }
                result
            }
            _ => Err("command is not a parallel read".into()),
        }
    }
}

fn owner_read(command: &Command) -> bool {
    matches!(
        command,
        Command::LiveOutput { .. }
            | Command::LiveOutputPage { .. }
            | Command::MaskedTranscript { .. }
            | Command::MaskedTranscriptTail { .. }
            | Command::MaskedTranscriptPage { .. }
            | Command::LiveRuns
            | Command::Clients
            | Command::ClientConfiguration { .. }
            | Command::Disclosures { .. }
            | Command::PreviewDisclosure { .. }
            | Command::PreviewExport { .. }
            | Command::PreviewRunbookExport { .. }
            | Command::RetentionSettings
            | Command::RetentionPressure
            | Command::DeletionJob { .. }
            | Command::DeletionJobsForPlan { .. }
            | Command::EnvironmentChoices { .. }
            | Command::EnvironmentDescriptors { .. }
            | Command::ProjectShellSettings { .. }
            | Command::PlanDeleteProject { .. }
    )
}

struct Bridge {
    database: PathBuf,
    capture_root: PathBuf,
    secrets: Arc<dyn SecretStore>,
    engine: ExecutionEngine,
    delete_confirmations: HashMap<String, crate::DeletionConfirmation>,
    credential_root: PathBuf,
    mcp_socket: Option<PathBuf>,
}

impl Bridge {
    fn check_version_binding(
        &self,
        version_id: &str,
        expected: Option<&VersionBinding>,
    ) -> Result<(), String> {
        let Some(expected) = expected else {
            return Ok(());
        };
        let actual = self.engine.load_version(version_id).map_err(display)?;
        if actual.source_sha256 != expected.source_sha256
            || actual.steps.len() != expected.ordered_steps.len()
            || actual
                .steps
                .iter()
                .zip(&expected.ordered_steps)
                .any(|(step, bound)| {
                    step.step_id != bound.step_id || step.execution_sha256 != bound.execution_sha256
                })
        {
            return Err("version differs from the inspected source or steps".into());
        }
        Ok(())
    }

    fn open(
        database: PathBuf,
        capture_root: PathBuf,
        credential_root: PathBuf,
        mcp_socket: Option<PathBuf>,
        fake: bool,
        #[cfg(target_os = "macos")] keychain_service: Option<String>,
    ) -> Result<Self, String> {
        let secrets: Arc<dyn SecretStore> = if fake {
            Arc::new(FakeSecretStore::new())
        } else {
            #[cfg(target_os = "macos")]
            {
                Arc::new(KeychainSecretStore::new(
                    keychain_service.unwrap_or_else(|| "com.hermetic.operator".into()),
                ))
            }
            #[cfg(target_os = "linux")]
            {
                Arc::new(SecretServiceStore)
            }
        };
        #[cfg(target_os = "linux")]
        let open_existing = !fake && has_encrypted_records(&database)?;
        #[cfg(target_os = "macos")]
        let open_existing = false;
        let mut engine = crate::startup_timing::measure("engine_initialize_total", || {
            if open_existing {
                ExecutionEngine::open_secure(&database, &capture_root, Arc::clone(&secrets))
            } else {
                ExecutionEngine::initialize_secure(&database, &capture_root, Arc::clone(&secrets))
            }
        })
        .map_err(|error| error.to_string())?;
        if fake && let Ok(value) = std::env::var("HERMETIC_FIXTURE_LIVE_RING_BYTES") {
            let bytes = value
                .parse::<usize>()
                .map_err(|_| "invalid fixture ring size")?;
            if !(16 * 1024..=8 * 1024 * 1024).contains(&bytes) {
                return Err("invalid fixture ring size".into());
            }
            engine.set_fixture_live_output_capacity(bytes);
        }
        crate::startup_timing::measure("result_recovery", || {
            ResultService::open(&database, &capture_root, Arc::clone(&secrets))
                .and_then(|service| service.resume_confirmed_jobs().map(|_| ()))
        })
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
            Command::ServiceInfo => Ok(json!({
                "protocol_version": OPERATOR_PROTOCOL_VERSION,
                "upgrade_contract_version": 1,
                "helper_version": env!("CARGO_PKG_VERSION"),
            })),
            Command::NavigationRevision => Ok(json!({
                "revision": Repository::open_read_only(&self.database)
                    .map_err(display)?
                    .navigation_revision()
                    .map_err(display)?
            })),
            Command::WatchNavigation { .. } => Err("watch requires a socket worker".into()),
            Command::Projects => value(self.engine.list_projects()),
            Command::ProjectShellSettings { project_id } => {
                value(load_project_shell_settings(&self.database, &project_id))
            }
            Command::UpdateProjectShellSettings {
                project_id,
                expected_revision,
                tool_search_paths,
                host_passthrough_names,
            } => value(save_project_shell_settings(
                &self.database,
                &project_id,
                expected_revision,
                tool_search_paths,
                host_passthrough_names,
            )),
            Command::CreateProject { name } => value(
                Repository::open(&self.database)
                    .and_then(|repository| repository.create_project(&name)),
            ),
            Command::PlanDeleteProject { project_id } => {
                value(crate::project_deletion::plan(&self.database, &project_id))
            }
            Command::ConfirmDeleteProject {
                project_id,
                plan_digest,
            } => {
                crate::project_deletion::confirm(
                    &self.database,
                    &project_id,
                    &plan_digest,
                    &self.results()?,
                )?;
                Ok(json!({"deleted": true}))
            }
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
                expected_version,
            } => {
                self.check_version_binding(&version_id, expected_version.as_ref())?;
                value(self.engine.mark_reviewed(&version_id, &operator_id))
            }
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
                let artifact = crate::parse_runbook_export(&content).map_err(display)?;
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
            Command::EnvironmentChoices { project_id } => {
                let mut service = self.environments()?;
                service.ensure_default(&project_id).map_err(display)?;
                value(service.list(&project_id))
            }
            Command::EnvironmentDescriptors { project_id } => {
                let mut service = self.environments()?;
                service.ensure_default(&project_id).map_err(display)?;
                let environments = service.list(&project_id).map_err(display)?;
                let data = environments
                    .into_iter()
                    .map(|environment| {
                        let variables = service
                            .discover(&environment.current_revision_id)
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
                expected_current_revision_id,
            } => {
                self.check_environment_revision(&environment_id, expected_current_revision_id)?;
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
                expected_current_revision_id,
            } => {
                self.check_environment_revision(&environment_id, expected_current_revision_id)?;
                value(self.environments()?.duplicate(&environment_id, &name))
            }
            Command::PlanDeleteEnvironment {
                environment_id,
                expected_current_revision_id,
            } => {
                self.check_environment_revision(&environment_id, expected_current_revision_id)?;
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
                expected_version,
                environment_revision_id,
                initial_cwd,
                timeout_ms,
                private_home,
                tool_search_paths,
                host_passthrough_names,
                expected_shell_settings_revision,
            } => {
                self.check_version_binding(&version_id, expected_version.as_ref())?;
                let (tool_search_paths, host_passthrough_names) =
                    if let Some(expected_revision) = expected_shell_settings_revision {
                        let saved = shell_settings_for_version(&self.database, &version_id)?;
                        if saved.revision != expected_revision {
                            return Err(
                                "project Shell settings changed; refresh before preparing".into()
                            );
                        }
                        (saved.tool_search_paths, saved.host_passthrough_names)
                    } else {
                        (tool_search_paths, host_passthrough_names)
                    };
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
                expected_version_id,
                expected_settings,
            } => {
                if let Some(expected_version_id) = expected_version_id {
                    let current = self.engine.get_run(&run_id).map_err(display)?;
                    if current.version_id != expected_version_id {
                        return Err("run version differs from the inspected version".into());
                    }
                    if expected_settings.as_ref() != Some(&current.settings) {
                        return Err("run settings differ from the inspected settings".into());
                    }
                }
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
            Command::RunSnapshot { run_id } => Ok(json!({
                "run": self.engine.get_run(&run_id).map_err(display)?,
                "attempts": self.engine.list_attempts(&run_id).map_err(display)?,
                "manual_intervals": self.engine.list_manual_intervals(&run_id).map_err(display)?,
                "annotations": self.engine.list_annotations(&run_id).map_err(display)?,
            })),
            Command::EventsPage {
                run_id,
                after_sequence,
                limit,
            } => {
                if !(1..=100).contains(&limit) {
                    return Err("event page limit must be between 1 and 100".into());
                }
                let run = self.engine.get_run(&run_id).map_err(display)?;
                let mut events = self
                    .engine
                    .list_events_after(&run_id, after_sequence, limit + 1)
                    .map_err(display)?;
                let has_more = events.len() > limit as usize;
                events.truncate(limit as usize);
                let next_sequence = events.last().map_or(after_sequence, |event| event.sequence);
                Ok(json!({
                    "run": run,
                    "events": events,
                    "next_sequence": next_sequence,
                    "has_more": has_more,
                }))
            }
            Command::LiveOutput { run_id } => {
                let batch = self.engine.take_live_output(&run_id).map_err(display)?;
                Ok(json!({
                    "bytes_base64": base64::engine::general_purpose::STANDARD.encode(batch.bytes),
                    "older_bytes_dropped_from_live_view": batch.older_bytes_dropped_from_live_view,
                }))
            }
            Command::LiveOutputPage {
                run_id,
                stream_id,
                after_sequence,
                max_bytes,
            } => {
                if !(16 * 1024..=128 * 1024).contains(&max_bytes) {
                    return Err(
                        "live output page size must be between 16384 and 131072 bytes".into(),
                    );
                }
                let page = self
                    .engine
                    .read_live_output_page(
                        &run_id,
                        stream_id.as_deref(),
                        after_sequence,
                        max_bytes as usize,
                    )
                    .map_err(display)?;
                Ok(json!({
                    "stream_id": page.stream_id,
                    "first_available_sequence": page.first_available_sequence,
                    "next_sequence": page.next_sequence,
                    "latest_sequence": page.latest_sequence,
                    "gap": page.gap,
                    "frames": page.frames.into_iter().map(|frame| json!({
                        "sequence": frame.sequence,
                        "bytes_base64": base64::engine::general_purpose::STANDARD.encode(frame.bytes),
                    })).collect::<Vec<_>>(),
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
            Command::MaskedTranscriptTail { run_id } => {
                let (text, truncated) = self
                    .engine
                    .read_masked_transcript_tail(&run_id, 64 * 1024)
                    .map_err(display)?;
                Ok(json!({
                    "text": text,
                    "truncated": truncated,
                    "masking": "best_effort_exact_known_values",
                }))
            }
            Command::MaskedTranscriptPage { run_id, after_byte } => {
                let (bytes, next_byte, total_bytes) = self
                    .engine
                    .read_masked_transcript_page(&run_id, after_byte)
                    .map_err(display)?;
                Ok(json!({
                    "bytes_base64": base64::engine::general_purpose::STANDARD.encode(bytes),
                    "next_byte": next_byte,
                    "total_bytes": total_bytes,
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
            Command::ClientConfiguration { client_id } => {
                let client = AgentService::open(&self.database)
                    .and_then(|service| service.list_clients())
                    .map_err(display)?
                    .into_iter()
                    .find(|client| client.id == client_id && !client.revoked)
                    .ok_or("client is absent or revoked")?;
                let file = self
                    .credential_root
                    .join(format!("{}.credential", client.id));
                let metadata = fs::symlink_metadata(&file)
                    .map_err(|_| "client credential file is unavailable")?;
                if !metadata.is_file()
                    || metadata.uid() != unsafe { libc::geteuid() }
                    || metadata.permissions().mode() & 0o077 != 0
                {
                    return Err("client credential file is not private".into());
                }
                let socket = self
                    .mcp_socket
                    .as_ref()
                    .ok_or("MCP socket is unavailable")?;
                Ok(json!({"client": client, "credential_file": file, "mcp_socket": socket}))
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
            Command::DeletionJobsForPlan { plan_digest } => {
                value(self.results()?.jobs_for_plan(&plan_digest))
            }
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

    fn check_environment_revision(
        &self,
        environment_id: &str,
        expected: Option<String>,
    ) -> Result<(), String> {
        if let Some(expected) = expected {
            let actual = self
                .environments()?
                .current_revision_id(environment_id)
                .map_err(display)?;
            if actual != expected {
                return Err("environment revision changed; refresh before editing".into());
            }
        }
        Ok(())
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

#[derive(serde::Serialize)]
struct ProjectShellSettings {
    revision: u64,
    tool_search_paths: Vec<String>,
    host_passthrough_names: Vec<String>,
}

fn shell_settings_connection(database: &Path) -> Result<Connection, String> {
    let connection = Connection::open(database).map_err(display)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(display)?;
    Ok(connection)
}

fn shell_settings_from_connection(
    connection: &Connection,
    project_id: &str,
) -> Result<ProjectShellSettings, String> {
    let exists = connection
        .query_row("SELECT 1 FROM projects WHERE id = ?1", [project_id], |_| {
            Ok(())
        })
        .optional()
        .map_err(display)?
        .is_some();
    if !exists {
        return Err("project is unavailable".into());
    }
    let row: Option<(u64, String, String)> = connection
        .query_row(
            "SELECT revision, tool_search_paths_json, host_passthrough_names_json FROM project_shell_settings WHERE project_id = ?1",
            [project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(display)?;
    match row {
        Some((revision, paths, names)) => Ok(ProjectShellSettings {
            revision,
            tool_search_paths: serde_json::from_str(&paths).map_err(display)?,
            host_passthrough_names: serde_json::from_str(&names).map_err(display)?,
        }),
        None => Ok(ProjectShellSettings {
            revision: 0,
            tool_search_paths: Vec::new(),
            host_passthrough_names: Vec::new(),
        }),
    }
}

fn load_project_shell_settings(
    database: &Path,
    project_id: &str,
) -> Result<ProjectShellSettings, String> {
    shell_settings_from_connection(&shell_settings_connection(database)?, project_id)
}

fn shell_settings_for_version(
    database: &Path,
    version_id: &str,
) -> Result<ProjectShellSettings, String> {
    let connection = shell_settings_connection(database)?;
    let project_id: String = connection
        .query_row(
            "SELECT sessions.project_id FROM runbook_versions JOIN runbooks ON runbooks.id = runbook_versions.runbook_id JOIN sessions ON sessions.id = runbooks.session_id WHERE runbook_versions.id = ?1",
            [version_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(display)?
        .ok_or("runbook version is unavailable")?;
    shell_settings_from_connection(&connection, &project_id)
}

fn save_project_shell_settings(
    database: &Path,
    project_id: &str,
    expected_revision: u64,
    tool_search_paths: Vec<String>,
    host_passthrough_names: Vec<String>,
) -> Result<ProjectShellSettings, String> {
    if tool_search_paths.len() > 32 || host_passthrough_names.len() > 32 {
        return Err("Shell settings allow at most 32 entries in each list".into());
    }
    let mut seen_paths = HashSet::new();
    for path in &tool_search_paths {
        if path.len() > 4096
            || !Path::new(path).is_absolute()
            || !Path::new(path).is_dir()
            || !seen_paths.insert(path)
        {
            return Err("tool search paths must be unique existing absolute directories".into());
        }
    }
    let forbidden = [
        "HOME",
        "PATH",
        "USER",
        "LOGNAME",
        "SHELL",
        "TMPDIR",
        "BASH_ENV",
        "ENV",
        "PROMPT_COMMAND",
        "SHELLOPTS",
        "BASHOPTS",
        "IFS",
    ];
    let mut seen_names = HashSet::new();
    for name in &host_passthrough_names {
        if name.len() > 128
            || !name
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            || forbidden.contains(&name.as_str())
            || !seen_names.insert(name)
        {
            return Err("host passthrough names must be unique safe variable names".into());
        }
    }
    let mut connection = shell_settings_connection(database)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(display)?;
    let current = shell_settings_from_connection(&transaction, project_id)?;
    if current.revision != expected_revision {
        return Err("project Shell settings changed; refresh before saving".into());
    }
    let updated = ProjectShellSettings {
        revision: expected_revision
            .checked_add(1)
            .ok_or("Shell settings revision overflow")?,
        tool_search_paths,
        host_passthrough_names,
    };
    transaction.execute(
        "INSERT INTO project_shell_settings(project_id, revision, tool_search_paths_json, host_passthrough_names_json) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(project_id) DO UPDATE SET revision = excluded.revision, tool_search_paths_json = excluded.tool_search_paths_json, host_passthrough_names_json = excluded.host_passthrough_names_json",
        params![project_id, updated.revision, serde_json::to_string(&updated.tool_search_paths).map_err(display)?, serde_json::to_string(&updated.host_passthrough_names).map_err(display)?],
    ).map_err(display)?;
    transaction.commit().map_err(display)?;
    Ok(updated)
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

#[cfg(target_os = "macos")]
fn helper_timing_request(database: &Path) -> Option<(PathBuf, String)> {
    let ipc = database.parent()?.join("ipc");
    let request = ipc.join("helper-timing-request");
    let metadata = fs::symlink_metadata(&request).ok()?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
        || metadata.len() > 64
    {
        return None;
    }
    let token = fs::read_to_string(&request).ok()?;
    Uuid::parse_str(&token).ok()?;
    Some((ipc.join("helper-startup-timings"), token))
}

#[cfg(target_os = "macos")]
fn write_helper_timing_report(report: &Path, token: &str, phases: &[String]) {
    let temporary = report.with_extension(format!("{}.tmp", Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        writeln!(file, "{token}")?;
        for phase in phases {
            writeln!(file, "{phase}")?;
        }
        fs::rename(&temporary, report)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
}

/// Runs the established stdio bridge or the separately started operator socket.
///
/// # Errors
///
/// Returns an error when arguments, storage, a transport, or controller polling fails.
#[allow(clippy::too_many_lines)]
pub fn run() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let database = arguments.next().map(PathBuf::from).ok_or_else(|| {
        "usage: operator-bridge <database> <capture-root> [--fake-secrets] [--mcp-socket PATH] [--credential-root PATH] [--operator-socket PATH --operator-credential-file PATH]".to_string()
    })?;
    let capture_root = arguments
        .next()
        .map(PathBuf::from)
        .ok_or_else(|| "capture root is required".to_string())?;
    let mut fake = false;
    #[cfg(target_os = "macos")]
    let mut keychain_service = None;
    let mut mcp_socket = None;
    let mut credential_root = None;
    let mut operator_socket = None;
    let mut operator_credential_file = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--fake-secrets" => fake = true,
            #[cfg(target_os = "macos")]
            "--fixture-keychain-service" => {
                let service = arguments
                    .next()
                    .ok_or_else(|| "--fixture-keychain-service requires a name".to_string())?;
                let suffix = service
                    .strip_prefix("com.hermetic.operator.fixture.")
                    .ok_or_else(|| "invalid fixture Keychain service".to_string())?;
                if suffix.len() != 16 || !suffix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err("invalid fixture Keychain service".into());
                }
                keychain_service = Some(service);
            }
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
            "--operator-socket" => {
                operator_socket = Some(
                    arguments
                        .next()
                        .map(PathBuf::from)
                        .ok_or_else(|| "--operator-socket requires a path".to_string())?,
                );
            }
            "--operator-credential-file" => {
                operator_credential_file = Some(
                    arguments
                        .next()
                        .map(PathBuf::from)
                        .ok_or_else(|| "--operator-credential-file requires a path".to_string())?,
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
    #[cfg(target_os = "macos")]
    if fake && keychain_service.is_some() {
        return Err("fixture Keychain service cannot be combined with fake secrets".into());
    }
    #[cfg(target_os = "linux")]
    let _database_lock = {
        secure_parent(&database)?;
        secure_directory(&capture_root)?;
        secure_directory(&credential_root)?;
        for path in [&operator_socket, &operator_credential_file, &mcp_socket]
            .into_iter()
            .flatten()
        {
            secure_parent(path)?;
        }
        lock_operator_database(&database)?
    };
    #[cfg(target_os = "macos")]
    let helper_timing = helper_timing_request(&database);
    #[cfg(target_os = "macos")]
    if helper_timing.is_some() {
        crate::startup_timing::begin();
    }
    let bridge = crate::startup_timing::measure("bridge_open_total", || {
        Bridge::open(
            database.clone(),
            capture_root,
            credential_root,
            mcp_socket.clone(),
            fake,
            #[cfg(target_os = "macos")]
            keychain_service,
        )
    });
    #[cfg(target_os = "macos")]
    if let Some((report, token)) = helper_timing {
        write_helper_timing_report(&report, &token, &crate::startup_timing::take());
    }
    let mut bridge = bridge?;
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
    if let Some(socket) = operator_socket {
        let credential_file = operator_credential_file
            .ok_or_else(|| "--operator-socket requires --operator-credential-file".to_string())?;
        return serve_operator_socket(&mut bridge, &socket, &credential_file);
    }
    if operator_credential_file.is_some() {
        return Err("--operator-credential-file requires --operator-socket".into());
    }
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.map_err(display)?;
        let response = dispatch_request(&mut bridge, &line, None);
        serde_json::to_writer(&mut stdout, &response).map_err(display)?;
        stdout.write_all(b"\n").map_err(display)?;
        stdout.flush().map_err(display)?;
    }
    Ok(())
}

fn dispatch_request(bridge: &mut Bridge, line: &str, credential: Option<&str>) -> Value {
    let Ok(request) = serde_json::from_str::<OperatorRequest>(line) else {
        return json!({"request_id": null, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": false, "error": "invalid operator request"});
    };
    let request_id = request.request_id;
    if request_id.is_empty() || request_id.len() > 128 {
        return json!({"request_id": null, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": false, "error": "invalid request ID"});
    }
    if let Some(expected) = credential {
        let supplied = request.credential.as_deref().unwrap_or_default();
        let expected_key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, expected.as_bytes());
        let supplied_key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, supplied.as_bytes());
        let supplied_tag = ring::hmac::sign(&supplied_key, b"operator-service-v1");
        if ring::hmac::verify(&expected_key, b"operator-service-v1", supplied_tag.as_ref()).is_err()
        {
            return json!({"request_id": request_id, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": false, "error": "operator authentication failed"});
        }
        if request.protocol_version != Some(OPERATOR_PROTOCOL_VERSION) {
            return json!({"request_id": request_id, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": false, "error": "unsupported operator protocol version"});
        }
    } else if request
        .protocol_version
        .is_some_and(|version| version != OPERATOR_PROTOCOL_VERSION)
    {
        return json!({"request_id": request_id, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": false, "error": "unsupported operator protocol version"});
    }
    match bridge.handle(request.command) {
        Ok(data) => {
            json!({"request_id": request_id, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": true, "data": data})
        }
        Err(error) => {
            json!({"request_id": request_id, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": false, "error": error})
        }
    }
}

fn secure_parent(path: &std::path::Path) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("IPC path requires a parent directory")?;
    secure_directory(parent)
}

fn secure_directory(directory: &Path) -> Result<(), String> {
    if !directory.exists() {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700);
        builder.create(directory).map_err(display)?;
    }
    let metadata = fs::symlink_metadata(directory).map_err(display)?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("operator IPC directory must be owned by this user and private".into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn has_encrypted_records(database: &Path) -> Result<bool, String> {
    if !database.try_exists().map_err(display)? {
        return Ok(false);
    }
    let _ = Repository::open(database).map_err(display)?;
    Connection::open(database)
        .and_then(|connection| {
            connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM run_capture_keys)
                     OR EXISTS(SELECT 1 FROM environment_revisions)",
                [],
                |row| row.get(0),
            )
        })
        .map_err(display)
}

#[cfg(target_os = "linux")]
fn lock_operator_database(database: &Path) -> Result<fs::File, String> {
    let mut path = database.as_os_str().to_os_string();
    path.push(".operator.lock");
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(display)?;
    let metadata = file.metadata().map_err(display)?;
    // SAFETY: geteuid takes no arguments.
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err("operator lock must be an owner-only regular file".into());
    }
    // SAFETY: file owns a live descriptor for the duration of the call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(format!(
            "could not acquire the operator database lock: {}",
            io::Error::last_os_error()
        ));
    }
    Ok(file)
}

fn operator_credential(path: &std::path::Path) -> Result<String, String> {
    secure_parent(path)?;
    if !path.exists() {
        let credential = format!("hop_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(display)?;
        file.write_all(credential.as_bytes()).map_err(display)?;
        file.sync_all().map_err(display)?;
    }
    let metadata = fs::symlink_metadata(path).map_err(display)?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err("operator credential must be an owner-only regular file".into());
    }
    let mut credential = String::new();
    fs::File::open(path)
        .map_err(display)?
        .take(200)
        .read_to_string(&mut credential)
        .map_err(display)?;
    if credential.len() != 68
        || !credential.starts_with("hop_")
        || !credential[4..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("operator credential format is invalid".into());
    }
    Ok(credential)
}

struct SocketGuard(PathBuf);

impl Drop for SocketGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct WorkerSlot(Arc<AtomicUsize>);

impl Drop for WorkerSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct OwnerRequest {
    request: OperatorRequest,
    command_digest: String,
    reply: SyncSender<Value>,
}

fn socket_error(request_id: Option<&str>, message: &str) -> Value {
    json!({
        "request_id": request_id,
        "protocol_version": OPERATOR_PROTOCOL_VERSION,
        "ok": false,
        "error": message,
    })
}

fn socket_response(request_id: &str, result: Result<Value, String>) -> Value {
    match result {
        Ok(data) => {
            json!({"request_id": request_id, "protocol_version": OPERATOR_PROTOCOL_VERSION, "ok": true, "data": data})
        }
        Err(error) => socket_error(Some(request_id), &error),
    }
}

fn parse_socket_request(line: &str, credential: &str) -> Result<OperatorRequest, Value> {
    let request: OperatorRequest =
        serde_json::from_str(line).map_err(|_| socket_error(None, "invalid operator request"))?;
    if request.request_id.is_empty() || request.request_id.len() > 128 {
        return Err(socket_error(None, "invalid request ID"));
    }
    let supplied = request.credential.as_deref().unwrap_or_default();
    let expected_key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, credential.as_bytes());
    let supplied_key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, supplied.as_bytes());
    let supplied_tag = ring::hmac::sign(&supplied_key, b"operator-service-v1");
    if ring::hmac::verify(&expected_key, b"operator-service-v1", supplied_tag.as_ref()).is_err() {
        return Err(socket_error(
            Some(&request.request_id),
            "operator authentication failed",
        ));
    }
    if request.protocol_version != Some(OPERATOR_PROTOCOL_VERSION) {
        return Err(socket_error(
            Some(&request.request_id),
            "unsupported operator protocol version",
        ));
    }
    Ok(request)
}

#[allow(clippy::format_collect)]
fn socket_command_digest(line: &str, credential: &str) -> Result<String, String> {
    let mut command: Value = serde_json::from_str(line).map_err(display)?;
    let object = command.as_object_mut().ok_or("invalid operator request")?;
    for field in [
        "request_id",
        "protocol_version",
        "credential",
        "idempotency_key",
    ] {
        object.remove(field);
    }
    let encoded = serde_json::to_vec(&command).map_err(display)?;
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, credential.as_bytes());
    Ok(ring::hmac::sign(&key, &encoded)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn dispatch_owner(
    bridge: &mut Bridge,
    receipts: &mut OperatorReceipts,
    request: OperatorRequest,
    digest: &str,
) -> Value {
    let request_id = request.request_id;
    if owner_read(&request.command) {
        return socket_response(&request_id, bridge.handle(request.command));
    }
    let Some(key) = request.idempotency_key else {
        return socket_error(
            Some(&request_id),
            "socket effects require an idempotency key",
        );
    };
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    {
        return socket_error(Some(&request_id), "invalid idempotency key");
    }
    match receipts.begin(&key, digest) {
        Ok(BeginReceipt::Conflict) => socket_error(
            Some(&request_id),
            "idempotency key was used for a different command",
        ),
        Ok(BeginReceipt::Pending) => socket_error(
            Some(&request_id),
            "effect outcome is uncertain; inspect durable state before any new request",
        ),
        Ok(BeginReceipt::Completed(body)) => {
            let result = if body["ok"] == true {
                Ok(body["data"].clone())
            } else {
                Err(body["error"]
                    .as_str()
                    .unwrap_or("recorded effect failed")
                    .to_string())
            };
            socket_response(&request_id, result)
        }
        Ok(BeginReceipt::New) => {
            let result =
                check_run_revision(bridge, &request.command, request.expected_run_revision)
                    .and_then(|()| bridge.handle(request.command));
            let body = match &result {
                Ok(data) => json!({"ok": true, "data": data}),
                Err(error) => json!({"ok": false, "error": error}),
            };
            if let Err(error) = receipts.complete(&key, digest, &body) {
                return socket_error(
                    Some(&request_id),
                    &format!("effect outcome is uncertain; receipt completion failed: {error}"),
                );
            }
            socket_response(&request_id, result)
        }
        Err(error) => socket_error(
            Some(&request_id),
            &format!("effect receipt unavailable: {error}"),
        ),
    }
}

fn check_run_revision(
    bridge: &Bridge,
    command: &Command,
    expected: Option<u64>,
) -> Result<(), String> {
    if expected.is_none()
        && matches!(
            command,
            Command::Approve { .. } | Command::Retry { .. } | Command::Intent { .. }
        )
    {
        return Err("run revision precondition is required for this effect".into());
    }
    let Some(expected) = expected else {
        return Ok(());
    };
    let (Command::Approve { run_id, .. }
    | Command::Retry { run_id, .. }
    | Command::Intent { run_id, .. }
    | Command::HumanInput { run_id, .. }
    | Command::ProtocolReply { run_id, .. }
    | Command::Resize { run_id, .. }
    | Command::AddAnnotation { run_id, .. }) = command
    else {
        return Err("run revision precondition is not valid for this command".into());
    };
    let actual = bridge.engine.get_run(run_id).map_err(display)?.revision;
    if actual != expected {
        return Err(format!(
            "run revision changed: expected {expected}, current {actual}"
        ));
    }
    Ok(())
}

fn write_socket_response(stream: &mut UnixStream, response: &Value) -> Result<(), String> {
    let mut encoded = serde_json::to_vec(&response).map_err(display)?;
    if encoded.len() >= MAX_OPERATOR_RESPONSE_BYTES {
        let request_id = response["request_id"].as_str();
        encoded = serde_json::to_vec(&socket_error(
            request_id,
            "operator response exceeded limit; use a bounded page",
        ))
        .map_err(display)?;
    }
    encoded.push(b'\n');
    stream.write_all(&encoded).map_err(display)
}

#[cfg(target_os = "linux")]
fn operator_peer_is_owner(stream: &UnixStream) -> bool {
    let mut credentials = std::mem::MaybeUninit::<libc::ucred>::uninit();
    let expected = libc::socklen_t::try_from(std::mem::size_of::<libc::ucred>())
        .expect("ucred size fits socklen_t");
    let mut length = expected;
    // SAFETY: the connected stream is live and both output pointers are writable.
    unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            credentials.as_mut_ptr().cast(),
            &raw mut length,
        ) == 0
            && length == expected
            && credentials.assume_init().uid == libc::geteuid()
    }
}

fn serve_operator_socket(
    bridge: &mut Bridge,
    socket: &std::path::Path,
    credential_file: &std::path::Path,
) -> Result<(), String> {
    secure_parent(socket)?;
    let credential = Arc::new(operator_credential(credential_file)?);
    if let Ok(metadata) = fs::symlink_metadata(socket) {
        if !metadata.file_type().is_socket()
            || metadata.uid() != unsafe { libc::geteuid() }
            || UnixStream::connect(socket).is_ok()
        {
            return Err("operator socket path is occupied".into());
        }
        fs::remove_file(socket).map_err(display)?;
    }
    let listener = UnixListener::bind(socket).map_err(display)?;
    let _guard = SocketGuard(socket.to_path_buf());
    fs::set_permissions(socket, Permissions::from_mode(0o600)).map_err(display)?;
    listener.set_nonblocking(true).map_err(display)?;
    let mut receipts = OperatorReceipts::open(&bridge.database)?;
    let (owner_tx, owner_rx) = mpsc::sync_channel::<OwnerRequest>(MAX_OWNER_QUEUE);
    let worker_count = Arc::new(AtomicUsize::new(0));
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                #[cfg(target_os = "linux")]
                if !operator_peer_is_owner(&stream) {
                    continue;
                }
                if worker_count
                    .try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                        (count < MAX_SOCKET_WORKERS).then_some(count + 1)
                    })
                    .is_ok()
                {
                    let slot = WorkerSlot(Arc::clone(&worker_count));
                    let database = bridge.database.clone();
                    let credential = Arc::clone(&credential);
                    let sender = owner_tx.clone();
                    std::thread::Builder::new()
                        .name("hermetic-operator-read".into())
                        .spawn(move || {
                            let _slot = slot;
                            let _ = handle_socket_worker(stream, &database, &credential, &sender);
                        })
                        .map_err(display)?;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error.to_string()),
        }
        for _ in 0..MAX_SOCKET_WORKERS {
            let Ok(request) = owner_rx.try_recv() else {
                break;
            };
            let response = dispatch_owner(
                bridge,
                &mut receipts,
                request.request,
                &request.command_digest,
            );
            let _ = request.reply.send(response);
        }
        bridge.engine.poll(Duration::ZERO).map_err(display)?;
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn handle_socket_worker(
    mut stream: UnixStream,
    database: &std::path::Path,
    credential: &str,
    owner_tx: &SyncSender<OwnerRequest>,
) -> Result<(), String> {
    // macOS can inherit the listener's nonblocking mode on accepted sockets.
    // A large reply otherwise stops after the socket's first writable chunk.
    stream.set_nonblocking(false).map_err(display)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(display)?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(display)?;
    let mut bytes = Vec::new();
    let read = io::BufReader::new(&stream)
        .take(MAX_OPERATOR_REQUEST_BYTES + 1)
        .read_until(b'\n', &mut bytes)
        .map_err(display)?;
    if read == 0 {
        return Ok(());
    }
    let response = if read as u64 > MAX_OPERATOR_REQUEST_BYTES || !bytes.ends_with(b"\n") {
        socket_error(None, "operator request limit exceeded or incomplete")
    } else {
        match std::str::from_utf8(&bytes) {
            Ok(line) => match parse_socket_request(line, credential) {
                Ok(OperatorRequest {
                    request_id,
                    command: Command::WatchNavigation { after_revision },
                    ..
                }) => socket_response(&request_id, watch_navigation(database, after_revision)),
                Ok(request) if ReadBridge::supports(&request.command) => {
                    let result = ReadBridge::open(database)
                        .and_then(|mut reader| reader.handle(request.command));
                    socket_response(&request.request_id, result)
                }
                Ok(request)
                    if matches!(
                        &request.command,
                        Command::RunDetail { .. } | Command::MaskedTranscript { .. }
                    ) =>
                {
                    socket_error(
                        Some(&request.request_id),
                        "unbounded socket read is unavailable; use snapshot, pages, or transcript tail",
                    )
                }
                Ok(request) => {
                    let digest = socket_command_digest(line, credential)?;
                    let (reply, answer) = mpsc::sync_channel(1);
                    let request_id = request.request_id.clone();
                    match owner_tx.try_send(OwnerRequest {
                        request,
                        command_digest: digest,
                        reply,
                    }) {
                        Ok(()) => match answer.recv_timeout(Duration::from_secs(30)) {
                            Ok(response) => response,
                            Err(_) => socket_error(
                                Some(&request_id),
                                "operator request timed out; effect outcome may be uncertain",
                            ),
                        },
                        Err(TrySendError::Full(_)) => {
                            socket_error(Some(&request_id), "operator effect queue is full")
                        }
                        Err(TrySendError::Disconnected(_)) => {
                            socket_error(Some(&request_id), "operator service is unavailable")
                        }
                    }
                }
                Err(response) => response,
            },
            Err(_) => socket_error(None, "invalid operator request"),
        }
    };
    write_socket_response(&mut stream, &response)
}

fn watch_navigation(database: &Path, after_revision: u64) -> Result<Value, String> {
    // This read-only worker never occupies the metadata owner thread. A single
    // indexed row read each second notices MCP writes from its separate thread.
    let repository = Repository::open_read_only(database).map_err(display)?;
    for _ in 0..20 {
        let revision = repository.navigation_revision().map_err(display)?;
        if revision != after_revision {
            return Ok(json!({ "revision": revision, "changed": true }));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(json!({ "revision": after_revision, "changed": false }))
}

#[cfg(test)]
mod project_shell_settings_tests {
    use super::*;

    #[test]
    fn navigation_watch_observes_committed_change_from_another_connection() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("hermetic.sqlite3");
        let repository = Repository::open(&database).unwrap();
        let initial = repository.navigation_revision().unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                repository.create_project("new project").unwrap();
            });
            let result = watch_navigation(&database, initial).unwrap();
            assert_eq!(result["changed"], true);
            assert!(result["revision"].as_u64().unwrap() > initial);
        });
    }

    #[test]
    fn settings_are_project_scoped_persistent_and_revision_checked() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("hermetic.sqlite3");
        let repository = Repository::open(&database).unwrap();
        let first = repository.create_project("first").unwrap();
        let second = repository.create_project("second").unwrap();
        let initial = load_project_shell_settings(&database, &first.id).unwrap();
        assert_eq!(initial.revision, 0);
        assert_eq!(initial.tool_search_paths.len(), 0);

        let updated = save_project_shell_settings(
            &database,
            &first.id,
            0,
            vec![directory.path().to_string_lossy().into_owned()],
            vec!["SDKROOT".into()],
        )
        .unwrap();
        assert_eq!(updated.revision, 1);
        assert_eq!(updated.host_passthrough_names, ["SDKROOT"]);
        assert_eq!(
            load_project_shell_settings(&database, &first.id)
                .unwrap()
                .revision,
            1
        );
        assert_eq!(
            load_project_shell_settings(&database, &second.id)
                .unwrap()
                .revision,
            0
        );
        assert!(save_project_shell_settings(&database, &first.id, 0, vec![], vec![]).is_err());
        assert!(
            save_project_shell_settings(&database, &first.id, 1, vec![], vec!["PATH".into()])
                .is_err()
        );
    }
}
