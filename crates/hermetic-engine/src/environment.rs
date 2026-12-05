#![allow(clippy::missing_errors_doc)]

use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{CryptoError, KEY_BYTES, NONCE_BYTES, open, random_bytes, seal};
use crate::secure_store::{SecretStore, SecretStoreError};

pub const MASTER_KEY_ID: &str = "hermetic.master.v1";
pub const DEFAULT_ENVIRONMENT_NAME: &str = "default";

const RESERVED: &[&str] = &[
    "BASH_ENV",
    "BASHOPTS",
    "CDPATH",
    "ENV",
    "FPATH",
    "GLOBIGNORE",
    "HOME",
    "IFS",
    "LANG",
    "LC_ALL",
    "LOGNAME",
    "PATH",
    "PROMPT_COMMAND",
    "SHELLOPTS",
    "TERM",
    "TMPDIR",
    "USER",
];

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EnvironmentValue {
    Literal { value: Vec<u8> },
    SecureReference { account: String },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EnvironmentEntry {
    pub name: String,
    pub value: EnvironmentValue,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EnvironmentSummary {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub current_revision_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EnvironmentRevisionSummary {
    pub id: String,
    pub environment_id: String,
    pub revision: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EnvironmentVariableDescriptor {
    pub name: String,
    pub secret_backed: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EnvironmentVariableEditDescriptor {
    pub name: String,
    pub secret_backed: bool,
    pub value_placeholder: String,
}

#[derive(Debug)]
pub struct ResolvedEnvironment {
    pub revision_id: String,
    pub values: Vec<(String, Zeroizing<Vec<u8>>)>,
    pub masking_values: Vec<Zeroizing<Vec<u8>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletionConfirmation {
    environment_id: String,
    current_revision_id: String,
    reference_count: u64,
}

impl DeletionConfirmation {
    #[must_use]
    pub fn reference_count(&self) -> u64 {
        self.reference_count
    }
}

#[derive(Debug)]
pub enum EnvironmentError {
    Database(rusqlite::Error),
    Serialization(serde_json::Error),
    Crypto(CryptoError),
    SecureStore(SecretStoreError),
    NotFound(String),
    Invalid(String),
    Referenced(u64),
    StaleConfirmation,
}

impl fmt::Display for EnvironmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "database error: {error}"),
            Self::Serialization(error) => write!(formatter, "serialization error: {error}"),
            Self::Crypto(error) => error.fmt(formatter),
            Self::SecureStore(error) => error.fmt(formatter),
            Self::NotFound(id) => write!(formatter, "environment object '{id}' was not found"),
            Self::Invalid(message) => formatter.write_str(message),
            Self::Referenced(count) => write!(formatter, "environment has {count} run references"),
            Self::StaleConfirmation => {
                formatter.write_str("environment deletion confirmation is stale")
            }
        }
    }
}

impl std::error::Error for EnvironmentError {}

impl From<rusqlite::Error> for EnvironmentError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Database(value)
    }
}
impl From<serde_json::Error> for EnvironmentError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}
impl From<CryptoError> for EnvironmentError {
    fn from(value: CryptoError) -> Self {
        Self::Crypto(value)
    }
}
impl From<SecretStoreError> for EnvironmentError {
    fn from(value: SecretStoreError) -> Self {
        Self::SecureStore(value)
    }
}

pub struct EnvironmentService {
    connection: Connection,
    secrets: Arc<dyn SecretStore>,
}

