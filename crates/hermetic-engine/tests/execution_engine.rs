#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use hermetic_engine::{
    AdvancementState, AttemptLifecycle, AttemptOutcome, CaptureState, ControllerReadiness,
    ExecutionEngine, IntentResult, OperatorIntent, RunLifecycle, RunRecord, RunSettings,
    StepSelection,
};
use rusqlite::Connection;

const WAIT: Duration = Duration::from_secs(10);

struct Fixture {
    temporary: tempfile::TempDir,
    path: PathBuf,
    project_id: String,
    session_id: String,
    runbook_id: String,
    version_id: String,
}

impl Fixture {
    fn new(markdown: &[u8]) -> Self {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let path = temporary.path().join("engine.sqlite3");
        let repository = Repository::open(&path).expect("open repository");
        let project = repository.create_project("Project").expect("project");
        let session = repository
            .create_session(&project.id, "Session")
            .expect("session");
        let receipt = repository
            .submit_version(&SubmitVersionRequest {
                project_id: project.id.clone(),
                session_id: session.id.clone(),
                target: SubmissionTarget::New {
                    title: "Runbook".into(),
                },
                markdown: markdown.into(),
                client_id: "test-agent".into(),
                idempotency_key: "initial".into(),
                author: AuthorMetadata {
                    kind: AuthorKind::Agent,
                    client_id: Some("test-agent".into()),
                    display_name: None,
                },
                revision_explanation: None,
                suggested_initial_cwd: None,
            })
            .expect("submit version")
            .receipt()
            .clone();
        Self {
            temporary,
            path,
            project_id: project.id,
            session_id: session.id,
            runbook_id: receipt.runbook_id,
            version_id: receipt.version_id,
        }
    }

    fn settings(&self) -> RunSettings {
        RunSettings::synthetic(
            self.temporary
                .path()
                .to_str()
                .expect("temporary path is UTF-8"),
        )
    }

    fn engine(&self) -> ExecutionEngine {
        ExecutionEngine::open(&self.path).expect("open engine")
    }
}

fn prepare(engine: &mut ExecutionEngine, fixture: &Fixture) -> RunRecord {
    engine
        .prepare_run(&fixture.version_id, fixture.settings())
        .expect("prepare run")
}

#[test]
fn project_run_history_excludes_runs_from_other_projects() {
    let fixture = Fixture::new(b"```bash hermetic:step id=one\nprintf 'one\\n'\n```\n");
    let repository = Repository::open(&fixture.path).expect("reopen repository");
    let other_project = repository
        .create_project("Other Project")
        .expect("other project");
    let other_session = repository
        .create_session(&other_project.id, "Other Session")
        .expect("other session");
    let other_version = repository
        .submit_version(&SubmitVersionRequest {
            project_id: other_project.id.clone(),
            session_id: other_session.id.clone(),
            target: SubmissionTarget::New {
                title: "Other Runbook".into(),
            },
            markdown: b"```bash hermetic:step id=two\nprintf 'two\\n'\n```\n".to_vec(),
            client_id: "test-agent".into(),
            idempotency_key: "other-project-version".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Agent,
                client_id: Some("test-agent".into()),
                display_name: None,
            },
            revision_explanation: None,
            suggested_initial_cwd: None,
        })
        .expect("submit other version")
        .receipt()
        .version_id
        .clone();
    drop(repository);

    let mut engine = fixture.engine();
    let first_run = prepare(&mut engine, &fixture);
    let other_run = engine
        .prepare_run(&other_version, fixture.settings())
        .expect("prepare other run");

    assert_eq!(
        engine
            .list_runs_for_project(&fixture.project_id)
            .expect("first project runs")
            .into_iter()
            .map(|run| run.id)
            .collect::<Vec<_>>(),
        vec![first_run.id.clone()]
    );
    assert_eq!(
        engine
            .list_runs_for_project(&other_project.id)
            .expect("other project runs")
            .into_iter()
            .map(|run| run.id)
            .collect::<Vec<_>>(),
        vec![other_run.id.clone()]
    );
    assert_eq!(
        engine
            .list_runs_for_session(&fixture.session_id)
            .expect("first session runs")
            .into_iter()
            .map(|run| run.id)
            .collect::<Vec<_>>(),
        vec![first_run.id]
    );
    assert_eq!(
        engine
            .list_runs_for_session(&other_session.id)
            .expect("other session runs")
            .into_iter()
            .map(|run| run.id)
            .collect::<Vec<_>>(),
        vec![other_run.id]
    );
}

