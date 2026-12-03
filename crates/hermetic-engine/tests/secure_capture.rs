#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hermetic_core::model::{AuthorKind, AuthorMetadata, SubmissionTarget, SubmitVersionRequest};
use hermetic_core::repository::Repository;
use hermetic_engine::{
    AdvancementState, CaptureLimits, DEFAULT_ENVIRONMENT_NAME, EncryptedCaptureStore,
    EnvironmentEntry, EnvironmentService, EnvironmentValue, ExecutionEngine, FakeSecretStore,
    IntentResult, MASTER_KEY_ID, OperatorIntent, RunRecord, RunSettings, SecretStore,
    SecretStoreError, StepSelection,
};
use rusqlite::Connection;

const WAIT: Duration = Duration::from_secs(10);

struct Fixture {
    temporary: tempfile::TempDir,
    database: PathBuf,
    capture_root: PathBuf,
    project_id: String,
    version_id: String,
    secrets: Arc<FakeSecretStore>,
}

impl Fixture {
    fn new(markdown: &[u8]) -> Self {
        let temporary = tempfile::tempdir().unwrap();
        let database = temporary.path().join("hermetic.sqlite3");
        let capture_root = temporary.path().join("capture");
        let repository = Repository::open(&database).unwrap();
        let project = repository.create_project("Project").unwrap();
        let session = repository.create_session(&project.id, "Session").unwrap();
        let receipt = repository
            .submit_version(&SubmitVersionRequest {
                project_id: project.id.clone(),
                session_id: session.id,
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
            .unwrap()
            .receipt()
            .clone();
        let secrets = Arc::new(FakeSecretStore::new());
        EnvironmentService::initialize(&database, secrets.clone()).unwrap();
        Self {
            temporary,
            database,
            capture_root,
            project_id: project.id,
            version_id: receipt.version_id,
            secrets,
        }
    }

    fn settings(&self, revision_id: &str) -> RunSettings {
        let mut settings = RunSettings::synthetic(self.temporary.path().to_str().unwrap());
        settings.synthetic_disposable = false;
        settings.environment_revision_id = revision_id.into();
        settings
    }

    fn engine(&self) -> ExecutionEngine {
        ExecutionEngine::open_secure(&self.database, &self.capture_root, self.secrets.clone())
            .unwrap()
    }
}

fn wait_for(
    engine: &mut ExecutionEngine,
    run_id: &str,
    predicate: impl Fn(&RunRecord) -> bool,
) -> RunRecord {
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(20)).unwrap();
        let run = engine.get_run(run_id).unwrap();
        if predicate(&run) {
            return run;
        }
        assert!(Instant::now() < deadline, "timed out: {run:?}");
    }
}

fn approve_all(engine: &mut ExecutionEngine, run_id: &str) {
    assert!(matches!(
        engine
            .apply(OperatorIntent::Approve {
                run_id: run_id.into(),
                operator_id: "operator".into(),
                selection: StepSelection::All,
            })
            .unwrap(),
        IntentResult::Approval(_)
    ));
}

#[test]
fn retained_output_pages_reconstruct_capture_beyond_the_first_page() {
    let fixture = Fixture::new(b"```bash hermetic:step id=long\nprintf '%050000d' 0\n```\n");
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let (_, revision) = environments
        .create(&fixture.project_id, "No secrets", &[])
        .unwrap();
    drop(environments);
    let mut engine = fixture.engine();
    let run = engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision.id))
        .unwrap();
    approve_all(&mut engine, &run.id);
    wait_for(&mut engine, &run.id, |run| {
        run.advancement == AdvancementState::AwaitingApproval
    });
    let expected = engine.read_masked_transcript(&run.id).unwrap();
    assert!(expected.len() > 32 * 1024);
    let mut cursor = 0;
    let mut collected = Vec::new();
    loop {
        let (page, next, total) = engine.read_masked_transcript_page(&run.id, cursor).unwrap();
        assert!(next > cursor);
        assert_eq!(u64::try_from(expected.len()).unwrap(), total);
        collected.extend(page);
        cursor = next;
        if cursor == total {
            break;
        }
    }
    assert_eq!(collected, expected);
}

