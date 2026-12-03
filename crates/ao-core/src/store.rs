//! The store: the service's only database connection.
//!
//! Every store call runs on one thread, so the connection is used through
//! `&self`. Writes run in IMMEDIATE transactions.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::types::Type;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use serde_json::Value;

use crate::db;
use crate::error::Error;

pub struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    /// Opens (or creates) the database at `path` and applies migrations.
    pub fn open(path: &Path) -> Result<Self, Error> {
        Ok(Self {
            conn: db::open(path)?,
        })
    }

    /// Starts a write transaction that takes the write lock up front.
    pub(crate) fn write_tx(&self) -> Result<Transaction<'_>, Error> {
        Ok(Transaction::new_unchecked(
            &self.conn,
            TransactionBehavior::Immediate,
        )?)
    }
}

/// The current time in milliseconds since the Unix epoch, UTC.
pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Parses JSON the store wrote earlier. A failure means the database was
/// changed outside the store; the error never carries the text.
pub(crate) fn stored_json(text: &str) -> Result<Value, Error> {
    serde_json::from_str(text).map_err(|_| {
        Error::Db(rusqlite::Error::FromSqlConversionFailure(
            0,
            Type::Text,
            "stored JSON is unreadable".into(),
        ))
    })
}
