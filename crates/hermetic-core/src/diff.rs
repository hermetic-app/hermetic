use std::collections::{BTreeSet, HashMap};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::{ShellDialect, StepDefinition, VersionSnapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonScope {
    SameRunbook,
    ExplicitCrossLineage,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    Equal,
    Removed,
    Added,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepPresence {
    Added,
    Removed,
    Matched,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct StepComparison {
    pub step_id: String,
    pub presence: StepPresence,
    pub before_ordinal: Option<u32>,
    pub after_ordinal: Option<u32>,
    pub reordered: bool,
    pub shell_changed: bool,
    pub execution_changed: bool,
    pub before_shell: Option<ShellDialect>,
    pub after_shell: Option<ShellDialect>,
    pub execution_diff: Vec<DiffLine>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct VersionComparison {
    pub before_version_id: String,
    pub after_version_id: String,
    pub cross_lineage: bool,
    pub parser_version_warning: Option<String>,
    pub source_changed: bool,
    pub commands_changed: bool,
    pub prose_only_change: bool,
    pub source_diff: Vec<DiffLine>,
    pub steps: Vec<StepComparison>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompareError {
    DifferentRunbooks,
}

impl fmt::Display for CompareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DifferentRunbooks => formatter.write_str(
                "versions are from different runbooks; use explicit cross-lineage comparison",
            ),
        }
    }
}

impl std::error::Error for CompareError {}

/// Compare immutable versions without claiming semantic equivalence.
///
/// # Errors
///
/// Returns [`CompareError::DifferentRunbooks`] unless cross-lineage comparison
/// was explicitly requested.
pub fn compare_versions(
    before: &VersionSnapshot,
    after: &VersionSnapshot,
    scope: ComparisonScope,
) -> Result<VersionComparison, CompareError> {
    let cross_lineage = before.runbook_id != after.runbook_id;
    if cross_lineage && scope == ComparisonScope::SameRunbook {
        return Err(CompareError::DifferentRunbooks);
    }
    let before_steps: HashMap<_, _> = before
        .steps
        .iter()
        .map(|step| (step.step_id.as_str(), step))
        .collect();
    let after_steps: HashMap<_, _> = after
        .steps
        .iter()
        .map(|step| (step.step_id.as_str(), step))
        .collect();
    let ids: BTreeSet<_> = before_steps
        .keys()
        .chain(after_steps.keys())
        .copied()
        .collect();
    let before_common: Vec<_> = before
        .steps
        .iter()
        .filter(|step| after_steps.contains_key(step.step_id.as_str()))
        .map(|step| step.step_id.as_str())
        .collect();
    let after_common_positions: HashMap<_, _> = after
        .steps
        .iter()
        .filter(|step| before_steps.contains_key(step.step_id.as_str()))
        .enumerate()
        .map(|(position, step)| (step.step_id.as_str(), position))
        .collect();
    let reordered_ids: BTreeSet<_> = before_common
        .iter()
        .enumerate()
        .filter(|(position, step_id)| after_common_positions.get(*step_id) != Some(position))
        .map(|(_, step_id)| *step_id)
        .collect();
    let mut steps = Vec::with_capacity(ids.len());
    for id in ids {
        steps.push(compare_step(
            id,
            before_steps.get(id).copied(),
            after_steps.get(id).copied(),
            reordered_ids.contains(id),
        ));
    }
    steps.sort_by_key(|comparison| {
        comparison
            .after_ordinal
            .or(comparison.before_ordinal)
            .unwrap_or(u32::MAX)
    });
    let commands_changed = steps.iter().any(|step| {
        step.presence != StepPresence::Matched
            || step.reordered
            || step.shell_changed
            || step.execution_changed
    });
    let source_changed = before.source_sha256 != after.source_sha256;
    let parser_version_warning = (before.parser_version != after.parser_version).then(|| {
        format!(
            "parser versions differ ({} versus {}); no equivalence claim is made",
            before.parser_version, after.parser_version
        )
    });
    Ok(VersionComparison {
        before_version_id: before.id.clone(),
        after_version_id: after.id.clone(),
        cross_lineage,
        parser_version_warning,
        source_changed,
        commands_changed,
        prose_only_change: source_changed && !commands_changed,
        source_diff: line_diff(&before.source, &after.source),
        steps,
    })
}

fn compare_step(
    step_id: &str,
    before: Option<&StepDefinition>,
    after: Option<&StepDefinition>,
    reordered: bool,
) -> StepComparison {
    match (before, after) {
        (None, Some(after)) => StepComparison {
            step_id: step_id.into(),
            presence: StepPresence::Added,
            before_ordinal: None,
            after_ordinal: Some(after.ordinal),
            reordered,
            shell_changed: false,
            execution_changed: true,
            before_shell: None,
            after_shell: Some(after.shell_dialect.clone()),
            execution_diff: line_diff("", &after.execution_text),
        },
        (Some(before), None) => StepComparison {
            step_id: step_id.into(),
            presence: StepPresence::Removed,
            before_ordinal: Some(before.ordinal),
            after_ordinal: None,
            reordered,
            shell_changed: false,
            execution_changed: true,
            before_shell: Some(before.shell_dialect.clone()),
            after_shell: None,
            execution_diff: line_diff(&before.execution_text, ""),
        },
        (Some(before), Some(after)) => {
            let shell_changed = before.shell_dialect != after.shell_dialect;
            let execution_changed = before.execution_sha256 != after.execution_sha256;
            StepComparison {
                step_id: step_id.into(),
                presence: StepPresence::Matched,
                before_ordinal: Some(before.ordinal),
                after_ordinal: Some(after.ordinal),
                reordered,
                shell_changed,
                execution_changed,
                before_shell: Some(before.shell_dialect.clone()),
                after_shell: Some(after.shell_dialect.clone()),
                execution_diff: if execution_changed {
                    line_diff(&before.execution_text, &after.execution_text)
                } else {
                    Vec::new()
                },
            }
        }
        (None, None) => unreachable!("step ID came from at least one version"),
    }
}

/// Produce a bounded-memory line diff.
///
/// The common prefix and suffix are preserved. The changed middle is reported
/// as exact removals followed by exact additions; no semantic/minimal-edit
/// claim is made.
#[must_use]
pub fn line_diff(before: &str, after: &str) -> Vec<DiffLine> {
    let before_lines: Vec<_> = before.split_inclusive('\n').collect();
    let after_lines: Vec<_> = after.split_inclusive('\n').collect();
    let prefix = before_lines
        .iter()
        .zip(&after_lines)
        .take_while(|(left, right)| left == right)
        .count();
    let remaining_before = before_lines.len().saturating_sub(prefix);
    let remaining_after = after_lines.len().saturating_sub(prefix);
    let suffix = before_lines[prefix..]
        .iter()
        .rev()
        .zip(after_lines[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count()
        .min(remaining_before)
        .min(remaining_after);
    let mut result = Vec::with_capacity(before_lines.len() + after_lines.len());
    result.extend(before_lines[..prefix].iter().map(|line| DiffLine {
        kind: DiffLineKind::Equal,
        text: (*line).into(),
    }));
    result.extend(
        before_lines[prefix..before_lines.len().saturating_sub(suffix)]
            .iter()
            .map(|line| DiffLine {
                kind: DiffLineKind::Removed,
                text: (*line).into(),
            }),
    );
    result.extend(
        after_lines[prefix..after_lines.len().saturating_sub(suffix)]
            .iter()
            .map(|line| DiffLine {
                kind: DiffLineKind::Added,
                text: (*line).into(),
            }),
    );
    result.extend(
        before_lines[before_lines.len().saturating_sub(suffix)..]
            .iter()
            .map(|line| DiffLine {
                kind: DiffLineKind::Equal,
                text: (*line).into(),
            }),
    );
    result
}
