use std::sync::{Arc, Barrier};
use std::thread;

use hermetic_core::diff::{ComparisonScope, StepPresence, compare_versions};
use hermetic_core::model::{
    AuthorKind, AuthorMetadata, ExecutionReference, ParseLimits, ShellDialect, SubmissionOutcome,
    SubmissionTarget, SubmitVersionRequest, VersionSnapshot,
};
use hermetic_core::parser::{ParseError, parse_runbook, sha256_hex};
use hermetic_core::repository::{Repository, RepositoryError};

const VALID_COMPLEX: &[u8] = include_bytes!("../../../fixtures/runbooks/valid-complex.md");
const INVALID_MARKERS: &[u8] = include_bytes!("../../../fixtures/runbooks/invalid-markers.md");
const DUPLICATE_IDS: &[u8] = include_bytes!("../../../fixtures/runbooks/duplicate-ids.md");

fn decode_hex_fixture(value: &str) -> Vec<u8> {
    let compact = value.trim();
    assert_eq!(compact.len() % 2, 0);
    compact
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let pair = std::str::from_utf8(pair).expect("hex fixture is ASCII");
            u8::from_str_radix(pair, 16).expect("hex fixture is valid")
        })
        .collect()
}

fn author() -> AuthorMetadata {
    AuthorMetadata {
        kind: AuthorKind::Agent,
        client_id: Some("agent-1".into()),
        display_name: Some("Test agent".into()),
    }
}

fn new_request(
    project_id: &str,
    session_id: &str,
    key: &str,
    markdown: &[u8],
) -> SubmitVersionRequest {
    SubmitVersionRequest {
        project_id: project_id.into(),
        session_id: session_id.into(),
        target: SubmissionTarget::New {
            title: "Runbook".into(),
        },
        markdown: markdown.into(),
        client_id: "agent-1".into(),
        idempotency_key: key.into(),
        author: author(),
        revision_explanation: Some("initial version".into()),
        suggested_initial_cwd: None,
    }
}

fn update_request(
    project_id: &str,
    session_id: &str,
    runbook_id: &str,
    parent_id: &str,
    key: &str,
    markdown: &[u8],
) -> SubmitVersionRequest {
    let mut request = new_request(project_id, session_id, key, markdown);
    request.target = SubmissionTarget::Update {
        runbook_id: runbook_id.into(),
        expected_parent_version_id: parent_id.into(),
    };
    request
}

fn setup(repository: &Repository) -> (String, String) {
    let project = repository
        .create_project("Project")
        .expect("create project");
    let session = repository
        .create_session(&project.id, "Session")
        .expect("create session");
    (project.id, session.id)
}

#[test]
fn navigation_revision_tracks_committed_submissions_once() {
    let repository = Repository::open_in_memory().expect("repository");
    assert_eq!(repository.navigation_revision().unwrap(), 0);
    let (project_id, session_id) = setup(&repository);
    assert_eq!(repository.navigation_revision().unwrap(), 2);

    let request = new_request(&project_id, &session_id, "navigation-1", VALID_COMPLEX);
    repository.submit_version(&request).expect("submit");
    let submitted = repository.navigation_revision().unwrap();
    assert!(submitted > 2);

    // A replay returns its receipt without announcing another navigation change.
    repository.submit_version(&request).expect("replay");
    assert_eq!(repository.navigation_revision().unwrap(), submitted);
}

