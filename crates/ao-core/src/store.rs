//! The store: the service's only database connection.
//!
//! Every store call runs on one thread, so the connection is used through
//! `&self`. Writes run in IMMEDIATE transactions, and the events a write
//! queues are sent only once it commits.

use std::cell::RefCell;
use std::ops::Deref;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::types::Type;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use serde_json::Value;
use tokio::sync::broadcast;

use crate::db;
use crate::error::Error;
use crate::events::{Envelope, Event, EventBus};
use crate::model::Snapshot;

pub struct Store {
    pub(crate) conn: Connection,
    bus: EventBus,
}

impl Store {
    /// Opens (or creates) the database at `path` and applies migrations.
    /// Each open starts a new event `boot` with `seq` 0.
    pub fn open(path: &Path) -> Result<Self, Error> {
        Ok(Self {
            conn: db::open(path)?,
            bus: EventBus::new(),
        })
    }

    /// A receiver for every event committed from now on. Subscribe before
    /// reading a [`snapshot`](Self::snapshot) so nothing falls in between.
    pub fn subscribe(&self) -> broadcast::Receiver<Envelope> {
        self.bus.subscribe()
    }

    /// The current `(boot, seq)`: the last event sent in this boot.
    pub fn position(&self) -> (ulid::Ulid, u64) {
        self.bus.position()
    }

    /// The bus itself, for callers off the store thread (subscribing, the
    /// position, and the `Resync` envelope for a lagged subscriber).
    pub fn bus(&self) -> &EventBus {
        &self.bus
    }

    /// Every page plus the position it was read at. Events are sent only
    /// from store calls, so none can land between the two reads.
    pub fn snapshot(&self) -> Result<Snapshot, Error> {
        let pages = self.pages()?;
        let (boot, seq) = self.position();
        Ok(Snapshot { boot, seq, pages })
    }

    /// Starts a write transaction that takes the write lock up front.
    pub(crate) fn write_tx(&self) -> Result<WriteTx<'_>, Error> {
        Ok(WriteTx {
            tx: Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?,
            bus: &self.bus,
            events: RefCell::new(Vec::new()),
        })
    }
}

/// A write transaction plus the events it queued. [`commit`](Self::commit)
/// sends them after the commit succeeds; dropping it rolls back and sends
/// nothing.
pub(crate) struct WriteTx<'a> {
    tx: Transaction<'a>,
    bus: &'a EventBus,
    events: RefCell<Vec<Event>>,
}

impl<'a> WriteTx<'a> {
    /// Queues an event to send if, and only if, this transaction commits.
    pub(crate) fn emit(&self, event: Event) {
        self.events.borrow_mut().push(event);
    }

    pub(crate) fn commit(self) -> Result<(), Error> {
        self.tx.commit()?;
        self.bus.send_all(self.events.into_inner());
        Ok(())
    }
}

impl<'a> Deref for WriteTx<'a> {
    type Target = Transaction<'a>;

    fn deref(&self) -> &Transaction<'a> {
        &self.tx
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
