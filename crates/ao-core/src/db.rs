//! Opening the database and running its migrations.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::Error;

/// One embedded migration script.
struct Migration {
    sql: &'static str,
    /// The script rebuilds a table: it runs on its own, with foreign keys
    /// off, after a file backup of the database.
    rebuild: bool,
}

/// Embedded migrations, applied in order. Migration `i` (0-based) brings the
/// schema to version `i + 1`, recorded in `PRAGMA user_version`.
const MIGRATIONS: &[Migration] = &[
    Migration {
        sql: include_str!("migrations/0001_init.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0002_session_turns.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0003_deleted_pages.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0004_unattended.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0005_list_fields.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0006_blocks_type.sql"),
        rebuild: true,
    },
    Migration {
        sql: include_str!("migrations/0007_records_dir.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0008_replies.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0009_updates.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0010_host_ref.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0011_assets.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0012_session_host.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0013_version_types.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0014_settings.sql"),
        rebuild: false,
    },
    Migration {
        sql: include_str!("migrations/0015_answer_wakes.sql"),
        rebuild: false,
    },
];

/// The schema version this build creates and expects.
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

const BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

/// Opens (or creates) the database at `path`: WAL mode, a 5000 ms busy
/// timeout, foreign keys on, and every pending migration applied. Before a
/// pending table rebuild, an existing database is copied to
/// `<file>.pre-v<version>` beside it (see [`backup_before_rebuilds`]).
/// Opening an up-to-date database changes nothing.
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
    backup_before_rebuilds(&conn, path)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Reads `PRAGMA user_version` of the database at `path` without changing
/// anything: a read-only connection (so WAL is honoured), with the 5000 ms
/// busy timeout, and no migration. Any failure (no file, a busy or locked
/// database, a recovery in progress) is an error.
pub fn read_user_version(path: &Path) -> Result<u32, Error> {
    let conn = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    user_version(&conn)
}

fn user_version(conn: &Connection) -> Result<u32, Error> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

fn newer_schema() -> Error {
    Error::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "database schema is newer than this build",
    ))
}

/// Applies every pending migration. Plain migrations run together in one
/// immediate transaction; each rebuild runs alone after them, so whatever
/// came before it is committed first. Every transaction reads the version
/// again, so two openers never apply the same migration.
fn migrate(conn: &mut Connection) -> Result<(), Error> {
    loop {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut current = user_version(&tx)?;
        if current > SCHEMA_VERSION {
            return Err(newer_schema());
        }
        for migration in MIGRATIONS[current as usize..]
            .iter()
            .take_while(|m| !m.rebuild)
        {
            tx.execute_batch(migration.sql)?;
            current += 1;
            tx.pragma_update(None, "user_version", current)?;
        }
        tx.commit()?;
        if current == SCHEMA_VERSION {
            return Ok(());
        }
        rebuild(conn, current)?;
    }
}

/// Runs the rebuild that brings the schema from `from` to `from + 1`, unless
/// another opener got there first. Foreign keys are off from before its
/// transaction begins (the pragma does nothing inside one) until after it
/// ends; any row `foreign_key_check` reports rolls it back.
fn rebuild(conn: &Connection, from: u32) -> Result<(), Error> {
    let keys = ForeignKeysOff::new(conn)?;
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    if user_version(&tx)? != from {
        return Ok(());
    }
    tx.execute_batch(MIGRATIONS[from as usize].sql)?;
    let violations: i64 =
        tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    if violations > 0 {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "migration to schema {to} stopped: {violations} rows refer to missing rows; \
                 the database is unchanged. Rename the backup ending `.pre-v{to}` before \
                 trying again, so the next try writes a fresh one",
                to = from + 1
            ),
        )));
    }
    tx.pragma_update(None, "user_version", from + 1)?;
    tx.commit()?;
    keys.restore()
}

/// Turns foreign keys off on a connection and back on when dropped, so they
/// come back on in every path, errors included. Must be made outside any
/// transaction, and dropped after the transaction it covers.
struct ForeignKeysOff<'a> {
    conn: &'a Connection,
    restored: bool,
}

impl<'a> ForeignKeysOff<'a> {
    fn new(conn: &'a Connection) -> Result<Self, Error> {
        conn.pragma_update(None, "foreign_keys", false)?;
        let guard = Self {
            conn,
            restored: false,
        };
        let on: bool = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        if on {
            return Err(Error::Io(std::io::Error::other(
                "foreign keys could not be turned off for a table rebuild",
            )));
        }
        Ok(guard)
    }

    /// Turns foreign keys back on, reporting a failure.
    fn restore(mut self) -> Result<(), Error> {
        self.restored = true;
        self.conn.pragma_update(None, "foreign_keys", true)?;
        Ok(())
    }
}

