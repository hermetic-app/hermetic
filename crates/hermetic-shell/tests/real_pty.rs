#![cfg(any(target_os = "macos", target_os = "linux"))]

use hermetic_shell::{ControllerError, Event, ShellContext, ShellController, UnknownReason};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(10);

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/shell")
        .join(relative)
}

fn wait_ready(controller: &ShellController) {
    wait_for(controller, |event| matches!(event, Event::Ready { .. }));
}

fn wait_for<F>(controller: &ShellController, predicate: F) -> Event
where
    F: Fn(&Event) -> bool,
{
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let event = controller
            .recv_timeout(remaining)
            .expect("expected controller event");
        if predicate(&event) {
            return event;
        }
    }
}

fn dispatch_file(controller: &ShellController, path: &Path) -> (u64, i32) {
    let attempt = controller.dispatch(&fs::read(path).unwrap()).unwrap();
    let event = wait_for(
        controller,
        |event| matches!(event, Event::AttemptCompleted { attempt_id, .. } if *attempt_id == attempt),
    );
    let Event::AttemptCompleted { status, .. } = event else {
        unreachable!()
    };
    (attempt, status)
}

fn assert_no_outcome(controller: &ShellController, attempt_id: u64, duration: Duration) {
    let deadline = Instant::now() + duration;
    while let Ok(event) =
        controller.recv_timeout(deadline.saturating_duration_since(Instant::now()))
    {
        assert!(
            !matches!(event, Event::AttemptCompleted { attempt_id: observed, .. } | Event::AttemptUnknown { attempt_id: observed, .. } if observed == attempt_id)
        );
        if Instant::now() >= deadline {
            break;
        }
    }
}

#[test]
fn twenty_six_exact_blocks_preserve_state_and_pause_on_failure() {
    let controller = ShellController::spawn().unwrap();
    assert!(matches!(
        controller.dispatch(b"true\n"),
        Err(ControllerError::NotReady)
    ));
    wait_ready(&controller);
    let mut paths: Vec<_> = fs::read_dir(fixture("representative"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    assert!(paths.len() >= 20);
    let expected_nonzero = [
        ("14-pipeline-pipefail.bash", 1),
        ("17-final-failure.bash", 1),
        ("18-top-level-return.bash", 7),
    ];
    for path in paths {
        let (_, status) = dispatch_file(&controller, &path);
        let name = path.file_name().unwrap().to_str().unwrap();
        let expected = expected_nonzero
            .iter()
            .find(|(fixture, _)| *fixture == name)
            .map_or(0, |(_, status)| *status);
        assert_eq!(status, expected, "unexpected status for {name}");
        if status != 0 {
            assert!(matches!(
                controller.dispatch(b"true\n"),
                Err(ControllerError::NotReady)
            ));
            controller.resume_automation().unwrap();
            wait_for(&controller, |event| {
                matches!(event, Event::AdvancementResumed)
            });
        }
    }
}

#[test]
fn separate_runs_do_not_share_shell_state() {
    let first = ShellController::spawn().unwrap();
    let second = ShellController::spawn().unwrap();
    wait_ready(&first);
    wait_ready(&second);
    assert_eq!(
        dispatch_file(&first, &fixture("representative/01-export.bash")).1,
        0
    );
    let (_, status) = dispatch_file(&second, &fixture("representative/02-export-observe.bash"));
    assert_ne!(status, 0);
}

#[test]
fn disabled_human_input_is_rejected_but_protocol_replies_are_written() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let source = fs::read(fixture("adversarial/read-line.bash")).unwrap();
    let attempt = controller.dispatch(&source).unwrap();
    wait_for(
        &controller,
        |event| matches!(event, Event::AttemptStarted { attempt_id, .. } if *attempt_id == attempt),
    );
    controller
        .send_human_input(b"human-must-not-pass\n".to_vec())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::HumanInputRejected { byte_count: 20 })
    });
    controller
        .send_protocol_reply(b"device-reply\n".to_vec())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::ProtocolReplyWritten { byte_count: 13 })
    });
    let event = wait_for(
        &controller,
        |event| matches!(event, Event::AttemptCompleted { attempt_id, .. } if *attempt_id == attempt),
    );
    assert!(matches!(event, Event::AttemptCompleted { status: 0, .. }));
}

#[test]
fn late_protocol_reply_is_not_prequeued_at_an_idle_prompt() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    controller
        .send_protocol_reply(b"late-device-reply".to_vec())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::ProtocolReplyRejected { byte_count: 17 })
    });
    assert_eq!(
        dispatch_file(&controller, &fixture("representative/25-fake-prompt.bash")).1,
        0
    );
}

