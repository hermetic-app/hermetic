#![allow(
    clippy::borrow_as_ptr,
    clippy::cast_sign_loss,
    clippy::if_same_then_else,
    clippy::manual_let_else,
    clippy::missing_errors_doc,
    clippy::needless_pass_by_value,
    clippy::semicolon_if_nothing_returned,
    clippy::single_match_else,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::ffi::{CStr, CString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::fd::RawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const CONTROL_FD: RawFd = 9;
const MAX_CONTROL_HEADER: usize = 256;
const MAX_CWD: usize = 16 * 1024;
const MAX_HUMAN_WRITE: usize = 1024 * 1024;
#[cfg(target_os = "macos")]
pub const HOST_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/local/sbin";
#[cfg(target_os = "linux")]
pub const HOST_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin:/usr/local/bin:/usr/local/sbin";

#[cfg(target_os = "macos")]
const HOST_LOCALE: &str = "en_US.UTF-8";
#[cfg(target_os = "linux")]
const HOST_LOCALE: &str = "C.UTF-8";
const BASELINE_NAMES: &[&str] = &[
    "HOME",
    "PATH",
    "TERM",
    "LANG",
    "LC_ALL",
    "HISTFILE",
    "BASH_SILENCE_DEPRECATION_WARNING",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
];

struct AccountIdentity {
    name: String,
    home: PathBuf,
}

fn account_identity() -> io::Result<AccountIdentity> {
    let mut entry = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut result = std::ptr::null_mut();
    let mut buffer = vec![0 as libc::c_char; 16 * 1024];
    // SAFETY: all pointers reference writable storage for the duration of the reentrant lookup.
    let status = unsafe {
        libc::getpwuid_r(
            libc::geteuid(),
            entry.as_mut_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut result,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status));
    }
    if result.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "effective account is unavailable",
        ));
    }
    // SAFETY: getpwuid_r succeeded and result points at the initialized entry.
    let entry = unsafe { entry.assume_init() };
    // SAFETY: a successful passwd entry contains NUL-terminated name and home strings.
    let name = unsafe { CStr::from_ptr(entry.pw_name) }
        .to_string_lossy()
        .into_owned();
    let home = unsafe { CStr::from_ptr(entry.pw_dir) }
        .to_string_lossy()
        .into_owned();
    if name.is_empty() || home.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "effective account is incomplete",
        ));
    }
    Ok(AccountIdentity {
        name,
        home: PathBuf::from(home),
    })
}

#[derive(Clone, Debug, Default)]
pub struct ShellContext {
    pub private_home: bool,
    pub tool_search_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Ready {
        generation: u64,
        cwd: Vec<u8>,
    },
    PtyOutput {
        sequence: u64,
        bytes: Vec<u8>,
    },
    AttemptStarted {
        attempt_id: u64,
        sha256: String,
    },
    AttemptCompleted {
        attempt_id: u64,
        status: i32,
        cwd: Vec<u8>,
    },
    AttemptUnknown {
        attempt_id: u64,
        reason: UnknownReason,
    },
    ShellExited {
        status: Option<i32>,
        signal: Option<i32>,
    },
    ManualInputChanged {
        enabled: bool,
        epoch: u64,
    },
    AdvancementResumed,
    HumanInputRejected {
        byte_count: usize,
    },
    HumanInputWritten {
        byte_count: usize,
    },
    ProtocolReplyWritten {
        byte_count: usize,
    },
    ProtocolReplyRejected {
        byte_count: usize,
    },
    Resized {
        rows: u16,
        columns: u16,
    },
    InterruptSent {
        process_group: i32,
    },
    TerminationSent {
        signal: i32,
        process_group: i32,
    },
    Error {
        operation: &'static str,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnknownReason {
    ShellExited,
    ControlChannelLost,
    ControlProtocolInvalid,
    IntegrityMismatch,
    Terminated,
}

#[derive(Debug)]
enum Command {
    Dispatch {
        attempt_id: u64,
        path: PathBuf,
        sha256: String,
    },
    ManualChanged {
        enabled: bool,
        epoch: u64,
    },
    Resume,
    HumanInput {
        bytes: Vec<u8>,
        epoch: u64,
    },
    ProtocolReply(Vec<u8>),
    Resize {
        rows: u16,
        columns: u16,
    },
    Interrupt,
    Terminate,
    ForceKill,
    Finish,
    Shutdown,
}

#[derive(Debug)]
pub enum ControllerError {
    Io(io::Error),
    QueueDisconnected,
    InvalidInput(&'static str),
    NotReady,
}

impl std::fmt::Display for ControllerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::QueueDisconnected => formatter.write_str("shell controller stopped"),
            Self::InvalidInput(message) => formatter.write_str(message),
            Self::NotReady => formatter.write_str("shell is not ready for dispatch"),
        }
    }
}

