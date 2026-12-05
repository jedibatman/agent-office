//! Opening the database and running its migrations.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

use crate::error::Error;

/// Embedded migrations, applied in order. Migration `i` (0-based) brings the
/// schema to version `i + 1`, recorded in `PRAGMA user_version`.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_init.sql"),
    include_str!("migrations/0002_session_turns.sql"),
    include_str!("migrations/0003_deleted_pages.sql"),
    include_str!("migrations/0004_unattended.sql"),
    include_str!("migrations/0005_list_fields.sql"),
];

/// The schema version this build creates and expects.
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

const BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

/// Opens (or creates) the database at `path`: WAL mode, a 5000 ms busy
/// timeout, foreign keys on, and every pending migration applied. Opening an
/// up-to-date database changes nothing.
pub fn open(path: &Path) -> Result<Connection, Error> {
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    let mode: String = conn.pragma_update_and_check(None, "journal_mode", "wal", |r| r.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(Error::Io(std::io::Error::other(
            "database could not switch to WAL mode",
        )));
    }
    conn.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> Result<(), Error> {
    // Read the version inside an IMMEDIATE transaction so two openers can't
    // both apply the same migration.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current: u32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if current > SCHEMA_VERSION {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "database schema is newer than this build",
        )));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
    }
    tx.commit()?;
    Ok(())
}
