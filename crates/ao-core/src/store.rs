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
use crate::sessions::{LabelRule, OpenLabelRule};

pub struct Store {
    pub(crate) conn: Connection,
    bus: EventBus,
    /// How each agent host labels a session's folder, if there is a rule.
    pub(crate) label_rule: Option<LabelRule>,
    /// How each agent host labels the control that opens a session, if
    /// there is a rule.
    pub(crate) open_label_rule: Option<OpenLabelRule>,
}

impl Store {
    /// Opens (or creates) the database at `path` and applies migrations.
    /// Each open starts a new event `boot` with `seq` 0.
    pub fn open(path: &Path) -> Result<Self, Error> {
        Ok(Self {
            conn: db::open(path)?,
            bus: EventBus::new(),
            label_rule: None,
            open_label_rule: None,
        })
    }

    /// Sets the label rule, used for every session label from now on (see
    /// [`session_label`](crate::sessions::session_label)). It is told each
    /// session's host.
    pub fn set_label_rule(&mut self, rule: LabelRule) {
        self.label_rule = Some(rule);
    }

    /// Sets the open label rule, used for every
    /// [`OwnerStatus::open_label`](crate::model::OwnerStatus::open_label)
    /// from now on. It is told each session's host. Without one, every
    /// `open_label` is `None`.
    pub fn set_open_label_rule(&mut self, rule: OpenLabelRule) {
        self.open_label_rule = Some(rule);
    }

    /// A receiver for every event sent from now on. Subscribe before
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

    /// Every page plus the position it was read at. An event that follows a
    /// commit is sent only from a store call, so none can land between the
    /// two reads. [`Event::ListeningChanged`] may, and does no harm: it
    /// changes nothing stored, and whoever reports whether a session can be
    /// reached looks after this position, so the change is in that reply.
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

#[cfg(test)]
mod tests {
    use tokio::sync::broadcast::error::TryRecvError;

    use super::*;
    use crate::model::{PageId, SessionId};

    fn event() -> Event {
        Event::PageChanged {
            page: PageId("p".into()),
            version: 1,
            revision: 1,
            session: SessionId("s".into()),
        }
    }

    fn open() -> (tempfile::TempDir, Store) {
        let dir = tempfile::TempDir::new().unwrap();
        let store = Store::open(&dir.path().join("agent-office.sqlite")).unwrap();
        (dir, store)
    }

    #[test]
    fn dropped_transaction_sends_nothing() {
        let (_dir, store) = open();
        let mut rx = store.subscribe();
        {
            let tx = store.write_tx().unwrap();
            tx.emit(event());
        }
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        assert_eq!(store.position().1, 0);
    }

    #[test]
    fn failed_commit_sends_nothing() {
        let (_dir, store) = open();
        let mut rx = store.subscribe();
        let tx = store.write_tx().unwrap();
        // The foreign key is checked only at COMMIT, so the commit itself fails.
        tx.execute_batch("PRAGMA defer_foreign_keys = ON").unwrap();
        tx.execute(
            "INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms,
                                  made_by_person, status)
             VALUES ('x', 'no-such-page', 1, 'message', 'c', '{}', 1, 1, 'held')",
            [],
        )
        .unwrap();
        tx.emit(event());
        assert!(matches!(tx.commit(), Err(Error::Db(_))));
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        assert_eq!(store.position().1, 0);
        let rows: i64 = store
            .conn
            .query_row("SELECT count(*) FROM answers", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn committed_transaction_sends_after_commit() {
        let (dir, store) = open();
        let mut rx = store.subscribe();
        let tx = store.write_tx().unwrap();
        tx.execute(
            "INSERT INTO sessions (id, folder, records_dir, first_seen_ms, last_seen_ms)
             VALUES ('s', 'f', 'c', 1, 1)",
            [],
        )
        .unwrap();
        tx.emit(event());
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        tx.commit().unwrap();
        let env = rx.try_recv().unwrap();
        assert_eq!((env.seq, env.event), (1, event()));
        let other = db::open(&dir.path().join("agent-office.sqlite")).unwrap();
        let seen: i64 = other
            .query_row("SELECT count(*) FROM sessions WHERE id = 's'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(seen, 1);
    }
}