#[test]
fn default_environment_is_empty_revisioned_and_idempotent() {
    let fixture =
        Fixture::new(b"```bash hermetic:step id=plain\nprintf 'no variables required\\n'\n```\n");
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();

    environments.ensure_default(&fixture.project_id).unwrap();
    environments.ensure_default(&fixture.project_id).unwrap();

    let listed = environments.list(&fixture.project_id).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, DEFAULT_ENVIRONMENT_NAME);
    assert_eq!(
        environments
            .describe_for_operator_edit(&listed[0].current_revision_id)
            .unwrap()
            .len(),
        0
    );
    drop(environments);

    let mut engine = fixture.engine();
    let run = engine
        .prepare_run(
            &fixture.version_id,
            fixture.settings(&listed[0].current_revision_id),
        )
        .unwrap();
    assert_eq!(
        run.settings.environment_revision_id,
        listed[0].current_revision_id
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn immutable_environments_resolve_rotation_only_for_new_shells_and_capture_is_encrypted() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=show\nprintf '\\033[?1049h%s:%s\\033[?1049l' \"$MODE\" \"$TOKEN\"\n```\n",
    );
    let old_secret = b"stage04-sentinel-old";
    let new_secret = b"stage04-sentinel-new";
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let account = environments.store_secret(old_secret).unwrap();
    let (environment, revision_one) = environments
        .create(
            &fixture.project_id,
            "Development",
            &[
                EnvironmentEntry {
                    name: "MODE".into(),
                    value: EnvironmentValue::Literal {
                        value: b"one".to_vec(),
                    },
                },
                EnvironmentEntry {
                    name: "TOKEN".into(),
                    value: EnvironmentValue::SecureReference {
                        account: account.clone(),
                    },
                },
            ],
        )
        .unwrap();
    let edited_revision = environments
        .edit(
            &environment.id,
            &[
                EnvironmentEntry {
                    name: "MODE".into(),
                    value: EnvironmentValue::Literal {
                        value: b"two".to_vec(),
                    },
                },
                EnvironmentEntry {
                    name: "TOKEN".into(),
                    value: EnvironmentValue::SecureReference {
                        account: account.clone(),
                    },
                },
            ],
        )
        .unwrap();
    let (second_environment, revision_two) = environments
        .duplicate(&environment.id, "Production")
        .unwrap();
    assert_ne!(environment.id, second_environment.id);
    assert_eq!(edited_revision.revision, 2);
    assert_eq!(
        environments.discover(&revision_one.id).unwrap()[1].name,
        "TOKEN"
    );
    let edit_descriptors = environments
        .describe_for_operator_edit(&revision_one.id)
        .unwrap();
    assert_eq!(edit_descriptors[0].value_placeholder, "one");
    assert!(!edit_descriptors[0].secret_backed);
    assert_eq!(edit_descriptors[1].value_placeholder, "********");
    assert!(edit_descriptors[1].secret_backed);
    assert_ne!(edit_descriptors[1].value_placeholder.as_bytes(), old_secret);

    let preserved_revision = environments
        .edit_preserving(
            &environment.id,
            &[
                EnvironmentEntry {
                    name: "MODE".into(),
                    value: EnvironmentValue::Literal { value: Vec::new() },
                },
                EnvironmentEntry {
                    name: "TOKEN".into(),
                    value: EnvironmentValue::Literal { value: Vec::new() },
                },
            ],
            &["MODE".to_string(), "TOKEN".to_string()]
                .into_iter()
                .collect(),
        )
        .unwrap();
    let preserved_descriptors = environments
        .describe_for_operator_edit(&preserved_revision.id)
        .unwrap();
    assert_eq!(preserved_descriptors[0].value_placeholder, "two");
    assert_eq!(preserved_descriptors[1].value_placeholder, "********");
    drop(environments);

    let mut engine = fixture.engine();
    let first = engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision_one.id))
        .unwrap();
    approve_all(&mut engine, &first.id);
    wait_for(&mut engine, &first.id, |run| {
        run.advancement == AdvancementState::AwaitingApproval
    });
    let first_raw = engine.read_raw_transcript(&first.id).unwrap();
    let (tail, truncated) = engine
        .read_masked_transcript_tail(&first.id, 64 * 1024)
        .unwrap();
    assert!(!truncated);
    assert!(tail.contains("one:***"));
    assert!(!tail.contains("stage04-sentinel-old"));
    assert!(tail.contains("\\u{001B}"));
    assert!(
        first_raw
            .windows(b"one:stage04-sentinel-old".len())
            .any(|window| window == b"one:stage04-sentinel-old")
    );

    fixture.secrets.put(&account, new_secret).unwrap();
    let second = engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision_two.id))
        .unwrap();
    approve_all(&mut engine, &second.id);
    wait_for(&mut engine, &second.id, |run| {
        run.advancement == AdvancementState::AwaitingApproval
    });
    let second_raw = engine.read_raw_transcript(&second.id).unwrap();
    assert!(
        second_raw
            .windows(b"two:stage04-sentinel-new".len())
            .any(|window| window == b"two:stage04-sentinel-new")
    );
    assert!(
        first_raw
            .windows(old_secret.len())
            .any(|window| window == old_secret)
    );

    for path in files_below(fixture.temporary.path()) {
        let bytes = fs::read(&path).unwrap();
        assert!(
            !bytes
                .windows(old_secret.len())
                .any(|window| window == old_secret),
            "plaintext secret in {}",
            path.display()
        );
        assert!(
            !bytes
                .windows(new_secret.len())
                .any(|window| window == new_secret),
            "plaintext secret in {}",
            path.display()
        );
    }
}