#[test]
fn commonmark_stream_drives_nodes_and_exact_step_extraction() {
    let document = parse_runbook(VALID_COMPLEX, ParseLimits::default()).expect("valid fixture");
    assert!(document.is_valid());
    assert!(document.execution_eligible());
    assert_eq!(document.steps.len(), 2);
    assert_eq!(document.steps[0].step_id, "prepare.target");
    assert_eq!(
        document.steps[0].execution_text,
        "value=\"literal ``` inside\"\nprintf '%s\\n' \"$value\"\n"
    );
    assert_eq!(document.steps[1].execution_text, "printf 'ready\\n'\n");
    assert_eq!(document.source.as_bytes(), VALID_COMPLEX);
    assert_eq!(document.source_sha256, sha256_hex(VALID_COMPLEX));
    for step in &document.steps {
        assert_eq!(
            step.execution_sha256,
            sha256_hex(step.execution_text.as_bytes())
        );
        let source_fragment = &document.source[step.source_span.start..step.source_span.end];
        assert!(source_fragment.contains("hermetic:step"));
    }
    let fenced_nodes = document
        .nodes
        .iter()
        .filter(|node| {
            matches!(
                node.kind,
                hermetic_core::model::DocumentNodeKind::FencedCode { .. }
            )
        })
        .count();
    assert_eq!(
        fenced_nodes, 3,
        "inert and executable fences share one parse path"
    );
}

#[test]
fn crlf_source_is_preserved_while_execution_is_lf_normalized() {
    let bytes = decode_hex_fixture(include_str!("../../../fixtures/runbooks/crlf.hex"));
    let document = parse_runbook(&bytes, ParseLimits::default()).expect("CRLF fixture parses");
    assert!(document.source.contains("\r\n"));
    assert_eq!(document.source.as_bytes(), bytes);
    assert_eq!(document.steps[0].execution_text, "printf 'ok\\n'\n");
    assert!(!document.steps[0].execution_text.contains('\r'));
}

#[test]
fn invalid_document_findings_are_distinct_from_request_errors() {
    let malformed =
        parse_runbook(INVALID_MARKERS, ParseLimits::default()).expect("stored invalid doc");
    assert!(!malformed.is_valid());
    assert_eq!(malformed.steps.len(), 0);
    let codes: Vec<_> = malformed
        .findings
        .iter()
        .map(|finding| finding.code.as_str())
        .collect();
    assert!(codes.contains(&"missing_step_id"));
    assert!(codes.contains(&"unsupported_shell"));
    assert_eq!(
        codes
            .iter()
            .filter(|code| **code == "malformed_step_marker")
            .count(),
        2
    );

    let duplicate =
        parse_runbook(DUPLICATE_IDS, ParseLimits::default()).expect("stored invalid doc");
    assert_eq!(duplicate.steps.len(), 2);
    assert!(
        duplicate
            .findings
            .iter()
            .any(|finding| finding.code == "duplicate_step_id")
    );

    let invalid_utf8 =
        decode_hex_fixture(include_str!("../../../fixtures/runbooks/invalid-utf8.hex"));
    assert_eq!(
        parse_runbook(&invalid_utf8, ParseLimits::default()),
        Err(ParseError::InvalidUtf8)
    );
    let nul = decode_hex_fixture(include_str!(
        "../../../fixtures/runbooks/nul-executable.hex"
    ));
    let nul = parse_runbook(&nul, ParseLimits::default()).expect("NUL is a stored finding");
    assert!(!nul.is_valid());
    assert!(
        nul.findings
            .iter()
            .any(|finding| finding.code == "nul_in_execution_text")
    );
}

#[test]
fn parser_limits_fail_the_whole_request() {
    let source_limit = ParseLimits {
        max_source_bytes: 5,
        ..ParseLimits::default()
    };
    assert!(matches!(
        parse_runbook(b"six!!!", source_limit),
        Err(ParseError::LimitExceeded {
            limit: "source size",
            ..
        })
    ));

    let block_limit = ParseLimits {
        max_execution_bytes_per_step: 3,
        ..ParseLimits::default()
    };
    assert!(matches!(
        parse_runbook(b"```bash hermetic:step id=x\ntrue\n```\n", block_limit),
        Err(ParseError::LimitExceeded {
            limit: "execution block size",
            ..
        })
    ));

    let step_limit = ParseLimits {
        max_steps: 1,
        ..ParseLimits::default()
    };
    assert!(matches!(
        parse_runbook(
            b"```bash hermetic:step id=a\na\n```\n```bash hermetic:step id=b\nb\n```\n",
            step_limit
        ),
        Err(ParseError::LimitExceeded {
            limit: "executable step count",
            ..
        })
    ));
}