impl std::error::Error for ControllerError {}

impl From<io::Error> for ControllerError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

pub struct ShellController {
    commands: mpsc::SyncSender<Command>,
    events: mpsc::Receiver<Event>,
    manual_enabled: Arc<AtomicBool>,
    manual_epoch: Arc<AtomicU64>,
    ready: Arc<AtomicBool>,
    in_flight: Arc<AtomicBool>,
    resume_required: Arc<AtomicBool>,
    resume_confirmed: Arc<AtomicBool>,
    next_attempt: AtomicU64,
    steps_dir: TempDir,
    worker: Option<JoinHandle<()>>,
}

impl ShellController {
    pub fn spawn() -> Result<Self, ControllerError> {
        Self::spawn_in(std::env::current_dir()?)
    }

    pub fn spawn_in(initial_cwd: PathBuf) -> Result<Self, ControllerError> {
        Self::spawn_in_with_environment(initial_cwd, Vec::new())
    }

    /// Spawn with an explicit environment overlay. The parent process environment is never read.
    pub fn spawn_in_with_environment(
        initial_cwd: PathBuf,
        environment: Vec<(String, Vec<u8>)>,
    ) -> Result<Self, ControllerError> {
        Self::spawn_in_with_context(
            initial_cwd,
            environment,
            ShellContext {
                private_home: true,
                tool_search_paths: Vec::new(),
            },
        )
    }

    pub fn spawn_in_with_context(
        initial_cwd: PathBuf,
        environment: Vec<(String, Vec<u8>)>,
        context: ShellContext,
    ) -> Result<Self, ControllerError> {
        if !initial_cwd.is_absolute() || !initial_cwd.is_dir() {
            return Err(ControllerError::InvalidInput(
                "initial working directory must be an existing absolute directory",
            ));
        }
        validate_environment(&environment)?;
        for path in &context.tool_search_paths {
            if !path.is_absolute() || !path.is_dir() {
                return Err(ControllerError::InvalidInput(
                    "tool search paths must be existing absolute directories",
                ));
            }
        }
        let steps_dir = tempfile::Builder::new()
            .prefix("hermetic-shell-")
            .tempdir()?;
        fs::set_permissions(steps_dir.path(), fs::Permissions::from_mode(0o700))?;
        let (command_tx, command_rx) = mpsc::sync_channel(64);
        let (event_tx, event_rx) = mpsc::sync_channel(1024);
        let manual_enabled = Arc::new(AtomicBool::new(false));
        let manual_epoch = Arc::new(AtomicU64::new(0));
        let ready = Arc::new(AtomicBool::new(false));
        let in_flight = Arc::new(AtomicBool::new(false));
        let resume_required = Arc::new(AtomicBool::new(false));
        let resume_confirmed = Arc::new(AtomicBool::new(false));
        let enabled_for_worker = Arc::clone(&manual_enabled);
        let epoch_for_worker = Arc::clone(&manual_epoch);
        let ready_for_worker = Arc::clone(&ready);
        let flight_for_worker = Arc::clone(&in_flight);
        let resume_for_worker = Arc::clone(&resume_required);
        let confirmed_for_worker = Arc::clone(&resume_confirmed);
        let child_home = steps_dir.path().to_path_buf();
        let private_home = context.private_home;
        let tool_search_paths = context.tool_search_paths;
        let worker = thread::Builder::new()
            .name("hermetic-shell-controller".into())
            .spawn(move || {
                worker_main(
                    command_rx,
                    event_tx,
                    enabled_for_worker,
                    epoch_for_worker,
                    ready_for_worker,
                    flight_for_worker,
                    resume_for_worker,
                    confirmed_for_worker,
                    child_home,
                    private_home,
                    tool_search_paths,
                    initial_cwd,
                    environment,
                )
            })?;
        Ok(Self {
            commands: command_tx,
            events: event_rx,
            manual_enabled,
            manual_epoch,
            ready,
            in_flight,
            resume_required,
            resume_confirmed,
            next_attempt: AtomicU64::new(1),
            steps_dir,
            worker: Some(worker),
        })
    }

    pub fn dispatch(&self, source: &[u8]) -> Result<u64, ControllerError> {
        let attempt_id = self.next_attempt.fetch_add(1, Ordering::Relaxed);
        self.dispatch_with_id(attempt_id, source)?;
        Ok(attempt_id)
    }