impl EnvironmentService {
    pub fn initialize(
        path: impl AsRef<Path>,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Self, EnvironmentError> {
        match crate::startup_timing::measure("master_key_lookup", || secrets.get(MASTER_KEY_ID)) {
            Ok(key) if key.len() == KEY_BYTES => {}
            Ok(_) => {
                return Err(EnvironmentError::Invalid(
                    "master key has an invalid length".into(),
                ));
            }
            Err(SecretStoreError::Missing) => {
                let key = Zeroizing::new(random_bytes::<KEY_BYTES>()?.to_vec());
                crate::startup_timing::measure("master_key_create", || {
                    secrets.put(MASTER_KEY_ID, &key)
                })?;
            }
            Err(error) => return Err(error.into()),
        }
        Self::open(path, secrets)
    }

    pub fn open(
        path: impl AsRef<Path>,
        secrets: Arc<dyn SecretStore>,
    ) -> Result<Self, EnvironmentError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 13 {
            return Err(EnvironmentError::Invalid(format!(
                "environment service requires schema version 13, found {version}"
            )));
        }
        let key =
            crate::startup_timing::measure("master_key_lookup", || secrets.get(MASTER_KEY_ID))?;
        if key.len() != KEY_BYTES {
            return Err(EnvironmentError::Invalid(
                "master key has an invalid length".into(),
            ));
        }
        Ok(Self {
            connection,
            secrets,
        })
    }

    pub fn store_secret(&self, value: &[u8]) -> Result<String, EnvironmentError> {
        let account = format!("hermetic.secret.{}", Uuid::new_v4());
        self.secrets.put(&account, value)?;
        Ok(account)
    }

