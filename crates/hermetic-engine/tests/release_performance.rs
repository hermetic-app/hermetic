#![cfg(target_os = "macos")]

use std::fmt::Write;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use hermetic_core::diff::{ComparisonScope, compare_versions};
use hermetic_core::model::{
    AuthorKind, AuthorMetadata, ParseLimits, SubmissionTarget, SubmitVersionRequest,
};
use hermetic_core::parser::parse_runbook;
use hermetic_core::repository::Repository;
use hermetic_engine::{
    CaptureLimits, EncryptedCaptureStore, EnvironmentService, ExecutionEngine, FakeSecretStore,
    RunSettings,
};
use rusqlite::Connection;

const MIB: usize = 1024 * 1024;

fn maximum_document(reverse: bool) -> Vec<u8> {
    let mut document = String::from("# Maximum document\n\n");
    let steps: Box<dyn Iterator<Item = usize>> = if reverse {
        Box::new((0..500).rev())
    } else {
        Box::new(0..500)
    };
    for step in steps {
        write!(
            document,
            "```bash hermetic:step id=step-{step:03}\nprintf 'step-{step:03}\\n'\n```\n\n"
        )
        .unwrap();
    }
    document.push_str("Release performance padding:\n");
    let maximum = ParseLimits::default().max_source_bytes;
    assert!(document.len() < maximum);
    document.extend(std::iter::repeat_n('p', maximum - document.len()));
    document.into_bytes()
}

#[test]
#[ignore = "Stage 08 measured workload; run explicitly in release mode"]
fn maximum_document_and_five_hundred_step_diff_measurement() {
    let before_source = maximum_document(false);
    let after_source = maximum_document(true);
    let parse_started = Instant::now();
    let before_parsed = parse_runbook(&before_source, ParseLimits::default()).unwrap();
    let after_parsed = parse_runbook(&after_source, ParseLimits::default()).unwrap();
    let parse_elapsed = parse_started.elapsed();
    assert_eq!(before_parsed.steps.len(), 500);
    assert_eq!(after_parsed.steps.len(), 500);

    let temporary = tempfile::tempdir().unwrap();
    let database = temporary.path().join("performance.sqlite3");
    let repository = Repository::open(&database).unwrap();
    let project = repository.create_project("Performance").unwrap();
    let session = repository
        .create_session(&project.id, "Maximum diff")
        .unwrap();
    let before = repository
        .submit_version(&SubmitVersionRequest {
            project_id: project.id.clone(),
            session_id: session.id.clone(),
            target: SubmissionTarget::New {
                title: "Maximum diff".into(),
            },
            markdown: before_source,
            client_id: "release-performance".into(),
            idempotency_key: "before".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Import,
                client_id: None,
                display_name: None,
            },
            revision_explanation: None,
            suggested_initial_cwd: None,
        })
        .unwrap()
        .receipt()
        .clone();
    let after = repository
        .submit_version(&SubmitVersionRequest {
            project_id: project.id,
            session_id: session.id,
            target: SubmissionTarget::Update {
                runbook_id: before.runbook_id.clone(),
                expected_parent_version_id: before.version_id.clone(),
            },
            markdown: after_source,
            client_id: "release-performance".into(),
            idempotency_key: "after".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Import,
                client_id: None,
                display_name: None,
            },
            revision_explanation: None,
            suggested_initial_cwd: None,
        })
        .unwrap()
        .receipt()
        .clone();
    let before_version = repository.load_version(&before.version_id).unwrap();
    let after_version = repository.load_version(&after.version_id).unwrap();
    let diff_started = Instant::now();
    let comparison = compare_versions(
        &before_version,
        &after_version,
        ComparisonScope::SameRunbook,
    )
    .unwrap();
    let diff_elapsed = diff_started.elapsed();
    assert_eq!(comparison.steps.len(), 500);
    assert!(comparison.steps.iter().all(|step| step.reordered));
    eprintln!(
        "release maximum document bytes={} steps=500 parse_pair_ms={} diff_ms={}",
        ParseLimits::default().max_source_bytes,
        parse_elapsed.as_millis(),
        diff_elapsed.as_millis()
    );
}

#[test]
#[ignore = "Stage 08 60-second sustained capture measurement; run explicitly"]
fn sustained_ten_mib_per_second_capture_measurement() {
    let temporary = tempfile::Builder::new()
        .prefix("hermetic-release-throughput-")
        .tempdir_in("/private/tmp")
        .unwrap();
    let database = temporary.path().join("performance.sqlite3");
    let capture_root = temporary.path().join("captures");
    let repository = Repository::open(&database).unwrap();
    let project = repository.create_project("Performance").unwrap();
    let session = repository.create_session(&project.id, "Capture").unwrap();
    let version = repository
        .submit_version(&SubmitVersionRequest {
            project_id: project.id,
            session_id: session.id,
            target: SubmissionTarget::New {
                title: "Capture".into(),
            },
            markdown: b"```bash hermetic:step id=capture\ntrue\n```\n".to_vec(),
            client_id: "release-performance".into(),
            idempotency_key: "capture".into(),
            author: AuthorMetadata {
                kind: AuthorKind::Import,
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
    let mut engine = ExecutionEngine::open(&database).unwrap();
    let run = engine
        .prepare_run(
            &version.version_id,
            RunSettings::synthetic(temporary.path().to_str().unwrap()),
        )
        .unwrap();
    drop(engine);

    let chunk_bytes = 256 * 1024;
    let chunks_per_second = (10 * MIB) / chunk_bytes;
    let seconds = 60;
    let total_chunks = chunks_per_second * seconds;
    let total_bytes = total_chunks * chunk_bytes;
    let mut capture = EncryptedCaptureStore::open(
        &database,
        &capture_root,
        secrets,
        CaptureLimits {
            maximum_chunk_bytes: chunk_bytes,
            maximum_run_bytes: (total_bytes + chunk_bytes) as u64,
        },
    )
    .unwrap();
    let mut handle = capture.start(&run.id).unwrap();
    let chunk = vec![b'x'; chunk_bytes];
    let started = Instant::now();
    for second in 0..seconds {
        for _ in 0..chunks_per_second {
            capture.append(&mut handle, &chunk).unwrap();
        }
        let target = Duration::from_secs((second + 1) as u64);
        if let Some(remaining) = target.checked_sub(started.elapsed()) {
            thread::sleep(remaining);
        }
    }
    let elapsed = started.elapsed();
    let connection = Connection::open(&database).unwrap();
    let (chunks, bytes): (u64, u64) = connection
        .query_row(
            "SELECT count(*), COALESCE(sum(plaintext_bytes), 0) FROM transcript_chunks WHERE run_id = ?1",
            [&run.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(chunks, u64::try_from(total_chunks).unwrap());
    assert_eq!(bytes, u64::try_from(total_bytes).unwrap());
    let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap();
    let hundredths_mib_per_second = (bytes / u64::try_from(MIB).unwrap()) * 100_000 / elapsed_ms;
    eprintln!(
        "release sustained capture bytes={bytes} chunks={chunks} elapsed_ms={elapsed_ms} observed_mib_per_second={}.{:02}",
        hundredths_mib_per_second / 100,
        hundredths_mib_per_second % 100
    );
}