#[test]
fn operator_review_navigation_and_annotations_retain_immutable_evidence() {
    let fixture =
        Fixture::new(b"# Review\n\n```bash hermetic:step id=inspect\nprintf 'reviewed\\n'\n```\n");
    let mut engine = fixture.engine();

    assert_eq!(engine.list_projects().unwrap()[0].id, fixture.project_id);
    assert_eq!(
        engine.list_sessions(&fixture.project_id).unwrap()[0].id,
        fixture.session_id
    );
    assert_eq!(
        engine.list_runbooks(&fixture.session_id).unwrap()[0].id,
        fixture.runbook_id
    );
    let before = engine.list_versions(&fixture.runbook_id).unwrap();
    assert_eq!(before.len(), 1);
    assert!(!before[0].reviewed);
    let source_hash = before[0].source_sha256.clone();

    let review = engine
        .mark_reviewed(&fixture.version_id, "test-operator")
        .unwrap();
    assert_eq!(review.version_id, fixture.version_id);
    let after = engine.list_versions(&fixture.runbook_id).unwrap();
    assert!(after[0].reviewed);
    assert_eq!(after[0].source_sha256, source_hash);

    let run = prepare(&mut engine, &fixture);
    let annotation = engine
        .add_annotation(&run.id, "test-operator", "review note")
        .unwrap();
    assert_eq!(annotation.body, "review note");
    assert_eq!(engine.list_annotations(&run.id).unwrap(), vec![annotation]);
    assert_eq!(
        engine
            .load_version(&fixture.version_id)
            .unwrap()
            .source_sha256,
        source_hash
    );
}

fn approve(engine: &mut ExecutionEngine, run_id: &str, selection: StepSelection) {
    let result = engine
        .apply(OperatorIntent::Approve {
            run_id: run_id.into(),
            operator_id: "operator".into(),
            selection,
        })
        .expect("approve");
    assert!(matches!(result, IntentResult::Approval(_)));
}

fn wait_for(
    engine: &mut ExecutionEngine,
    run_id: &str,
    predicate: impl Fn(&RunRecord) -> bool,
) -> RunRecord {
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).expect("poll engine");
        let run = engine.get_run(run_id).expect("load run");
        if predicate(&run) {
            return run;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for run state: {run:?}"
        );
    }
}

fn wait_for_attempt(
    engine: &mut ExecutionEngine,
    run_id: &str,
    predicate: impl Fn(AttemptLifecycle) -> bool,
) {
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).expect("poll engine");
        let attempts = engine.list_attempts(run_id).expect("attempts");
        if attempts
            .last()
            .is_some_and(|attempt| predicate(attempt.lifecycle))
        {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for attempt");
    }
}