    pub fn create(
        &mut self,
        project_id: &str,
        name: &str,
        entries: &[EnvironmentEntry],
    ) -> Result<(EnvironmentSummary, EnvironmentRevisionSummary), EnvironmentError> {
        validate_name(name)?;
        validate_entries(entries)?;
        let environment_id = Uuid::new_v4().to_string();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let project_exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = ?1)",
            [project_id],
            |row| row.get(0),
        )?;
        if !project_exists {
            return Err(EnvironmentError::NotFound(project_id.into()));
        }
        let created_at = utc_now(&transaction)?;
        transaction.execute(
            "INSERT INTO environments(id, project_id, name, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![environment_id, project_id, name, created_at],
        )?;
        let revision = insert_revision(&transaction, &*self.secrets, &environment_id, 1, entries)?;
        transaction.execute(
            "UPDATE environments SET current_revision_id = ?1 WHERE id = ?2",
            params![revision.id, environment_id],
        )?;
        transaction.commit()?;
        Ok((
            EnvironmentSummary {
                id: environment_id,
                project_id: project_id.into(),
                name: name.into(),
                current_revision_id: revision.id.clone(),
            },
            revision,
        ))
    }

    pub fn ensure_default(&mut self, project_id: &str) -> Result<(), EnvironmentError> {
        if self.list(project_id)?.is_empty() {
            self.create(project_id, DEFAULT_ENVIRONMENT_NAME, &[])?;
        }
        Ok(())
    }

    pub fn edit(
        &mut self,
        environment_id: &str,
        entries: &[EnvironmentEntry],
    ) -> Result<EnvironmentRevisionSummary, EnvironmentError> {
        validate_entries(entries)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let next: Option<u64> = transaction
            .query_row(
                "SELECT MAX(revision) + 1 FROM environment_revisions WHERE environment_id = ?1",
                [environment_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        let revision = insert_revision(
            &transaction,
            &*self.secrets,
            environment_id,
            next.ok_or_else(|| EnvironmentError::NotFound(environment_id.into()))?,
            entries,
        )?;
        transaction.execute(
            "UPDATE environments SET current_revision_id = ?1 WHERE id = ?2",
            params![revision.id, environment_id],
        )?;
        transaction.commit()?;
        Ok(revision)
    }

    pub fn edit_preserving(
        &mut self,
        environment_id: &str,
        entries: &[EnvironmentEntry],
        preserved_names: &HashSet<String>,
    ) -> Result<EnvironmentRevisionSummary, EnvironmentError> {
        let current_revision_id: String = self
            .connection
            .query_row(
                "SELECT current_revision_id FROM environments WHERE id = ?1",
                [environment_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| EnvironmentError::NotFound(environment_id.into()))?;
        let mut current_entries = self
            .decrypt_entries(&current_revision_id)?
            .into_iter()
            .map(|entry| (entry.name.clone(), entry))
            .collect::<std::collections::HashMap<_, _>>();
        let merged = entries
            .iter()
            .map(|entry| {
                if preserved_names.contains(&entry.name) {
                    current_entries.remove(&entry.name).ok_or_else(|| {
                        EnvironmentError::Invalid(format!(
                            "cannot preserve missing environment variable '{}'",
                            entry.name
                        ))
                    })
                } else {
                    Ok(entry.clone())
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.edit(environment_id, &merged)
    }

    pub fn duplicate(
        &mut self,
        environment_id: &str,
        new_name: &str,
    ) -> Result<(EnvironmentSummary, EnvironmentRevisionSummary), EnvironmentError> {
        let (project_id, revision_id): (String, String) = self
            .connection
            .query_row(
                "SELECT project_id, current_revision_id FROM environments WHERE id = ?1",
                [environment_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| EnvironmentError::NotFound(environment_id.into()))?;
        let entries = self.decrypt_entries(&revision_id)?;
        self.create(&project_id, new_name, &entries)
    }

    pub fn list(&self, project_id: &str) -> Result<Vec<EnvironmentSummary>, EnvironmentError> {
        let mut statement = self.connection.prepare(
            "SELECT id, project_id, name, current_revision_id FROM environments WHERE project_id = ?1 ORDER BY name",
        )?;
        Ok(statement
            .query_map([project_id], |row| {
                Ok(EnvironmentSummary {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    current_revision_id: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub fn current_revision_id(&self, environment_id: &str) -> Result<String, EnvironmentError> {
        self.connection
            .query_row(
                "SELECT current_revision_id FROM environments WHERE id = ?1",
                [environment_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| EnvironmentError::NotFound(environment_id.into()))
    }

    pub fn discover(
        &self,
        revision_id: &str,
    ) -> Result<Vec<EnvironmentVariableDescriptor>, EnvironmentError> {
        let mut statement = self.connection.prepare(
            "SELECT name, secret_backed FROM environment_entry_index WHERE revision_id = ?1 ORDER BY name",
        )?;
        let values = statement
            .query_map([revision_id], |row| {
                Ok(EnvironmentVariableDescriptor {
                    name: row.get(0)?,
                    secret_backed: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        if values.is_empty() {
            let exists: bool = self.connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM environment_revisions WHERE id = ?1)",
                [revision_id],
                |row| row.get(0),
            )?;
            if !exists {
                return Err(EnvironmentError::NotFound(revision_id.into()));
            }
        }
        Ok(values)
    }

    pub fn describe_for_operator_edit(
        &self,
        revision_id: &str,
    ) -> Result<Vec<EnvironmentVariableEditDescriptor>, EnvironmentError> {
        self.decrypt_entries(revision_id)?
            .into_iter()
            .map(|entry| {
                let (secret_backed, value_placeholder) = match entry.value {
                    EnvironmentValue::Literal { value } => (
                        false,
                        String::from_utf8(value).map_err(|_| {
                            EnvironmentError::Invalid(format!(
                                "environment variable '{}' is not valid UTF-8",
                                entry.name
                            ))
                        })?,
                    ),
                    EnvironmentValue::SecureReference { .. } => (true, "********".to_string()),
                };
                Ok(EnvironmentVariableEditDescriptor {
                    name: entry.name,
                    secret_backed,
                    value_placeholder,
                })
            })
            .collect()
    }

    pub fn resolve_once(&self, revision_id: &str) -> Result<ResolvedEnvironment, EnvironmentError> {
        let entries = self.decrypt_entries(revision_id)?;
        let mut values = Vec::with_capacity(entries.len());
        let mut masking_values = Vec::new();
        for entry in entries {
            let (value, secret) = match entry.value {
                EnvironmentValue::Literal { value } => (Zeroizing::new(value), false),
                EnvironmentValue::SecureReference { account } => {
                    (self.secrets.get(&account)?, true)
                }
            };
            if value.contains(&0) {
                return Err(EnvironmentError::Invalid(format!(
                    "environment variable {} contains NUL",
                    entry.name
                )));
            }
            if secret && !value.is_empty() {
                masking_values.push(Zeroizing::new(value.to_vec()));
            }
            values.push((entry.name, value));
        }
        Ok(ResolvedEnvironment {
            revision_id: revision_id.into(),
            values,
            masking_values,
        })
    }

    /// Return every configured value plus secure-store reference identifiers for
    /// operator export masking. This is never exposed through agent discovery.
    pub fn export_masking_values(
        &self,
        revision_id: &str,
    ) -> Result<Vec<Zeroizing<Vec<u8>>>, EnvironmentError> {
        let entries = self.decrypt_entries(revision_id)?;
        let mut values = Vec::new();
        for entry in entries {
            match entry.value {
                EnvironmentValue::Literal { value } => {
                    if !value.is_empty() {
                        values.push(Zeroizing::new(value));
                    }
                }
                EnvironmentValue::SecureReference { account } => {
                    if !account.is_empty() {
                        values.push(Zeroizing::new(account.as_bytes().to_vec()));
                    }
                    let value = self.secrets.get(&account)?;
                    if !value.is_empty() {
                        values.push(Zeroizing::new(value.to_vec()));
                    }
                }
            }
        }
        Ok(values)
    }

    pub fn validate_revision_scope(
        &self,
        revision_id: &str,
        version_id: &str,
    ) -> Result<(), EnvironmentError> {
        let matches: bool = self.connection.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM environment_revisions er
                JOIN environments e ON e.id = er.environment_id
                JOIN runbook_versions rv ON rv.id = ?2
                JOIN runbooks r ON r.id = rv.runbook_id
                JOIN sessions s ON s.id = r.session_id
                WHERE er.id = ?1 AND e.project_id = s.project_id
             )",
            params![revision_id, version_id],
            |row| row.get(0),
        )?;
        if matches {
            Ok(())
        } else {
            Err(EnvironmentError::Invalid(
                "environment revision is absent or outside the runbook project".into(),
            ))
        }
    }

    pub fn plan_delete(
        &self,
        environment_id: &str,
    ) -> Result<DeletionConfirmation, EnvironmentError> {
        let current_revision_id: String = self
            .connection
            .query_row(
                "SELECT current_revision_id FROM environments WHERE id = ?1",
                [environment_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| EnvironmentError::NotFound(environment_id.into()))?;
        let count = self.reference_count(environment_id)?;
        Ok(DeletionConfirmation {
            environment_id: environment_id.into(),
            current_revision_id,
            reference_count: count,
        })
    }

    pub fn confirm_delete(
        &mut self,
        confirmation: &DeletionConfirmation,
    ) -> Result<(), EnvironmentError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: Option<String> = transaction
            .query_row(
                "SELECT current_revision_id FROM environments WHERE id = ?1",
                [&confirmation.environment_id],
                |row| row.get(0),
            )
            .optional()?;
        if current.as_deref() != Some(&confirmation.current_revision_id) {
            return Err(EnvironmentError::StaleConfirmation);
        }
        let count: u64 = transaction.query_row(
            "SELECT count(*) FROM runs r JOIN environment_revisions er ON er.id = r.environment_revision_id WHERE er.environment_id = ?1",
            [&confirmation.environment_id], |row| row.get(0),
        )?;
        if count != confirmation.reference_count {
            return Err(EnvironmentError::StaleConfirmation);
        }
        if count != 0 {
            return Err(EnvironmentError::Referenced(count));
        }
        transaction.execute("DELETE FROM environment_entry_index WHERE revision_id IN (SELECT id FROM environment_revisions WHERE environment_id = ?1)", [&confirmation.environment_id])?;
        transaction.execute(
            "DELETE FROM environment_revisions WHERE environment_id = ?1",
            [&confirmation.environment_id],
        )?;
        transaction.execute(
            "DELETE FROM environments WHERE id = ?1",
            [&confirmation.environment_id],
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn decrypt_entries(
        &self,
        revision_id: &str,
    ) -> Result<Vec<EnvironmentEntry>, EnvironmentError> {
        let (key_id, nonce, ciphertext): (String, Vec<u8>, Vec<u8>) = self
            .connection
            .query_row(
                "SELECT key_id, nonce, encrypted_payload FROM environment_revisions WHERE id = ?1",
                [revision_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| EnvironmentError::NotFound(revision_id.into()))?;
        let nonce: [u8; NONCE_BYTES] = nonce
            .try_into()
            .map_err(|_| EnvironmentError::Invalid("stored environment nonce is invalid".into()))?;
        let key = self.secrets.get(&key_id)?;
        let aad = environment_aad(revision_id);
        let plaintext = open(&key, &nonce, aad.as_bytes(), &ciphertext)?;
        Ok(serde_json::from_slice(&plaintext)?)
    }

    fn reference_count(&self, environment_id: &str) -> Result<u64, EnvironmentError> {
        Ok(self.connection.query_row(
            "SELECT count(*) FROM runs r JOIN environment_revisions er ON er.id = r.environment_revision_id WHERE er.environment_id = ?1",
            [environment_id], |row| row.get(0),
        )?)
    }
}

fn insert_revision(
    transaction: &rusqlite::Transaction<'_>,
    secrets: &dyn SecretStore,
    environment_id: &str,
    revision: u64,
    entries: &[EnvironmentEntry],
) -> Result<EnvironmentRevisionSummary, EnvironmentError> {
    let id = Uuid::new_v4().to_string();
    let key = secrets.get(MASTER_KEY_ID)?;
    let nonce = random_bytes::<NONCE_BYTES>()?;
    let plaintext = Zeroizing::new(serde_json::to_vec(entries)?);
    let ciphertext = seal(&key, &nonce, environment_aad(&id).as_bytes(), &plaintext)?;
    transaction.execute(
        "INSERT INTO environment_revisions(id, environment_id, revision, key_id, nonce, encrypted_payload, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, environment_id, revision, MASTER_KEY_ID, nonce.as_slice(), ciphertext, utc_now(transaction)?],
    )?;
    for entry in entries {
        transaction.execute(
            "INSERT INTO environment_entry_index(revision_id, name, secret_backed) VALUES (?1, ?2, ?3)",
            params![id, entry.name, matches!(entry.value, EnvironmentValue::SecureReference { .. })],
        )?;
    }
    Ok(EnvironmentRevisionSummary {
        id,
        environment_id: environment_id.into(),
        revision,
    })
}

fn validate_name(name: &str) -> Result<(), EnvironmentError> {
    if name.trim().is_empty() {
        Err(EnvironmentError::Invalid(
            "environment name must not be empty".into(),
        ))
    } else {
        Ok(())
    }
}

pub fn validate_entries(entries: &[EnvironmentEntry]) -> Result<(), EnvironmentError> {
    let mut names = HashSet::new();
    for entry in entries {
        let valid = !entry.name.is_empty()
            && (entry.name.as_bytes()[0].is_ascii_alphabetic() || entry.name.starts_with('_'));
        let valid = valid
            && entry
                .name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid {
            return Err(EnvironmentError::Invalid(format!(
                "invalid environment variable name {}",
                entry.name
            )));
        }
        if RESERVED.contains(&entry.name.as_str()) {
            return Err(EnvironmentError::Invalid(format!(
                "environment variable {} is reserved by the host baseline",
                entry.name
            )));
        }
        if !names.insert(&entry.name) {
            return Err(EnvironmentError::Invalid(format!(
                "duplicate environment variable {}",
                entry.name
            )));
        }
        if matches!(&entry.value, EnvironmentValue::SecureReference { account } if account.is_empty())
        {
            return Err(EnvironmentError::Invalid(
                "secure-store reference must be opaque and nonempty".into(),
            ));
        }
    }
    Ok(())
}

fn environment_aad(revision_id: &str) -> String {
    format!("hermetic/environment/v1/{revision_id}")
}

fn utc_now(connection: &Connection) -> Result<String, rusqlite::Error> {
    connection.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
        row.get(0)
    })
}