    pub fn dispatch_with_id(&self, attempt_id: u64, source: &[u8]) -> Result<(), ControllerError> {
        if attempt_id == 0 {
            return Err(ControllerError::InvalidInput(
                "attempt correlation ID must be nonzero",
            ));
        }
        if source.contains(&0) {
            return Err(ControllerError::InvalidInput("step contains NUL"));
        }
        if self.manual_enabled.load(Ordering::SeqCst) || self.resume_required.load(Ordering::SeqCst)
        {
            return Err(ControllerError::NotReady);
        }
        if self
            .ready
            .compare_exchange(true, false, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(ControllerError::NotReady);
        }
        if self.in_flight.swap(true, Ordering::SeqCst) {
            self.ready.store(false, Ordering::SeqCst);
            return Err(ControllerError::NotReady);
        }
        self.next_attempt
            .fetch_max(attempt_id + 1, Ordering::Relaxed);
        let path = self
            .steps_dir
            .path()
            .join(format!("attempt-{attempt_id}.bash"));
        let file_result = (|| -> io::Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)?;
            file.write_all(source)?;
            file.sync_all()
        })();
        if let Err(error) = file_result {
            self.in_flight.store(false, Ordering::SeqCst);
            self.ready.store(true, Ordering::SeqCst);
            return Err(ControllerError::Io(error));
        }
        let sha256 = hex_sha256(source);
        if let Err(error) = self.send(Command::Dispatch {
            attempt_id,
            path,
            sha256,
        }) {
            self.in_flight.store(false, Ordering::SeqCst);
            self.ready.store(true, Ordering::SeqCst);
            return Err(error);
        }
        Ok(())
    }

    pub fn set_manual_input(&self, enabled: bool) -> Result<(), ControllerError> {
        self.manual_enabled.store(enabled, Ordering::SeqCst);
        if enabled {
            self.resume_required.store(true, Ordering::SeqCst);
            self.resume_confirmed
                .store(self.ready.load(Ordering::SeqCst), Ordering::SeqCst);
            self.ready.store(false, Ordering::SeqCst);
        }
        let epoch = self.manual_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        self.send(Command::ManualChanged { enabled, epoch })
    }

    pub fn resume_automation(&self) -> Result<(), ControllerError> {
        if self.manual_enabled.load(Ordering::SeqCst)
            || !self.resume_required.load(Ordering::SeqCst)
            || !self.resume_confirmed.load(Ordering::SeqCst)
        {
            return Err(ControllerError::NotReady);
        }
        self.send(Command::Resume)
    }

    pub fn send_human_input(&self, bytes: Vec<u8>) -> Result<(), ControllerError> {
        if bytes.len() > MAX_HUMAN_WRITE {
            return Err(ControllerError::InvalidInput("human input exceeds one MiB"));
        }
        let epoch = self.manual_epoch.load(Ordering::SeqCst);
        self.send(Command::HumanInput { bytes, epoch })
    }

    pub fn send_protocol_reply(&self, bytes: Vec<u8>) -> Result<(), ControllerError> {
        self.send(Command::ProtocolReply(bytes))
    }

    pub fn resize(&self, rows: u16, columns: u16) -> Result<(), ControllerError> {
        if rows == 0 || columns == 0 {
            return Err(ControllerError::InvalidInput(
                "terminal size must be nonzero",
            ));
        }
        self.send(Command::Resize { rows, columns })
    }

    pub fn interrupt(&self) -> Result<(), ControllerError> {
        self.send(Command::Interrupt)
    }
    pub fn terminate(&self) -> Result<(), ControllerError> {
        self.send(Command::Terminate)
    }
    pub fn force_kill(&self) -> Result<(), ControllerError> {
        self.send(Command::ForceKill)
    }
    pub fn finish(&self) -> Result<(), ControllerError> {
        let was_ready = self.ready.load(Ordering::SeqCst);
        let prompt_confirmed = self.resume_confirmed.load(Ordering::SeqCst);
        if self.in_flight.load(Ordering::SeqCst)
            || self.manual_enabled.load(Ordering::SeqCst)
            || !(was_ready || prompt_confirmed)
        {
            return Err(ControllerError::NotReady);
        }
        self.ready.store(false, Ordering::SeqCst);
        if let Err(error) = self.send(Command::Finish) {
            self.ready.store(was_ready, Ordering::SeqCst);
            return Err(error);
        }
        Ok(())
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Event, mpsc::RecvTimeoutError> {
        self.events.recv_timeout(timeout)
    }

    fn send(&self, command: Command) -> Result<(), ControllerError> {
        self.commands
            .send(command)
            .map_err(|_| ControllerError::QueueDisconnected)
    }
}

