//! Disposable Stage 01 shell controller prototype.
//!
//! The controller owns the PTY and is the only component allowed to write it.
//! Bash reports readiness and step completion on a separate control socket; PTY
//! text is never interpreted as a completion signal.

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod unix;

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use unix::*;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("the Stage 01 real-PTY prototype currently supports macOS and Linux");
