#![allow(clippy::missing_errors_doc)]

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{CryptoError, KEY_BYTES, NONCE_BYTES, open, random_bytes, seal};
use crate::environment::MASTER_KEY_ID;
use crate::secure_store::{SecretStore, SecretStoreError};

#[derive(Clone, Copy, Debug)]
pub struct CaptureLimits {
    pub maximum_chunk_bytes: usize,
    pub maximum_run_bytes: u64,
}

impl Default for CaptureLimits {
    fn default() -> Self {
        Self {
            maximum_chunk_bytes: 256 * 1024,
            maximum_run_bytes: 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug)]
pub enum CaptureError {
    Database(rusqlite::Error),
    Io(std::io::Error),
    Crypto(CryptoError),
    SecureStore(SecretStoreError),
    Invalid(String),
    LimitExceeded,
    MissingChunk(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "capture database error: {error}"),
            Self::Io(error) => write!(formatter, "capture I/O error: {error}"),
            Self::Crypto(error) => error.fmt(formatter),
            Self::SecureStore(error) => error.fmt(formatter),
            Self::Invalid(message) => formatter.write_str(message),
            Self::LimitExceeded => formatter.write_str("capture limit exceeded"),
            Self::MissingChunk(path) => write!(formatter, "capture chunk is missing: {path}"),
        }
    }
}

impl std::error::Error for CaptureError {}
impl From<rusqlite::Error> for CaptureError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Database(value)
    }
}
impl From<std::io::Error> for CaptureError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<CryptoError> for CaptureError {
    fn from(value: CryptoError) -> Self {
        Self::Crypto(value)
    }
}
impl From<SecretStoreError> for CaptureError {
    fn from(value: SecretStoreError) -> Self {
        Self::SecureStore(value)
    }
}

pub struct CaptureHandle {
    run_id: String,
    key: Zeroizing<Vec<u8>>,
    next_sequence: u64,
    next_offset: u64,
    limits: CaptureLimits,
}