impl Drop for ShellController {
    fn drop(&mut self) {
        // Release a worker blocked on bounded event backpressure before asking
        // it to shut down; otherwise dropping an undrained controller could
        // deadlock while joining the worker.
        let (_discard_sender, discard_receiver) = mpsc::sync_channel(1);
        let receiver = std::mem::replace(&mut self.events, discard_receiver);
        drop(receiver);
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct ChildProcess {
    pid: libc::pid_t,
    master: RawFd,
    control: RawFd,
}

fn spawn_bash(
    home: &Path,
    private_home: bool,
    tool_search_paths: &[PathBuf],
    initial_cwd: &Path,
    environment: &[(String, Vec<u8>)],
) -> io::Result<ChildProcess> {
    let account = account_identity()?;
    let effective_home = if private_home {
        home
    } else {
        account.home.as_path()
    };
    let temporary = home.join("tmp");
    fs::create_dir_all(&temporary)?;
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o700))?;
    let mut sockets = [-1; 2];
    // SAFETY: valid pointer to two descriptors and supported socket parameters.
    if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sockets.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let bash = CString::new("/bin/bash").unwrap();
    let argv_values = [
        CString::new("bash").unwrap(),
        CString::new("--noprofile").unwrap(),
        CString::new("--norc").unwrap(),
        CString::new("-i").unwrap(),
    ];
    let argv = [
        argv_values[0].as_ptr(),
        argv_values[1].as_ptr(),
        argv_values[2].as_ptr(),
        argv_values[3].as_ptr(),
        std::ptr::null(),
    ];
    let home_value = format!("HOME={}", effective_home.display());
    let mut path_value = HOST_PATH.to_string();
    for path in tool_search_paths {
        path_value.push(':');
        path_value.push_str(&path.to_string_lossy());
    }
    let initial_cwd = CString::new(initial_cwd.as_os_str().as_encoded_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "cwd contains NUL"))?;
    let mut env_values = vec![
        CString::new(home_value).unwrap(),
        CString::new(format!("PATH={path_value}")).unwrap(),
        CString::new(format!("USER={}", account.name)).unwrap(),
        CString::new(format!("LOGNAME={}", account.name)).unwrap(),
        CString::new("SHELL=/bin/bash").unwrap(),
        CString::new(format!("TMPDIR={}/", temporary.display())).unwrap(),
        CString::new("TERM=xterm-256color").unwrap(),
        CString::new(format!("LANG={HOST_LOCALE}")).unwrap(),
        CString::new(format!("LC_ALL={HOST_LOCALE}")).unwrap(),
        CString::new("HISTFILE=/dev/null").unwrap(),
        CString::new("BASH_SILENCE_DEPRECATION_WARNING=1").unwrap(),
    ];
    for (name, value) in environment {
        let mut assignment = name.as_bytes().to_vec();
        assignment.push(b'=');
        assignment.extend_from_slice(value);
        env_values.push(CString::new(assignment).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "environment value contains NUL",
            )
        })?);
    }
    let mut envp: Vec<_> = env_values.iter().map(|value| value.as_ptr()).collect();
    envp.push(std::ptr::null());
    let mut master = -1;
    let window = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // libc exposes a mutable window-size pointer on macOS and a const pointer on Linux.
    #[cfg(target_os = "macos")]
    let mut window = window;
    #[cfg(target_os = "macos")]
    let window = &mut window;
    #[cfg(target_os = "linux")]
    let window = &window;
    // SAFETY: arguments reference initialized storage and forkpty populates master in the parent.
    let pid = unsafe {
        libc::forkpty(
            &mut master,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            window,
        )
    };
    if pid < 0 {
        close_fd(sockets[0]);
        close_fd(sockets[1]);
        return Err(io::Error::last_os_error());
    }
    if pid == 0 {
        // Child: only async-signal-safe operations before execve.
        unsafe {
            libc::close(sockets[0]);
            if libc::chdir(initial_cwd.as_ptr()) != 0 {
                libc::_exit(126);
            }
            if sockets[1] != CONTROL_FD {
                libc::dup2(sockets[1], CONTROL_FD);
                libc::close(sockets[1]);
            }
            libc::execve(bash.as_ptr(), argv.as_ptr(), envp.as_ptr());
            libc::_exit(127);
        }
    }
    close_fd(sockets[1]);
    set_nonblocking(master)?;
    set_nonblocking(sockets[0])?;
    Ok(ChildProcess {
        pid,
        master,
        control: sockets[0],
    })
}

