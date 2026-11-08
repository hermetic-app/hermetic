#![cfg(target_os = "macos")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use hermetic_agent::{AgentCommand, AgentService, DiffView};
use hermetic_core::repository::Repository;
use hermetic_engine::{
    AdvancementState, AttemptDisclosureSelection, AttemptLifecycle, AttemptOutcome,
    CleanupItemRequest, CleanupMode, CleanupRequest, DisclosureRequest, EnvironmentEntry,
    EnvironmentService, EnvironmentValue, ExecutionEngine, FakeSecretStore, OperatorIntent,
    ResultService, RunLifecycle, RunSettings, StepSelection,
};

const WAIT: Duration = Duration::from_secs(10);

fn wait_for(
    engine: &mut ExecutionEngine,
    run_id: &str,
    predicate: impl Fn(&ExecutionEngine) -> bool,
) {
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        if predicate(engine) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for run {run_id}"
        );
    }
}

fn approve(engine: &mut ExecutionEngine, run_id: &str, selection: StepSelection) {
    engine
        .apply(OperatorIntent::Approve {
            run_id: run_id.into(),
            operator_id: "release-operator".into(),
            selection,
        })
        .unwrap();
}

fn selection(attempt_id: &str) -> AttemptDisclosureSelection {
    AttemptDisclosureSelection {
        attempt_id: attempt_id.into(),
        relative_byte_start: None,
        relative_byte_end: None,
        include_status_summary: true,
        include_manual_intervals: true,
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn representative_agent_to_cleanup_release_flow() {
    let started = Instant::now();
    let temporary = tempfile::Builder::new()
        .prefix("hermetic-release-flow-")
        .tempdir_in("/private/tmp")
        .unwrap();
    let database = temporary.path().join("hermetic.sqlite3");
    let capture_root = temporary.path().join("captures");
    Repository::open(&database).unwrap();

    let agent = AgentService::open(&database).unwrap();
    let pairing = agent.pair_client("release client", &[]).unwrap();
    let credential = pairing.credential.as_str();
    let project = agent
        .handle(
            credential,
            AgentCommand::CreateProject {
                name: "Release validation".into(),
                idempotency_key: "release-project".into(),
            },
        )
        .unwrap();
    let project_id = project["project_id"].as_str().unwrap();
    let session = agent
        .handle(
            credential,
            AgentCommand::CreateSession {
                project_id: project_id.into(),
                title: "End to end".into(),
                idempotency_key: "release-session".into(),
            },
        )
        .unwrap();
    let session_id = session["session_id"].as_str().unwrap();
    let first_markdown = "# Release flow\n\n```bash hermetic:step id=setup\nexport RELEASE_STATE=preserved\ncd /tmp\nprintf 'setup:%s\\n' \"$RELEASE_MODE\"\n```\n\n```bash hermetic:step id=interactive\nIFS= read -r RELEASE_MANUAL\nexport RELEASE_MANUAL\ntest \"$RELEASE_MANUAL\" = approved-input\n```\n\n```bash hermetic:step id=retry\nrelease_count=${release_count:-0}\nrelease_count=$((release_count + 1))\ntest \"$release_count\" -ge 2\n```\n\n```bash hermetic:step id=verify\ntest \"$RELEASE_STATE\" = preserved\ntest \"$RELEASE_MANUAL\" = approved-input\ntest \"$PWD\" = /tmp\nprintf 'verified\\n'\n```\n";
    let first = agent
        .handle(
            credential,
            AgentCommand::SubmitRunbook {
                project_id: project_id.into(),
                session_id: session_id.into(),
                markdown: first_markdown.into(),
                idempotency_key: "release-v1".into(),
                title: Some("Release flow".into()),
                runbook_id: None,
                expected_parent_version_id: None,
                revision_explanation: Some("Initial representative flow".into()),
                suggested_initial_cwd: None,
            },
        )
        .unwrap();
    let runbook_id = first["runbook_id"].as_str().unwrap();
    let first_version = first["version_id"].as_str().unwrap();
    let second_markdown = first_markdown.replace(
        "# Release flow",
        "# Release flow\n\nReviewed prose revision.",
    );
    let second = agent
        .handle(
            credential,
            AgentCommand::SubmitRunbook {
                project_id: project_id.into(),
                session_id: session_id.into(),
                markdown: second_markdown,
                idempotency_key: "release-v2".into(),
                title: None,
                runbook_id: Some(runbook_id.into()),
                expected_parent_version_id: Some(first_version.into()),
                revision_explanation: Some("Prose-only review revision".into()),
                suggested_initial_cwd: None,
            },
        )
        .unwrap();
    let second_version = second["version_id"].as_str().unwrap();
    let document_diff = agent
        .handle(
            credential,
            AgentCommand::CompareVersions {
                runbook_id: runbook_id.into(),
                before_version_id: first_version.into(),
                after_version_id: second_version.into(),
                view: DiffView::Document,
            },
        )
        .unwrap();
    let command_diff = agent
        .handle(
            credential,
            AgentCommand::CompareVersions {
                runbook_id: runbook_id.into(),
                before_version_id: first_version.into(),
                after_version_id: second_version.into(),
                view: DiffView::Commands,
            },
        )
        .unwrap();
    assert_ne!(document_diff, command_diff);

    let secrets = Arc::new(FakeSecretStore::new());
    EnvironmentService::initialize(&database, secrets.clone()).unwrap();
    let mut environments = EnvironmentService::open(&database, secrets.clone()).unwrap();
    let (_, revision) = environments
        .create(
            project_id,
            "Release environment",
            &[EnvironmentEntry {
                name: "RELEASE_MODE".into(),
                value: EnvironmentValue::Literal {
                    value: b"candidate".to_vec(),
                },
            }],
        )
        .unwrap();
    drop(environments);

    let mut engine =
        ExecutionEngine::open_secure(&database, &capture_root, secrets.clone()).unwrap();
    engine
        .mark_reviewed(second_version, "release-operator")
        .unwrap();
    let mut settings = RunSettings::synthetic(temporary.path().to_str().unwrap());
    settings.synthetic_disposable = false;
    settings.environment_revision_id = revision.id;
    let run = engine.prepare_run(second_version, settings).unwrap();

    approve(&mut engine, &run.id, StepSelection::One("setup".into()));
    wait_for(&mut engine, &run.id, |state| {
        state.get_run(&run.id).unwrap().advancement == AdvancementState::AwaitingApproval
    });
    approve(
        &mut engine,
        &run.id,
        StepSelection::Selected(vec!["interactive".into()]),
    );
    wait_for(&mut engine, &run.id, |state| {
        state
            .list_attempts(&run.id)
            .unwrap()
            .last()
            .unwrap()
            .lifecycle
            == AttemptLifecycle::Running
    });
    engine
        .apply(OperatorIntent::HumanInput {
            run_id: run.id.clone(),
            bytes: b"blocked-input\n".to_vec(),
        })
        .unwrap();
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: true,
        })
        .unwrap();
    engine
        .apply(OperatorIntent::HumanInput {
            run_id: run.id.clone(),
            bytes: b"approved-input\n".to_vec(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        let current = state.get_run(&run.id).unwrap();
        current.advancement == AdvancementState::PausedManual
            && state
                .list_attempts(&run.id)
                .unwrap()
                .last()
                .unwrap()
                .lifecycle
                == AttemptLifecycle::Ended
    });
    engine
        .apply(OperatorIntent::SetManualInput {
            run_id: run.id.clone(),
            enabled: false,
        })
        .unwrap();
    engine
        .apply(OperatorIntent::Resume {
            run_id: run.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        state.get_run(&run.id).unwrap().advancement == AdvancementState::AwaitingApproval
    });

    approve(&mut engine, &run.id, StepSelection::One("retry".into()));
    wait_for(&mut engine, &run.id, |state| {
        state.get_run(&run.id).unwrap().advancement == AdvancementState::PausedFailure
    });
    engine
        .apply(OperatorIntent::Retry {
            run_id: run.id.clone(),
            operator_id: "release-operator".into(),
            step_id: "retry".into(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        state.get_run(&run.id).unwrap().advancement == AdvancementState::AwaitingApproval
    });
    approve(&mut engine, &run.id, StepSelection::One("verify".into()));
    wait_for(&mut engine, &run.id, |state| {
        state.get_run(&run.id).unwrap().advancement == AdvancementState::AwaitingApproval
    });
    engine
        .apply(OperatorIntent::Finish {
            run_id: run.id.clone(),
        })
        .unwrap();
    wait_for(&mut engine, &run.id, |state| {
        state.get_run(&run.id).unwrap().lifecycle == RunLifecycle::Finished
    });

    let attempts = engine.list_attempts(&run.id).unwrap();
    assert_eq!(attempts.len(), 5);
    assert_eq!(attempts[2].outcome, Some(AttemptOutcome::Failed));
    assert_eq!(attempts[3].outcome, Some(AttemptOutcome::Succeeded));
    assert_eq!(attempts[4].outcome, Some(AttemptOutcome::Succeeded));
    assert_eq!(engine.list_manual_intervals(&run.id).unwrap().len(), 1);

    let withheld = agent
        .handle(
            credential,
            AgentCommand::GetRunResults {
                run_id: run.id.clone(),
                disclosure_id: "not-released".into(),
                cursor: None,
            },
        )
        .unwrap_err();
    assert_eq!(withheld.failure().code, "results_withheld");

    let results = ResultService::open(&database, &capture_root, secrets).unwrap();
    let disclosure_request = DisclosureRequest {
        client_id: pairing.client.id,
        run_id: run.id.clone(),
        selections: attempts
            .iter()
            .map(|attempt| selection(&attempt.id))
            .collect(),
    };
    let preview = results.preview_disclosure(&disclosure_request).unwrap();
    assert_eq!(preview.kind, "bundle");
    let disclosure = results
        .release_disclosure(&disclosure_request, &preview.preview_digest)
        .unwrap();
    let released = agent
        .handle(
            credential,
            AgentCommand::GetRunResults {
                run_id: run.id.clone(),
                disclosure_id: disclosure.id.clone(),
                cursor: None,
            },
        )
        .unwrap();
    assert_eq!(released["fixed_snapshot"], true);

    let cleanup = CleanupRequest {
        items: vec![CleanupItemRequest {
            run_id: run.id.clone(),
            mode: CleanupMode::OutputOnly,
            delete_disclosures: true,
        }],
    };
    let plan = results.plan_cleanup(&cleanup).unwrap();
    let job = results
        .confirm_cleanup(&cleanup, &plan.plan_digest)
        .unwrap();
    assert_eq!(job.state, "completed");
    let deleted = agent
        .handle(
            credential,
            AgentCommand::GetRunResults {
                run_id: run.id,
                disclosure_id: disclosure.id,
                cursor: None,
            },
        )
        .unwrap_err();
    assert_eq!(deleted.failure().code, "content_deleted");
    eprintln!(
        "release representative flow elapsed_ms={}",
        started.elapsed().as_millis()
    );
}

#[test]
fn four_independent_runs_keep_output_and_resources_isolated() {
    let started = Instant::now();
    let temporary = tempfile::Builder::new()
        .prefix("hermetic-four-runs-")
        .tempdir_in("/private/tmp")
        .unwrap();
    let database = temporary.path().join("hermetic.sqlite3");
    let capture_root = temporary.path().join("captures");
    let repository = Repository::open(&database).unwrap();
    let project = repository.create_project("Four runs").unwrap();
    let session = repository.create_session(&project.id, "Isolation").unwrap();
    let version = repository
        .submit_version(&hermetic_core::model::SubmitVersionRequest {
            project_id: project.id.clone(),
            session_id: session.id,
            target: hermetic_core::model::SubmissionTarget::New {
                title: "Isolation".into(),
            },
            markdown: b"```bash hermetic:step id=slot\nprintf 'slot=%s\\n' \"$RUN_SLOT\"\nsleep 0.1\n```\n".to_vec(),
            client_id: "release-fixture".into(),
            idempotency_key: "four-runs".into(),
            author: hermetic_core::model::AuthorMetadata {
                kind: hermetic_core::model::AuthorKind::Import,
                client_id: None,
                display_name: None,
            },
            revision_explanation: None,
            suggested_initial_cwd: None,
        })
        .unwrap()
        .receipt()
        .clone();
    let secrets = Arc::new(FakeSecretStore::new());
    EnvironmentService::initialize(&database, secrets.clone()).unwrap();
    let mut environments = EnvironmentService::open(&database, secrets.clone()).unwrap();
    let mut revisions = Vec::new();
    for slot in 1..=4 {
        let (_, revision) = environments
            .create(
                &project.id,
                &format!("Slot {slot}"),
                &[EnvironmentEntry {
                    name: "RUN_SLOT".into(),
                    value: EnvironmentValue::Literal {
                        value: slot.to_string().into_bytes(),
                    },
                }],
            )
            .unwrap();
        revisions.push(revision.id);
    }
    drop(environments);
    let mut engine = ExecutionEngine::open_secure(&database, &capture_root, secrets).unwrap();
    let mut run_ids = Vec::new();
    for revision in revisions {
        let mut settings = RunSettings::synthetic(temporary.path().to_str().unwrap());
        settings.synthetic_disposable = false;
        settings.environment_revision_id = revision;
        let run = engine.prepare_run(&version.version_id, settings).unwrap();
        approve(&mut engine, &run.id, StepSelection::All);
        run_ids.push(run.id);
    }
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        if run_ids.iter().all(|run_id| {
            engine.get_run(run_id).unwrap().advancement == AdvancementState::AwaitingApproval
        }) {
            break;
        }
        assert!(Instant::now() < deadline, "four runs did not complete");
    }
    for (index, run_id) in run_ids.iter().enumerate() {
        let transcript = engine.read_raw_transcript(run_id).unwrap();
        let expected = format!("slot={}", index + 1);
        assert!(
            String::from_utf8_lossy(&transcript).contains(&expected),
            "run {run_id} did not contain {expected}"
        );
        for other in 1..=4 {
            if other != index + 1 {
                assert!(!String::from_utf8_lossy(&transcript).contains(&format!("slot={other}")));
            }
        }
        assert_eq!(engine.list_attempts(run_id).unwrap().len(), 1);
        assert_eq!(
            engine.list_attempts(run_id).unwrap()[0].outcome,
            Some(AttemptOutcome::Succeeded)
        );
    }
    eprintln!(
        "release four-run isolation elapsed_ms={} runs=4",
        started.elapsed().as_millis()
    );
}
