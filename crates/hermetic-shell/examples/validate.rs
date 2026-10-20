use hermetic_shell::{ControllerError, Event, ShellController};
use std::fs;
use std::path::Path;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let controller = ShellController::spawn()?;
    wait_for(&controller, |event| matches!(event, Event::Ready { .. }))?;
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/shell/representative");
    let mut paths: Vec<_> = fs::read_dir(fixture_dir)?
        .map(|entry| entry.map(|value| value.path()))
        .collect::<Result<_, _>>()?;
    paths.sort();
    for path in paths {
        let source = fs::read(&path)?;
        let attempt_id = controller.dispatch(&source)?;
        let completed = wait_for(
            &controller,
            |event| matches!(event, Event::AttemptCompleted { attempt_id: observed, .. } if *observed == attempt_id),
        )?;
        let Event::AttemptCompleted { status, .. } = completed else {
            unreachable!()
        };
        println!(
            "{}: status {status}",
            path.file_name().unwrap().to_string_lossy()
        );
        if status != 0 {
            assert!(matches!(
                controller.dispatch(b"true\n"),
                Err(ControllerError::NotReady)
            ));
            controller.resume_automation()?;
            wait_for(&controller, |event| {
                matches!(event, Event::AdvancementResumed)
            })?;
        }
    }
    Ok(())
}

fn wait_for<F>(
    controller: &ShellController,
    predicate: F,
) -> Result<Event, Box<dyn std::error::Error>>
where
    F: Fn(&Event) -> bool,
{
    loop {
        let event = controller.recv_timeout(Duration::from_secs(10))?;
        if predicate(&event) {
            return Ok(event);
        }
    }
}