#[test]
fn resize_updates_the_real_pty_dimensions() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    controller.resize(40, 120).unwrap();
    wait_for(&controller, |event| {
        matches!(
            event,
            Event::Resized {
                rows: 40,
                columns: 120
            }
        )
    });
    let (_, status) = {
        let attempt = controller
            .dispatch(b"test \"$(stty size)\" = \"40 120\"\n")
            .unwrap();
        let event = wait_for(
            &controller,
            |event| matches!(event, Event::AttemptCompleted { attempt_id, .. } if *attempt_id == attempt),
        );
        let Event::AttemptCompleted { status, .. } = event else {
            unreachable!()
        };
        (attempt, status)
    };
    assert_eq!(status, 0);
}

#[test]
fn closing_manual_mode_invalidates_queued_human_writes_and_requires_resume() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    controller.set_manual_input(true).unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::ManualInputChanged { enabled: true, .. })
    });
    for _ in 0..64 {
        controller.send_human_input(Vec::new()).unwrap();
    }
    controller.set_manual_input(false).unwrap();
    controller.send_human_input(b"stale\n".to_vec()).unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::HumanInputRejected { byte_count: 6 })
    });
    assert!(matches!(
        controller.dispatch(b"true\n"),
        Err(ControllerError::NotReady)
    ));
    controller.resume_automation().unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::AdvancementResumed)
    });
    assert_eq!(
        dispatch_file(&controller, &fixture("representative/25-fake-prompt.bash")).1,
        0
    );
}

#[test]
fn interrupt_targets_the_foreground_process_group_and_completion_is_explicit() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller.dispatch(b"sleep 30\n").unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::AttemptStarted { .. })
    });
    std::thread::sleep(Duration::from_millis(100));
    controller.interrupt().unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::InterruptSent { .. })
    });
    let event = wait_for(
        &controller,
        |event| matches!(event, Event::AttemptCompleted { attempt_id, .. } if *attempt_id == attempt),
    );
    assert!(matches!(event, Event::AttemptCompleted { status: 130, .. }));
}

#[test]
fn lost_control_channel_is_unknown_not_success() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/close-control.bash")).unwrap())
        .unwrap();
    let event = wait_for(
        &controller,
        |event| matches!(event, Event::AttemptUnknown { attempt_id, .. } if *attempt_id == attempt),
    );
    assert_eq!(
        event,
        Event::AttemptUnknown {
            attempt_id: attempt,
            reason: UnknownReason::ControlChannelLost
        }
    );
    assert!(matches!(
        controller.dispatch(b"true\n"),
        Err(ControllerError::NotReady)
    ));
}

#[test]
fn shell_exit_is_unknown_and_reports_exit_status() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/exit-shell.bash")).unwrap())
        .unwrap();
    wait_for(
        &controller,
        |event| matches!(event, Event::AttemptUnknown { attempt_id, .. } if *attempt_id == attempt),
    );
    let event = wait_for(&controller, |event| {
        matches!(event, Event::ShellExited { .. })
    });
    assert_eq!(
        event,
        Event::ShellExited {
            status: Some(23),
            signal: None
        }
    );
}

#[test]
fn exec_replaces_the_shell_and_cannot_report_completion() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/exec-shell.bash")).unwrap())
        .unwrap();
    wait_for(
        &controller,
        |event| matches!(event, Event::AttemptUnknown { attempt_id, .. } if *attempt_id == attempt),
    );
    let event = wait_for(&controller, |event| {
        matches!(event, Event::ShellExited { .. })
    });
    assert_eq!(
        event,
        Event::ShellExited {
            status: Some(0),
            signal: None
        }
    );
}

#[test]
fn errexit_shell_loss_is_never_reported_as_completion() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/errexit-shell.bash")).unwrap())
        .unwrap();
    wait_for(
        &controller,
        |event| matches!(event, Event::AttemptUnknown { attempt_id, .. } if *attempt_id == attempt),
    );
    wait_for(&controller, |event| {
        matches!(event, Event::ShellExited { .. })
    });
}

#[test]
fn ignored_interrupt_requires_explicit_termination() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/ignore-interrupt.bash")).unwrap())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::AttemptStarted { .. })
    });
    controller.interrupt().unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::InterruptSent { .. })
    });
    assert_no_outcome(&controller, attempt, Duration::from_millis(250));
    controller.terminate().unwrap();
    wait_for(&controller, |event| {
        matches!(
            event,
            Event::TerminationSent {
                signal: libc::SIGTERM,
                ..
            }
        )
    });
    assert_no_outcome(&controller, attempt, Duration::from_millis(250));
    controller.force_kill().unwrap();
    wait_for(&controller, |event| {
        matches!(
            event,
            Event::TerminationSent {
                signal: libc::SIGKILL,
                ..
            }
        )
    });
    wait_for(
        &controller,
        |event| matches!(event, Event::AttemptUnknown { attempt_id, .. } if *attempt_id == attempt),
    );
}