#[test]
fn repository_stores_invalid_versions_and_replays_identical_requests() {
    let repository = Repository::open_in_memory().expect("open repository");
    let (project_id, session_id) = setup(&repository);
    let request = new_request(&project_id, &session_id, "same-key", DUPLICATE_IDS);
    let created = repository
        .submit_version(&request)
        .expect("store invalid version");
    assert!(matches!(created, SubmissionOutcome::Created(_)));
    assert!(!created.receipt().valid);
    assert!(!created.receipt().execution_eligible);
    let replayed = repository.submit_version(&request).expect("replay request");
    assert!(matches!(replayed, SubmissionOutcome::Replayed(_)));
    assert_eq!(created.receipt(), replayed.receipt());
    assert_eq!(
        repository
            .version_count(&created.receipt().runbook_id)
            .unwrap(),
        1
    );
    assert!(matches!(
        repository.record_execution_reference(&ExecutionReference {
            run_id: "invalid-run".into(),
            version_id: created.receipt().version_id.clone(),
            executed_at: "2026-10-20T00:00:00Z".into(),
            executed_step_ids: Vec::new(),
            total_step_count: 2,
        }),
        Err(RepositoryError::InvalidRequest(_))
    ));

    let mut cwd_changed = request.clone();
    cwd_changed.suggested_initial_cwd = Some("/tmp/client-choice".into());
    assert!(matches!(
        repository.submit_version(&cwd_changed),
        Err(RepositoryError::IdempotencyConflict)
    ));

    let mut changed = request;
    changed.markdown.extend_from_slice(b"\nchanged");
    assert!(matches!(
        repository.submit_version(&changed),
        Err(RepositoryError::IdempotencyConflict)
    ));
    assert_eq!(
        repository
            .version_count(&created.receipt().runbook_id)
            .unwrap(),
        1
    );
}

#[test]
fn identical_retry_replays_before_current_parser_limits_are_applied() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let path = temporary.path().join("replay.sqlite3");
    let repository = Repository::open(&path).expect("open repository");
    let (project_id, session_id) = setup(&repository);
    let request = new_request(&project_id, &session_id, "durable-retry", VALID_COMPLEX);
    let created = repository
        .submit_version(&request)
        .expect("create version")
        .receipt()
        .clone();
    drop(repository);

    let restricted = Repository::open(&path)
        .expect("reopen repository")
        .with_limits(ParseLimits {
            max_source_bytes: 1,
            ..ParseLimits::default()
        });
    let replay = restricted
        .submit_version(&request)
        .expect("stored receipt bypasses changed parser limits");
    assert!(matches!(replay, SubmissionOutcome::Replayed(_)));
    assert_eq!(replay.receipt(), &created);
}

#[test]
fn stale_parent_appends_nothing_and_snapshots_remain_immutable() {
    let repository = Repository::open_in_memory().expect("open repository");
    let (project_id, session_id) = setup(&repository);
    let first_request = new_request(&project_id, &session_id, "v1", VALID_COMPLEX);
    let first = repository
        .submit_version(&first_request)
        .expect("first version")
        .receipt()
        .clone();
    let held_snapshot = repository
        .load_version(&first.version_id)
        .expect("load snapshot");
    let second_source = b"# Changed prose\n\n```bash hermetic:step id=prepare.target\nvalue=\"literal ``` inside\"\nprintf '%s\\n' \"$value\"\n```\n\n```bash hermetic:step id=verify-target\nprintf 'ready\\n'\n```\n";
    let second = repository
        .submit_version(&update_request(
            &project_id,
            &session_id,
            &first.runbook_id,
            &first.version_id,
            "v2",
            second_source,
        ))
        .expect("second version")
        .receipt()
        .clone();
    assert_eq!(
        repository.load_version(&first.version_id).unwrap(),
        held_snapshot
    );
    let runbook = repository.get_runbook(&first.runbook_id).unwrap();
    assert_eq!(runbook.head_version_id, second.version_id);
    assert_eq!(runbook.revision, 2);
    let late_replay = repository
        .submit_version(&first_request)
        .expect("late replay");
    assert!(matches!(late_replay, SubmissionOutcome::Replayed(_)));
    assert_eq!(late_replay.receipt(), &first);

    let stale = update_request(
        &project_id,
        &session_id,
        &first.runbook_id,
        &first.version_id,
        "stale",
        b"stale",
    );
    assert!(matches!(
        repository.submit_version(&stale),
        Err(RepositoryError::VersionConflict { .. })
    ));
    assert_eq!(repository.version_count(&first.runbook_id).unwrap(), 2);
}