#[test]
fn dispatch_requires_current_approval_and_selection_is_document_ordered() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=a\ntrue\n```\n```bash hermetic:step id=b\ntrue\n```\n",
    );
    let mut engine = fixture.engine();
    let run = prepare(&mut engine, &fixture);
    engine.poll(Duration::from_millis(50)).unwrap();
    assert_eq!(engine.list_attempts(&run.id).unwrap().len(), 0);
    assert_eq!(
        engine.get_run(&run.id).unwrap().lifecycle,
        RunLifecycle::Created
    );
    assert_eq!(run.capture_state, CaptureState::Limited);
    assert!(run.settings.shell_version.starts_with("GNU bash, version "));

    let error = engine
        .apply(OperatorIntent::Approve {
            run_id: run.id.clone(),
            operator_id: "operator".into(),
            selection: StepSelection::Selected(vec!["b".into(), "a".into()]),
        })
        .expect_err("out-of-order selection must fail");
    assert!(error.to_string().contains("document order"));

    approve(
        &mut engine,
        &run.id,
        StepSelection::Selected(vec!["a".into(), "b".into()]),
    );
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
            && state.controller_readiness == ControllerReadiness::Ready
    });
    let attempts = engine.list_attempts(&run.id).unwrap();
    assert_eq!(attempts.len(), 2);
    assert!(
        attempts
            .iter()
            .all(|attempt| attempt.outcome == Some(AttemptOutcome::Succeeded))
    );
}

#[test]
fn schema_one_upgrades_transactionally_and_operator_api_is_not_in_agent_bridge() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("upgrade.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(include_str!(
            "../../hermetic-core/migrations/0001_runbook_core.sql"
        ))
        .unwrap();
    connection.pragma_update(None, "user_version", 1).unwrap();
    drop(connection);

    Repository::open(&path).expect("schema one migrates to current schema");
    let connection = Connection::open(&path).unwrap();
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 12);
    let migration: String = connection
        .query_row(
            "SELECT name FROM schema_migrations WHERE version = 6",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(migration, "frozen disclosures and confirmed retention");
    let foreign_key_errors: u64 = connection
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(foreign_key_errors, 0);

    assert!(!include_str!("../../hermetic-ffi/Cargo.toml").contains("hermetic-engine"));
    assert!(!include_str!("../../hermetic-ffi/src/lib.rs").contains("OperatorIntent"));
}

#[test]
fn separate_approval_units_share_exact_shell_state_and_cwd() {
    let temporary = tempfile::tempdir().unwrap();
    let child = temporary.path().join("child");
    let markdown = format!(
        "```bash hermetic:step id=prepare\nexport STAGE03_VALUE=kept\nmkdir -p '{}'\ncd '{}'\n```\n\n```bash hermetic:step id=observe\ntest \"$STAGE03_VALUE\" = kept\ntest \"$PWD\" = '{}'\n```\n",
        child.display(),
        child.display(),
        child.display()
    );
    let fixture = Fixture::new(markdown.as_bytes());
    let mut settings = fixture.settings();
    settings.initial_cwd = temporary.path().to_str().unwrap().into();
    let mut engine = fixture.engine();
    let run = engine.prepare_run(&fixture.version_id, settings).unwrap();

    approve(&mut engine, &run.id, StepSelection::One("prepare".into()));
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
    });
    approve(&mut engine, &run.id, StepSelection::One("observe".into()));
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
    });

    let attempts = engine.list_attempts(&run.id).unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[1].outcome, Some(AttemptOutcome::Succeeded));
    assert_eq!(attempts[1].cwd_at_start.as_deref(), child.to_str());
}

#[test]
fn failure_pause_retry_uses_current_state_while_restart_is_fresh() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=stateful\ncount=${count:-0}\ncount=$((count + 1))\ntest \"$count\" -ge 2\n```\n",
    );
    let mut engine = fixture.engine();
    let first = prepare(&mut engine, &fixture);
    approve(&mut engine, &first.id, StepSelection::All);
    wait_for(&mut engine, &first.id, |run| {
        run.advancement == AdvancementState::PausedFailure
    });
    engine
        .apply(OperatorIntent::Retry {
            run_id: first.id.clone(),
            operator_id: "operator".into(),
            step_id: "stateful".into(),
        })
        .unwrap();
    wait_for(&mut engine, &first.id, |run| {
        run.advancement == AdvancementState::AwaitingApproval
    });
    let attempts = engine.list_attempts(&first.id).unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].outcome, Some(AttemptOutcome::Failed));
    assert_eq!(attempts[1].outcome, Some(AttemptOutcome::Succeeded));

    let restarted = prepare(&mut engine, &fixture);
    assert_ne!(first.id, restarted.id);
    approve(&mut engine, &restarted.id, StepSelection::All);
    wait_for(&mut engine, &restarted.id, |run| {
        run.advancement == AdvancementState::PausedFailure
    });
    assert_eq!(
        engine.list_attempts(&restarted.id).unwrap()[0].outcome,
        Some(AttemptOutcome::Failed)
    );
}