#[test]
fn stopped_shell_requires_explicit_force_kill() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/stopped-shell.bash")).unwrap())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::AttemptStarted { .. })
    });
    std::thread::sleep(Duration::from_millis(100));
    assert_no_outcome(&controller, attempt, Duration::from_millis(150));
    controller.force_kill().unwrap();
    wait_for(&controller, |event| {
        matches!(
            event,
            Event::TerminationSent {
                signal: libc::SIGKILL,
                ..
            }
        )
    });
    wait_for(
        &controller,
        |event| matches!(event, Event::AttemptUnknown { attempt_id, .. } if *attempt_id == attempt),
    );
}

#[test]
fn no_echo_read_accepts_only_enabled_human_input() {
    let controller = ShellController::spawn().unwrap();
    wait_ready(&controller);
    let attempt = controller
        .dispatch(&fs::read(fixture("adversarial/no-echo.bash")).unwrap())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::AttemptStarted { .. })
    });
    controller.set_manual_input(true).unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::ManualInputChanged { enabled: true, .. })
    });
    controller
        .send_human_input(b"synthetic-secret\n".to_vec())
        .unwrap();
    wait_for(&controller, |event| {
        matches!(event, Event::HumanInputWritten { byte_count: 17 })
    });
    let event = wait_for(
        &controller,
        |event| matches!(event, Event::AttemptCompleted { attempt_id, .. } if *attempt_id == attempt),
    );
    assert!(matches!(event, Event::AttemptCompleted { status: 0, .. }));
    controller.set_manual_input(false).unwrap();
    controller.resume_automation().unwrap();
}

#[test]
fn explicit_child_environment_excludes_parent_credentials_and_accepts_reviewed_values() {
    // SAFETY: this suite is required to run with --test-threads=1 and the value is restored
    // before the test returns; no other test thread can concurrently access the process env.
    unsafe { std::env::set_var("HERMETIC_PARENT_CREDENTIAL", "must-not-cross-exec") };
    let controller = ShellController::spawn_in_with_environment(
        std::env::current_dir().unwrap(),
        vec![("HERMETIC_SELECTED_VALUE".into(), b"selected".to_vec())],
    )
    .unwrap();
    wait_ready(&controller);
    // SAFETY: see the serialized-test invariant above.
    unsafe { std::env::remove_var("HERMETIC_PARENT_CREDENTIAL") };
    let (_, status) = dispatch_file_source(
        &controller,
        b"test -z \"${HERMETIC_PARENT_CREDENTIAL+x}\" && test \"$HERMETIC_SELECTED_VALUE\" = selected && test -n \"$USER\" && test \"$LOGNAME\" = \"$USER\" && test \"$SHELL\" = /bin/bash && test -d \"$TMPDIR\" && test \"${TMPDIR%/}\" != /tmp\n",
    );
    assert_eq!(status, 0);

    let Err(error) = ShellController::spawn_in_with_environment(
        std::env::current_dir().unwrap(),
        vec![("PATH".into(), b"/unreviewed".to_vec())],
    ) else {
        panic!("reserved PATH must be rejected");
    };
    assert!(matches!(error, ControllerError::InvalidInput(_)));
}

#[test]
fn account_home_and_approved_tool_paths_are_explicit() {
    let tools = tempfile::tempdir().unwrap();
    let controller = ShellController::spawn_in_with_context(
        std::env::current_dir().unwrap(),
        Vec::new(),
        ShellContext {
            private_home: false,
            tool_search_paths: vec![tools.path().to_path_buf()],
        },
    )
    .unwrap();
    wait_ready(&controller);
    let command = format!(
        "test \"$HOME\" != \"${{TMPDIR%/}}\" && case :$PATH: in *:{}:*) true;; *) false;; esac\n",
        tools.path().display()
    );
    let (_, status) = dispatch_file_source(&controller, command.as_bytes());
    assert_eq!(status, 0);
}

fn dispatch_file_source(controller: &ShellController, source: &[u8]) -> (u64, i32) {
    let attempt = controller.dispatch(source).unwrap();
    let event = wait_for(
        controller,
        |event| matches!(event, Event::AttemptCompleted { attempt_id, .. } if *attempt_id == attempt),
    );
    let Event::AttemptCompleted { status, .. } = event else {
        unreachable!()
    };
    (attempt, status)
}