#[test]
fn concurrent_updates_from_one_parent_have_one_winner() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    let path = temporary.path().join("history.sqlite3");
    let seed = Repository::open(&path).expect("seed repository");
    let (project_id, session_id) = setup(&seed);
    let first = seed
        .submit_version(&new_request(&project_id, &session_id, "v1", VALID_COMPLEX))
        .expect("seed version")
        .receipt()
        .clone();
    drop(seed);

    let barrier = Arc::new(Barrier::new(3));
    let mut handles = Vec::new();
    for number in 0..2 {
        let path = path.clone();
        let barrier = Arc::clone(&barrier);
        let request = update_request(
            &project_id,
            &session_id,
            &first.runbook_id,
            &first.version_id,
            &format!("concurrent-{number}"),
            format!("# update {number}\n\n```bash hermetic:step id=x\necho {number}\n```\n")
                .as_bytes(),
        );
        handles.push(thread::spawn(move || {
            let repository = Repository::open(path).expect("open concurrent repository");
            barrier.wait();
            repository.submit_version(&request)
        }));
    }
    barrier.wait();
    let results: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| matches!(result, Err(RepositoryError::VersionConflict { .. })))
            .count(),
        1
    );
    let repository = Repository::open(&path).expect("reopen repository");
    assert_eq!(repository.version_count(&first.runbook_id).unwrap(), 2);
}

#[test]
fn diffs_distinguish_prose_indent_whitespace_and_reorder_changes() {
    let repository = Repository::open_in_memory().expect("open repository");
    let (project_id, session_id) = setup(&repository);
    let v1 = repository
        .submit_version(&new_request(
            &project_id,
            &session_id,
            "diff-1",
            b"# One\n\n```bash hermetic:step id=a\nprintf 'a\\n'\n```\n\n```bash hermetic:step id=b\nprintf 'b\\n'\n```\n",
        ))
        .unwrap()
        .receipt()
        .clone();
    let v2 = repository
        .submit_version(&update_request(
            &project_id,
            &session_id,
            &v1.runbook_id,
            &v1.version_id,
            "diff-2",
            b"# Prose changed\n\n- item\n\n  ```bash hermetic:step id=a\n  printf 'a\\n'\n  ```\n\n```bash hermetic:step id=b\nprintf 'b\\n'\n```\n",
        ))
        .unwrap()
        .receipt()
        .clone();
    let prose_indent = repository
        .compare(&v1.version_id, &v2.version_id, ComparisonScope::SameRunbook)
        .unwrap();
    assert!(prose_indent.source_changed);
    assert!(!prose_indent.commands_changed);
    assert!(prose_indent.prose_only_change);
    let v1_snapshot = repository.load_version(&v1.version_id).unwrap();
    let v2_snapshot = repository.load_version(&v2.version_id).unwrap();
    assert_eq!(
        v1_snapshot.steps[0].execution_sha256,
        v2_snapshot.steps[0].execution_sha256
    );
    assert_eq!(
        v1_snapshot.steps[1].execution_sha256,
        v2_snapshot.steps[1].execution_sha256
    );

    let v3 = repository
        .submit_version(&update_request(
            &project_id,
            &session_id,
            &v1.runbook_id,
            &v2.version_id,
            "diff-3",
            b"```bash hermetic:step id=b\nprintf  'b\\n'\n```\n\n```bash hermetic:step id=a\nprintf 'a\\n'\n```\n\n```bash hermetic:step id=c\nprintf 'c\\n'\n```\n",
        ))
        .unwrap()
        .receipt()
        .clone();
    let changed = repository
        .compare(&v2.version_id, &v3.version_id, ComparisonScope::SameRunbook)
        .unwrap();
    assert!(changed.commands_changed);
    assert!(
        changed
            .steps
            .iter()
            .any(|step| { step.step_id == "b" && step.reordered && step.execution_changed })
    );
    assert!(
        changed
            .steps
            .iter()
            .any(|step| step.step_id == "a" && step.reordered)
    );
    assert!(
        changed
            .steps
            .iter()
            .any(|step| { step.step_id == "c" && step.presence == StepPresence::Added })
    );
    assert_ne!(v2.source_sha256, v3.source_sha256);

    let reverse = repository
        .compare(&v3.version_id, &v2.version_id, ComparisonScope::SameRunbook)
        .unwrap();
    assert!(
        reverse
            .steps
            .iter()
            .any(|step| { step.step_id == "c" && step.presence == StepPresence::Removed })
    );

    let mut future_dialect = repository.load_version(&v3.version_id).unwrap();
    future_dialect.steps[0].shell_dialect = ShellDialect::Other("future-shell".into());
    let dialect_change = compare_versions(
        &repository.load_version(&v3.version_id).unwrap(),
        &future_dialect,
        ComparisonScope::SameRunbook,
    )
    .unwrap();
    assert!(dialect_change.steps.iter().any(|step| step.shell_changed));
}