impl CaptureHandle {
    #[must_use]
    pub fn queued_memory_bound(&self) -> usize {
        self.limits.maximum_chunk_bytes
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReconciliationReport {
    pub temporary_files_removed: u64,
    pub orphan_files_removed: u64,
    pub runs_marked_incomplete: u64,
}

pub struct EncryptedCaptureStore {
    connection: Connection,
    root: PathBuf,
    secrets: Arc<dyn SecretStore>,
    limits: CaptureLimits,
}

impl EncryptedCaptureStore {
    pub fn open(
        database: impl AsRef<Path>,
        root: impl AsRef<Path>,
        secrets: Arc<dyn SecretStore>,
        limits: CaptureLimits,
    ) -> Result<Self, CaptureError> {
        if limits.maximum_chunk_bytes == 0 || limits.maximum_run_bytes == 0 {
            return Err(CaptureError::Invalid(
                "capture limits must be nonzero".into(),
            ));
        }
        let connection = Connection::open(database)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 13 {
            return Err(CaptureError::Invalid(format!(
                "capture requires schema version 13, found {version}"
            )));
        }
        fs::create_dir_all(root.as_ref())?;
        fs::set_permissions(root.as_ref(), fs::Permissions::from_mode(0o700))?;
        Ok(Self {
            connection,
            root: root.as_ref().to_path_buf(),
            secrets,
            limits,
        })
    }

    pub fn start(&mut self, run_id: &str) -> Result<CaptureHandle, CaptureError> {
        let master = self.secrets.get(MASTER_KEY_ID)?;
        if master.len() != KEY_BYTES {
            return Err(CaptureError::Invalid(
                "master key has an invalid length".into(),
            ));
        }
        let key = Zeroizing::new(random_bytes::<KEY_BYTES>()?.to_vec());
        let nonce = random_bytes::<NONCE_BYTES>()?;
        let wrapped = seal(&master, &nonce, wrap_aad(run_id).as_bytes(), &key)?;
        let run_dir = self.root.join(run_id);
        fs::create_dir_all(&run_dir)?;
        fs::set_permissions(&run_dir, fs::Permissions::from_mode(0o700))?;
        self.connection.execute(
            "INSERT INTO run_capture_keys(run_id, wrapping_key_id, nonce, wrapped_key, created_at) VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![run_id, MASTER_KEY_ID, nonce.as_slice(), wrapped],
        )?;
        self.connection.execute(
            "UPDATE runs SET capture_state = 'healthy' WHERE id = ?1",
            [run_id],
        )?;
        Ok(CaptureHandle {
            run_id: run_id.into(),
            key,
            next_sequence: 0,
            next_offset: 0,
            limits: self.limits,
        })
    }

    pub fn append(&mut self, handle: &mut CaptureHandle, bytes: &[u8]) -> Result<(), CaptureError> {
        if bytes.len() > handle.limits.maximum_chunk_bytes {
            return Err(CaptureError::LimitExceeded);
        }
        let byte_end = handle
            .next_offset
            .checked_add(bytes.len() as u64)
            .ok_or(CaptureError::LimitExceeded)?;
        if byte_end > handle.limits.maximum_run_bytes {
            return Err(CaptureError::LimitExceeded);
        }
        let id = Uuid::new_v4().to_string();
        let relative = format!("{}/{:020}-{id}.hcap", handle.run_id, handle.next_sequence);
        let final_path = self.root.join(&relative);
        let temporary_path = final_path.with_extension("tmp");
        let nonce = random_bytes::<NONCE_BYTES>()?;
        let aad = chunk_aad(
            &handle.run_id,
            handle.next_sequence,
            handle.next_offset,
            byte_end,
        );
        let ciphertext = seal(&handle.key, &nonce, aad.as_bytes(), bytes)?;
        let hash = hex_sha256(&ciphertext);
        atomic_write(&temporary_path, &final_path, &ciphertext)?;
        let observed = utc_now(&self.connection)?;
        self.connection.execute(
            "INSERT INTO transcript_chunks(id, run_id, chunk_sequence, byte_start, byte_end, observed_start, observed_end, relative_path, nonce, ciphertext_sha256, plaintext_bytes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9, ?10, ?6)",
            params![id, handle.run_id, handle.next_sequence, handle.next_offset, byte_end, observed, relative, nonce.as_slice(), hash, bytes.len()],
        )?;
        handle.next_sequence += 1;
        handle.next_offset = byte_end;
        Ok(())
    }

    pub fn resize(
        &self,
        handle: &CaptureHandle,
        rows: u16,
        columns: u16,
    ) -> Result<(), CaptureError> {
        if rows == 0 || columns == 0 {
            return Err(CaptureError::Invalid(
                "terminal size must be nonzero".into(),
            ));
        }
        self.connection.execute(
            "INSERT INTO transcript_resizes(run_id, sequence, byte_offset, rows, columns, observed_at)
             VALUES (?1, COALESCE((SELECT MAX(sequence) + 1 FROM transcript_resizes WHERE run_id = ?1), 0), ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![handle.run_id, handle.next_offset, rows, columns],
        )?;
        Ok(())
    }

    /// Raw capture is deliberately exposed only from this local operator-side type.
    pub fn read_raw_operator(&self, run_id: &str) -> Result<Zeroizing<Vec<u8>>, CaptureError> {
        let key = self.unwrap_key(run_id)?;
        let mut statement = self.connection.prepare(
            "SELECT chunk_sequence, byte_start, byte_end, relative_path, nonce, ciphertext_sha256 FROM transcript_chunks WHERE run_id = ?1 ORDER BY chunk_sequence",
        )?;
        let rows = statement
            .query_map([run_id], |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, u64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut output = Zeroizing::new(Vec::new());
        for (sequence, start, end, relative, nonce, expected_hash) in rows {
            let path = self.root.join(&relative);
            let mut ciphertext = Vec::new();
            OpenOptions::new()
                .read(true)
                .open(&path)
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        CaptureError::MissingChunk(relative.clone())
                    } else {
                        error.into()
                    }
                })?
                .read_to_end(&mut ciphertext)?;
            if hex_sha256(&ciphertext) != expected_hash {
                return Err(CryptoError::Authentication.into());
            }
            let nonce: [u8; NONCE_BYTES] = nonce
                .try_into()
                .map_err(|_| CaptureError::Invalid("stored capture nonce is invalid".into()))?;
            let plaintext = open(
                &key,
                &nonce,
                chunk_aad(run_id, sequence, start, end).as_bytes(),
                &ciphertext,
            )?;
            output.extend_from_slice(&plaintext);
        }
        Ok(output)
    }

    /// Decrypt only chunks intersecting the requested raw tail. The caller may request
    /// additional prefix bytes so masking can recognize a secret across the cut.
    pub fn read_raw_tail_operator(
        &self,
        run_id: &str,
        maximum_bytes: usize,
    ) -> Result<(Zeroizing<Vec<u8>>, bool), CaptureError> {
        if maximum_bytes == 0 || maximum_bytes > 128 * 1024 {
            return Err(CaptureError::Invalid(
                "transcript tail limit is invalid".into(),
            ));
        }
        let total: u64 = self.connection.query_row(
            "SELECT COALESCE(MAX(byte_end), 0) FROM transcript_chunks WHERE run_id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        let start = total.saturating_sub(maximum_bytes as u64);
        let key = self.unwrap_key(run_id)?;
        let mut statement = self.connection.prepare(
            "SELECT chunk_sequence, byte_start, byte_end, relative_path, nonce, ciphertext_sha256 FROM transcript_chunks WHERE run_id = ?1 AND byte_end > ?2 ORDER BY chunk_sequence",
        )?;
        let rows = statement
            .query_map(params![run_id, start], |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, u64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut output = Zeroizing::new(Vec::with_capacity(maximum_bytes));
        for (sequence, chunk_start, end, relative, nonce, expected_hash) in rows {
            let mut ciphertext = Vec::new();
            OpenOptions::new()
                .read(true)
                .open(self.root.join(&relative))
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        CaptureError::MissingChunk(relative.clone())
                    } else {
                        error.into()
                    }
                })?
                .read_to_end(&mut ciphertext)?;
            if hex_sha256(&ciphertext) != expected_hash {
                return Err(CryptoError::Authentication.into());
            }
            let nonce: [u8; NONCE_BYTES] = nonce
                .try_into()
                .map_err(|_| CaptureError::Invalid("stored capture nonce is invalid".into()))?;
            let plaintext = open(
                &key,
                &nonce,
                chunk_aad(run_id, sequence, chunk_start, end).as_bytes(),
                &ciphertext,
            )?;
            let skip = usize::try_from(start.saturating_sub(chunk_start)).map_err(|_| {
                CaptureError::Invalid("transcript tail offset exceeds platform size".into())
            })?;
            output.extend_from_slice(&plaintext[skip..]);
        }
        Ok((output, start > 0))
    }

