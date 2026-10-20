use base64::Engine as _;
use hermetic_shell::{Event, ShellController};
use serde::Deserialize;
use serde_json::json;
use std::io::{self, BufRead, Write};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum BridgeCommand {
    Dispatch { source_base64: String },
    ManualInput { enabled: bool },
    HumanInput { bytes_base64: String },
    ProtocolReply { bytes_base64: String },
    Resume,
    Resize { rows: u16, columns: u16 },
    Interrupt,
    Terminate,
    ForceKill,
    Shutdown,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let controller = ShellController::spawn()?;
    let (commands, input) = mpsc::sync_channel(64);
    thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            match line {
                Ok(line) => {
                    if commands.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    loop {
        while let Ok(line) = input.try_recv() {
            let command: BridgeCommand = match serde_json::from_str(&line) {
                Ok(command) => command,
                Err(error) => {
                    output(&json!({"type":"bridge_error", "message":error.to_string()}))?;
                    continue;
                }
            };
            let result =
                match command {
                    BridgeCommand::Dispatch { source_base64 } => decode(&source_base64)
                        .and_then(|bytes| controller.dispatch(&bytes).map(|_| ())),
                    BridgeCommand::ManualInput { enabled } => controller.set_manual_input(enabled),
                    BridgeCommand::HumanInput { bytes_base64 } => {
                        decode(&bytes_base64).and_then(|bytes| controller.send_human_input(bytes))
                    }
                    BridgeCommand::ProtocolReply { bytes_base64 } => decode(&bytes_base64)
                        .and_then(|bytes| controller.send_protocol_reply(bytes)),
                    BridgeCommand::Resume => controller.resume_automation(),
                    BridgeCommand::Resize { rows, columns } => controller.resize(rows, columns),
                    BridgeCommand::Interrupt => controller.interrupt(),
                    BridgeCommand::Terminate => controller.terminate(),
                    BridgeCommand::ForceKill => controller.force_kill(),
                    BridgeCommand::Shutdown => return Ok(()),
                };
            if let Err(error) = result {
                output(&json!({"type":"command_rejected", "message":error.to_string()}))?;
            }
        }
        match controller.recv_timeout(Duration::from_millis(20)) {
            Ok(event) => output_event(event)?,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn decode(value: &str) -> Result<Vec<u8>, hermetic_shell::ControllerError> {
    base64::engine::general_purpose::STANDARD
        .decode(value)
        .map_err(|_| hermetic_shell::ControllerError::InvalidInput("invalid base64"))
}

fn output_event(event: Event) -> Result<(), Box<dyn std::error::Error>> {
    let value = match event {
        Event::PtyOutput { sequence, bytes } => json!({
            "type": "pty_output", "sequence": sequence,
            "bytes_base64": base64::engine::general_purpose::STANDARD.encode(bytes)
        }),
        other => serde_json::to_value(other)?,
    };
    output(&value)
}

fn output(value: &serde_json::Value) -> Result<(), Box<dyn std::error::Error>> {
    let stdout = io::stdout();
    let mut lock = stdout.lock();
    serde_json::to_writer(&mut lock, value)?;
    lock.write_all(b"\n")?;
    lock.flush()?;
    Ok(())
}