#[test]
fn missing_or_denied_secure_store_values_fail_closed_before_shell_start() {
    let fixture = Fixture::new(b"```bash hermetic:step id=one\ntrue\n```\n");
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let missing = "hermetic.secret.missing".to_string();
    let (_, revision) = environments
        .create(
            &fixture.project_id,
            "Missing",
            &[EnvironmentEntry {
                name: "TOKEN".into(),
                value: EnvironmentValue::SecureReference {
                    account: missing.clone(),
                },
            }],
        )
        .unwrap();
    drop(environments);
    let mut engine = fixture.engine();
    let run = engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision.id))
        .unwrap();
    let error = engine
        .apply(OperatorIntent::Approve {
            run_id: run.id.clone(),
            operator_id: "operator".into(),
            selection: StepSelection::All,
        })
        .unwrap_err();
    assert!(error.to_string().contains("missing"));
    assert_eq!(engine.list_attempts(&run.id).unwrap().len(), 0);

    fixture.secrets.put(&missing, b"value").unwrap();
    fixture.secrets.deny(&missing);
    let error = engine
        .apply(OperatorIntent::Approve {
            run_id: run.id.clone(),
            operator_id: "operator".into(),
            selection: StepSelection::All,
        })
        .unwrap_err();
    assert!(error.to_string().contains("denied"));

    fixture.secrets.deny(MASTER_KEY_ID);
    let Err(open_error) = ExecutionEngine::open_secure(
        &fixture.database,
        &fixture.capture_root,
        fixture.secrets.clone(),
    ) else {
        panic!("denied master key must fail");
    };
    assert!(open_error.to_string().contains("denied"));
}