#[test]
fn skip_and_continue_are_separate_actions() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=fail\nfalse\n```\n```bash hermetic:step id=skip\nfalse\n```\n```bash hermetic:step id=after\ntrue\n```\n",
    );
    let mut engine = fixture.engine();
    let run = prepare(&mut engine, &fixture);
    approve(&mut engine, &run.id, StepSelection::All);
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::PausedFailure
            && state.controller_readiness == ControllerReadiness::Ready
    });
    engine
        .apply(OperatorIntent::Skip {
            run_id: run.id.clone(),
            step_id: "skip".into(),
        })
        .unwrap();
    assert_eq!(
        engine.get_run(&run.id).unwrap().advancement,
        AdvancementState::PausedFailure
    );
    engine
        .apply(OperatorIntent::Continue {
            run_id: run.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
    });
    let attempts = engine.list_attempts(&run.id).unwrap();
    assert_eq!(
        attempts
            .iter()
            .find(|attempt| attempt.step_id == "skip")
            .unwrap()
            .outcome,
        Some(AttemptOutcome::Skipped)
    );
    assert_eq!(
        attempts.last().unwrap().outcome,
        Some(AttemptOutcome::Succeeded)
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn manual_gate_records_interval_without_keystrokes_and_requires_resume() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=interactive\nIFS= read -r answer\ntest \"$answer\" = okay\n```\n",
    );
    let mut engine = fixture.engine();
    let run = prepare(&mut engine, &fixture);
    approve(&mut engine, &run.id, StepSelection::All);
    wait_for_attempt(&mut engine, &run.id, |state| {
        state == AttemptLifecycle::Running
    });
    engine
        .apply(OperatorIntent::HumanInput {
            run_id: run.id.clone(),
            bytes: b"blocked\n".to_vec(),
        })
        .unwrap();
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: true,
        })
        .unwrap();
    let written_before = engine
        .list_events(&run.id)
        .unwrap()
        .iter()
        .filter(|event| event.kind == "human_input_written")
        .count();
    engine
        .apply(OperatorIntent::HumanInput {
            run_id: run.id.clone(),
            bytes: b"okay\n".to_vec(),
        })
        .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        let state = engine.get_run(&run.id).unwrap();
        let ended = engine
            .list_attempts(&run.id)
            .unwrap()
            .last()
            .unwrap()
            .lifecycle
            == AttemptLifecycle::Ended;
        if state.advancement == AdvancementState::PausedManual && ended {
            break;
        }
        assert!(Instant::now() < deadline, "manual attempt did not complete");
    }
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: false,
        })
        .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        let written = engine
            .list_events(&run.id)
            .unwrap()
            .iter()
            .filter(|event| event.kind == "human_input_written")
            .count();
        if written > written_before {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "off-script command was not written"
        );
    }
    engine
        .apply(OperatorIntent::Resume {
            run_id: run.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
    });

    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: true,
        })
        .unwrap();
    let written_before_blocking_command = engine
        .list_events(&run.id)
        .unwrap()
        .iter()
        .filter(|event| event.kind == "human_input_written")
        .count();
    engine
        .apply(OperatorIntent::HumanInput {
            run_id: run.id.clone(),
            bytes: b"read ignored\n".to_vec(),
        })
        .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        let written = engine
            .list_events(&run.id)
            .unwrap()
            .iter()
            .filter(|event| event.kind == "human_input_written")
            .count();
        if written > written_before_blocking_command {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "off-script command was not written"
        );
    }
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: false,
        })
        .unwrap();
    assert!(
        engine
            .apply(OperatorIntent::Resume {
                run_id: run.id.clone(),
            })
            .is_err()
    );
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: true,
        })
        .unwrap();
    engine
        .apply(OperatorIntent::HumanInput {
            run_id: run.id.clone(),
            bytes: b"release\n".to_vec(),
        })
        .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        let written = engine
            .list_events(&run.id)
            .unwrap()
            .iter()
            .filter(|event| event.kind == "human_input_written")
            .count();
        if written > written_before_blocking_command + 1 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "interactive response was not written"
        );
    }
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: false,
        })
        .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        if engine
            .apply(OperatorIntent::Resume {
                run_id: run.id.clone(),
            })
            .is_ok()
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "shell readiness was not re-established"
        );
    }
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
    });
    let intervals = engine.list_manual_intervals(&run.id).unwrap();
    assert_eq!(intervals.len(), 3);
    assert!(
        intervals
            .iter()
            .all(|interval| interval.end_event_sequence.is_some())
    );
    let events = engine.list_events(&run.id).unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "human_input_rejected")
    );
    assert!(events.iter().any(|event| {
        event.kind == "human_input_written" && event.payload["raw_input_retained"] == false
    }));
    assert!(!serde_json::to_string(&events).unwrap().contains("okay"));
}

