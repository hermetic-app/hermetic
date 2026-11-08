use serde::{Deserialize, Serialize};

/// Parser/extraction contract stored with every immutable version.
pub const PARSER_VERSION: &str = "hermetic-commonmark-1";

/// Default request and extraction limits advertised by the runbook core.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ParseLimits {
    pub max_source_bytes: usize,
    pub max_steps: usize,
    pub max_execution_bytes_per_step: usize,
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 2 * 1024 * 1024,
            max_steps: 500,
            max_execution_bytes_per_step: 256 * 1024,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellDialect {
    Bash,
    /// Preserves a dialect from a future or imported snapshot without making it executable.
    Other(String),
}

impl ShellDialect {
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Bash => "bash",
            Self::Other(value) => value,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentNodeKind {
    Paragraph,
    Heading,
    BlockQuote,
    List,
    ListItem,
    FencedCode { info: String, executable: bool },
    IndentedCode,
    Html,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct DocumentNode {
    pub kind: DocumentNodeKind,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct StepDefinition {
    pub step_id: String,
    pub ordinal: u32,
    pub shell_dialect: ShellDialect,
    pub source_span: SourceSpan,
    pub execution_text: String,
    pub execution_sha256: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    Error,
    Warning,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ValidationFinding {
    pub code: String,
    pub severity: FindingSeverity,
    pub source_span: Option<SourceSpan>,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ParsedDocument {
    pub source: String,
    pub source_sha256: String,
    pub parser_version: String,
    pub nodes: Vec<DocumentNode>,
    pub steps: Vec<StepDefinition>,
    pub findings: Vec<ValidationFinding>,
}

impl ParsedDocument {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self
            .findings
            .iter()
            .any(|finding| finding.severity == FindingSeverity::Error)
    }

    #[must_use]
    pub fn execution_eligible(&self) -> bool {
        self.is_valid() && !self.steps.is_empty()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorKind {
    Agent,
    Operator,
    Import,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct AuthorMetadata {
    pub kind: AuthorKind,
    pub client_id: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Session {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Runbook {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub head_version_id: String,
    pub revision: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct VersionSnapshot {
    pub id: String,
    pub runbook_id: String,
    pub parent_version_id: Option<String>,
    pub source: String,
    pub source_sha256: String,
    pub parser_version: String,
    pub author: AuthorMetadata,
    pub revision_explanation: Option<String>,
    pub suggested_initial_cwd: Option<String>,
    pub created_at: String,
    pub valid: bool,
    pub execution_eligible: bool,
    pub steps: Vec<StepDefinition>,
    pub findings: Vec<ValidationFinding>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct VersionSummary {
    pub id: String,
    pub runbook_id: String,
    pub parent_version_id: Option<String>,
    pub source_sha256: String,
    pub created_at: String,
    pub valid: bool,
    pub execution_eligible: bool,
    pub reviewed: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SubmissionReceipt {
    pub project_id: String,
    pub session_id: String,
    pub runbook_id: String,
    pub version_id: String,
    pub parent_version_id: Option<String>,
    pub source_sha256: String,
    pub valid: bool,
    pub execution_eligible: bool,
    pub findings: Vec<ValidationFinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmissionTarget {
    New {
        title: String,
    },
    Update {
        runbook_id: String,
        expected_parent_version_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmitVersionRequest {
    pub project_id: String,
    pub session_id: String,
    pub target: SubmissionTarget,
    pub markdown: Vec<u8>,
    pub client_id: String,
    pub idempotency_key: String,
    pub author: AuthorMetadata,
    pub revision_explanation: Option<String>,
    pub suggested_initial_cwd: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", content = "receipt", rename_all = "snake_case")]
pub enum SubmissionOutcome {
    Created(SubmissionReceipt),
    Replayed(SubmissionReceipt),
}

impl SubmissionOutcome {
    #[must_use]
    pub const fn receipt(&self) -> &SubmissionReceipt {
        match self {
            Self::Created(receipt) | Self::Replayed(receipt) => receipt,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ExecutionReference {
    pub run_id: String,
    pub version_id: String,
    pub executed_at: String,
    pub executed_step_ids: Vec<String>,
    pub total_step_count: u32,
}

impl ExecutionReference {
    #[must_use]
    pub fn was_partial(&self) -> bool {
        self.executed_step_ids.len() != self.total_step_count as usize
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ComparisonBaselines {
    pub prior_version_id: Option<String>,
    pub last_executed: Option<ExecutionReference>,
}
