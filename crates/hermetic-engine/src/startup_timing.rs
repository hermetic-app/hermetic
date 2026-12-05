//! Opt-in, thread-local startup phases. Labels and durations only; no payloads.

use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static PHASES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

#[cfg(target_os = "macos")]
pub(crate) fn begin() {
    PHASES.with(|phases| *phases.borrow_mut() = Some(Vec::new()));
}

#[cfg(target_os = "macos")]
pub(crate) fn take() -> Vec<String> {
    PHASES.with(|phases| phases.borrow_mut().take().unwrap_or_default())
}

pub(crate) fn measure<T, E>(
    phase: &'static str,
    operation: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let enabled = PHASES.with(|phases| phases.borrow().is_some());
    if !enabled {
        return operation();
    }
    let started = Instant::now();
    let result = operation();
    PHASES.with(|phases| {
        if let Some(phases) = phases.borrow_mut().as_mut() {
            phases.push(format!(
                "hermetic-helper-timing phase={phase} duration_ms={} outcome={}",
                started.elapsed().as_millis(),
                if result.is_ok() { "ok" } else { "error" }
            ));
        }
    });
    result
}
