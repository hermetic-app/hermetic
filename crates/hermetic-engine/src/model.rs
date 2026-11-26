use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunLifecycle {
    Created,
    Starting,
    Active,
    Finishing,
    Finished,
    Interrupted,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerReadiness {
    Starting,
    Ready,
    Executing,
    Lost,
    Exited,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvancementState {
    AwaitingApproval,
    Automatic,
    PausedFailure,
    PausedManual,
    PausedStorage,
    PausedUnknown,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureState {
    Healthy,
    Limited,
    Failed,
    Incomplete,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptLifecycle {
    Prepared,
    Dispatched,
    Running,
    Ended,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptOutcome {
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
    TimedOut,
    Interrupted,
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalScope {
    One,
    Selected,
    All,
    Retry,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepSelection {
    One(String),
    Selected(Vec<String>),
    All,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RunSettings {
    pub environment_revision_id: String,
    pub host_id: String,
    pub shell_path: String,
    pub shell_version: String,
    pub shell_flags: Vec<String>,
    pub initial_cwd: String,
    pub timeout_ms: Option<u64>,
    pub synthetic_disposable: bool,
    pub private_home: bool,
    pub tool_search_paths: Vec<String>,
    pub host_passthrough_names: Vec<String>,
}

impl RunSettings {
    #[must_use]
    pub fn synthetic(initial_cwd: impl Into<String>) -> Self {
        Self {
            environment_revision_id: "synthetic-stage-03".into(),
            host_id: "local-development-host".into(),
            shell_path: "/bin/bash".into(),
            shell_version: "detect-at-prepare".into(),
            shell_flags: vec!["--noprofile".into(), "--norc".into(), "-i".into()],
            initial_cwd: initial_cwd.into(),
            timeout_ms: None,
            synthetic_disposable: true,
            private_home: true,
            tool_search_paths: Vec::new(),
            host_passthrough_names: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RunRecord {
    pub id: String,
    pub version_id: String,
    pub settings: RunSettings,
    pub lifecycle: RunLifecycle,
    pub controller_readiness: ControllerReadiness,
    pub advancement: AdvancementState,
    pub capture_state: CaptureState,
    pub manual_enabled: bool,
    pub revision: u64,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub shell_exit_status: Option<i32>,
    pub shell_exit_signal: Option<i32>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ApprovalRecord {
    pub id: String,
    pub run_id: String,
    pub scope: ApprovalScope,
    pub ordered_step_ids: Vec<String>,
    pub execution_hashes: Vec<String>,
    pub settings_digest: String,
    pub operator_id: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct StepAttemptRecord {
    pub id: String,
    pub run_id: String,
    pub step_id: String,
    pub attempt_number: u32,
    pub approval_id: String,
    pub controller_attempt_id: Option<u64>,
    pub lifecycle: AttemptLifecycle,
    pub outcome: Option<AttemptOutcome>,
    pub reported_status: Option<i32>,
    pub cwd_at_start: Option<String>,
    pub terminal_sequence_start: Option<u64>,
    pub terminal_sequence_end: Option<u64>,
    pub initiating_reason: String,
    pub prepared_at: String,
    pub dispatched_at: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RunEventRecord {
    pub run_id: String,
    pub sequence: u64,
    pub kind: String,
    pub observed_at: String,
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ManualIntervalRecord {
    pub id: String,
    pub run_id: String,
    pub start_event_sequence: u64,
    pub end_event_sequence: Option<u64>,
    pub affected_attempt_id: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct VersionReviewRecord {
    pub version_id: String,
    pub operator_id: String,
    pub reviewed_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RunAnnotationRecord {
    pub id: String,
    pub run_id: String,
    pub operator_id: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct LiveOutputBatch {
    pub bytes: Vec<u8>,
    pub older_bytes_dropped_from_live_view: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveOutputFrame {
    pub sequence: u64,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveOutputPage {
    pub stream_id: String,
    pub first_available_sequence: u64,
    pub next_sequence: u64,
    pub latest_sequence: u64,
    pub gap: bool,
    pub frames: Vec<LiveOutputFrame>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperatorIntent {
    Approve {
        run_id: String,
        operator_id: String,
        selection: StepSelection,
    },
    Retry {
        run_id: String,
        operator_id: String,
        step_id: String,
    },
    Skip {
        run_id: String,
        step_id: String,
    },
    Continue {
        run_id: String,
    },
    SetManualInput {
        run_id: String,
        enabled: bool,
    },
    Resume {
        run_id: String,
    },
    Cancel {
        run_id: String,
    },
    Finish {
        run_id: String,
    },
    HumanInput {
        run_id: String,
        bytes: Vec<u8>,
    },
    ProtocolReply {
        run_id: String,
        bytes: Vec<u8>,
    },
    Resize {
        run_id: String,
        rows: u16,
        columns: u16,
    },
    Terminate {
        run_id: String,
    },
    ForceKill {
        run_id: String,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "result", content = "record", rename_all = "snake_case")]
pub enum IntentResult {
    Accepted,
    Approval(ApprovalRecord),
}