#[test]
fn capture_tampering_limits_faults_and_reconciliation_are_explicit() {
    let fixture = Fixture::new(b"```bash hermetic:step id=output\nprintf 'captured-output'\n```\n");
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let (_, revision) = environments
        .create(&fixture.project_id, "Empty", &[])
        .unwrap();
    drop(environments);
    let mut engine = fixture.engine();
    let run = engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision.id))
        .unwrap();
    approve_all(&mut engine, &run.id);
    wait_for(&mut engine, &run.id, |state| {
        state.advancement == AdvancementState::AwaitingApproval
    });

    let connection = Connection::open(&fixture.database).unwrap();
    let relative: String = connection
        .query_row(
            "SELECT relative_path FROM transcript_chunks WHERE run_id = ?1 ORDER BY chunk_sequence LIMIT 1",
            [&run.id],
            |row| row.get(0),
        )
        .unwrap();
    let chunk = fixture.capture_root.join(&relative);
    let mut bytes = fs::read(&chunk).unwrap();
    bytes[0] ^= 1;
    fs::write(&chunk, bytes).unwrap();
    assert!(
        engine
            .read_raw_transcript(&run.id)
            .unwrap_err()
            .to_string()
            .contains("authentication")
    );

    fs::remove_file(&chunk).unwrap();
    let orphan_dir = fixture.capture_root.join("orphan-run");
    fs::create_dir_all(&orphan_dir).unwrap();
    fs::write(orphan_dir.join("dangling.hcap"), b"ciphertext").unwrap();
    fs::write(orphan_dir.join("interrupted.tmp"), b"partial").unwrap();
    drop(engine);
    let mut capture = EncryptedCaptureStore::open(
        &fixture.database,
        &fixture.capture_root,
        fixture.secrets.clone(),
        CaptureLimits::default(),
    )
    .unwrap();
    let report = capture.reconcile().unwrap();
    assert_eq!(report.orphan_files_removed, 1);
    assert_eq!(report.temporary_files_removed, 1);
    assert_eq!(report.runs_marked_incomplete, 1);
    let state: String = connection
        .query_row(
            "SELECT capture_state FROM runs WHERE id = ?1",
            [&run.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "incomplete");
}

#[test]
fn reserved_names_and_deletion_reference_checks_hold() {
    let fixture = Fixture::new(b"```bash hermetic:step id=one\ntrue\n```\n");
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let error = environments
        .create(
            &fixture.project_id,
            "Unsafe",
            &[EnvironmentEntry {
                name: "BASH_ENV".into(),
                value: EnvironmentValue::Literal {
                    value: b"ignored".to_vec(),
                },
            }],
        )
        .unwrap_err();
    assert!(error.to_string().contains("reserved"));
    let (environment, revision) = environments
        .create(&fixture.project_id, "Used", &[])
        .unwrap();
    let (unused, _) = environments
        .duplicate(&environment.id, "Unused copy")
        .unwrap();
    let unused_confirmation = environments.plan_delete(&unused.id).unwrap();
    assert_eq!(unused_confirmation.reference_count(), 0);
    environments.confirm_delete(&unused_confirmation).unwrap();
    drop(environments);
    let mut engine = fixture.engine();
    engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision.id))
        .unwrap();
    drop(engine);
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let confirmation = environments.plan_delete(&environment.id).unwrap();
    assert_eq!(confirmation.reference_count(), 1);
    assert!(
        environments
            .confirm_delete(&confirmation)
            .unwrap_err()
            .to_string()
            .contains("run references")
    );
}

fn files_below(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                directories.push(entry.path());
            } else if entry.file_type().unwrap().is_file() {
                files.push(entry.path());
            }
        }
    }
    files
}

#[test]
fn fake_store_distinguishes_missing_denied_and_unavailable() {
    let store = FakeSecretStore::new();
    assert_eq!(store.get("absent").unwrap_err(), SecretStoreError::Missing);
    store.put("item", b"value").unwrap();
    store.deny("item");
    assert_eq!(store.get("item").unwrap_err(), SecretStoreError::Denied);
    store.set_unavailable(true);
    assert_eq!(
        store.get("anything").unwrap_err(),
        SecretStoreError::Unavailable
    );
}