fn worker_main(
    commands: mpsc::Receiver<Command>,
    events: mpsc::SyncSender<Event>,
    manual_enabled: Arc<AtomicBool>,
    manual_epoch: Arc<AtomicU64>,
    ready: Arc<AtomicBool>,
    in_flight: Arc<AtomicBool>,
    resume_required: Arc<AtomicBool>,
    resume_confirmed: Arc<AtomicBool>,
    home: PathBuf,
    private_home: bool,
    tool_search_paths: Vec<PathBuf>,
    initial_cwd: PathBuf,
    environment: Vec<(String, Vec<u8>)>,
) {
    let child = match spawn_bash(
        &home,
        private_home,
        &tool_search_paths,
        &initial_cwd,
        &environment,
    ) {
        Ok(child) => child,
        Err(error) => {
            emit(
                &events,
                Event::Error {
                    operation: "spawn",
                    message: error.to_string(),
                },
            );
            return;
        }
    };
    set_terminal_echo(child.master, false);
    let startup = b"__hermetic_generation=1; __hermetic_attempt=0; PS1=''; PS2=''; PROMPT_COMMAND='__hermetic_status=$?; __hermetic_cwd=$PWD; printf \"H1 %s %s %s %s\\n%s\" \"$__hermetic_generation\" \"$__hermetic_attempt\" \"$__hermetic_status\" \"${#__hermetic_cwd}\" \"$__hermetic_cwd\" >&9; __hermetic_attempt=0'; stty echo\n";
    if let Err(error) = write_all_fd(child.master, startup) {
        emit(
            &events,
            Event::Error {
                operation: "startup",
                message: error.to_string(),
            },
        );
    }
    let mut sequence = 0;
    let mut current_attempt = None;
    let mut control_buffer = Vec::new();
    let mut control_open = true;
    let mut running = true;
    while running {
        while let Ok(command) = commands.try_recv() {
            running = handle_command(
                command,
                &child,
                &events,
                &manual_enabled,
                &manual_epoch,
                &ready,
                &in_flight,
                &resume_required,
                &resume_confirmed,
                control_open,
                &mut current_attempt,
            );
            if !running {
                break;
            }
        }
        drain_pty(child.master, &events, &mut sequence);
        if control_open {
            control_open = drain_control(
                child.control,
                &events,
                &mut control_buffer,
                &mut current_attempt,
                &ready,
                &in_flight,
                &resume_required,
                &resume_confirmed,
            );
            if !control_open {
                ready.store(false, Ordering::SeqCst);
                in_flight.store(false, Ordering::SeqCst);
                if let Some(attempt_id) = current_attempt.take() {
                    emit(
                        &events,
                        Event::AttemptUnknown {
                            attempt_id,
                            reason: UnknownReason::ControlChannelLost,
                        },
                    );
                }
            }
        }
        let mut status = 0;
        // SAFETY: child pid is owned by this worker and status is writable.
        let waited = unsafe { libc::waitpid(child.pid, &mut status, libc::WNOHANG) };
        if waited == child.pid {
            ready.store(false, Ordering::SeqCst);
            in_flight.store(false, Ordering::SeqCst);
            if let Some(attempt_id) = current_attempt.take() {
                emit(
                    &events,
                    Event::AttemptUnknown {
                        attempt_id,
                        reason: UnknownReason::ShellExited,
                    },
                );
            }
            drain_pty(child.master, &events, &mut sequence);
            let (exit, signal) = decode_wait_status(status);
            emit(
                &events,
                Event::ShellExited {
                    status: exit,
                    signal,
                },
            );
            running = false;
        }
        if running {
            thread::sleep(Duration::from_millis(5));
        }
    }
    if running_process(child.pid) {
        // Shutdown is an explicit controller teardown, not a successful attempt.
        signal_foreground(child.master, libc::SIGHUP, &events);
        reap_with_deadline(child.pid, Duration::from_secs(1));
    }
    close_fd(child.master);
    close_fd(child.control);
}

