//! Disposable Stage 01 shell controller prototype.
//!
//! The controller owns the PTY and is the only component allowed to write it.
//! Bash reports readiness and step completion on a separate control socket; PTY
//! text is never interpreted as a completion signal.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(not(target_os = "macos"))]
compile_error!("the Stage 01 real-PTY prototype currently supports macOS only");