#[test]
fn sustained_capture_is_ordered_and_memory_and_io_faults_are_bounded() {
    let fixture = Fixture::new(b"```bash hermetic:step id=one\ntrue\n```\n");
    let mut engine = ExecutionEngine::open(&fixture.database).unwrap();
    let synthetic = engine
        .prepare_run(
            &fixture.version_id,
            RunSettings::synthetic(fixture.temporary.path().to_str().unwrap()),
        )
        .unwrap();
    let faulted = engine
        .prepare_run(
            &fixture.version_id,
            RunSettings::synthetic(fixture.temporary.path().to_str().unwrap()),
        )
        .unwrap();
    drop(engine);

    let limits = CaptureLimits {
        maximum_chunk_bytes: 4096,
        maximum_run_bytes: 128 * 4096,
    };
    let mut capture = EncryptedCaptureStore::open(
        &fixture.database,
        &fixture.capture_root,
        fixture.secrets.clone(),
        limits,
    )
    .unwrap();
    let mut handle = capture.start(&synthetic.id).unwrap();
    assert_eq!(handle.queued_memory_bound(), 4096);
    for sequence in 0_u32..128 {
        let mut block = vec![0_u8; 4096];
        block[..4].copy_from_slice(&sequence.to_be_bytes());
        capture.append(&mut handle, &block).unwrap();
    }
    assert!(
        capture
            .append(&mut handle, b"over-limit")
            .unwrap_err()
            .to_string()
            .contains("limit")
    );
    let raw = capture.read_raw_operator(&synthetic.id).unwrap();
    assert_eq!(raw.len(), 128 * 4096);
    let (tail, truncated) = capture.read_raw_tail_operator(&synthetic.id, 4097).unwrap();
    assert!(truncated);
    assert_eq!(&*tail, &raw[raw.len() - 4097..]);
    let (middle, total) = capture
        .read_raw_range_operator(&synthetic.id, 4095, 8194)
        .unwrap();
    assert_eq!(total, raw.len() as u64);
    assert_eq!(&*middle, &raw[4095..4095 + 8194]);
    assert!(
        capture
            .read_raw_range_operator(&synthetic.id, total + 1, 4096)
            .is_err()
    );
    for sequence in 0_u32..128 {
        let start = sequence as usize * 4096;
        assert_eq!(&raw[start..start + 4], &sequence.to_be_bytes());
    }

    let mut fault_handle = capture.start(&faulted.id).unwrap();
    let fault_directory = fixture.capture_root.join(&faulted.id);
    fs::remove_dir(&fault_directory).unwrap();
    fs::write(&fault_directory, b"not a directory").unwrap();
    assert!(capture.append(&mut fault_handle, b"cannot-write").is_err());
}

#[test]
fn capture_failure_pauses_new_dispatch_without_claiming_the_active_job_stopped() {
    let fixture = Fixture::new(
        b"```bash hermetic:step id=stream\nprintf 'before-fault\\n'\nsleep 1\nprintf 'after-fault\\n'\n```\n",
    );
    let mut environments =
        EnvironmentService::open(&fixture.database, fixture.secrets.clone()).unwrap();
    let (_, revision) = environments
        .create(&fixture.project_id, "Capture fault", &[])
        .unwrap();
    drop(environments);
    let mut engine = fixture.engine();
    let run = engine
        .prepare_run(&fixture.version_id, fixture.settings(&revision.id))
        .unwrap();
    approve_all(&mut engine, &run.id);
    let deadline = Instant::now() + WAIT;
    loop {
        engine.poll(Duration::from_millis(10)).unwrap();
        if engine
            .list_attempts(&run.id)
            .unwrap()
            .last()
            .is_some_and(|attempt| attempt.lifecycle == hermetic_engine::AttemptLifecycle::Running)
        {
            break;
        }
        assert!(Instant::now() < deadline);
    }

    let run_directory = fixture.capture_root.join(&run.id);
    fs::rename(
        &run_directory,
        fixture.capture_root.join("detached-capture"),
    )
    .unwrap();
    fs::write(&run_directory, b"writer fault").unwrap();
    let failed = wait_for(&mut engine, &run.id, |state| {
        state.capture_state == hermetic_engine::CaptureState::Failed
            && state.advancement == AdvancementState::PausedStorage
    });
    let blocked = engine
        .apply(OperatorIntent::Approve {
            run_id: run.id,
            operator_id: "operator".into(),
            selection: StepSelection::All,
        })
        .unwrap_err();
    assert!(blocked.to_string().contains("approval"));
    assert!(engine.list_events(&failed.id).unwrap().iter().any(|event| {
        event.kind == "capture_failed" && event.payload["active_job_may_still_be_running"] == true
    }));
}
