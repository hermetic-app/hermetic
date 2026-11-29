use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::Value;

pub enum BeginReceipt {
    New,
    Pending,
    Completed(Value),
    Conflict,
}

pub struct OperatorReceipts {
    connection: Connection,
}

impl OperatorReceipts {
    pub fn open(path: &Path) -> Result<Self, String> {
        let connection = Connection::open(path).map_err(|error| error.to_string())?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())?;
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| error.to_string())?;
        if version != 12 {
            return Err(format!(
                "operator receipts require schema version 12, found {version}"
            ));
        }
        Ok(Self { connection })
    }

    pub fn begin(&mut self, key: &str, digest: &str) -> Result<BeginReceipt, String> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let existing: Option<(String, String, Option<String>)> = transaction
            .query_row(
                "SELECT command_sha256, state, response_json FROM operator_effect_receipts WHERE idempotency_key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        let outcome = match existing {
            Some((stored_digest, _, _)) if stored_digest != digest => BeginReceipt::Conflict,
            Some((_, state, _)) if state == "pending" => BeginReceipt::Pending,
            Some((_, _, Some(response))) => BeginReceipt::Completed(
                serde_json::from_str(&response).map_err(|error| error.to_string())?,
            ),
            Some(_) => return Err("operator receipt is corrupt".into()),
            None => {
                transaction
                    .execute(
                        "INSERT INTO operator_effect_receipts(idempotency_key, command_sha256, state, created_at) VALUES (?1, ?2, 'pending', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                        params![key, digest],
                    )
                    .map_err(|error| error.to_string())?;
                BeginReceipt::New
            }
        };
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(outcome)
    }

    pub fn complete(&mut self, key: &str, digest: &str, response: &Value) -> Result<(), String> {
        let encoded = serde_json::to_string(response).map_err(|error| error.to_string())?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| error.to_string())?;
        let changed = transaction
            .execute(
                "UPDATE operator_effect_receipts SET state = 'completed', response_json = ?3, completed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE idempotency_key = ?1 AND command_sha256 = ?2 AND state = 'pending'",
                params![key, digest, encoded],
            )
            .map_err(|error| error.to_string())?;
        if changed != 1 {
            return Err("operator receipt could not be completed".into());
        }
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(())
    }
}