    /// Read a bounded raw byte range and report the current capture length.
    pub fn read_raw_range_operator(
        &self,
        run_id: &str,
        start: u64,
        maximum_bytes: usize,
    ) -> Result<(Zeroizing<Vec<u8>>, u64), CaptureError> {
        if maximum_bytes == 0 || maximum_bytes > 192 * 1024 {
            return Err(CaptureError::Invalid(
                "transcript page limit is invalid".into(),
            ));
        }
        let total: u64 = self.connection.query_row(
            "SELECT COALESCE(MAX(byte_end), 0) FROM transcript_chunks WHERE run_id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        if start > total {
            return Err(CaptureError::Invalid(
                "transcript page offset exceeds capture".into(),
            ));
        }
        let end = start.saturating_add(maximum_bytes as u64).min(total);
        let key = self.unwrap_key(run_id)?;
        let mut statement = self.connection.prepare(
            "SELECT chunk_sequence, byte_start, byte_end, relative_path, nonce, ciphertext_sha256 FROM transcript_chunks WHERE run_id = ?1 AND byte_end > ?2 AND byte_start < ?3 ORDER BY chunk_sequence",
        )?;
        let rows = statement
            .query_map(params![run_id, start, end], |row| {
                Ok((
                    row.get::<_, u64>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, u64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let capacity = usize::try_from(end - start)
            .map_err(|_| CaptureError::Invalid("transcript page limit is invalid".into()))?;
        let mut output = Zeroizing::new(Vec::with_capacity(capacity));
        for (sequence, chunk_start, chunk_end, relative, nonce, expected_hash) in rows {
            let mut ciphertext = Vec::new();
            OpenOptions::new()
                .read(true)
                .open(self.root.join(&relative))
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        CaptureError::MissingChunk(relative.clone())
                    } else {
                        error.into()
                    }
                })?
                .read_to_end(&mut ciphertext)?;
            if hex_sha256(&ciphertext) != expected_hash {
                return Err(CryptoError::Authentication.into());
            }
            let nonce: [u8; NONCE_BYTES] = nonce
                .try_into()
                .map_err(|_| CaptureError::Invalid("stored capture nonce is invalid".into()))?;
            let plaintext = open(
                &key,
                &nonce,
                chunk_aad(run_id, sequence, chunk_start, chunk_end).as_bytes(),
                &ciphertext,
            )?;
            let from = usize::try_from(start.saturating_sub(chunk_start)).map_err(|_| {
                CaptureError::Invalid("transcript page offset exceeds platform size".into())
            })?;
            let to = usize::try_from(end.min(chunk_end) - chunk_start).map_err(|_| {
                CaptureError::Invalid("transcript page end exceeds platform size".into())
            })?;
            output.extend_from_slice(&plaintext[from..to]);
        }
        Ok((output, total))
    }

    pub fn reconcile(&mut self) -> Result<ReconciliationReport, CaptureError> {
        let mut report = ReconciliationReport::default();
        if self.root.exists() {
            for run_entry in fs::read_dir(&self.root)? {
                let run_entry = run_entry?;
                if !run_entry.file_type()?.is_dir() {
                    continue;
                }
                for entry in fs::read_dir(run_entry.path())? {
                    let entry = entry?;
                    if !entry.file_type()?.is_file() {
                        continue;
                    }
                    let path = entry.path();
                    if path.extension().is_some_and(|extension| extension == "tmp") {
                        fs::remove_file(path)?;
                        report.temporary_files_removed += 1;
                    } else if path
                        .extension()
                        .is_some_and(|extension| extension == "hcap")
                    {
                        let relative = path
                            .strip_prefix(&self.root)
                            .map_err(|_| CaptureError::Invalid("capture path escaped root".into()))?
                            .to_string_lossy()
                            .into_owned();
                        let known: bool = self.connection.query_row("SELECT EXISTS(SELECT 1 FROM transcript_chunks WHERE relative_path = ?1)", [&relative], |row| row.get(0))?;
                        if !known {
                            fs::remove_file(path)?;
                            report.orphan_files_removed += 1;
                        }
                    }
                }
            }
        }
        let mut statement = self
            .connection
            .prepare("SELECT DISTINCT run_id, relative_path FROM transcript_chunks")?;
        let manifests = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);
        for (run_id, relative) in manifests {
            if !self.root.join(relative).is_file() {
                let changed = self.connection.execute("UPDATE runs SET capture_state = 'incomplete', advancement = 'paused_storage', revision = revision + 1 WHERE id = ?1 AND capture_state != 'incomplete'", [&run_id])?;
                report.runs_marked_incomplete += changed as u64;
            }
        }
        Ok(report)
    }

