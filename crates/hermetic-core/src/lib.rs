//! Portable command/event boundary for Hermetic.
//!
//! The core owns the versioned protocol plus portable runbook parsing,
//! immutable history, and comparison behavior. It has no process-launch or
//! execution-authority API.

pub mod diff;
pub mod model;
pub mod parser;
pub mod repository;

use std::fmt;

use serde::{Deserialize, Serialize};

/// The command/event wire protocol implemented by this build.
pub const PROTOCOL_VERSION: u32 = 1;

/// A versioned command submitted to the portable core.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct CommandEnvelope {
    pub protocol_version: u32,
    pub request_id: String,
    pub command: Command,
}

/// Commands supported by the Stage 00 boundary.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Verify version negotiation, request correlation, and FFI ownership.
    Probe { nonce: String },
}

/// A versioned event emitted by the portable core.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EventEnvelope {
    pub protocol_version: u32,
    pub request_id: String,
    pub event: Event,
}

/// Events supported by the Stage 00 boundary.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Confirms that the foundation boundary handled a correlated probe.
    FoundationReady {
        nonce: String,
        engine_version: String,
    },
}

/// Stable protocol error categories exposed to adapters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtocolErrorKind {
    InvalidRequest,
    UnsupportedProtocol,
    Internal,
}

/// A protocol failure with a non-sensitive diagnostic.
#[derive(Debug, PartialEq, Eq)]
pub struct ProtocolError {
    kind: ProtocolErrorKind,
    message: String,
}

impl ProtocolError {
    #[must_use]
    pub const fn kind(&self) -> ProtocolErrorKind {
        self.kind
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            kind: ProtocolErrorKind::InvalidRequest,
            message: message.into(),
        }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ProtocolError {}

/// Decode one command and return one correlated event.
///
/// This function is deliberately stateless. Stateful engine behavior begins
/// in later stages after its persistence and authorization rules exist.
///
/// # Errors
///
/// Returns a categorized protocol error when the command is malformed, uses
/// an unsupported protocol version, or cannot be encoded as an event.
pub fn handle_command(input: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    let envelope: CommandEnvelope = serde_json::from_slice(input).map_err(|error| {
        ProtocolError::invalid_request(format!("invalid command JSON: {error}"))
    })?;

    if envelope.protocol_version != PROTOCOL_VERSION {
        return Err(ProtocolError {
            kind: ProtocolErrorKind::UnsupportedProtocol,
            message: format!(
                "unsupported protocol version {}; expected {PROTOCOL_VERSION}",
                envelope.protocol_version
            ),
        });
    }

    if envelope.request_id.is_empty() {
        return Err(ProtocolError::invalid_request(
            "request_id must not be empty",
        ));
    }

    let event = match envelope.command {
        Command::Probe { nonce } => Event::FoundationReady {
            nonce,
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        },
    };

    serde_json::to_vec(&EventEnvelope {
        protocol_version: PROTOCOL_VERSION,
        request_id: envelope.request_id,
        event,
    })
    .map_err(|error| ProtocolError {
        kind: ProtocolErrorKind::Internal,
        message: format!("could not encode protocol event: {error}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE_COMMAND: &[u8] = include_bytes!("../../../fixtures/protocol/probe-command.json");
    const PROBE_EVENT: &[u8] = include_bytes!("../../../fixtures/protocol/probe-event.json");

    #[test]
    fn probe_fixture_produces_correlated_event() {
        let actual = handle_command(PROBE_COMMAND).expect("probe fixture should be valid");
        let actual: EventEnvelope = serde_json::from_slice(&actual).expect("event should be JSON");
        let expected: EventEnvelope =
            serde_json::from_slice(PROBE_EVENT).expect("event fixture should be valid");

        assert_eq!(actual, expected);
    }

    #[test]
    fn malformed_json_is_rejected() {
        let error = handle_command(br"{").expect_err("malformed JSON must fail");
        assert_eq!(error.kind(), ProtocolErrorKind::InvalidRequest);
    }

    #[test]
    fn unsupported_protocol_is_distinct() {
        let error = handle_command(
            br#"{"protocol_version":99,"request_id":"version-test","command":{"type":"probe","nonce":"n"}}"#,
        )
        .expect_err("unsupported protocol must fail");

        assert_eq!(error.kind(), ProtocolErrorKind::UnsupportedProtocol);
    }

    #[test]
    fn empty_request_id_is_rejected() {
        let error = handle_command(
            br#"{"protocol_version":1,"request_id":"","command":{"type":"probe","nonce":"n"}}"#,
        )
        .expect_err("empty request id must fail");

        assert_eq!(error.kind(), ProtocolErrorKind::InvalidRequest);
    }
}