#[test]
fn cancellation_timeout_shell_exit_and_finish_remain_distinct() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=sleep\nsleep 30\n```\n```bash hermetic:step id=exit\nexit 23\n```\n",
    );
    let mut engine = fixture.engine();
    let cancelled = prepare(&mut engine, &fixture);
    approve(
        &mut engine,
        &cancelled.id,
        StepSelection::One("sleep".into()),
    );
    wait_for_attempt(&mut engine, &cancelled.id, |state| {
        state == AttemptLifecycle::Running
    });
    engine
        .apply(OperatorIntent::Cancel {
            run_id: cancelled.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &cancelled.id, |run| {
        run.advancement == AdvancementState::PausedUnknown
    });
    assert_eq!(
        engine.list_attempts(&cancelled.id).unwrap()[0].outcome,
        Some(AttemptOutcome::Cancelled)
    );
    engine
        .apply(OperatorIntent::Resume {
            run_id: cancelled.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &cancelled.id, |run| {
        run.advancement == AdvancementState::AwaitingApproval
    });
    engine
        .apply(OperatorIntent::Resize {
            run_id: cancelled.id.clone(),
            rows: 40,
            columns: 100,
        })
        .unwrap();
    engine
        .apply(OperatorIntent::ProtocolReply {
            run_id: cancelled.id.clone(),
            bytes: b"late".to_vec(),
        })
        .unwrap();
    engine
        .apply(OperatorIntent::Finish {
            run_id: cancelled.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &cancelled.id, |run| {
        run.lifecycle == RunLifecycle::Finished
    });

    let mut timed_settings = fixture.settings();
    timed_settings.timeout_ms = Some(50);
    let timed = engine
        .prepare_run(&fixture.version_id, timed_settings)
        .unwrap();
    approve(&mut engine, &timed.id, StepSelection::One("sleep".into()));
    wait_for(&mut engine, &timed.id, |run| {
        run.advancement == AdvancementState::PausedUnknown
    });
    assert_eq!(
        engine.list_attempts(&timed.id).unwrap()[0].outcome,
        Some(AttemptOutcome::TimedOut)
    );

    let exited = prepare(&mut engine, &fixture);
    approve(&mut engine, &exited.id, StepSelection::One("exit".into()));
    wait_for(&mut engine, &exited.id, |run| {
        run.lifecycle == RunLifecycle::Interrupted
    });
    let exited = engine.get_run(&exited.id).unwrap();
    assert_eq!(exited.shell_exit_status, Some(23));
    assert_eq!(
        engine.list_attempts(&exited.id).unwrap()[0].outcome,
        Some(AttemptOutcome::Unknown)
    );
}

#[test]
fn crash_windows_recover_unknown_without_automatic_replay() {
    let fixture = Fixture::new(b"```bash hermetic:step id=slow\nsleep 30\n```\n");

    let prepared_id = {
        let mut engine = fixture.engine();
        let run = prepare(&mut engine, &fixture);
        approve(&mut engine, &run.id, StepSelection::All);
        assert_eq!(
            engine.list_attempts(&run.id).unwrap()[0].lifecycle,
            AttemptLifecycle::Prepared
        );
        run.id
    };
    let reopened = fixture.engine();
    let attempt = &reopened.list_attempts(&prepared_id).unwrap()[0];
    assert_eq!(attempt.outcome, Some(AttemptOutcome::Unknown));
    assert_eq!(
        reopened.get_run(&prepared_id).unwrap().lifecycle,
        RunLifecycle::Interrupted
    );

    let dispatched_id = {
        let mut engine = fixture.engine();
        let run = prepare(&mut engine, &fixture);
        approve(&mut engine, &run.id, StepSelection::All);
        wait_for_attempt(&mut engine, &run.id, |state| {
            matches!(
                state,
                AttemptLifecycle::Dispatched | AttemptLifecycle::Running
            )
        });
        run.id
    };
    let reopened = fixture.engine();
    let attempts = reopened.list_attempts(&dispatched_id).unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].outcome, Some(AttemptOutcome::Unknown));
    assert_eq!(
        reopened.get_run(&dispatched_id).unwrap().advancement,
        AdvancementState::PausedUnknown
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn active_run_keeps_version_snapshot_and_independent_runs_do_not_cross_route() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=x\nIFS= read -r value\ntest \"$value\" = one\n```\n",
    );
    let mut engine = fixture.engine();
    let first = prepare(&mut engine, &fixture);

    let repository = Repository::open(&fixture.path).unwrap();
    let newer = repository
        .submit_version(&SubmitVersionRequest {
            project_id: fixture.project_id.clone(),
            session_id: fixture.session_id.clone(),
            target: SubmissionTarget::Update {
                runbook_id: fixture.runbook_id.clone(),
                expected_parent_version_id: fixture.version_id.clone(),
            },
            markdown:
                b"```bash hermetic:step id=x\nIFS= read -r value\ntest \"$value\" = two\n```\n"
                    .to_vec(),
            client_id: "test-agent".into(),
            idempotency_key: "newer".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Agent,
                client_id: Some("test-agent".into()),
                display_name: None,
            },
            revision_explanation: None,
            suggested_initial_cwd: None,
        })
        .unwrap()
        .receipt()
        .clone();
    assert_ne!(newer.version_id, fixture.version_id);
    let second = engine
        .prepare_run(&newer.version_id, fixture.settings())
        .unwrap();
    approve(&mut engine, &first.id, StepSelection::All);
    approve(&mut engine, &second.id, StepSelection::All);
    wait_for_attempt(&mut engine, &first.id, |state| {
        state == AttemptLifecycle::Running
    });
    wait_for_attempt(&mut engine, &second.id, |state| {
        state == AttemptLifecycle::Running
    });
    for (run_id, input) in [
        (&first.id, b"one\n".to_vec()),
        (&second.id, b"two\n".to_vec()),
    ] {
        engine
            .apply(OperatorIntent::SetManualInput {
                run_id: run_id.clone(),
                enabled: true,
            })
            .unwrap();
        engine
            .apply(OperatorIntent::HumanInput {
                run_id: run_id.clone(),
                bytes: input,
            })
            .unwrap();
    }

    for run_id in [&first.id, &second.id] {
        wait_for_attempt(&mut engine, run_id, |state| {
            state == AttemptLifecycle::Ended
        });
        engine
            .apply(OperatorIntent::SetManualInput {
                run_id: run_id.clone(),
                enabled: false,
            })
            .unwrap();
        engine
            .apply(OperatorIntent::Resume {
                run_id: run_id.clone(),
            })
            .unwrap();
        wait_for(&mut engine, run_id, |run| {
            run.advancement == AdvancementState::AwaitingApproval
        });
    }
    assert_eq!(
        engine.get_run(&first.id).unwrap().version_id,
        fixture.version_id
    );
    assert_eq!(
        engine.get_run(&second.id).unwrap().version_id,
        newer.version_id
    );
    assert_eq!(
        engine.list_attempts(&first.id).unwrap()[0].outcome,
        Some(AttemptOutcome::Succeeded)
    );
    assert_eq!(
        engine.list_attempts(&second.id).unwrap()[0].outcome,
        Some(AttemptOutcome::Succeeded)
    );
    assert_eq!(
        engine.list_attempts(&first.id).unwrap()[0].controller_attempt_id,
        engine.list_attempts(&second.id).unwrap()[0].controller_attempt_id,
        "correlation IDs are scoped by run and may overlap"
    );
    assert!(
        engine
            .list_events(&first.id)
            .unwrap()
            .iter()
            .all(|event| event.run_id == first.id)
    );
    assert!(
        engine
            .list_events(&second.id)
            .unwrap()
            .iter()
            .all(|event| event.run_id == second.id)
    );
}