impl Drop for ForeignKeysOff<'_> {
    fn drop(&mut self) {
        if !self.restored {
            let _ = self.conn.pragma_update(None, "foreign_keys", true);
        }
    }
}

/// Before each table rebuild still pending on an existing database (version
/// 1 or more), writes a consistent copy of it to `<file>.pre-v<version>`,
/// where `<version>` is the version the rebuild brings it to. The copy goes
/// to a uniquely named temporary file first, which is then hard-linked into
/// place: a link never replaces a file, so a backup already there is kept,
/// openers racing each other both go on, and a crash mid-copy leaves at most
/// a temporary file, never a torn backup. The temporary file is removed in
/// every path.
fn backup_before_rebuilds(conn: &Connection, path: &Path) -> Result<(), Error> {
    let current = user_version(conn)?;
    if current == 0 {
        return Ok(());
    }
    for (i, migration) in MIGRATIONS.iter().enumerate() {
        let version = i as u32 + 1;
        if migration.rebuild && current < version {
            let backup = sibling(path, &format!(".pre-v{version}"))?;
            if !backup.exists() {
                backup_to(conn, path, &backup)?;
            }
        }
    }
    Ok(())
}

fn backup_to(conn: &Connection, path: &Path, backup: &Path) -> Result<(), Error> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp = sibling(
        path,
        &format!(
            ".backup-{}-{nanos}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ),
    )?;
    let copied = copy_and_link(conn, &temp, backup);
    let removed = match std::fs::remove_file(&temp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::Io(e)),
        _ => Ok(()),
    };
    copied.and(removed)
}

fn copy_and_link(conn: &Connection, temp: &Path, backup: &Path) -> Result<(), Error> {
    let temp_str = temp.to_str().ok_or_else(|| {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "database path is not UTF-8",
        ))
    })?;
    conn.execute("VACUUM INTO ?1", [temp_str])?;
    // Durable before it is linked: a `.pre-v6` that exists holds its bytes.
    std::fs::File::open(temp)?.sync_all()?;
    match std::fs::hard_link(temp, backup) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(Error::Io(e)),
        _ => Ok(()),
    }
}

/// `path` with `suffix` added to its file name.
fn sibling(path: &Path, suffix: &str) -> Result<PathBuf, Error> {
    let mut name = path
        .file_name()
        .ok_or_else(|| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "database path has no file name",
            ))
        })?
        .to_os_string();
    name.push(suffix);
    Ok(path.with_file_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection at the version before the rebuild, holding an answer
    /// whose page is missing.
    fn violating() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        let rebuild = MIGRATIONS.iter().position(|m| m.rebuild).unwrap();
        for m in &MIGRATIONS[..rebuild] {
            conn.execute_batch(m.sql).unwrap();
        }
        conn.pragma_update(None, "user_version", rebuild as u32)
            .unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        conn.execute(
            "INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms, \
                                  made_by_person, status) \
             VALUES ('a', 'missing', 1, 'answer', 'c', '{}', 1, 1, 'held')",
            [],
        )
        .unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        conn
    }

    fn foreign_keys(conn: &Connection) -> bool {
        conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn failed_rebuild_turns_foreign_keys_back_on() {
        let conn = violating();
        let from = user_version(&conn).unwrap();
        let err = rebuild(&conn, from).unwrap_err();
        assert!(
            matches!(&err, Error::Io(e) if e.to_string().contains("refer to missing rows")),
            "{err:?}"
        );
        assert!(foreign_keys(&conn));
        assert!(conn.is_autocommit());
        assert_eq!(user_version(&conn).unwrap(), from);
    }

    #[test]
    fn skipped_rebuild_turns_foreign_keys_back_on() {
        let conn = violating();
        let from = user_version(&conn).unwrap();
        // Another opener already applied it: nothing runs, no check fails.
        rebuild(&conn, from - 1).unwrap();
        assert!(foreign_keys(&conn));
        assert!(conn.is_autocommit());
        assert_eq!(user_version(&conn).unwrap(), from);
    }

    #[test]
    fn rebuild_inside_a_transaction_is_refused() {
        let conn = violating();
        conn.execute_batch("BEGIN").unwrap();
        assert!(ForeignKeysOff::new(&conn).is_err());
        assert!(foreign_keys(&conn));
    }

    #[test]
    fn read_user_version_reads_without_creating_or_migrating() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        assert!(read_user_version(&path).is_err());
        assert!(!path.exists(), "a read created the file");
        drop(open(&path).unwrap());
        assert_eq!(read_user_version(&path).unwrap(), SCHEMA_VERSION);
        let older = Connection::open(&path).unwrap();
        older
            .pragma_update(None, "user_version", SCHEMA_VERSION - 1)
            .unwrap();
        drop(older);
        assert_eq!(read_user_version(&path).unwrap(), SCHEMA_VERSION - 1);
    }
}