#[test]
fn baselines_preserve_prior_and_partial_last_execution_separately() {
    let repository = Repository::open_in_memory().expect("open repository");
    let (project_id, session_id) = setup(&repository);
    let first = repository
        .submit_version(&new_request(
            &project_id,
            &session_id,
            "base-1",
            VALID_COMPLEX,
        ))
        .unwrap()
        .receipt()
        .clone();
    repository
        .record_execution_reference(&ExecutionReference {
            run_id: "run-1".into(),
            version_id: first.version_id.clone(),
            executed_at: "2026-10-20T00:00:00Z".into(),
            executed_step_ids: vec!["prepare.target".into()],
            total_step_count: 2,
        })
        .unwrap();
    let second = repository
        .submit_version(&update_request(
            &project_id,
            &session_id,
            &first.runbook_id,
            &first.version_id,
            "base-2",
            b"# newer\n\n```bash hermetic:step id=x\ntrue\n```\n",
        ))
        .unwrap()
        .receipt()
        .clone();
    let baselines = repository.comparison_baselines(&second.version_id).unwrap();
    assert_eq!(
        baselines.prior_version_id.as_deref(),
        Some(first.version_id.as_str())
    );
    let last = baselines.last_executed.expect("last execution");
    assert_eq!(last.version_id, first.version_id);
    assert!(last.was_partial());
}

#[test]
fn cross_lineage_comparison_requires_explicit_scope() {
    let repository = Repository::open_in_memory().expect("open repository");
    let (project_id, session_id) = setup(&repository);
    let first = repository
        .submit_version(&new_request(&project_id, &session_id, "one", VALID_COMPLEX))
        .unwrap()
        .receipt()
        .clone();
    let second = repository
        .submit_version(&new_request(&project_id, &session_id, "two", VALID_COMPLEX))
        .unwrap()
        .receipt()
        .clone();
    let before: VersionSnapshot = repository.load_version(&first.version_id).unwrap();
    let after = repository.load_version(&second.version_id).unwrap();
    assert!(compare_versions(&before, &after, ComparisonScope::SameRunbook).is_err());
    let comparison =
        compare_versions(&before, &after, ComparisonScope::ExplicitCrossLineage).unwrap();
    assert!(comparison.cross_lineage);
}

#[test]
fn parser_repository_and_diff_modules_have_no_process_launch_surface() {
    for source in [
        include_str!("../src/parser.rs"),
        include_str!("../src/repository.rs"),
        include_str!("../src/diff.rs"),
    ] {
        assert!(!source.contains("std::process"));
        assert!(!source.contains("Command::new"));
    }
}