#[test]
fn syntax_errors_and_production_settings_without_secure_entry_point_never_start_runs() {
    let fixture = Fixture::new(b"```bash hermetic:step id=bad\nif true; then\n```\n");
    let mut engine = fixture.engine();
    let error = engine
        .prepare_run(&fixture.version_id, fixture.settings())
        .expect_err("syntax error must block run preparation");
    assert!(error.to_string().contains("syntax validation"));

    let valid = Fixture::new(b"```bash hermetic:step id=ok\ntrue\n```\n");
    let mut engine = valid.engine();
    let mut settings = valid.settings();
    settings.synthetic_disposable = false;
    let error = engine
        .prepare_run(&valid.version_id, settings)
        .expect_err("production settings require the secure entry point");
    assert!(error.to_string().contains("secure engine entry point"));
}

#[test]
fn terminate_and_force_kill_are_explicit_and_never_success() {
    for force in [false, true] {
        let fixture = Fixture::new(b"```bash hermetic:step id=slow\nsleep 30\n```\n");
        let mut engine = fixture.engine();
        let run = prepare(&mut engine, &fixture);
        approve(&mut engine, &run.id, StepSelection::All);
        wait_for_attempt(&mut engine, &run.id, |state| {
            state == AttemptLifecycle::Running
        });
        let intent = if force {
            OperatorIntent::ForceKill {
                run_id: run.id.clone(),
            }
        } else {
            OperatorIntent::Terminate {
                run_id: run.id.clone(),
            }
        };
        engine.apply(intent).unwrap();
        wait_for(&mut engine, &run.id, |state| {
            state.lifecycle == RunLifecycle::Interrupted
                || state.advancement == AdvancementState::PausedFailure
                || state.advancement == AdvancementState::PausedUnknown
        });
        assert_ne!(
            engine.list_attempts(&run.id).unwrap()[0].outcome,
            Some(AttemptOutcome::Succeeded)
        );
    }
}

#[test]
fn idle_run_can_finish_after_failure_without_false_termination_events() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=failed\nfalse\n```\n```bash hermetic:step id=later\nprintf 'later\\n'\n```\n",
    );
    let mut engine = fixture.engine();
    let run = prepare(&mut engine, &fixture);
    approve(&mut engine, &run.id, StepSelection::All);
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::PausedFailure
    });
    let event_count = engine.list_events(&run.id).unwrap().len();
    for intent in [
        OperatorIntent::Terminate {
            run_id: run.id.clone(),
        },
        OperatorIntent::ForceKill {
            run_id: run.id.clone(),
        },
    ] {
        assert!(
            engine
                .apply(intent)
                .unwrap_err()
                .to_string()
                .contains("requires an active attempt")
        );
        assert_eq!(engine.list_events(&run.id).unwrap().len(), event_count);
    }
    engine
        .apply(OperatorIntent::Finish {
            run_id: run.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        state.lifecycle == RunLifecycle::Finished
    });
    assert_eq!(engine.list_attempts(&run.id).unwrap().len(), 1);
}
