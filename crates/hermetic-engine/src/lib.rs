//! Local operator-only execution engine with secure revisioned environments and
//! encrypted raw transcript capture. These APIs remain absent from the agent protocol.

#![cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]

mod capture;
mod crypto;
mod disclosure;
mod environment;
mod masking;
mod model;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod observation;
mod operator_receipts;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod operator_service;
mod project_deletion;
mod secure_store;
mod startup_timing;
mod store;

pub use capture::*;
pub use disclosure::*;
pub use environment::*;
pub use masking::*;
pub use model::*;
pub use secure_store::*;
pub use store::StoreError;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("the Stage 03 execution adapter supports macOS and Linux");

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[allow(clippy::missing_errors_doc)]
mod unix {
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::fmt::{self, Write as _};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError, TrySendError};
    use std::thread;
    use std::time::{Duration, Instant};

    use hermetic_core::diff::{ComparisonScope, VersionComparison};
    use hermetic_core::model::{
        ComparisonBaselines, Project, Runbook, Session, StepDefinition, VersionSnapshot,
        VersionSummary,
    };
    use hermetic_core::repository::{Repository, RepositoryError};
    use hermetic_shell::{ControllerError, Event as ShellEvent, ShellContext, ShellController};
    use serde_json::json;

    use crate::SecretStore;
    use crate::capture::{CaptureError, CaptureHandle, CaptureLimits, EncryptedCaptureStore};
    use crate::environment::{EnvironmentError, EnvironmentService};
    use crate::model::{
        AdvancementState, ApprovalScope, AttemptOutcome, ControllerReadiness, IntentResult,
        OperatorIntent, RunEventRecord, RunRecord, RunSettings, StepAttemptRecord, StepSelection,
    };
    use crate::observation::LiveOutputBuffer;
    use crate::store::{ExecutionStore, StoreError};
    use crate::{
        LiveOutputBatch, LiveOutputPage, RunAnnotationRecord, StreamingMasker, VersionReviewRecord,
        masked_page, masked_view,
    };

    #[derive(Debug)]
    pub enum EngineError {
        Repository(RepositoryError),
        Store(StoreError),
        Controller(ControllerError),
        Environment(EnvironmentError),
        Capture(CaptureError),
        InvalidIntent(String),
        SyntaxCheck { step_id: String, diagnostic: String },
    }

    impl fmt::Display for EngineError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Repository(error) => error.fmt(formatter),
                Self::Store(error) => error.fmt(formatter),
                Self::Controller(error) => error.fmt(formatter),
                Self::Environment(error) => error.fmt(formatter),
                Self::Capture(error) => error.fmt(formatter),
                Self::InvalidIntent(message) => formatter.write_str(message),
                Self::SyntaxCheck {
                    step_id,
                    diagnostic,
                } => write!(
                    formatter,
                    "step '{step_id}' failed Bash syntax validation: {diagnostic}"
                ),
            }
        }
    }

    impl std::error::Error for EngineError {}

    impl From<RepositoryError> for EngineError {
        fn from(value: RepositoryError) -> Self {
            Self::Repository(value)
        }
    }

    impl From<StoreError> for EngineError {
        fn from(value: StoreError) -> Self {
            Self::Store(value)
        }
    }

    impl From<ControllerError> for EngineError {
        fn from(value: ControllerError) -> Self {
            Self::Controller(value)
        }
    }

    impl From<EnvironmentError> for EngineError {
        fn from(value: EnvironmentError) -> Self {
            Self::Environment(value)
        }
    }

    impl From<CaptureError> for EngineError {
        fn from(value: CaptureError) -> Self {
            Self::Capture(value)
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum CancellationReason {
        Operator,
        Timeout,
        Termination,
    }

    enum CaptureCommand {
        Bytes(Vec<u8>),
        Resize(u16, u16),
        Flush(mpsc::SyncSender<Result<(), String>>),
        Stop,
    }

    struct CaptureWorker {
        commands: mpsc::SyncSender<CaptureCommand>,
        failures: mpsc::Receiver<String>,
    }

    impl CaptureWorker {
        fn spawn(
            mut store: EncryptedCaptureStore,
            mut handle: CaptureHandle,
        ) -> Result<Self, String> {
            let (commands, receiver) = mpsc::sync_channel(64);
            let (failure_sender, failures) = mpsc::sync_channel(1);
            thread::Builder::new()
                .name("hermetic-capture-writer".into())
                .spawn(move || {
                    while let Ok(command) = receiver.recv() {
                        let result = match command {
                            CaptureCommand::Bytes(bytes) => store.append(&mut handle, &bytes),
                            CaptureCommand::Resize(rows, columns) => {
                                store.resize(&handle, rows, columns)
                            }
                            CaptureCommand::Flush(reply) => {
                                let _ = reply.send(Ok(()));
                                continue;
                            }
                            CaptureCommand::Stop => break,
                        };
                        if let Err(error) = result {
                            let _ = failure_sender.try_send(error.to_string());
                            break;
                        }
                    }
                })
                .map_err(|error| format!("could not start capture writer: {error}"))?;
            Ok(Self { commands, failures })
        }

        fn write(&self, bytes: Vec<u8>) -> Result<(), String> {
            self.check_failure()?;
            self.commands
                .try_send(CaptureCommand::Bytes(bytes))
                .map_err(|error| capture_queue_error(&error))
        }

        fn resize(&self, rows: u16, columns: u16) -> Result<(), String> {
            self.check_failure()?;
            self.commands
                .try_send(CaptureCommand::Resize(rows, columns))
                .map_err(|error| capture_queue_error(&error))
        }

        fn flush(&self) -> Result<(), String> {
            self.check_failure()?;
            let (sender, receiver) = mpsc::sync_channel(1);
            self.commands
                .try_send(CaptureCommand::Flush(sender))
                .map_err(|error| capture_queue_error(&error))?;
            receiver
                .recv_timeout(Duration::from_secs(5))
                .map_err(|_| {
                    "capture writer did not reach its flush barrier within five seconds".to_string()
                })??;
            self.check_failure()
        }

        fn check_failure(&self) -> Result<(), String> {
            match self.failures.try_recv() {
                Ok(error) => Err(error),
                Err(TryRecvError::Disconnected) => {
                    Err("capture writer stopped before the run completed".into())
                }
                Err(TryRecvError::Empty) => Ok(()),
            }
        }
    }

    impl Drop for CaptureWorker {
        fn drop(&mut self) {
            let _ = self.commands.try_send(CaptureCommand::Stop);
        }
    }

    fn capture_queue_error(error: &TrySendError<CaptureCommand>) -> String {
        match error {
            TrySendError::Full(_) => {
                "bounded capture writer queue is full; writer is stalled".into()
            }
            TrySendError::Disconnected(_) => "capture writer stopped unexpectedly".into(),
        }
    }

    struct LiveRun {
        controller: ShellController,
        version: VersionSnapshot,
        queue_approval_id: String,
        remaining: VecDeque<String>,
        active: Option<StepAttemptRecord>,
        cancellation: Option<CancellationReason>,
        deadline: Option<Instant>,
        terminal_sequence: u64,
        cwd: String,
        manual_enabled: bool,
        resume_target: AdvancementState,
        capture: Option<CaptureWorker>,
        view_masker: StreamingMasker,
        live_view: LiveOutputBuffer,
    }

    pub struct ExecutionEngine {
        versions: Repository,
        store: ExecutionStore,
        live: HashMap<String, LiveRun>,
        database_path: PathBuf,
        secrets: Option<Arc<dyn SecretStore>>,
        capture: Option<EncryptedCaptureStore>,
        capture_root: Option<PathBuf>,
        pending_capture: HashMap<String, CaptureHandle>,
        live_output_capacity: usize,
    }

    impl ExecutionEngine {
        /// Open the local execution service and conservatively recover abandoned attempts.
        ///
        /// # Errors
        ///
        /// Returns an error if the repository cannot migrate or recovery cannot commit.
        pub fn open(path: impl AsRef<Path>) -> Result<Self, EngineError> {
            let path = path.as_ref();
            let versions = Repository::open(path)?;
            let mut store = ExecutionStore::open(path)?;
            store.recover_uncertain()?;
            Ok(Self {
                versions,
                store,
                live: HashMap::new(),
                database_path: path.to_path_buf(),
                secrets: None,
                capture: None,
                capture_root: None,
                pending_capture: HashMap::new(),
                live_output_capacity: 8 * 1024 * 1024,
            })
        }

        /// Initialize secure storage for a new repository, then open production capture.
        ///
        /// # Errors
        ///
        /// Fails if migration, master-key creation, capture setup, or recovery fails.
        pub fn initialize_secure(
            path: impl AsRef<Path>,
            capture_root: impl AsRef<Path>,
            secrets: Arc<dyn SecretStore>,
        ) -> Result<Self, EngineError> {
            let path = path.as_ref();
            let _ =
                crate::startup_timing::measure("repository_migration", || Repository::open(path))?;
            let _ = crate::startup_timing::measure("environment_initialize", || {
                EnvironmentService::initialize(path, Arc::clone(&secrets))
            })?;
            Self::open_secure(path, capture_root, secrets)
        }

        /// Open production mode. Missing or denied master-key access fails closed.
        ///
        /// # Errors
        ///
        /// Fails if storage, Keychain access, capture setup, or recovery fails.
        pub fn open_secure(
            path: impl AsRef<Path>,
            capture_root: impl AsRef<Path>,
            secrets: Arc<dyn SecretStore>,
        ) -> Result<Self, EngineError> {
            let path = path.as_ref();
            let capture_root = capture_root.as_ref();
            let versions =
                crate::startup_timing::measure("repository_open", || Repository::open(path))?;
            let _ = crate::startup_timing::measure("environment_open", || {
                EnvironmentService::open(path, Arc::clone(&secrets))
            })?;
            let mut store =
                crate::startup_timing::measure("run_store_open", || ExecutionStore::open(path))?;
            crate::startup_timing::measure("run_recovery", || store.recover_uncertain())?;
            let mut capture = crate::startup_timing::measure("capture_open", || {
                EncryptedCaptureStore::open(
                    path,
                    capture_root,
                    Arc::clone(&secrets),
                    CaptureLimits::default(),
                )
            })?;
            crate::startup_timing::measure("capture_reconciliation", || capture.reconcile())?;
            Ok(Self {
                versions,
                store,
                live: HashMap::new(),
                database_path: path.to_path_buf(),
                secrets: Some(secrets),
                capture: Some(capture),
                capture_root: Some(capture_root.to_path_buf()),
                pending_capture: HashMap::new(),
                live_output_capacity: 8 * 1024 * 1024,
            })
        }

        pub(crate) fn set_fixture_live_output_capacity(&mut self, bytes: usize) {
            assert!(self.live.is_empty());
            assert!((16 * 1024..=8 * 1024 * 1024).contains(&bytes));
            self.live_output_capacity = bytes;
        }

        /// Create an immutable synthetic run snapshot without starting a shell.
        ///
        /// # Errors
        ///
        /// Returns an error for an absent/ineligible version or unsupported settings.
        #[allow(clippy::needless_pass_by_value)]
        pub fn prepare_run(
            &mut self,
            version_id: &str,
            mut settings: RunSettings,
        ) -> Result<RunRecord, EngineError> {
            let version = self.versions.load_version(version_id)?;
            validate_bash_syntax(&version)?;
            let observed_version = observe_shell_version()?;
            if settings.shell_version == "detect-at-prepare" {
                settings.shell_version = observed_version;
            } else if settings.shell_version != observed_version {
                return Err(EngineError::InvalidIntent(format!(
                    "configured shell version does not match the observed adapter: {observed_version}"
                )));
            }
            if !settings.synthetic_disposable {
                let secrets = self.secrets.as_ref().ok_or_else(|| {
                    EngineError::InvalidIntent(
                        "production runs require the secure engine entry point".into(),
                    )
                })?;
                EnvironmentService::open(&self.database_path, Arc::clone(secrets))?
                    .validate_revision_scope(&settings.environment_revision_id, version_id)?;
            }
            let run = self.store.create_run(&version, &settings)?;
            if !settings.synthetic_disposable {
                let handle = self
                    .capture
                    .as_mut()
                    .ok_or_else(|| {
                        EngineError::InvalidIntent("encrypted capture is unavailable".into())
                    })?
                    .start(&run.id)?;
                self.pending_capture.insert(run.id.clone(), handle);
                return Ok(self.store.get_run(&run.id)?);
            }
            Ok(run)
        }

        /// Apply a native/operator intent. No agent-facing protocol calls this API.
        ///
        /// # Errors
        ///
        /// Returns an error when the intent is invalid for the durable current state.
        #[allow(clippy::too_many_lines)]
        pub fn apply(&mut self, intent: OperatorIntent) -> Result<IntentResult, EngineError> {
            match intent {
                OperatorIntent::Approve {
                    run_id,
                    operator_id,
                    selection,
                } => self.approve(&run_id, &operator_id, selection),
                OperatorIntent::Retry {
                    run_id,
                    operator_id,
                    step_id,
                } => self.retry(&run_id, &operator_id, &step_id),
                OperatorIntent::Skip { run_id, step_id } => {
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    let Some(front) = live.remaining.front() else {
                        return Err(EngineError::InvalidIntent(
                            "no remaining step to skip".into(),
                        ));
                    };
                    if front != &step_id {
                        return Err(EngineError::InvalidIntent(
                            "only the next approved step can be skipped".into(),
                        ));
                    }
                    let run = self.store.get_run(&run_id)?;
                    if run.advancement != AdvancementState::PausedFailure {
                        return Err(EngineError::InvalidIntent(
                            "skip is available only while paused after failure".into(),
                        ));
                    }
                    self.store
                        .mark_skipped(&run_id, &live.queue_approval_id, &step_id)?;
                    live.remaining.pop_front();
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::Continue { run_id } => {
                    let run = self.store.get_run(&run_id)?;
                    if run.advancement != AdvancementState::PausedFailure {
                        return Err(EngineError::InvalidIntent(
                            "continue requires a failure pause".into(),
                        ));
                    }
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    live.resume_target = if live.remaining.is_empty() {
                        AdvancementState::AwaitingApproval
                    } else {
                        AdvancementState::Automatic
                    };
                    live.controller.resume_automation()?;
                    self.store
                        .append_observation(&run_id, "continue_requested", json!({}))?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::SetManualInput { run_id, enabled } => {
                    let run = self.store.get_run(&run_id)?;
                    if !matches!(
                        run.controller_readiness,
                        ControllerReadiness::Ready | ControllerReadiness::Executing
                    ) {
                        return Err(EngineError::InvalidIntent(
                            "manual input requires a ready or executing live shell".into(),
                        ));
                    }
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    if enabled && run.manual_enabled {
                        return Err(EngineError::InvalidIntent(
                            "manual input is already enabled".into(),
                        ));
                    }
                    if !enabled && !run.manual_enabled {
                        return Err(EngineError::InvalidIntent(
                            "manual input is already disabled".into(),
                        ));
                    }
                    if enabled && run.advancement != AdvancementState::PausedManual {
                        live.resume_target = run.advancement;
                    }
                    let affected = live.active.as_ref().map(|attempt| attempt.id.as_str());
                    self.store.set_manual(&run_id, enabled, affected)?;
                    live.controller.set_manual_input(enabled)?;
                    live.manual_enabled = enabled;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::Resume { run_id } => {
                    let run = self.store.get_run(&run_id)?;
                    let resumable_manual = run.advancement == AdvancementState::PausedManual;
                    let resumable_cancellation = run.advancement == AdvancementState::PausedUnknown
                        && run.controller_readiness == ControllerReadiness::Ready;
                    if (!resumable_manual && !resumable_cancellation) || run.manual_enabled {
                        return Err(EngineError::InvalidIntent(
                            "resume requires a disabled manual gate and a ready paused shell"
                                .into(),
                        ));
                    }
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    if resumable_cancellation {
                        live.resume_target = AdvancementState::AwaitingApproval;
                    }
                    live.controller.resume_automation()?;
                    self.store
                        .append_observation(&run_id, "manual_resume_requested", json!({}))?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::Cancel { run_id } => {
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    if live.active.is_none() {
                        return Err(EngineError::InvalidIntent(
                            "cancel requires an active attempt".into(),
                        ));
                    }
                    self.store
                        .append_observation(&run_id, "cancellation_requested", json!({}))?;
                    live.cancellation = Some(CancellationReason::Operator);
                    live.controller.interrupt()?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::Finish { run_id } => {
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    if live.active.is_some() {
                        return Err(EngineError::InvalidIntent(
                            "finish requires no active attempt".into(),
                        ));
                    }
                    if live.manual_enabled {
                        return Err(EngineError::InvalidIntent(
                            "finish requires manual input off".into(),
                        ));
                    }
                    self.store.mark_finishing(&run_id)?;
                    live.controller.finish()?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::HumanInput { run_id, bytes } => {
                    self.live
                        .get(&run_id)
                        .ok_or_else(|| no_live(&run_id))?
                        .controller
                        .send_human_input(bytes)?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::ProtocolReply { run_id, bytes } => {
                    self.live
                        .get(&run_id)
                        .ok_or_else(|| no_live(&run_id))?
                        .controller
                        .send_protocol_reply(bytes)?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::Resize {
                    run_id,
                    rows,
                    columns,
                } => {
                    self.live
                        .get(&run_id)
                        .ok_or_else(|| no_live(&run_id))?
                        .controller
                        .resize(rows, columns)?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::Terminate { run_id } => {
                    if self
                        .live
                        .get(&run_id)
                        .ok_or_else(|| no_live(&run_id))?
                        .active
                        .is_none()
                    {
                        return Err(EngineError::InvalidIntent(
                            "termination requires an active attempt".into(),
                        ));
                    }
                    self.store
                        .append_observation(&run_id, "termination_requested", json!({}))?;
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    live.cancellation = Some(CancellationReason::Termination);
                    live.controller.terminate()?;
                    Ok(IntentResult::Accepted)
                }
                OperatorIntent::ForceKill { run_id } => {
                    if self
                        .live
                        .get(&run_id)
                        .ok_or_else(|| no_live(&run_id))?
                        .active
                        .is_none()
                    {
                        return Err(EngineError::InvalidIntent(
                            "force kill requires an active attempt".into(),
                        ));
                    }
                    self.store
                        .append_observation(&run_id, "force_kill_requested", json!({}))?;
                    let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                    live.cancellation = Some(CancellationReason::Termination);
                    live.controller.force_kill()?;
                    Ok(IntentResult::Accepted)
                }
            }
        }

        /// Pump controller events and configured deadlines for all independent runs.
        ///
        /// # Errors
        ///
        /// Returns an error if a controller observation cannot be committed.
        pub fn poll(&mut self, wait: Duration) -> Result<usize, EngineError> {
            let deadline = Instant::now() + wait;
            let mut handled = 0;
            loop {
                let run_ids: Vec<_> = self.live.keys().cloned().collect();
                let mut observed = Vec::new();
                for run_id in &run_ids {
                    let live = &self.live[run_id];
                    match live.controller.recv_timeout(Duration::ZERO) {
                        Ok(event) => observed.push((run_id.clone(), event)),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => observed.push((
                            run_id.clone(),
                            ShellEvent::Error {
                                operation: "event_queue",
                                message: "controller event queue disconnected".into(),
                            },
                        )),
                    }
                }
                for (run_id, event) in observed {
                    self.handle_shell_event(&run_id, event)?;
                    handled += 1;
                }
                self.check_timeouts()?;
                if handled > 0 || Instant::now() >= deadline {
                    return Ok(handled);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        /// Load the durable orthogonal state for one run.
        ///
        /// # Errors
        ///
        /// Returns an error if the run is absent or storage is unavailable.
        pub fn get_run(&self, run_id: &str) -> Result<RunRecord, EngineError> {
            Ok(self.store.get_run(run_id)?)
        }

        /// List immutable attempts in preparation order.
        ///
        /// # Errors
        ///
        /// Returns an error if stored attempt data cannot be loaded.
        pub fn list_attempts(&self, run_id: &str) -> Result<Vec<StepAttemptRecord>, EngineError> {
            Ok(self.store.list_attempts(run_id)?)
        }

        /// List append-only metadata events for a run.
        ///
        /// # Errors
        ///
        /// Returns an error if stored event data cannot be loaded.
        pub fn list_events(&self, run_id: &str) -> Result<Vec<RunEventRecord>, EngineError> {
            Ok(self.store.list_events(run_id)?)
        }

        pub fn list_events_after(
            &self,
            run_id: &str,
            after_sequence: u64,
            limit: u32,
        ) -> Result<Vec<RunEventRecord>, EngineError> {
            self.store.get_run(run_id)?;
            Ok(self
                .store
                .list_events_after(run_id, after_sequence, limit)?)
        }

        /// List manual-input intervals without raw human input bytes.
        ///
        /// # Errors
        ///
        /// Returns an error if stored interval data cannot be loaded.
        pub fn list_manual_intervals(
            &self,
            run_id: &str,
        ) -> Result<Vec<crate::ManualIntervalRecord>, EngineError> {
            Ok(self.store.list_manual_intervals(run_id)?)
        }

        pub fn list_projects(&self) -> Result<Vec<Project>, EngineError> {
            Ok(self.versions.list_projects()?)
        }

        pub fn list_sessions(&self, project_id: &str) -> Result<Vec<Session>, EngineError> {
            Ok(self.versions.list_sessions(project_id)?)
        }

        pub fn list_runbooks(&self, session_id: &str) -> Result<Vec<Runbook>, EngineError> {
            Ok(self.versions.list_runbooks(session_id)?)
        }

        pub fn list_versions(&self, runbook_id: &str) -> Result<Vec<VersionSummary>, EngineError> {
            Ok(self.versions.list_versions(runbook_id)?)
        }

        pub fn load_version(&self, version_id: &str) -> Result<VersionSnapshot, EngineError> {
            Ok(self.versions.load_version(version_id)?)
        }

        pub fn compare_versions(
            &self,
            before_id: &str,
            after_id: &str,
        ) -> Result<VersionComparison, EngineError> {
            Ok(self
                .versions
                .compare(before_id, after_id, ComparisonScope::SameRunbook)?)
        }

        pub fn comparison_baselines(
            &self,
            version_id: &str,
        ) -> Result<ComparisonBaselines, EngineError> {
            Ok(self.versions.comparison_baselines(version_id)?)
        }

        pub fn list_runs(&self) -> Result<Vec<RunRecord>, EngineError> {
            Ok(self.store.list_runs()?)
        }

        pub fn list_runs_for_project(
            &self,
            project_id: &str,
        ) -> Result<Vec<RunRecord>, EngineError> {
            Ok(self.store.list_runs_for_project(project_id)?)
        }

        pub fn list_runs_for_session(
            &self,
            session_id: &str,
        ) -> Result<Vec<RunRecord>, EngineError> {
            Ok(self.store.list_runs_for_session(session_id)?)
        }

        pub fn mark_reviewed(
            &mut self,
            version_id: &str,
            operator_id: &str,
        ) -> Result<VersionReviewRecord, EngineError> {
            Ok(self.store.mark_reviewed(version_id, operator_id)?)
        }

        pub fn add_annotation(
            &mut self,
            run_id: &str,
            operator_id: &str,
            body: &str,
        ) -> Result<RunAnnotationRecord, EngineError> {
            Ok(self.store.add_annotation(run_id, operator_id, body)?)
        }

        pub fn list_annotations(
            &self,
            run_id: &str,
        ) -> Result<Vec<RunAnnotationRecord>, EngineError> {
            Ok(self.store.list_annotations(run_id)?)
        }

        #[must_use]
        pub fn live_run_ids(&self) -> Vec<String> {
            self.live.keys().cloned().collect()
        }

        pub fn take_live_output(&mut self, run_id: &str) -> Result<LiveOutputBatch, EngineError> {
            let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
            Ok(live.live_view.take_legacy())
        }

        pub fn read_live_output_page(
            &self,
            run_id: &str,
            stream_id: Option<&str>,
            after_sequence: u64,
            max_bytes: usize,
        ) -> Result<LiveOutputPage, EngineError> {
            let live = self.live.get(run_id).ok_or_else(|| no_live(run_id))?;
            live.live_view
                .page(stream_id, after_sequence, max_bytes)
                .map_err(|message| EngineError::InvalidIntent(message.into()))
        }

        pub fn read_masked_transcript(&self, run_id: &str) -> Result<Vec<u8>, EngineError> {
            let run = self.store.get_run(run_id)?;
            let secrets = self.secrets.as_ref().ok_or_else(|| {
                EngineError::InvalidIntent("secure environment resolution is unavailable".into())
            })?;
            let resolved = EnvironmentService::open(&self.database_path, Arc::clone(secrets))?
                .resolve_once(&run.settings.environment_revision_id)?;
            let masking_values = resolved
                .masking_values
                .iter()
                .map(|value| value.to_vec())
                .collect();
            let raw = self
                .capture
                .as_ref()
                .ok_or_else(|| {
                    EngineError::InvalidIntent("encrypted capture is unavailable".into())
                })?
                .read_raw_operator(run_id)?;
            Ok(masked_view(&[&raw], masking_values))
        }

        pub fn read_masked_transcript_tail(
            &self,
            run_id: &str,
            maximum_bytes: usize,
        ) -> Result<(String, bool), EngineError> {
            if maximum_bytes == 0 || maximum_bytes > 64 * 1024 {
                return Err(EngineError::InvalidIntent(
                    "transcript tail limit is invalid".into(),
                ));
            }
            let run = self.store.get_run(run_id)?;
            let secrets = self.secrets.as_ref().ok_or_else(|| {
                EngineError::InvalidIntent("secure environment resolution is unavailable".into())
            })?;
            let resolved = EnvironmentService::open(&self.database_path, Arc::clone(secrets))?
                .resolve_once(&run.settings.environment_revision_id)?;
            let masking_values: Vec<Vec<u8>> = resolved
                .masking_values
                .iter()
                .map(|value| value.to_vec())
                .collect();
            let overlap = masking_values
                .iter()
                .map(Vec::len)
                .max()
                .unwrap_or(1)
                .saturating_sub(1);
            if overlap > 64 * 1024 {
                return Err(EngineError::InvalidIntent(
                    "known masking value exceeds bounded transcript tail overlap".into(),
                ));
            }
            let requested = maximum_bytes.checked_add(overlap).ok_or_else(|| {
                EngineError::InvalidIntent("transcript tail limit overflowed".into())
            })?;
            let (raw, raw_truncated) = self
                .capture
                .as_ref()
                .ok_or_else(|| {
                    EngineError::InvalidIntent("encrypted capture is unavailable".into())
                })?
                .read_raw_tail_operator(run_id, requested)?;
            let masked = masked_view(&[&raw], masking_values);
            let selected = &masked[masked.len().saturating_sub(maximum_bytes)..];
            let mut text = String::new();
            for character in String::from_utf8_lossy(selected).chars() {
                match character {
                    '\n' | '\t' => text.push(character),
                    value if value.is_control() => {
                        write!(text, "\\u{{{:04X}}}", value as u32)
                            .expect("writing to a String cannot fail");
                    }
                    value => text.push(value),
                }
            }
            Ok((text, raw_truncated || masked.len() > maximum_bytes))
        }

        pub fn read_masked_transcript_page(
            &self,
            run_id: &str,
            after_byte: u64,
        ) -> Result<(Vec<u8>, u64, u64), EngineError> {
            const PAGE_BYTES: u64 = 32 * 1024;
            let run = self.store.get_run(run_id)?;
            let secrets = self.secrets.as_ref().ok_or_else(|| {
                EngineError::InvalidIntent("secure environment resolution is unavailable".into())
            })?;
            let resolved = EnvironmentService::open(&self.database_path, Arc::clone(secrets))?
                .resolve_once(&run.settings.environment_revision_id)?;
            let masking_values: Vec<Vec<u8>> = resolved
                .masking_values
                .iter()
                .map(|value| value.to_vec())
                .collect();
            let overlap = masking_values
                .iter()
                .map(Vec::len)
                .max()
                .unwrap_or(1)
                .saturating_sub(1);
            if overlap > 64 * 1024 {
                return Err(EngineError::InvalidIntent(
                    "known masking value exceeds bounded transcript page overlap".into(),
                ));
            }
            let window_start = after_byte.saturating_sub(overlap as u64);
            let requested = usize::try_from(PAGE_BYTES).map_err(|_| {
                EngineError::InvalidIntent("transcript page size exceeds this platform".into())
            })? + overlap * 2;
            let (window, total) = self
                .capture
                .as_ref()
                .ok_or_else(|| {
                    EngineError::InvalidIntent("encrypted capture is unavailable".into())
                })?
                .read_raw_range_operator(run_id, window_start, requested)?;
            if after_byte > total {
                return Err(EngineError::InvalidIntent(
                    "transcript page offset exceeds capture".into(),
                ));
            }
            let next_byte = after_byte.saturating_add(PAGE_BYTES).min(total);
            let masked = masked_page(&window, window_start, after_byte, next_byte, masking_values);
            Ok((masked, next_byte, total))
        }

        /// Decrypt raw transcript bytes for the local operator surface only.
        ///
        /// # Errors
        ///
        /// Fails if capture is unavailable, incomplete, or cannot authenticate.
        pub fn read_raw_transcript(
            &self,
            run_id: &str,
        ) -> Result<zeroize::Zeroizing<Vec<u8>>, EngineError> {
            Ok(self
                .capture
                .as_ref()
                .ok_or_else(|| {
                    EngineError::InvalidIntent("encrypted capture is unavailable".into())
                })?
                .read_raw_operator(run_id)?)
        }

        #[allow(clippy::too_many_lines)]
        fn approve(
            &mut self,
            run_id: &str,
            operator_id: &str,
            selection: StepSelection,
        ) -> Result<IntentResult, EngineError> {
            let run = self.store.get_run(run_id)?;
            let version = self.versions.load_version(&run.version_id)?;
            let (scope, ids, hashes) = resolve_selection(&version, selection)?;
            let (mut environment, mut masking_values) = if run.settings.synthetic_disposable {
                (Vec::new(), Vec::new())
            } else {
                let secrets = self.secrets.as_ref().ok_or_else(|| {
                    EngineError::InvalidIntent(
                        "secure environment resolution is unavailable".into(),
                    )
                })?;
                let resolved = EnvironmentService::open(&self.database_path, Arc::clone(secrets))?
                    .resolve_once(&run.settings.environment_revision_id)?;
                let masking_values = resolved
                    .masking_values
                    .iter()
                    .map(|value| value.to_vec())
                    .collect();
                let environment = resolved
                    .values
                    .into_iter()
                    .map(|(name, value)| (name, value.to_vec()))
                    .collect();
                (environment, masking_values)
            };
            for name in &run.settings.host_passthrough_names {
                if let Some(value) = std::env::var_os(name) {
                    let value = value.as_encoded_bytes().to_vec();
                    if !value.is_empty() {
                        masking_values.push(value.clone());
                    }
                    environment.push((name.clone(), value));
                }
            }
            let (approval, attempt) =
                self.store
                    .create_approval(&run, scope, operator_id, &ids, &hashes, "approval")?;
            let remaining = ids.iter().skip(1).cloned().collect();
            let existing_live = self.live.contains_key(run_id);
            if let Some(live) = self.live.get_mut(run_id) {
                live.queue_approval_id.clone_from(&approval.id);
                live.remaining = remaining;
                live.active = Some(attempt);
                live.resume_target = AdvancementState::Automatic;
            } else {
                let controller = match ShellController::spawn_in_with_context(
                    PathBuf::from(&run.settings.initial_cwd),
                    environment,
                    ShellContext {
                        private_home: run.settings.private_home,
                        tool_search_paths: run
                            .settings
                            .tool_search_paths
                            .iter()
                            .map(PathBuf::from)
                            .collect(),
                    },
                ) {
                    Ok(controller) => controller,
                    Err(error) => {
                        self.store.mark_prepared_unknown(
                            run_id,
                            &attempt.id,
                            "shell spawn failed",
                        )?;
                        return Err(error.into());
                    }
                };
                let capture = match self.pending_capture.remove(run_id) {
                    Some(handle) => {
                        let store = EncryptedCaptureStore::open(
                            &self.database_path,
                            self.capture_root.as_ref().ok_or_else(|| {
                                EngineError::InvalidIntent("capture root is unavailable".into())
                            })?,
                            Arc::clone(self.secrets.as_ref().ok_or_else(|| {
                                EngineError::InvalidIntent(
                                    "capture key store is unavailable".into(),
                                )
                            })?),
                            CaptureLimits::default(),
                        )?;
                        Some(
                            CaptureWorker::spawn(store, handle)
                                .map_err(EngineError::InvalidIntent)?,
                        )
                    }
                    None => None,
                };
                self.live.insert(
                    run_id.into(),
                    LiveRun {
                        controller,
                        version,
                        queue_approval_id: approval.id.clone(),
                        remaining,
                        active: Some(attempt),
                        cancellation: None,
                        deadline: None,
                        terminal_sequence: 0,
                        cwd: run.settings.initial_cwd,
                        manual_enabled: false,
                        resume_target: AdvancementState::Automatic,
                        capture,
                        view_masker: StreamingMasker::new(masking_values),
                        live_view: LiveOutputBuffer::new(self.live_output_capacity),
                    },
                );
            }
            if existing_live {
                self.dispatch_active(run_id)?;
            }
            Ok(IntentResult::Approval(approval))
        }

        fn retry(
            &mut self,
            run_id: &str,
            operator_id: &str,
            step_id: &str,
        ) -> Result<IntentResult, EngineError> {
            let run = self.store.get_run(run_id)?;
            if run.advancement != AdvancementState::PausedFailure {
                return Err(EngineError::InvalidIntent(
                    "retry requires a failure pause".into(),
                ));
            }
            let version = self.versions.load_version(&run.version_id)?;
            let step = step_by_id(&version, step_id)?;
            let (approval, attempt) = self.store.create_approval(
                &run,
                ApprovalScope::Retry,
                operator_id,
                &[step_id.into()],
                std::slice::from_ref(&step.execution_sha256),
                "retry",
            )?;
            let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
            live.active = Some(attempt);
            live.resume_target = AdvancementState::Automatic;
            live.controller.resume_automation()?;
            Ok(IntentResult::Approval(approval))
        }

        fn dispatch_active(&mut self, run_id: &str) -> Result<(), EngineError> {
            let run = self.store.get_run(run_id)?;
            if !run.settings.synthetic_disposable
                && run.capture_state != crate::CaptureState::Healthy
            {
                return Err(EngineError::InvalidIntent(
                    "dispatch is blocked because encrypted capture is not healthy".into(),
                ));
            }
            let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
            let attempt = live
                .active
                .as_ref()
                .ok_or_else(|| EngineError::InvalidIntent("no prepared attempt".into()))?;
            let step = step_by_id(&live.version, &attempt.step_id)?;
            let correlation = self.store.mark_dispatched(run_id, &attempt.id)?;
            if let Err(error) = live
                .controller
                .dispatch_with_id(correlation, step.execution_text.as_bytes())
            {
                self.store
                    .mark_attempt_unknown(run_id, correlation, "dispatch send failed")?;
                return Err(error.into());
            }
            live.deadline = self
                .store
                .get_run(run_id)?
                .settings
                .timeout_ms
                .map(|milliseconds| Instant::now() + Duration::from_millis(milliseconds));
            Ok(())
        }

        #[allow(clippy::too_many_lines)]
        fn handle_shell_event(
            &mut self,
            run_id: &str,
            event: ShellEvent,
        ) -> Result<(), EngineError> {
            match event {
                ShellEvent::Ready { cwd, .. } => {
                    let cwd = String::from_utf8_lossy(&cwd).into_owned();
                    let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
                    live.cwd.clone_from(&cwd);
                    self.store.mark_ready(run_id, &cwd)?;
                    if live.active.is_some() {
                        self.dispatch_active(run_id)?;
                    }
                }
                ShellEvent::PtyOutput { sequence, bytes } => {
                    let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
                    live.terminal_sequence = sequence;
                    let byte_count = bytes.len();
                    let masked = live.view_masker.push(&bytes);
                    if !masked.is_empty() {
                        live.live_view.append(&masked);
                    }
                    if let Some(capture) = live.capture.as_ref()
                        && let Err(error) = capture.write(bytes)
                    {
                        live.capture = None;
                        self.store.mark_capture_failed(run_id, &error)?;
                        return Ok(());
                    }
                    self.store.append_observation(
                        run_id,
                        "terminal_bytes_observed",
                        json!({
                            "controller_sequence": sequence,
                            "byte_count": byte_count,
                            "capture": if live.capture.is_some() { "encrypted" } else { "synthetic_not_retained" },
                            "causal_ownership": "unknown",
                        }),
                    )?;
                }
                ShellEvent::AttemptStarted { attempt_id, sha256 } => {
                    let live = self.live.get(run_id).ok_or_else(|| no_live(run_id))?;
                    let active = live.active.as_ref().ok_or_else(|| {
                        EngineError::InvalidIntent("start had no active attempt".into())
                    })?;
                    let expected = &step_by_id(&live.version, &active.step_id)?.execution_sha256;
                    if &sha256 != expected {
                        self.store.mark_attempt_unknown(
                            run_id,
                            attempt_id,
                            "controller execution hash differed from approved snapshot",
                        )?;
                        return Ok(());
                    }
                    self.store.mark_started(
                        run_id,
                        attempt_id,
                        &sha256,
                        &live.cwd,
                        live.terminal_sequence,
                    )?;
                }
                ShellEvent::AttemptCompleted {
                    attempt_id,
                    status,
                    cwd,
                } => {
                    let cwd = String::from_utf8_lossy(&cwd).into_owned();
                    let flush_error = self
                        .live
                        .get(run_id)
                        .and_then(|live| live.capture.as_ref())
                        .and_then(|capture| capture.flush().err());
                    if let Some(error) = flush_error {
                        if let Some(live) = self.live.get_mut(run_id) {
                            live.capture = None;
                        }
                        self.store.mark_capture_failed(run_id, &error)?;
                    }
                    let capture_failed =
                        self.store.get_run(run_id)?.capture_state == crate::CaptureState::Failed;
                    let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
                    live.cwd.clone_from(&cwd);
                    live.deadline = None;
                    let reason = live.cancellation.take();
                    let outcome = match reason {
                        Some(CancellationReason::Operator) => AttemptOutcome::Cancelled,
                        Some(CancellationReason::Timeout) => AttemptOutcome::TimedOut,
                        Some(CancellationReason::Termination) => AttemptOutcome::Interrupted,
                        None if status == 0 => AttemptOutcome::Succeeded,
                        None => AttemptOutcome::Failed,
                    };
                    let was_retry = live
                        .active
                        .as_ref()
                        .is_some_and(|attempt| attempt.initiating_reason == "retry");
                    let desired = if capture_failed {
                        AdvancementState::PausedStorage
                    } else if live.manual_enabled {
                        AdvancementState::PausedManual
                    } else if reason.is_some() {
                        AdvancementState::PausedUnknown
                    } else if status != 0 || (was_retry && !live.remaining.is_empty()) {
                        AdvancementState::PausedFailure
                    } else if live.remaining.is_empty() {
                        AdvancementState::AwaitingApproval
                    } else {
                        AdvancementState::Automatic
                    };
                    if live.manual_enabled {
                        live.resume_target = if status == 0 && !live.remaining.is_empty() {
                            AdvancementState::Automatic
                        } else if status == 0 {
                            AdvancementState::AwaitingApproval
                        } else {
                            AdvancementState::PausedFailure
                        };
                    }
                    self.store.mark_completed(
                        run_id,
                        attempt_id,
                        status,
                        &cwd,
                        outcome,
                        desired,
                        live.terminal_sequence,
                    )?;
                    live.active = None;
                    if desired == AdvancementState::Automatic {
                        self.prepare_and_dispatch_next(run_id)?;
                    }
                }
                ShellEvent::AttemptUnknown { attempt_id, reason } => {
                    self.store
                        .mark_attempt_unknown(run_id, attempt_id, &format!("{reason:?}"))?;
                    if let Some(live) = self.live.get_mut(run_id) {
                        live.active = None;
                        live.deadline = None;
                    }
                }
                ShellEvent::ShellExited { status, signal } => {
                    self.store.mark_shell_exit(run_id, status, signal)?;
                    self.live.remove(run_id);
                }
                ShellEvent::ManualInputChanged { enabled, epoch } => {
                    self.store.append_observation(
                        run_id,
                        "manual_gate_observed",
                        json!({"enabled": enabled, "epoch": epoch}),
                    )?;
                }
                ShellEvent::AdvancementResumed => {
                    let target = self
                        .live
                        .get(run_id)
                        .ok_or_else(|| no_live(run_id))?
                        .resume_target;
                    self.store
                        .set_advancement(run_id, target, "advancement_resumed")?;
                    if target == AdvancementState::Automatic {
                        if self.live[run_id].active.is_some() {
                            self.dispatch_active(run_id)?;
                        } else {
                            self.prepare_and_dispatch_next(run_id)?;
                        }
                    }
                }
                ShellEvent::HumanInputRejected { byte_count } => {
                    self.store.append_observation(
                        run_id,
                        "human_input_rejected",
                        json!({"byte_count": byte_count}),
                    )?;
                }
                ShellEvent::HumanInputWritten { byte_count } => {
                    self.store.append_observation(
                        run_id,
                        "human_input_written",
                        json!({"byte_count": byte_count, "raw_input_retained": false}),
                    )?;
                }
                ShellEvent::ProtocolReplyWritten { byte_count }
                | ShellEvent::ProtocolReplyRejected { byte_count } => {
                    self.store.append_observation(
                        run_id,
                        "protocol_reply_observed",
                        json!({"byte_count": byte_count}),
                    )?;
                }
                ShellEvent::Resized { rows, columns } => {
                    let capture_error = self
                        .live
                        .get(run_id)
                        .ok_or_else(|| no_live(run_id))?
                        .capture
                        .as_ref()
                        .and_then(|capture| capture.resize(rows, columns).err());
                    if let Some(error) = capture_error {
                        if let Some(live) = self.live.get_mut(run_id) {
                            live.capture = None;
                        }
                        self.store.mark_capture_failed(run_id, &error)?;
                    }
                    self.store.append_observation(
                        run_id,
                        "terminal_resized",
                        json!({"rows": rows, "columns": columns}),
                    )?;
                }
                ShellEvent::InterruptSent { process_group } => {
                    self.store.append_observation(
                        run_id,
                        "interrupt_sent",
                        json!({"process_group": process_group}),
                    )?;
                }
                ShellEvent::TerminationSent {
                    signal,
                    process_group,
                } => {
                    self.store.append_observation(
                        run_id,
                        "termination_sent",
                        json!({"signal": signal, "process_group": process_group}),
                    )?;
                }
                ShellEvent::Error { operation, message } => {
                    self.store.append_observation(
                        run_id,
                        "controller_error",
                        json!({"operation": operation, "message": message}),
                    )?;
                }
            }
            Ok(())
        }

        fn prepare_and_dispatch_next(&mut self, run_id: &str) -> Result<(), EngineError> {
            let (approval_id, next) = {
                let live = self.live.get_mut(run_id).ok_or_else(|| no_live(run_id))?;
                (live.queue_approval_id.clone(), live.remaining.pop_front())
            };
            let Some(step_id) = next else {
                self.store.set_advancement(
                    run_id,
                    AdvancementState::AwaitingApproval,
                    "approval_unit_completed",
                )?;
                return Ok(());
            };
            let attempt = self
                .store
                .prepare_next(run_id, &approval_id, &step_id, "automatic")?;
            self.live
                .get_mut(run_id)
                .ok_or_else(|| no_live(run_id))?
                .active = Some(attempt);
            self.dispatch_active(run_id)
        }

        fn check_timeouts(&mut self) -> Result<(), EngineError> {
            let timed_out: Vec<_> = self
                .live
                .iter()
                .filter(|(_, live)| {
                    live.deadline
                        .is_some_and(|deadline| deadline <= Instant::now())
                        && live.cancellation.is_none()
                })
                .map(|(run_id, _)| run_id.clone())
                .collect();
            for run_id in timed_out {
                let live = self.live.get_mut(&run_id).ok_or_else(|| no_live(&run_id))?;
                live.cancellation = Some(CancellationReason::Timeout);
                live.deadline = None;
                self.store
                    .append_observation(&run_id, "timeout_elapsed", json!({}))?;
                live.controller.interrupt()?;
            }
            Ok(())
        }
    }

    fn resolve_selection(
        version: &VersionSnapshot,
        selection: StepSelection,
    ) -> Result<(ApprovalScope, Vec<String>, Vec<String>), EngineError> {
        let document_ids: Vec<_> = version
            .steps
            .iter()
            .map(|step| step.step_id.clone())
            .collect();
        let (scope, ids) = match selection {
            StepSelection::One(id) => (ApprovalScope::One, vec![id]),
            StepSelection::Selected(ids) => (ApprovalScope::Selected, ids),
            StepSelection::All => (ApprovalScope::All, document_ids.clone()),
        };
        if ids.is_empty() || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(EngineError::InvalidIntent(
                "execution selection must contain distinct step IDs".into(),
            ));
        }
        let selected_in_document_order: Vec<_> = document_ids
            .iter()
            .filter(|id| ids.contains(id))
            .cloned()
            .collect();
        if selected_in_document_order != ids {
            return Err(EngineError::InvalidIntent(
                "selected steps must exist and be supplied in document order".into(),
            ));
        }
        let hashes = ids
            .iter()
            .map(|id| Ok(step_by_id(version, id)?.execution_sha256.clone()))
            .collect::<Result<_, EngineError>>()?;
        Ok((scope, ids, hashes))
    }

    fn step_by_id<'a>(
        version: &'a VersionSnapshot,
        step_id: &str,
    ) -> Result<&'a StepDefinition, EngineError> {
        version
            .steps
            .iter()
            .find(|step| step.step_id == step_id)
            .ok_or_else(|| {
                EngineError::InvalidIntent(format!("step '{step_id}' is not in the run snapshot"))
            })
    }

    fn no_live(run_id: &str) -> EngineError {
        EngineError::InvalidIntent(format!("run '{run_id}' has no live shell"))
    }

    fn validate_bash_syntax(version: &VersionSnapshot) -> Result<(), EngineError> {
        use std::io::Write as _;

        for step in &version.steps {
            let mut child = Command::new("/bin/bash")
                .args(["--noprofile", "--norc", "-n"])
                .env_clear()
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(ControllerError::Io)?;
            child
                .stdin
                .take()
                .expect("piped stdin exists")
                .write_all(step.execution_text.as_bytes())
                .map_err(ControllerError::Io)?;
            let output = child.wait_with_output().map_err(ControllerError::Io)?;
            if !output.status.success() {
                return Err(EngineError::SyntaxCheck {
                    step_id: step.step_id.clone(),
                    diagnostic: String::from_utf8_lossy(&output.stderr).trim().into(),
                });
            }
        }
        Ok(())
    }

    fn observe_shell_version() -> Result<String, EngineError> {
        let output = Command::new("/bin/bash")
            .arg("--version")
            .env_clear()
            .output()
            .map_err(ControllerError::Io)?;
        if !output.status.success() {
            return Err(EngineError::InvalidIntent(
                "could not identify the configured Bash adapter".into(),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or("unknown Bash version")
            .into())
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use unix::{EngineError, ExecutionEngine};