    fn unwrap_key(&self, run_id: &str) -> Result<Zeroizing<Vec<u8>>, CaptureError> {
        let (key_id, nonce, wrapped): (String, Vec<u8>, Vec<u8>) = self.connection.query_row(
            "SELECT wrapping_key_id, nonce, wrapped_key FROM run_capture_keys WHERE run_id = ?1", [run_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).optional()?.ok_or_else(|| CaptureError::Invalid("capture key manifest is missing".into()))?;
        let master = self.secrets.get(&key_id)?;
        let nonce: [u8; NONCE_BYTES] = nonce
            .try_into()
            .map_err(|_| CaptureError::Invalid("stored wrapping nonce is invalid".into()))?;
        open(&master, &nonce, wrap_aad(run_id).as_bytes(), &wrapped).map_err(Into::into)
    }
}

fn atomic_write(temporary: &Path, final_path: &Path, bytes: &[u8]) -> Result<(), CaptureError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, final_path)?;
    if let Some(parent) = final_path.parent() {
        OpenOptions::new().read(true).open(parent)?.sync_all()?;
    }
    Ok(())
}

fn wrap_aad(run_id: &str) -> String {
    format!("hermetic/run-key/v1/{run_id}")
}
fn chunk_aad(run_id: &str, sequence: u64, start: u64, end: u64) -> String {
    format!("hermetic/transcript/v1/{run_id}/{sequence}/{start}/{end}")
}
fn utc_now(connection: &Connection) -> Result<String, rusqlite::Error> {
    connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
        row.get(0)
    })
}
fn hex_sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