fn validate_environment(environment: &[(String, Vec<u8>)]) -> Result<(), ControllerError> {
    let mut names = std::collections::HashSet::new();
    for (name, value) in environment {
        let valid = !name.is_empty()
            && (name.as_bytes()[0].is_ascii_alphabetic() || name.starts_with('_'))
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid || BASELINE_NAMES.contains(&name.as_str()) || !names.insert(name) {
            return Err(ControllerError::InvalidInput(
                "invalid, duplicate, or reserved environment variable",
            ));
        }
        if value.contains(&0) {
            return Err(ControllerError::InvalidInput(
                "environment value contains NUL",
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_command(
    command: Command,
    child: &ChildProcess,
    events: &mpsc::SyncSender<Event>,
    manual_enabled: &AtomicBool,
    manual_epoch: &AtomicU64,
    ready: &AtomicBool,
    in_flight: &AtomicBool,
    resume_required: &AtomicBool,
    resume_confirmed: &AtomicBool,
    control_open: bool,
    current_attempt: &mut Option<u64>,
) -> bool {
    match command {
        Command::Dispatch {
            attempt_id,
            path,
            sha256,
        } => {
            if current_attempt.is_some() {
                in_flight.store(false, Ordering::SeqCst);
                emit(
                    events,
                    Event::AttemptUnknown {
                        attempt_id,
                        reason: UnknownReason::ControlProtocolInvalid,
                    },
                );
                return true;
            }
            match fs::read(&path) {
                Ok(bytes) if hex_sha256(&bytes) == sha256 => {
                    let quoted = shell_quote(path.as_os_str().as_encoded_bytes());
                    let line =
                        format!("__hermetic_attempt={attempt_id}; builtin source -- {quoted}\n");
                    if let Err(error) = write_all_fd(child.master, line.as_bytes()) {
                        emit(
                            events,
                            Event::Error {
                                operation: "dispatch",
                                message: error.to_string(),
                            },
                        );
                        emit(
                            events,
                            Event::AttemptUnknown {
                                attempt_id,
                                reason: UnknownReason::ShellExited,
                            },
                        );
                    } else {
                        *current_attempt = Some(attempt_id);
                        emit(events, Event::AttemptStarted { attempt_id, sha256 });
                    }
                }
                _ => {
                    in_flight.store(false, Ordering::SeqCst);
                    ready.store(false, Ordering::SeqCst);
                    emit(
                        events,
                        Event::AttemptUnknown {
                            attempt_id,
                            reason: UnknownReason::IntegrityMismatch,
                        },
                    );
                }
            }
        }
        Command::ManualChanged { enabled, epoch } => {
            emit(events, Event::ManualInputChanged { enabled, epoch })
        }
        Command::Resume => {
            if control_open
                && current_attempt.is_none()
                && !manual_enabled.load(Ordering::SeqCst)
                && resume_confirmed.load(Ordering::SeqCst)
            {
                resume_required.store(false, Ordering::SeqCst);
                resume_confirmed.store(false, Ordering::SeqCst);
                ready.store(true, Ordering::SeqCst);
                emit(events, Event::AdvancementResumed);
            }
        }
        Command::HumanInput { bytes, epoch } => {
            if manual_enabled.load(Ordering::SeqCst) && manual_epoch.load(Ordering::SeqCst) == epoch
            {
                if !bytes.is_empty() {
                    resume_confirmed.store(false, Ordering::SeqCst);
                }
                match write_all_fd(child.master, &bytes) {
                    Ok(()) => emit(
                        events,
                        Event::HumanInputWritten {
                            byte_count: bytes.len(),
                        },
                    ),
                    Err(error) => emit(
                        events,
                        Event::Error {
                            operation: "human input",
                            message: error.to_string(),
                        },
                    ),
                }
            } else {
                emit(
                    events,
                    Event::HumanInputRejected {
                        byte_count: bytes.len(),
                    },
                );
            }
        }
        Command::ProtocolReply(bytes) => {
            if in_flight.load(Ordering::SeqCst) {
                match write_all_fd(child.master, &bytes) {
                    Ok(()) => emit(
                        events,
                        Event::ProtocolReplyWritten {
                            byte_count: bytes.len(),
                        },
                    ),
                    Err(error) => emit(
                        events,
                        Event::Error {
                            operation: "protocol reply",
                            message: error.to_string(),
                        },
                    ),
                }
            } else {
                emit(
                    events,
                    Event::ProtocolReplyRejected {
                        byte_count: bytes.len(),
                    },
                );
            }
        }
        Command::Resize { rows, columns } => {
            let size = libc::winsize {
                ws_row: rows,
                ws_col: columns,
                ws_xpixel: 0,
                ws_ypixel: 0,
            };
            // SAFETY: master is an open PTY and size points to initialized data.
            if unsafe { libc::ioctl(child.master, libc::TIOCSWINSZ, &size) } == 0 {
                emit(events, Event::Resized { rows, columns });
            } else {
                emit(
                    events,
                    Event::Error {
                        operation: "resize",
                        message: io::Error::last_os_error().to_string(),
                    },
                );
            }
        }
        Command::Interrupt => signal_foreground(child.master, libc::SIGINT, events),
        Command::Terminate => signal_foreground(child.master, libc::SIGTERM, events),
        Command::ForceKill => force_kill_shell(child, events),
        Command::Finish => {
            if current_attempt.is_none()
                && let Err(error) = write_all_fd(child.master, b"builtin exit\n")
            {
                emit(
                    events,
                    Event::Error {
                        operation: "finish",
                        message: error.to_string(),
                    },
                );
            }
        }
        Command::Shutdown => return false,
    }
    true
}

fn drain_pty(fd: RawFd, events: &mpsc::SyncSender<Event>, sequence: &mut u64) {
    let mut buffer = [0_u8; 8192];
    loop {
        // SAFETY: buffer is valid and fd is owned by the worker.
        let count = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
        if count > 0 {
            *sequence += 1;
            emit(
                events,
                Event::PtyOutput {
                    sequence: *sequence,
                    bytes: buffer[..count as usize].to_vec(),
                },
            );
        } else if count == 0 || io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock {
            break;
        } else {
            break;
        }
    }
}

fn drain_control(
    fd: RawFd,
    events: &mpsc::SyncSender<Event>,
    buffer: &mut Vec<u8>,
    current_attempt: &mut Option<u64>,
    ready: &AtomicBool,
    in_flight: &AtomicBool,
    resume_required: &AtomicBool,
    resume_confirmed: &AtomicBool,
) -> bool {
    let mut input = [0_u8; 4096];
    loop {
        // SAFETY: buffer is valid and fd is owned by the worker.
        let count = unsafe { libc::read(fd, input.as_mut_ptr().cast(), input.len()) };
        if count > 0 {
            buffer.extend_from_slice(&input[..count as usize]);
        } else if count == 0 {
            return false;
        } else if io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock {
            break;
        } else {
            return false;
        }
    }
    loop {
        let Some(newline) = buffer.iter().position(|byte| *byte == b'\n') else {
            if buffer.len() > MAX_CONTROL_HEADER {
                if let Some(attempt_id) = current_attempt.take() {
                    emit(
                        events,
                        Event::AttemptUnknown {
                            attempt_id,
                            reason: UnknownReason::ControlProtocolInvalid,
                        },
                    );
                }
                buffer.clear();
            }
            break;
        };
        if newline > MAX_CONTROL_HEADER {
            buffer.drain(..=newline);
            continue;
        }
        let header = match std::str::from_utf8(&buffer[..newline]) {
            Ok(value) => value,
            Err(_) => {
                buffer.drain(..=newline);
                continue;
            }
        };
        let fields: Vec<_> = header.split(' ').collect();
        if fields.len() != 5 || fields[0] != "H1" {
            buffer.drain(..=newline);
            continue;
        }
        let parsed = (
            fields[1].parse::<u64>(),
            fields[2].parse::<u64>(),
            fields[3].parse::<i32>(),
            fields[4].parse::<usize>(),
        );
        let (Ok(generation), Ok(attempt_id), Ok(status), Ok(cwd_len)) = parsed else {
            buffer.drain(..=newline);
            continue;
        };
        if cwd_len > MAX_CWD {
            buffer.drain(..=newline);
            continue;
        }
        let record_len = newline + 1 + cwd_len;
        if buffer.len() < record_len {
            break;
        }
        let cwd = buffer[newline + 1..record_len].to_vec();
        buffer.drain(..record_len);
        if attempt_id == 0 {
            if resume_required.load(Ordering::SeqCst) {
                resume_confirmed.store(true, Ordering::SeqCst);
            }
            if !resume_required.load(Ordering::SeqCst) {
                ready.store(true, Ordering::SeqCst);
            }
            emit(events, Event::Ready { generation, cwd });
        } else if *current_attempt == Some(attempt_id) {
            *current_attempt = None;
            in_flight.store(false, Ordering::SeqCst);
            if status != 0 {
                resume_required.store(true, Ordering::SeqCst);
            }
            if resume_required.load(Ordering::SeqCst) {
                resume_confirmed.store(true, Ordering::SeqCst);
            }
            if !resume_required.load(Ordering::SeqCst) {
                ready.store(true, Ordering::SeqCst);
            }
            emit(
                events,
                Event::AttemptCompleted {
                    attempt_id,
                    status,
                    cwd,
                },
            );
        }
    }
    true
}

fn write_all_fd(fd: RawFd, mut bytes: &[u8]) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !bytes.is_empty() {
        // SAFETY: byte slice is readable and fd is an owned PTY descriptor.
        let count = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if count > 0 {
            bytes = &bytes[count as usize..];
            continue;
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        return Err(error);
    }
    Ok(())
}

fn signal_foreground(master: RawFd, signal: i32, events: &mpsc::SyncSender<Event>) {
    // SAFETY: master is an open PTY descriptor.
    let process_group = unsafe { libc::tcgetpgrp(master) };
    if process_group > 0 {
        // SAFETY: negative pid addresses the foreground process group.
        if unsafe { libc::kill(-process_group, signal) } == 0 {
            if signal == libc::SIGINT {
                emit(events, Event::InterruptSent { process_group });
            } else {
                emit(
                    events,
                    Event::TerminationSent {
                        signal,
                        process_group,
                    },
                );
            }
        } else {
            emit(
                events,
                Event::Error {
                    operation: "signal",
                    message: io::Error::last_os_error().to_string(),
                },
            );
        }
    } else {
        emit(
            events,
            Event::Error {
                operation: "foreground process group",
                message: io::Error::last_os_error().to_string(),
            },
        );
    }
}

fn force_kill_shell(child: &ChildProcess, events: &mpsc::SyncSender<Event>) {
    // The foreground job may have changed or already exited after an earlier
    // signal. A force kill is explicit authority to kill both the current
    // foreground process group and the Bash session leader.
    let foreground = unsafe { libc::tcgetpgrp(child.master) };
    if foreground > 0 {
        unsafe {
            libc::kill(-foreground, libc::SIGKILL);
        }
    }
    unsafe {
        libc::kill(-child.pid, libc::SIGKILL);
        libc::kill(child.pid, libc::SIGKILL);
    }
    emit(
        events,
        Event::TerminationSent {
            signal: libc::SIGKILL,
            process_group: if foreground > 0 {
                foreground
            } else {
                child.pid
            },
        },
    );
}

fn shell_quote(bytes: &[u8]) -> String {
    let mut result = String::from("'");
    for &byte in bytes {
        if byte == b'\'' {
            result.push_str("'\\''");
        } else {
            result.push(char::from(byte));
        }
    }
    result.push('\'');
    result
}

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut result = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut result, "{byte:02x}").unwrap();
    }
    result
}

fn set_nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: fcntl queries and updates flags on an owned descriptor.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn set_terminal_echo(fd: RawFd, enabled: bool) {
    let mut settings = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: settings points to writable storage and fd is an open PTY.
    if unsafe { libc::tcgetattr(fd, settings.as_mut_ptr()) } != 0 {
        return;
    }
    // SAFETY: tcgetattr initialized settings on success.
    let mut settings = unsafe { settings.assume_init() };
    if enabled {
        settings.c_lflag |= libc::ECHO;
    } else {
        settings.c_lflag &= !libc::ECHO;
    }
    // SAFETY: settings is initialized and fd is an open PTY.
    unsafe {
        libc::tcsetattr(fd, libc::TCSANOW, &settings);
    }
}

fn close_fd(fd: RawFd) {
    if fd >= 0 {
        unsafe {
            libc::close(fd);
        }
    }
}
fn emit(sender: &mpsc::SyncSender<Event>, event: Event) {
    let _ = sender.send(event);
}
fn running_process(pid: libc::pid_t) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

fn reap_with_deadline(pid: libc::pid_t, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let mut status = 0;
        if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } == pid {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    unsafe {
        libc::kill(pid, libc::SIGKILL);
    }
    // A child can linger in an uninterruptible/exiting state on macOS even
    // after SIGKILL. Never turn controller teardown into an unbounded join.
    let kill_deadline = Instant::now() + timeout;
    while Instant::now() < kill_deadline {
        let mut status = 0;
        if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } == pid {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn decode_wait_status(status: i32) -> (Option<i32>, Option<i32>) {
    if libc::WIFEXITED(status) {
        (Some(libc::WEXITSTATUS(status)), None)
    } else if libc::WIFSIGNALED(status) {
        (None, Some(libc::WTERMSIG(status)))
    } else {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tampered_step_is_unknown_and_never_written() {
        let controller = ShellController::spawn().unwrap();
        loop {
            if matches!(
                controller.recv_timeout(Duration::from_secs(5)).unwrap(),
                Event::Ready { .. }
            ) {
                break;
            }
        }
        assert!(controller.ready.swap(false, Ordering::SeqCst));
        assert!(!controller.in_flight.swap(true, Ordering::SeqCst));
        let path = controller.steps_dir.path().join("tampered.bash");
        fs::write(&path, b"printf 'reviewed'\n").unwrap();
        let reviewed_hash = hex_sha256(b"printf 'reviewed'\n");
        fs::write(&path, b"printf 'changed'\n").unwrap();
        controller
            .send(Command::Dispatch {
                attempt_id: 999,
                path,
                sha256: reviewed_hash,
            })
            .unwrap();
        loop {
            let event = controller.recv_timeout(Duration::from_secs(5)).unwrap();
            if matches!(
                event,
                Event::AttemptUnknown {
                    attempt_id: 999,
                    reason: UnknownReason::IntegrityMismatch
                }
            ) {
                break;
            }
        }
    }
}
