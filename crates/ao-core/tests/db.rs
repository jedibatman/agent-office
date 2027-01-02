mod common;

use std::path::PathBuf;

use ao_core::Error;
use ao_core::error::TypeChangeRefusal;
use ao_core::model::{AnswerStatus, PageType};
use rusqlite::Connection;
use tempfile::TempDir;

fn db_path(home: &TempDir) -> PathBuf {
    home.path().join("agent-office.sqlite")
}

fn user_version(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn schema_sql(conn: &Connection) -> Vec<(String, String)> {
    let mut stmt = conn
        .prepare("SELECT name, ifnull(sql, '') FROM sqlite_master ORDER BY type, name")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// One column as `pragma_table_info` reports it: name, declared type,
/// NOT NULL, and its position in the primary key (0 when not part of it).
type Col = (&'static str, &'static str, bool, i64);

/// A column's name, type, whether it is NOT NULL, and its primary-key
/// position.
type Column = (String, String, bool, i64);

/// The `replies` table's columns, in order.
const REPLIES_COLUMNS: &[Col] = &[
    ("seq", "INTEGER", false, 1),
    ("id", "TEXT", true, 0),
    ("page_id", "TEXT", true, 0),
    ("to_id", "TEXT", true, 0),
    ("thread_id", "TEXT", true, 0),
    ("session_id", "TEXT", true, 0),
    ("client_id", "TEXT", true, 0),
    ("text", "TEXT", true, 0),
    ("made_ms", "INTEGER", true, 0),
];

/// The `update_setting` table's columns, in order.
const UPDATE_SETTING_COLUMNS: &[Col] = &[
    ("id", "INTEGER", false, 1),
    ("mode", "TEXT", true, 0),
    ("channel", "TEXT", false, 0),
    ("changed_ms", "INTEGER", true, 0),
];

/// The `update_state` table's columns, in order.
const UPDATE_STATE_COLUMNS: &[Col] = &[
    ("id", "INTEGER", false, 1),
    ("last_check_ms", "INTEGER", false, 0),
    ("last_error_code", "TEXT", false, 0),
    ("last_error_detail", "TEXT", false, 0),
    ("latest_version", "TEXT", false, 0),
    ("latest_tag", "TEXT", false, 0),
    ("latest_url", "TEXT", false, 0),
    ("notified_version", "TEXT", false, 0),
    ("skipped_json", "TEXT", true, 0),
    ("last_install_json", "TEXT", false, 0),
    ("installing_json", "TEXT", false, 0),
];

/// The `assets` table's columns, in order.
const ASSETS_COLUMNS: &[Col] = &[
    ("sha256", "TEXT", true, 1),
    ("media_type", "TEXT", true, 0),
    ("size", "INTEGER", true, 0),
    ("width", "INTEGER", true, 0),
    ("height", "INTEGER", true, 0),
    ("uploaded_ms", "INTEGER", true, 0),
    ("bytes", "BLOB", true, 0),
];

/// The `page_version_assets` table's columns, in order.
const PAGE_VERSION_ASSETS_COLUMNS: &[Col] = &[
    ("page_id", "TEXT", true, 1),
    ("version", "INTEGER", true, 2),
    ("sha256", "TEXT", true, 3),
];

/// The settings table's columns, in order.
const SETTINGS_COLUMNS: &[Col] = &[
    ("name", "TEXT", true, 1),
    ("is_on", "INTEGER", true, 0),
    ("changed_ms", "INTEGER", true, 0),
];

/// The tables migration 11 adds.
const ASSET_TABLES: [&str; 2] = ["assets", "page_version_assets"];

/// The columns migration 13 adds, as (table, column).
const TYPE_COLUMNS: [(&str, &str); 2] = [("page_versions", "type"), ("answers", "page_type")];
/// The column migration 15 adds: the wake that covered the answer.
const WAKE_MARK: (&str, &str) = ("answers", "woken_ms");

fn want_columns(cols: &[Col]) -> Vec<Column> {
    cols.iter()
        .map(|&(n, t, nn, pk)| (n.to_string(), t.to_string(), nn, pk))
        .collect()
}

/// The table's foreign keys as (from column, to table, to column), sorted.
fn foreign_keys(conn: &Connection, table: &str) -> Vec<(String, String, String)> {
    let mut fks = rows(
        conn,
        "SELECT \"from\", \"table\", \"to\" FROM pragma_foreign_key_list(?1)",
        [table],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    fks.sort();
    fks
}

/// The columns of each unique index on the table, comma-joined, sorted.
fn unique_columns(conn: &Connection, table: &str) -> Vec<String> {
    let mut unique: Vec<String> = rows(
        conn,
        "SELECT group_concat(ii.name, ',') FROM pragma_index_list(?1) il \
         JOIN pragma_index_info(il.name) ii WHERE il.\"unique\" = 1 GROUP BY il.name",
        [table],
        |r| r.get(0),
    );
    unique.sort();
    unique
}

fn columns(conn: &Connection, table: &str) -> Vec<Column> {
    rows(
        conn,
        "SELECT name, type, \"notnull\", pk FROM pragma_table_info(?1) ORDER BY cid",
        [table],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )
}

fn rows<T, P: rusqlite::Params>(
    conn: &Connection,
    sql: &str,
    params: P,
    f: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Vec<T> {
    conn.prepare(sql)
        .unwrap()
        .query_map(params, f)
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn open_creates_schema_v1() {
    let home = TempDir::new().unwrap();
    let conn = ao_core::open(&db_path(&home)).unwrap();
    assert_eq!(user_version(&conn), 15);

    const T: &str = "TEXT";
    const I: &str = "INTEGER";
    let expected: &[(&str, &[Col])] = &[
        (
            "pages",
            &[
                ("id", T, true, 1),
                ("type", T, true, 0),
                ("title", T, true, 0),
                ("session_id", T, true, 0),
                ("current_version", I, true, 0),
                ("created_ms", I, true, 0),
                ("unattended_requested_version", I, false, 0),
                ("last_stop_ms", I, false, 0),
                ("pinned_ms", I, false, 0),
                ("updated_ms", I, true, 0),
            ],
        ),
        (
            "page_versions",
            &[
                ("page_id", T, true, 1),
                ("version", I, true, 2),
                ("data_json", T, true, 0),
                ("created_ms", I, true, 0),
                ("type", T, true, 0),
            ],
        ),
        (
            "page_state",
            &[
                ("page_id", T, true, 1),
                ("state_json", T, true, 0),
                ("revision", I, true, 0),
            ],
        ),
        (
            "answers",
            &[
                ("seq", I, false, 1),
                ("id", T, true, 0),
                ("page_id", T, true, 0),
                ("version", I, true, 0),
                ("kind", T, true, 0),
                ("client_id", T, true, 0),
                ("data_json", T, true, 0),
                ("anchor_json", T, false, 0),
                ("made_ms", I, true, 0),
                ("made_by_person", I, true, 0),
                ("status", T, true, 0),
                ("claim_token", T, false, 0),
                ("lease_until_ms", I, false, 0),
                ("taken_ms", I, false, 0),
                ("set_aside_ms", I, false, 0),
                ("set_aside_reason", T, false, 0),
                ("on_requested", I, true, 0),
                ("page_type", T, true, 0),
                ("woken_ms", I, false, 0),
            ],
        ),
        (
            "sessions",
            &[
                ("id", T, true, 1),
                ("folder", T, true, 0),
                ("records_dir", T, true, 0),
                ("first_seen_ms", I, true, 0),
                ("last_seen_ms", I, true, 0),
                ("turn", T, true, 0),
                ("last_hook_ms", I, false, 0),
                ("path_env", T, false, 0),
                ("host_ref", T, false, 0),
                ("host", T, true, 0),
                ("woken_ms", I, false, 0),
                ("interrupted", I, true, 0),
                ("outer_session", T, false, 0),
            ],
        ),
        (
            "runs",
            &[
                ("id", T, true, 1),
                ("session_id", T, true, 0),
                ("started_ms", I, true, 0),
                ("ended_ms", I, false, 0),
                ("exit_code", I, false, 0),
                ("outcome", T, false, 0),
                ("answer_ids_json", T, true, 0),
                ("pid", I, false, 0),
                ("stopped_ms", I, false, 0),
            ],
        ),
        (
            "browser_sessions",
            &[
                ("token_hash", T, true, 1),
                ("created_ms", I, true, 0),
                ("last_seen_ms", I, true, 0),
            ],
        ),
        (
            "pair_codes",
            &[
                ("code_hash", T, true, 1),
                ("expires_ms", I, true, 0),
                ("used_ms", I, false, 0),
            ],
        ),
        (
            "deleted_pages",
            &[
                ("id", T, true, 1),
                ("last_version", I, true, 0),
                ("deleted_ms", I, true, 0),
            ],
        ),
        (
            "unattended_setting",
            &[
                ("id", I, false, 1),
                ("is_on", I, true, 0),
                ("on_ms", I, false, 0),
                ("changed_ms", I, true, 0),
            ],
        ),
        ("replies", REPLIES_COLUMNS),
        ("update_setting", UPDATE_SETTING_COLUMNS),
        ("update_state", UPDATE_STATE_COLUMNS),
        ("assets", ASSETS_COLUMNS),
        ("page_version_assets", PAGE_VERSION_ASSETS_COLUMNS),
        ("settings", SETTINGS_COLUMNS),
    ];

    let mut tables: Vec<String> = rows(
        &conn,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        [],
        |r| r.get(0),
    );
    tables.sort();
    let mut want: Vec<String> = expected.iter().map(|(t, _)| t.to_string()).collect();
    want.sort();
    assert_eq!(tables, want);

    for (table, cols) in expected {
        assert_eq!(
            columns(&conn, table),
            want_columns(cols),
            "columns of {table}"
        );
    }

    // Foreign keys: (table, from column, to table, to column). Only
    // page_version_assets points at page_versions, so pruning versions never
    // touches answers.
    let mut fks: Vec<(String, String, String, String)> = Vec::new();
    for (table, _) in expected {
        for (from, to_table, to) in foreign_keys(&conn, table) {
            fks.push((table.to_string(), from, to_table, to));
        }
    }
    fks.sort();
    let fk = |t: &str, f: &str, to: &str, column: &str| {
        (
            t.to_string(),
            f.to_string(),
            to.to_string(),
            column.to_string(),
        )
    };
    assert_eq!(
        fks,
        [
            fk("answers", "page_id", "pages", "id"),
            fk("page_state", "page_id", "pages", "id"),
            fk("page_version_assets", "page_id", "page_versions", "page_id"),
            fk("page_version_assets", "sha256", "assets", "sha256"),
            fk("page_version_assets", "version", "page_versions", "version"),
            fk("page_versions", "page_id", "pages", "id"),
            fk("replies", "page_id", "pages", "id"),
            fk("replies", "thread_id", "answers", "id"),
            fk("replies", "to_id", "answers", "id"),
        ]
    );

    // Named indexes (auto-created ones for UNIQUE and PRIMARY KEY are excluded).
    let mut indexes: Vec<(String, String, String)> = rows(
        &conn,
        "SELECT name, tbl_name, sql FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    indexes.sort();
    let names: Vec<(&str, &str)> = indexes
        .iter()
        .map(|(n, t, _)| (n.as_str(), t.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("answers_by_status", "answers"),
            ("page_version_assets_by_asset", "page_version_assets"),
            ("pages_by_session", "pages"),
            ("replies_by_page", "replies"),
            ("replies_by_thread", "replies"),
            ("runs_by_session_started", "runs"),
            ("runs_open_by_session", "runs"),
        ]
    );
    let (_, _, runs_open) = indexes
        .iter()
        .find(|(name, ..)| name == "runs_open_by_session")
        .unwrap();
    assert!(runs_open.starts_with("CREATE UNIQUE INDEX"), "{runs_open}");
    assert!(runs_open.contains("WHERE ended_ms IS NULL"), "{runs_open}");

    // answers: seq is the AUTOINCREMENT delivery order (which creates
    // sqlite_sequence); id and (page_id, client_id) are each unique.
    let has_sequence: bool = conn
        .query_row(
            "SELECT count(*) = 1 FROM sqlite_master WHERE name = 'sqlite_sequence'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(has_sequence);
    assert_eq!(
        unique_columns(&conn, "answers"),
        ["id", "page_id,client_id"]
    );
    // replies: the same pattern, with client ids unique per page.
    assert_eq!(
        unique_columns(&conn, "replies"),
        ["id", "page_id,client_id"]
    );
}

#[test]
fn one_open_run_per_session() {
    let home = TempDir::new().unwrap();
    let conn = ao_core::open(&db_path(&home)).unwrap();
    let insert = "INSERT INTO runs (id, session_id, started_ms, ended_ms) VALUES (?1, 's1', 1, ?2)";
    conn.execute(insert, rusqlite::params!["r1", None::<i64>])
        .unwrap();
    assert!(
        conn.execute(insert, rusqlite::params!["r2", None::<i64>])
            .is_err()
    );
    // Ended runs don't count toward the limit.
    conn.execute(insert, rusqlite::params!["r3", Some(2_i64)])
        .unwrap();
    conn.execute(insert, rusqlite::params!["r4", Some(3_i64)])
        .unwrap();
}

#[test]
fn open_uses_wal_and_busy_timeout() {
    let home = TempDir::new().unwrap();
    let conn = ao_core::open(&db_path(&home)).unwrap();
    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    let timeout: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap();
    assert_eq!(timeout, 5000);
    let fks: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fks, 1);
}

#[test]
fn open_is_idempotent() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let before = {
        let conn = ao_core::open(&path).unwrap();
        conn.execute(
            "INSERT INTO sessions (id, folder, records_dir, first_seen_ms, last_seen_ms) \
             VALUES ('s1', 'f', 'c', 1, 2)",
            [],
        )
        .unwrap();
        schema_sql(&conn)
    };

    assert!(before.iter().any(|(name, _)| name == "deleted_pages"));
    assert!(before.iter().any(|(name, _)| name == "unattended_setting"));
    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(schema_sql(&conn), before);
    let n: i64 = conn
        .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn migration_0002_adds_turn_columns() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    {
        // A version-1 database as M1 left it, holding one session row.
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("../src/migrations/0001_init.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute(
            "INSERT INTO sessions (id, folder, config_dir, first_seen_ms, last_seen_ms) \
             VALUES ('s1', '/f', '/c', 1, 2)",
            [],
        )
        .unwrap();
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    let row: (String, String, i64, i64, String, Option<i64>) = conn
        .query_row(
            "SELECT folder, records_dir, first_seen_ms, last_seen_ms, turn, last_hook_ms \
               FROM sessions WHERE id = 's1'",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(row, ("/f".into(), "/c".into(), 1, 2, "idle".into(), None));

    // The turn takes only 'busy' or 'idle'.
    conn.execute("UPDATE sessions SET turn = 'busy' WHERE id = 's1'", [])
        .unwrap();
    assert!(
        conn.execute("UPDATE sessions SET turn = 'done' WHERE id = 's1'", [])
            .is_err()
    );
}

#[test]
fn migration_0003_adds_deleted_pages() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let page_sql = "SELECT id, type, title, session_id, current_version, created_ms FROM pages";
    let read_page = |conn: &Connection| -> (String, String, String, String, i64, i64) {
        conn.query_row(page_sql, [], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })
        .unwrap()
    };
    let before = {
        // A version-2 database as M3 left it, holding one page.
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("../src/migrations/0001_init.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../src/migrations/0002_session_turns.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 2).unwrap();
        conn.execute_batch(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms) \
             VALUES ('p1', 'options', 'A Page', 's1', 4, 7); \
             INSERT INTO page_state (page_id, state_json, revision) VALUES ('p1', '{}', 1); \
             INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES ('p1', 4, '{}', 7);",
        )
        .unwrap();
        read_page(&conn)
    };

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(read_page(&conn), before);
    assert_eq!(list_fields(&conn, "p1"), (None, 7));
    let n: i64 = conn
        .query_row("SELECT count(*) FROM deleted_pages", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);

    // The id follows the page id rule, and the last version is 1 or more.
    let insert = "INSERT INTO deleted_pages (id, last_version, deleted_ms) VALUES (?1, ?2, 1)";
    conn.execute(insert, rusqlite::params!["p1", 4]).unwrap();
    for (id, version) in [("Bad_Id", 1), ("", 1), ("p2", 0)] {
        assert!(
            conn.execute(insert, rusqlite::params![id, version])
                .is_err(),
            "{id:?} {version}"
        );
    }
}

#[test]
fn migration_0004_adds_unattended_setting() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let page_sql = "SELECT id, type, title, session_id, current_version, created_ms, \
                           unattended_requested_version, last_stop_ms FROM pages";
    type Page = (
        String,
        String,
        String,
        String,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
    );
    let read_page = |conn: &Connection| -> Page {
        conn.query_row(page_sql, [], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })
        .unwrap()
    };
    let run_sql = "SELECT id, session_id, started_ms, ended_ms, exit_code, outcome, \
                          answer_ids_json FROM runs";
    type Run = (String, String, i64, i64, i64, String, String);
    let read_run = |conn: &Connection| -> Run {
        conn.query_row(run_sql, [], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .unwrap()
    };
    let (page_before, run_before) = {
        // A version-3 database as page delete left it: a requested page and
        // a closed run.
        let conn = Connection::open(&path).unwrap();
        for sql in [
            include_str!("../src/migrations/0001_init.sql"),
            include_str!("../src/migrations/0002_session_turns.sql"),
            include_str!("../src/migrations/0003_deleted_pages.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 3).unwrap();
        conn.execute_batch(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms, \
                                unattended_requested_version, last_stop_ms) \
             VALUES ('p1', 'options', 'A Page', 's1', 2, 7, 2, 9); \
             INSERT INTO page_state (page_id, state_json, revision) VALUES ('p1', '{}', 1); \
             INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES ('p1', 2, '{}', 7); \
             INSERT INTO sessions (id, folder, config_dir, first_seen_ms, last_seen_ms) \
             VALUES ('s1', '/f', '/c', 1, 2); \
             INSERT INTO runs (id, session_id, started_ms, ended_ms, exit_code, outcome, \
                               answer_ids_json) \
             VALUES ('r1', 's1', 3, 4, 1, 'failed', '[\"a\"]');",
        )
        .unwrap();
        (read_page(&conn), read_run(&conn))
    };

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    // A request made under M3's rules no longer counts: the person never
    // saw the mark M4 shows.
    let mut page_after = page_before;
    page_after.6 = None;
    assert_eq!(read_page(&conn), page_after);
    assert_eq!(list_fields(&conn, "p1"), (None, 7));
    assert_eq!(read_run(&conn), run_before);
    let pid: Option<i64> = conn
        .query_row("SELECT pid FROM runs WHERE id = 'r1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(pid, None);
    let path_env: Option<String> = conn
        .query_row("SELECT path_env FROM sessions WHERE id = 's1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(path_env, None);
    drop(conn);

    let store = ao_core::Store::open(&path).unwrap();
    assert_eq!(
        store.unattended_setting().unwrap(),
        ao_core::settings::UnattendedSetting {
            on: false,
            on_ms: None,
            changed_ms: 0,
        }
    );
    // The setting is one row and only 0 or 1.
    let conn = ao_core::open(&path).unwrap();
    assert!(
        conn.execute(
            "INSERT INTO unattended_setting (id, is_on, changed_ms) VALUES (2, 0, 0)",
            []
        )
        .is_err()
    );
    assert!(
        conn.execute("UPDATE unattended_setting SET is_on = 2", [])
            .is_err()
    );
}

/// A page's `pinned_ms` and `updated_ms`.
fn list_fields(conn: &Connection, page: &str) -> (Option<i64>, i64) {
    conn.query_row(
        "SELECT pinned_ms, updated_ms FROM pages WHERE id = ?1",
        [page],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

/// The first four migrations, as a version-4 database has them.
const MIGRATIONS_TO_V4: [&str; 4] = [
    include_str!("../src/migrations/0001_init.sql"),
    include_str!("../src/migrations/0002_session_turns.sql"),
    include_str!("../src/migrations/0003_deleted_pages.sql"),
    include_str!("../src/migrations/0004_unattended.sql"),
];

/// The first five migrations, as a version-5 database has them.
const MIGRATIONS_TO_V5: [&str; 5] = [
    MIGRATIONS_TO_V4[0],
    MIGRATIONS_TO_V4[1],
    MIGRATIONS_TO_V4[2],
    MIGRATIONS_TO_V4[3],
    include_str!("../src/migrations/0005_list_fields.sql"),
];

/// A version-5 database at `path` built from its scripts, in WAL mode as the
/// UX polish build left it, through a plain connection.
fn v5_database(path: &std::path::Path) -> Connection {
    let conn = Connection::open(path).unwrap();
    let mode: String = conn
        .pragma_update_and_check(None, "journal_mode", "wal", |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    for sql in MIGRATIONS_TO_V5 {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 5).unwrap();
    conn
}

#[test]
fn migration_0005_adds_list_fields() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    // Every column a version-4 database has, for the before-and-after check.
    let page_sql = "SELECT id, type, title, session_id, current_version, created_ms, \
                           unattended_requested_version, last_stop_ms FROM pages ORDER BY id";
    let other_sql = "SELECT page_id || '|' || version || '|' || data_json || '|' || created_ms \
                       FROM page_versions \
                     UNION ALL \
                     SELECT page_id || '|' || state_json || '|' || revision FROM page_state \
                     ORDER BY 1";
    type Page = (
        String,
        String,
        String,
        String,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
    );
    let read = |conn: &Connection| -> (Vec<Page>, Vec<String>) {
        let pages = rows(conn, page_sql, [], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        });
        (pages, rows(conn, other_sql, [], |r| r.get(0)))
    };
    let before = {
        // A version-4 database as M4 left it: page p1 at version 2, created
        // at 5000 with its version 2 published at 7000; page p2 has lost its
        // version row, so it falls back to its own creation time.
        let conn = Connection::open(&path).unwrap();
        for sql in MIGRATIONS_TO_V4 {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 4).unwrap();
        conn.execute_batch(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms, \
                                unattended_requested_version, last_stop_ms) \
             VALUES ('p1', 'options', 'A Page', 's1', 2, 5000, 2, 6000), \
                    ('p2', 'report', 'Other', 's1', 1, 3000, NULL, NULL); \
             INSERT INTO page_state (page_id, state_json, revision) \
             VALUES ('p1', '{\"status\":\"x\"}', 3), ('p2', '{}', 1); \
             INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES ('p1', 1, '{\"v\":1}', 5000), ('p1', 2, '{\"v\":2}', 7000);",
        )
        .unwrap();
        read(&conn)
    };

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(list_fields(&conn, "p1"), (None, 7000));
    assert_eq!(list_fields(&conn, "p2"), (None, 3000));
    assert_eq!(read(&conn), before);
}

#[test]
fn open_refuses_a_newer_schema() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    {
        let conn = ao_core::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
    }
    assert!(matches!(
        ao_core::open(&path),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::InvalidData
    ));
}

/// One sample per variant. The exhaustive match fails to compile when a
/// variant is added, and the length check catches a sample left out.
fn sample_of_every_variant() -> Vec<Error> {
    let all = vec![
        Error::NotFound,
        Error::Exists,
        Error::TooLarge { what: "bytes" },
        Error::InvalidData {
            path: "questions[0].options".into(),
        },
        Error::MissingWhy {
            path: "questions[0].options[0].why".into(),
        },
        Error::StrayWhy {
            path: "questions[0].options[1].why".into(),
        },
        Error::UnclearChoice {
            path: "asks[0].choices".into(),
        },
        Error::StaleVersion { current: 2 },
        Error::RevisionMismatch { current: 3 },
        Error::ClientIdReused,
        Error::VersionGone,
        Error::LeaseLost,
        Error::BadTransition {
            from: AnswerStatus::Taken,
            op: "set_aside",
        },
        Error::RunOpen,
        Error::NotOwner,
        Error::Protected,
        Error::AnswersPending {
            held: 2,
            claimed: 1,
        },
        Error::PageRewriting,
        Error::TypeChangeRefused {
            current: PageType::Work,
            why: TypeChangeRefusal::LiveRows,
        },
        Error::SocketPathTooLong { len: 120, max: 103 },
        Error::AlreadyRunning,
        Error::Io(std::io::Error::other("x")),
        Error::Db(rusqlite::Error::InvalidQuery),
    ];
    for e in &all {
        match e {
            Error::NotFound
            | Error::Exists
            | Error::TooLarge { .. }
            | Error::InvalidData { .. }
            | Error::MissingWhy { .. }
            | Error::StrayWhy { .. }
            | Error::UnclearChoice { .. }
            | Error::StaleVersion { .. }
            | Error::RevisionMismatch { .. }
            | Error::ClientIdReused
            | Error::VersionGone
            | Error::LeaseLost
            | Error::BadTransition { .. }
            | Error::RunOpen
            | Error::NotOwner
            | Error::Protected
            | Error::AnswersPending { .. }
            | Error::PageRewriting
            | Error::TypeChangeRefused { .. }
            | Error::SocketPathTooLong { .. }
            | Error::AlreadyRunning
            | Error::Io(_)
            | Error::Db(_) => {}
        }
    }
    assert_eq!(all.len(), 23, "one sample per Error variant");
    all
}

#[test]
fn error_codes_are_stable() {
    let codes: Vec<&str> = sample_of_every_variant().iter().map(Error::code).collect();
    assert_eq!(
        codes,
        [
            "not_found",
            "exists",
            "too_large",
            "invalid_data",
            "missing_why",
            "stray_why",
            "unclear_choice",
            "stale_version",
            "revision_mismatch",
            "client_id_reused",
            "version_gone",
            "lease_lost",
            "bad_transition",
            "run_open",
            "not_owner",
            "protected",
            "answers_pending",
            "page_rewriting",
            "type_change_refused",
            "socket_path_too_long",
            "already_running",
            "io",
            "db",
        ]
    );
    for code in codes {
        assert!(
            code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
            "{code} is not lowercase"
        );
    }

    // The detail the routes send for the delete refusals.
    let details: Vec<String> = sample_of_every_variant()
        .iter()
        .filter(|e| matches!(e.code(), "not_owner" | "protected" | "answers_pending"))
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        details,
        [
            "not_owner",
            "protected",
            "answers_pending: held=2 claimed=1"
        ]
    );

    // Each refused type change says what to do, with the page's own type.
    let refused = |current, why| Error::TypeChangeRefused { current, why }.to_string();
    assert_eq!(
        refused(PageType::Work, TypeChangeRefusal::LiveRows),
        "type_change_refused: this page's type is `work`, and checks and work pages can't change \
         type, nor can another page become one: their rows are live state, which a change would \
         erase. Publish under a new id"
    );
    assert_eq!(
        refused(PageType::Options, TypeChangeRefusal::NotOwner),
        "type_change_refused: this page's type is `options` and another session owns it. Only the \
         owner can change its type. If you meant a page of your own, use another id. If you mean \
         to take this one over, publish it as `options` first, then change its type"
    );
}

/// The SQL that undid M4's schema change (version 4 back to 3), kept as a
/// fixture after the README dropped its rollback steps.
const ROLLBACK_V4: &str = include_str!("fixtures/rollback_v4.sql");

/// Every table and index name, and each listed table's columns, sorted.
fn schema_shape(conn: &Connection, tables: &[&str]) -> (Vec<String>, Vec<Vec<Column>>) {
    let names = rows(
        conn,
        "SELECT name FROM sqlite_master WHERE type IN ('table', 'index')
           AND name NOT LIKE 'sqlite_%' ORDER BY name",
        [],
        |r| r.get(0),
    );
    // By name: a column the rollback adds back comes last.
    let columns = tables
        .iter()
        .map(|table| {
            let mut cols = columns(conn, table);
            cols.sort();
            cols
        })
        .collect();
    (names, columns)
}

#[test]
fn rollback_v4_fixture_restores_v3_schema() {
    let rollback = ROLLBACK_V4.trim();
    const TABLES: [&str; 4] = ["pages", "sessions", "runs", "answers"];

    let v3 = TempDir::new().unwrap();
    let want = {
        let conn = Connection::open(db_path(&v3)).unwrap();
        for sql in [
            include_str!("../src/migrations/0001_init.sql"),
            include_str!("../src/migrations/0002_session_turns.sql"),
            include_str!("../src/migrations/0003_deleted_pages.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        schema_shape(&conn, &TABLES)
    };

    // Built by hand: this build opens to a later version.
    let v4 = TempDir::new().unwrap();
    let conn = Connection::open(db_path(&v4)).unwrap();
    for sql in MIGRATIONS_TO_V4 {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 4).unwrap();
    conn.execute_batch(rollback).unwrap();
    assert_eq!(user_version(&conn), 3);
    assert_eq!(schema_shape(&conn, &TABLES), want);
}

/// The SQL that undid the UX polish's schema change (version 5 back to 4),
/// kept as a fixture.
const ROLLBACK_V5: &str = include_str!("fixtures/rollback_v5.sql");

#[test]
fn rollback_v5_fixture_restores_v4_schema() {
    let rollback = ROLLBACK_V5.trim();
    const TABLES: [&str; 1] = ["pages"];

    let v4 = TempDir::new().unwrap();
    let want = {
        let conn = Connection::open(db_path(&v4)).unwrap();
        for sql in MIGRATIONS_TO_V4 {
            conn.execute_batch(sql).unwrap();
        }
        schema_shape(&conn, &TABLES)
    };

    // A version-5 database built from its scripts, then the rollback through a plain connection.
    let v5 = TempDir::new().unwrap();
    let conn = v5_database(&db_path(&v5));
    conn.execute_batch(rollback).unwrap();
    assert_eq!(user_version(&conn), 4);
    let names: Vec<String> = columns(&conn, "pages").into_iter().map(|c| c.0).collect();
    assert!(!names.iter().any(|n| n == "pinned_ms" || n == "updated_ms"));
    assert_eq!(schema_shape(&conn, &TABLES), want);
}

/// Fills a version-5 database with pages of every type, several versions,
/// state, answers in every status, a pin, an unattended request, a run, a
/// deleted page and a row in every other table.
const FULL_V5_ROWS: &str = "
    INSERT INTO sessions (id, folder, config_dir, first_seen_ms, last_seen_ms, turn, \
                          last_hook_ms, path_env) \
    VALUES ('s1', '/f', '/c', 1, 2, 'busy', 3, '/bin');
    INSERT INTO pages (id, type, title, session_id, current_version, created_ms, \
                       unattended_requested_version, last_stop_ms, pinned_ms, updated_ms) \
    VALUES ('p-options', 'options', 'Options', 's1', 2, 100, 2, 150, 900, 200), \
           ('p-decisions', 'decisions', 'Decisions', 's1', 1, 101, NULL, NULL, NULL, 101), \
           ('p-plan', 'plan', 'Plan', 's1', 1, 102, NULL, NULL, NULL, 102), \
           ('p-draft', 'draft', 'Draft', 's1', 1, 103, NULL, NULL, NULL, 103), \
           ('p-checks', 'checks', 'Checks', 's1', 1, 104, NULL, NULL, NULL, 104), \
           ('p-work', 'work', 'Work', 's1', 1, 105, NULL, NULL, NULL, 105), \
           ('p-report', 'report', 'Report', 's1', 1, 106, NULL, NULL, NULL, 106);
    INSERT INTO page_versions (page_id, version, data_json, created_ms) \
    VALUES ('p-options', 1, '{\"v\":1}', 100), ('p-options', 2, '{\"v\":2}', 200), \
           ('p-decisions', 1, '{}', 101), ('p-plan', 1, '{}', 102), \
           ('p-draft', 1, '{}', 103), ('p-checks', 1, '{}', 104), \
           ('p-work', 1, '{}', 105), ('p-report', 1, '{}', 106);
    INSERT INTO page_state (page_id, state_json, revision) \
    VALUES ('p-options', '{\"status\":\"open\"}', 2), ('p-decisions', '{}', 1), \
           ('p-plan', '{}', 1), ('p-draft', '{}', 1), ('p-checks', '{\"checks\":[]}', 3), \
           ('p-work', '{\"items\":[]}', 4), ('p-report', '{}', 1);
    INSERT INTO answers (id, page_id, version, kind, client_id, data_json, anchor_json, \
                         made_ms, made_by_person, status, claim_token, lease_until_ms, \
                         taken_ms, set_aside_ms, set_aside_reason, on_requested) \
    VALUES ('a1', 'p-options', 2, 'answer', 'c1', '{}', NULL, 300, 1, 'held', \
            NULL, NULL, NULL, NULL, NULL, 1), \
           ('a2', 'p-decisions', 1, 'message', 'c2', '{}', NULL, 301, 1, 'claimed', \
            'tok', 400, NULL, NULL, NULL, 0), \
           ('a3', 'p-plan', 1, 'comment', 'c3', '{}', '{\"x\":1}', 302, 0, 'taken', \
            NULL, NULL, 350, NULL, NULL, 0), \
           ('a4', 'p-draft', 1, 'answer', 'c4', '{}', NULL, 303, 1, 'set_aside', \
            NULL, NULL, NULL, 360, 'stopped', 0);
    INSERT INTO runs (id, session_id, started_ms, ended_ms, exit_code, outcome, \
                      answer_ids_json, pid, stopped_ms) \
    VALUES ('r1', 's1', 500, 600, 0, 'done', '[\"a3\"]', 42, 550);
    INSERT INTO deleted_pages (id, last_version, deleted_ms) VALUES ('p-gone', 3, 700);
    UPDATE unattended_setting SET is_on = 1, on_ms = 800, changed_ms = 800;
    INSERT INTO browser_sessions (token_hash, created_ms, last_seen_ms) VALUES ('h', 1, 2);
    INSERT INTO pair_codes (code_hash, expires_ms, used_ms) VALUES ('c', 9, NULL);
";

/// Every row of every table, by table name, each row printed and sorted.
fn dump(conn: &Connection) -> Vec<(String, Vec<String>)> {
    dump_columns(conn, |_, _| true)
}

/// The columns migration 12 adds to `sessions`.
const SESSION_HOST_COLUMNS: &[Col] = &[
    ("host", "TEXT", true, 0),
    ("woken_ms", "INTEGER", false, 0),
    ("interrupted", "INTEGER", true, 0),
    ("outer_session", "TEXT", false, 0),
];

/// Whether migration 12 added the column.
fn is_session_host_column(table: &str, column: &str) -> bool {
    table == "sessions" && SESSION_HOST_COLUMNS.iter().any(|c| c.0 == column)
}

/// Checks that every session holds what migration 12 gives a row that was
/// there before it.
fn assert_session_host_defaults(conn: &Connection) {
    let changed: i64 = conn
        .query_row(
            "SELECT count(*) FROM sessions
              WHERE host IS NOT 'claude-code' OR woken_ms IS NOT NULL
                 OR interrupted IS NOT 0 OR outer_session IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(changed, 0);
}

/// The rows of `settings`: name, on or off, and when it last changed.
fn settings_rows(conn: &Connection) -> Vec<(String, i64, i64)> {
    rows(
        conn,
        "SELECT name, is_on, changed_ms FROM settings ORDER BY name",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
}

/// A dump of a migrated database without the `settings` table migration 14
/// adds, after checking that it holds its one row, off.
fn without_settings(
    conn: &Connection,
    dump: Vec<(String, Vec<String>)>,
) -> Vec<(String, Vec<String>)> {
    assert_eq!(settings_rows(conn), [("ask_on_pages".to_string(), 0, 0)]);
    dump.into_iter().filter(|(t, _)| t != "settings").collect()
}

/// A dump of a migrated database as version 14 would print it: without the
/// column migration 15 adds, after checking that it is NULL in every row.
fn dump_as_v14(conn: &Connection) -> Vec<(String, Vec<String>)> {
    let marked: i64 = conn
        .query_row(
            "SELECT count(*) FROM answers WHERE woken_ms IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(marked, 0);
    dump_columns(conn, |table, column| (table, column) != WAKE_MARK)
}

/// A dump of a migrated database as version 13 would print it.
fn dump_as_v13(conn: &Connection) -> Vec<(String, Vec<String>)> {
    without_settings(conn, dump_as_v14(conn))
}

/// A dump of a migrated database as version 12 would print it: as version 13
/// would, and without the columns migration 13 adds, which its own test
/// checks.
fn dump_as_v12(conn: &Connection) -> Vec<(String, Vec<String>)> {
    without_settings(
        conn,
        dump_columns(conn, |table, column| {
            (table, column) != WAKE_MARK && !TYPE_COLUMNS.contains(&(table, column))
        }),
    )
}

/// A dump of a migrated database as version 11 would print it: as
/// [`dump_as_v12`] and without the columns migration 12 adds, after checking
/// their values.
fn dump_as_v11(conn: &Connection) -> Vec<(String, Vec<String>)> {
    assert_session_host_defaults(conn);
    without_settings(
        conn,
        dump_columns(conn, |table, column| {
            (table, column) != WAKE_MARK
                && !is_session_host_column(table, column)
                && !TYPE_COLUMNS.contains(&(table, column))
        }),
    )
}

/// A dump of a migrated database as version 9 would print it: as version 11
/// would, and without `sessions.host_ref`, after checking that it is NULL in
/// every row.
fn dump_as_v9(conn: &Connection) -> Vec<(String, Vec<String>)> {
    let set: i64 = conn
        .query_row(
            "SELECT count(*) FROM sessions WHERE host_ref IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(set, 0);
    assert_session_host_defaults(conn);
    without_settings(
        conn,
        dump_columns(conn, |table, column| {
            (table, column) != WAKE_MARK
                && (table, column) != ("sessions", "host_ref")
                && !is_session_host_column(table, column)
                && !TYPE_COLUMNS.contains(&(table, column))
        }),
    )
}

/// A dump of the columns `keep` accepts, given each table and column name.
fn dump_columns(
    conn: &Connection,
    keep: impl Fn(&str, &str) -> bool,
) -> Vec<(String, Vec<String>)> {
    let tables: Vec<String> = rows(
        conn,
        "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name",
        [],
        |r| r.get(0),
    );
    tables
        .into_iter()
        .map(|table| {
            let names: Vec<String> = columns(conn, &table)
                .into_iter()
                .map(|c| c.0)
                .filter(|c| keep(&table, c))
                .collect();
            let sql = format!(
                "SELECT {} FROM \"{table}\"",
                names
                    .iter()
                    .map(|n| format!("\"{n}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let mut all: Vec<String> = rows(conn, &sql, [], |r| {
                let values = (0..names.len())
                    .map(|i| r.get::<_, rusqlite::types::Value>(i))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("{values:?}"))
            });
            all.sort();
            (table, all)
        })
        .collect()
}

/// A dump without the tables migrations 8, 9 and 11 add, after checking that
/// `replies` and the asset tables are empty and each update table holds its
/// one row.
fn without_later_tables(dump: Vec<(String, Vec<String>)>) -> Vec<(String, Vec<String>)> {
    const LATER: [&str; 5] = [
        ASSET_TABLES[0],
        ASSET_TABLES[1],
        "replies",
        "update_setting",
        "update_state",
    ];
    let (later, rest): (Vec<_>, Vec<_>) = dump
        .into_iter()
        .partition(|(t, _)| LATER.contains(&t.as_str()));
    let counts: Vec<(&str, usize)> = later.iter().map(|(t, r)| (t.as_str(), r.len())).collect();
    assert_eq!(
        counts,
        [
            ("assets", 0),
            ("page_version_assets", 0),
            ("replies", 0),
            ("update_setting", 1),
            ("update_state", 1)
        ]
    );
    rest
}

fn fk_check_rows(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })
    .unwrap()
}

fn backup_path(home: &TempDir) -> PathBuf {
    home.path().join("agent-office.sqlite.pre-v6")
}

/// Inserts a page row of `kind` with no other rows.
fn insert_page(conn: &Connection, id: &str, kind: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO pages (id, type, title, session_id, current_version, created_ms) \
         VALUES (?1, ?2, 'T', 's1', 1, 1)",
        [id, kind],
    )
}

/// Opening failed on the rebuild's foreign key check, not on anything else.
fn assert_foreign_key_failure(opened: Result<Connection, Error>) {
    match opened {
        Err(Error::Io(e))
            if e.to_string().contains("refer to missing rows")
                && e.to_string().contains("`.pre-v6`") => {}
        Err(e) => panic!("failed for another reason: {e:?}"),
        Ok(_) => panic!("opened despite a row referring to a missing page"),
    }
}

#[test]
fn migration_0006_keeps_every_row_and_accepts_blocks() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let (before, pages_cols) = {
        let conn = v5_database(&path);
        conn.execute_batch(FULL_V5_ROWS).unwrap();
        (dump(&conn), columns(&conn, "pages"))
    };

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    // Migrations 8, 9 and 11 run after the rebuild and add `replies` and the
    // asset tables, empty, and the update tables.
    assert_eq!(without_later_tables(dump_as_v9(&conn)), before);
    assert_eq!(columns(&conn, "pages"), pages_cols);
    let index: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'index' \
               AND name = 'pages_by_session' AND tbl_name = 'pages'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(index, 1);
    assert_eq!(fk_check_rows(&conn), 0);
    let fks: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fks, 1);

    // The checks hold as before, with `blocks` added to the types.
    insert_page(&conn, "p-blocks", "blocks").unwrap();
    assert!(insert_page(&conn, "p-bad", "sketch").is_err());
    assert!(insert_page(&conn, "Bad_Id", "options").is_err());
    assert!(
        conn.execute(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms) \
             VALUES ('p-zero', 'options', 'T', 's1', 0, 1)",
            [],
        )
        .is_err()
    );
    // References to pages still hold: an answer for a missing page is refused.
    assert!(
        conn.execute(
            "INSERT INTO page_state (page_id, state_json, revision) VALUES ('nope', '{}', 1)",
            [],
        )
        .is_err()
    );
}

#[test]
fn migration_rebuild_aborts_on_foreign_key_violation() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let before = {
        let conn = v5_database(&path);
        conn.execute_batch(FULL_V5_ROWS).unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        conn.execute(
            "INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms, \
                                  made_by_person, status) \
             VALUES ('orphan', 'p-missing', 1, 'answer', 'c9', '{}', 1, 1, 'held')",
            [],
        )
        .unwrap();
        dump(&conn)
    };

    assert_foreign_key_failure(ao_core::open(&path));
    let conn = Connection::open(&path).unwrap();
    assert_eq!(user_version(&conn), 5);
    assert_eq!(dump(&conn), before);
    assert!(insert_page(&conn, "p-blocks", "blocks").is_err());
}

#[test]
fn earlier_migrations_commit_before_rebuild() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    {
        let conn = Connection::open(&path).unwrap();
        for sql in MIGRATIONS_TO_V4 {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 4).unwrap();
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        conn.execute_batch(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms) \
             VALUES ('p1', 'options', 'A Page', 's1', 1, 5000); \
             INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES ('p1', 1, '{}', 7000); \
             INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms, \
                                  made_by_person, status) \
             VALUES ('orphan', 'p-missing', 1, 'answer', 'c9', '{}', 1, 1, 'held');",
        )
        .unwrap();
    }

    assert_foreign_key_failure(ao_core::open(&path));
    let conn = Connection::open(&path).unwrap();
    assert_eq!(user_version(&conn), 5);
    assert_eq!(list_fields(&conn, "p1"), (None, 7000));
}

#[test]
fn backup_written_once_before_0006() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let pages_sql = "SELECT id || '|' || type || '|' || title FROM pages ORDER BY id";
    let pages = {
        let conn = v5_database(&path);
        conn.execute_batch(FULL_V5_ROWS).unwrap();
        rows(&conn, pages_sql, [], |r| r.get::<_, String>(0))
    };

    drop(ao_core::open(&path).unwrap());
    let backup = backup_path(&home);
    let bytes = std::fs::read(&backup).expect("the backup exists after the first open");
    drop(ao_core::open(&path).unwrap());
    assert_eq!(std::fs::read(&backup).unwrap(), bytes);

    let copy = Connection::open(&backup).unwrap();
    assert_eq!(user_version(&copy), 5);
    assert_eq!(rows(&copy, pages_sql, [], |r| r.get::<_, String>(0)), pages);
}

#[test]
fn existing_backup_is_kept_and_startup_continues() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let conn = v5_database(&path);
    conn.execute_batch(FULL_V5_ROWS).unwrap();
    drop(conn);
    let backup = backup_path(&home);
    std::fs::write(&backup, b"an older backup").unwrap();

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(std::fs::read(&backup).unwrap(), b"an older backup");
}

#[test]
fn new_database_gets_no_backup() {
    let home = TempDir::new().unwrap();
    let conn = ao_core::open(&db_path(&home)).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert!(!backup_path(&home).exists());
    drop(conn);
    // Nor does opening it again at the current version.
    drop(ao_core::open(&db_path(&home)).unwrap());
    assert!(!backup_path(&home).exists());
}

#[test]
fn racing_openers_apply_0006_once() {
    // 0006 would give the same result if it ran twice, so this proves both
    // openers succeed and one backup exists; the `user_version` re-read is
    // proved by `skipped_rebuild_turns_foreign_keys_back_on` in `db.rs`.
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    {
        let conn = v5_database(&path);
        conn.execute_batch(FULL_V5_ROWS).unwrap();
    }

    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        let openers: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(|| {
                    barrier.wait();
                    ao_core::open(&path).map(drop)
                })
            })
            .collect();
        for opener in openers {
            opener.join().unwrap().unwrap();
        }
    });

    let conn = Connection::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    let (all, distinct): (i64, i64) = conn
        .query_row("SELECT count(*), count(DISTINCT id) FROM pages", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!((all, distinct), (7, 7));
    assert!(backup_path(&home).is_file());
    for entry in std::fs::read_dir(home.path()).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(
            [
                "agent-office.sqlite",
                "agent-office.sqlite-wal",
                "agent-office.sqlite-shm",
                "agent-office.sqlite.pre-v6",
            ]
            .contains(&name.as_str()),
            "unexpected file {name}"
        );
    }
}

/// The SQL that undid block pages' schema change (version 6 back to 5),
/// kept as a fixture.
const ROLLBACK_V6: &str = include_str!("fixtures/rollback_v6.sql");

/// A version-6 database at `path` built from its scripts, through a plain
/// connection (foreign keys off, as the rebuild runs).
fn v6_database(path: &std::path::Path) -> Connection {
    let conn = v5_database(path);
    conn.execute_batch(include_str!("../src/migrations/0006_blocks_type.sql"))
        .unwrap();
    conn.pragma_update(None, "user_version", 6).unwrap();
    conn
}

#[test]
fn migration_7_renames_config_dir_keeping_rows() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let sessions_sql = "SELECT id, folder, {dir}, first_seen_ms, last_seen_ms, turn, \
                        last_hook_ms, path_env FROM sessions ORDER BY id";
    type Row = (
        String,
        String,
        String,
        i64,
        i64,
        String,
        Option<i64>,
        Option<String>,
    );
    let read = |conn: &Connection, dir: &str| -> Vec<Row> {
        rows(conn, &sessions_sql.replace("{dir}", dir), [], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })
    };
    let (before, others) = {
        let conn = v6_database(&path);
        conn.execute_batch(
            "INSERT INTO sessions (id, folder, config_dir, first_seen_ms, last_seen_ms, turn, \
                                   last_hook_ms, path_env) \
             VALUES ('s1', '/f', '/c', 1, 2, 'busy', 3, '/bin'), \
                    ('s2', '/g', '/d', 4, 5, 'idle', NULL, NULL);",
        )
        .unwrap();
        let before = read(&conn, "config_dir");
        let others: Vec<_> = dump(&conn)
            .into_iter()
            .filter(|(t, _)| t != "sessions")
            .collect();
        (before, others)
    };
    assert_eq!(before.len(), 2);

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(read(&conn, "records_dir"), before);
    let names: Vec<String> = columns(&conn, "sessions")
        .into_iter()
        .map(|c| c.0)
        .collect();
    assert!(!names.iter().any(|n| n == "config_dir"), "{names:?}");
    // The renamed column keeps its type, NOT NULL and position: the same
    // shape as a new database's.
    let fresh = TempDir::new().unwrap();
    assert_eq!(
        columns(&conn, "sessions"),
        columns(&ao_core::open(&db_path(&fresh)).unwrap(), "sessions")
    );
    // Migrations 8, 9 and 11 add `replies` and the asset tables, empty, and
    // the update tables.
    let after: Vec<_> = without_later_tables(dump_as_v9(&conn))
        .into_iter()
        .filter(|(t, _)| t != "sessions")
        .collect();
    assert_eq!(after, others);
    // A plain rename: no backup is written.
    assert!(!home.path().join("agent-office.sqlite.pre-v7").exists());
    assert!(!backup_path(&home).exists());
}

#[test]
fn rollback_v6_fixture_restores_v5_schema() {
    let rollback = ROLLBACK_V6.trim();
    assert!(rollback.starts_with("PRAGMA foreign_keys = OFF; BEGIN;"));
    assert!(rollback.ends_with("PRAGMA user_version = 5; COMMIT;"));
    const TABLES: [&str; 10] = [
        "pages",
        "page_versions",
        "page_state",
        "answers",
        "sessions",
        "runs",
        "browser_sessions",
        "pair_codes",
        "deleted_pages",
        "unattended_setting",
    ];

    let fresh = TempDir::new().unwrap();
    let (want_shape, want_cols) = {
        let conn = v5_database(&db_path(&fresh));
        (schema_shape(&conn, &TABLES), columns(&conn, "pages"))
    };

    // A version-6 database holding an options page and a blocks page, each
    // with versions, state and answers.
    let v6 = TempDir::new().unwrap();
    let path = db_path(&v6);
    let options_rows = |conn: &Connection| -> Vec<String> {
        rows(
            conn,
            "SELECT 'page|' || id || '|' || type || '|' || title || '|' || current_version \
               FROM pages WHERE id = 'p-options' \
             UNION ALL SELECT 'version|' || version || '|' || data_json FROM page_versions \
               WHERE page_id = 'p-options' \
             UNION ALL SELECT 'state|' || state_json || '|' || revision FROM page_state \
               WHERE page_id = 'p-options' \
             UNION ALL SELECT 'answer|' || id || '|' || status FROM answers \
               WHERE page_id = 'p-options' \
             ORDER BY 1",
            [],
            |r| r.get(0),
        )
    };
    let options_before = {
        let conn = v6_database(&path);
        conn.execute_batch(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms, \
                                updated_ms) \
             VALUES ('p-options', 'options', 'Options', 's1', 2, 100, 200), \
                    ('p-blocks', 'blocks', 'Blocks', 's1', 2, 101, 201); \
             INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES ('p-options', 1, '{}', 100), ('p-options', 2, '{}', 200), \
                    ('p-blocks', 1, '{}', 101), ('p-blocks', 2, '{}', 201); \
             INSERT INTO page_state (page_id, state_json, revision) \
             VALUES ('p-options', '{}', 1), ('p-blocks', '{}', 2); \
             INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms, \
                                  made_by_person, status) \
             VALUES ('a1', 'p-options', 2, 'answer', 'c1', '{}', 300, 1, 'held'), \
                    ('a2', 'p-blocks', 2, 'answer', 'c2', '{}', 301, 1, 'taken'), \
                    ('a3', 'p-blocks', 1, 'message', 'c3', '{}', 302, 1, 'held');",
        )
        .unwrap();
        options_rows(&conn)
    };
    assert_eq!(options_before.len(), 5);

    let conn = Connection::open(&path).unwrap();
    conn.execute_batch(rollback).unwrap();
    assert_eq!(user_version(&conn), 5);
    assert_eq!(schema_shape(&conn, &TABLES), want_shape);
    assert_eq!(columns(&conn, "pages"), want_cols);
    assert_eq!(options_rows(&conn), options_before);
    let left: i64 = conn
        .query_row(
            "SELECT (SELECT count(*) FROM pages WHERE id = 'p-blocks' OR type = 'blocks') \
                  + (SELECT count(*) FROM page_versions WHERE page_id = 'p-blocks') \
                  + (SELECT count(*) FROM page_state WHERE page_id = 'p-blocks') \
                  + (SELECT count(*) FROM answers WHERE page_id = 'p-blocks')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(fk_check_rows(&conn), 0);
    // The removed page is recorded as deleted at its last version, so a
    // schema-5 build publishing the id again keeps counting from there.
    let deleted: Vec<(String, i64, i64)> = rows(
        &conn,
        "SELECT id, last_version, deleted_ms FROM deleted_pages ORDER BY id",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    assert_eq!(deleted.len(), 1, "{deleted:?}");
    assert_eq!((deleted[0].0.as_str(), deleted[0].1), ("p-blocks", 2));
    assert!(deleted[0].2 > 1_700_000_000_000, "{deleted:?}");
    // The schema-5 type check is back.
    assert!(insert_page(&conn, "p-new", "blocks").is_err());
    insert_page(&conn, "p-new", "report").unwrap();
}

/// A version-7 database at `path` built from its scripts, after `rows`
/// (written against version 6's column names) are added at version 6.
fn v7_database(path: &std::path::Path, rows: &str) -> Connection {
    let conn = v6_database(path);
    conn.execute_batch(rows).unwrap();
    conn.execute_batch(include_str!("../src/migrations/0007_records_dir.sql"))
        .unwrap();
    conn.pragma_update(None, "user_version", 7).unwrap();
    conn
}

#[test]
fn migration_adds_replies_table() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let before = {
        let conn = v7_database(&path, FULL_V5_ROWS);
        conn.execute_batch(
            "INSERT INTO pages (id, type, title, session_id, current_version, created_ms, \
                                updated_ms) \
             VALUES ('p-blocks', 'blocks', 'Blocks', 's1', 1, 107, 107); \
             INSERT INTO page_versions (page_id, version, data_json, created_ms) \
             VALUES ('p-blocks', 1, '{}', 107); \
             INSERT INTO page_state (page_id, state_json, revision) VALUES ('p-blocks', '{}', 1); \
             INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms, \
                                  made_by_person, status) \
             VALUES ('m1', 'p-blocks', 1, 'message', 'c-m1', '{\"text\":\"hi\"}', 400, 1, \
                     'held');",
        )
        .unwrap();
        dump(&conn)
    };

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(without_later_tables(dump_as_v9(&conn)), before);
    assert_eq!(columns(&conn, "replies"), want_columns(REPLIES_COLUMNS));
    assert_eq!(
        unique_columns(&conn, "replies"),
        ["id", "page_id,client_id"]
    );
    let index = |name: &str| -> Vec<String> {
        rows(
            &conn,
            "SELECT ii.name FROM sqlite_master m JOIN pragma_index_info(m.name) ii \
              WHERE m.type = 'index' AND m.name = ?1 AND m.tbl_name = 'replies' \
              ORDER BY ii.seqno",
            [name],
            |r| r.get(0),
        )
    };
    assert_eq!(index("replies_by_thread"), ["thread_id"]);
    assert_eq!(index("replies_by_page"), ["page_id", "seq"]);
    let fk = |from: &str, table: &str| (from.to_string(), table.to_string(), "id".to_string());
    assert_eq!(
        foreign_keys(&conn, "replies"),
        [
            fk("page_id", "pages"),
            fk("thread_id", "answers"),
            fk("to_id", "answers"),
        ]
    );
    assert_eq!(fk_check_rows(&conn), 0);
    assert!(!home.path().join("agent-office.sqlite.pre-v8").exists());

    // The keys hold: a reply to a missing answer is refused, and so is
    // deleting an answer a reply points at.
    let insert = "INSERT INTO replies (id, page_id, to_id, thread_id, session_id, client_id, \
                                       text, made_ms) \
                  VALUES (?1, 'p-blocks', ?2, ?2, 's1', ?1, 'ok', 500)";
    assert!(conn.execute(insert, ["r0", "missing"]).is_err());
    conn.execute(insert, ["r1", "m1"]).unwrap();
    assert!(
        conn.execute("DELETE FROM answers WHERE id = 'm1'", [])
            .is_err()
    );
}

/// A version-8 database at `path` built from its scripts, holding the full
/// version-5 rows plus a blocks page with a message and a reply to it.
fn v8_database(path: &std::path::Path) -> Connection {
    let conn = v7_database(path, FULL_V5_ROWS);
    conn.execute_batch(include_str!("../src/migrations/0008_replies.sql"))
        .unwrap();
    conn.pragma_update(None, "user_version", 8).unwrap();
    conn.execute_batch(
        "INSERT INTO pages (id, type, title, session_id, current_version, created_ms, \
                            updated_ms) \
         VALUES ('p-blocks', 'blocks', 'Blocks', 's1', 1, 107, 107); \
         INSERT INTO page_versions (page_id, version, data_json, created_ms) \
         VALUES ('p-blocks', 1, '{}', 107); \
         INSERT INTO page_state (page_id, state_json, revision) VALUES ('p-blocks', '{}', 1); \
         INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms, \
                              made_by_person, status) \
         VALUES ('m1', 'p-blocks', 1, 'message', 'c-m1', '{\"text\":\"hi\"}', 400, 1, \
                 'held'); \
         INSERT INTO replies (id, page_id, to_id, thread_id, session_id, client_id, text, \
                              made_ms) \
         VALUES ('r1', 'p-blocks', 'm1', 'm1', 's1', 'c-r1', 'ok', 500);",
    )
    .unwrap();
    conn
}

#[test]
fn migration_0009_adds_update_tables() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let before = dump(&v8_database(&path));
    assert!(before.iter().any(|(t, r)| t == "replies" && r.len() == 1));

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    let (added, rest): (Vec<_>, Vec<_>) = dump_as_v9(&conn)
        .into_iter()
        .filter(|(t, _)| !ASSET_TABLES.contains(&t.as_str()))
        .partition(|(t, _)| t == "update_setting" || t == "update_state");
    assert_eq!(rest, before);
    assert_eq!(added.len(), 2, "{added:?}");
    assert_eq!(
        columns(&conn, "update_setting"),
        want_columns(UPDATE_SETTING_COLUMNS)
    );
    assert_eq!(
        columns(&conn, "update_state"),
        want_columns(UPDATE_STATE_COLUMNS)
    );

    let setting: (i64, String, Option<String>) = conn
        .query_row("SELECT id, mode, channel FROM update_setting", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!(setting, (1, "notify".to_string(), None));
    let state: (i64, Option<String>, String) = conn
        .query_row(
            "SELECT id, installing_json, skipped_json FROM update_state",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(state, (1, None, "[]".to_string()));
    let counts: (i64, i64) = conn
        .query_row(
            "SELECT (SELECT count(*) FROM update_setting), (SELECT count(*) FROM update_state)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (1, 1));
    assert_eq!(fk_check_rows(&conn), 0);
    assert!(!home.path().join("agent-office.sqlite.pre-v9").exists());

    // One row each: a second row and unknown values are refused.
    assert!(
        conn.execute(
            "INSERT INTO update_setting (id, mode, changed_ms) VALUES (2, 'notify', 0)",
            [],
        )
        .is_err()
    );
    assert!(
        conn.execute("INSERT INTO update_state (id) VALUES (2)", [])
            .is_err()
    );
    assert!(
        conn.execute("UPDATE update_setting SET mode = 'sometimes'", [])
            .is_err()
    );
    assert!(
        conn.execute("UPDATE update_setting SET channel = 'nightly'", [])
            .is_err()
    );
    // The error's code and detail, and the latest release's fields, are
    // set together or not at all.
    assert!(
        conn.execute("UPDATE update_state SET last_error_code = 'x'", [])
            .is_err()
    );
    assert!(
        conn.execute("UPDATE update_state SET latest_version = '1.0.0'", [])
            .is_err()
    );
}

#[test]
fn migration_10_adds_host_ref_and_keeps_rows() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let (before, mut sessions_cols) = {
        // A version-9 database holding pages, answers and two sessions.
        let conn = v8_database(&path);
        conn.execute_batch(include_str!("../src/migrations/0009_updates.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 9).unwrap();
        conn.execute_batch(
            "INSERT INTO sessions (id, folder, records_dir, first_seen_ms, last_seen_ms) \
             VALUES ('s2', '/g', '/d', 4, 5); \
             UPDATE update_setting SET mode = 'auto', channel = 'stable', changed_ms = 6;",
        )
        .unwrap();
        (dump(&conn), columns(&conn, "sessions"))
    };
    for (table, count) in [("sessions", 2), ("pages", 8), ("answers", 5)] {
        let (_, held) = before.iter().find(|(t, _)| t == table).unwrap();
        assert_eq!(held.len(), count, "{table}");
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    // Checks that every `host_ref` is NULL, too.
    let after: Vec<_> = dump_as_v9(&conn)
        .into_iter()
        .filter(|(t, _)| !ASSET_TABLES.contains(&t.as_str()))
        .collect();
    assert_eq!(after, before);
    // One nullable text column, added last; migration 12 adds the rest.
    sessions_cols.extend(want_columns(&[("host_ref", "TEXT", false, 0)]));
    sessions_cols.extend(want_columns(SESSION_HOST_COLUMNS));
    assert_eq!(columns(&conn, "sessions"), sessions_cols);
    assert_eq!(fk_check_rows(&conn), 0);
    assert!(!home.path().join("agent-office.sqlite.pre-v10").exists());
}

/// The extended SQLite code a statement was refused with.
fn refusal(result: rusqlite::Result<usize>) -> i32 {
    match result {
        Err(rusqlite::Error::SqliteFailure(e, _)) => e.extended_code,
        other => panic!("not refused by SQLite: {other:?}"),
    }
}

#[test]
fn migration_0011_adds_asset_tables() {
    use rusqlite::ffi::{SQLITE_CONSTRAINT_CHECK, SQLITE_CONSTRAINT_FOREIGNKEY};

    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let before = {
        // A version-10 database holding a page with two versions, a reply,
        // the update rows and a session's host reference.
        let conn = v8_database(&path);
        for sql in [
            include_str!("../src/migrations/0009_updates.sql"),
            include_str!("../src/migrations/0010_host_ref.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 10).unwrap();
        conn.execute_batch(
            "UPDATE update_setting SET mode = 'auto', channel = 'stable', changed_ms = 6; \
             UPDATE sessions SET host_ref = 'ref-1' WHERE id = 's1';",
        )
        .unwrap();
        dump(&conn)
    };
    for (table, count) in [
        ("page_versions", 9),
        ("replies", 1),
        ("update_setting", 1),
        ("update_state", 1),
    ] {
        let (_, held) = before.iter().find(|(t, _)| t == table).unwrap();
        assert_eq!(held.len(), count, "{table}");
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    let (added, rest): (Vec<_>, Vec<_>) = dump_as_v11(&conn)
        .into_iter()
        .partition(|(t, _)| ASSET_TABLES.contains(&t.as_str()));
    assert_eq!(rest, before);
    assert_eq!(added, ASSET_TABLES.map(|t| (t.to_string(), Vec::new())));
    assert_eq!(columns(&conn, "assets"), want_columns(ASSETS_COLUMNS));
    assert_eq!(
        columns(&conn, "page_version_assets"),
        want_columns(PAGE_VERSION_ASSETS_COLUMNS)
    );
    assert_eq!(foreign_keys(&conn, "assets"), []);
    let fk = |from: &str, table: &str| (from.to_string(), table.to_string(), from.to_string());
    assert_eq!(
        foreign_keys(&conn, "page_version_assets"),
        [
            fk("page_id", "page_versions"),
            fk("sha256", "assets"),
            fk("version", "page_versions"),
        ]
    );
    let index: Vec<String> = rows(
        &conn,
        "SELECT ii.name FROM sqlite_master m JOIN pragma_index_info(m.name) ii \
          WHERE m.name = 'page_version_assets_by_asset' AND m.tbl_name = 'page_version_assets'",
        [],
        |r| r.get(0),
    );
    assert_eq!(index, ["sha256"]);
    assert_eq!(fk_check_rows(&conn), 0);
    // A plain migration: no backup is written.
    assert!(!home.path().join("agent-office.sqlite.pre-v11").exists());

    // The checks hold. Each bad row differs from a good one in one value.
    let insert = |sha: &str, media: &str, size: i64, width: i64, height: i64, length: i64| {
        conn.execute(
            "INSERT INTO assets (sha256, media_type, size, width, height, bytes, uploaded_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, zeroblob(?6), 1)",
            rusqlite::params![sha, media, size, width, height, length],
        )
    };
    let id = |c: &str| c.repeat(64);
    insert(&id("a"), "image/png", 1, 1, 1, 1).unwrap();
    insert(&id("0"), "image/jpeg", 2_097_152, 4_096, 4_096, 2_097_152).unwrap();
    insert(&id("9"), "image/webp", 3, 2, 2, 3).unwrap();
    for (what, refused) in [
        ("short id", insert(&"f".repeat(63), "image/png", 1, 1, 1, 1)),
        ("long id", insert(&"f".repeat(65), "image/png", 1, 1, 1, 1)),
        ("upper-case id", insert(&id("F"), "image/png", 1, 1, 1, 1)),
        ("id not hex", insert(&id("g"), "image/png", 1, 1, 1, 1)),
        ("type", insert(&id("f"), "image/gif", 1, 1, 1, 1)),
        ("no bytes", insert(&id("f"), "image/png", 0, 1, 1, 0)),
        (
            "too many bytes",
            insert(&id("f"), "image/png", 2_097_153, 1, 1, 2_097_153),
        ),
        ("wrong size", insert(&id("f"), "image/png", 2, 1, 1, 1)),
        ("width 0", insert(&id("f"), "image/png", 1, 0, 1, 1)),
        ("width 4097", insert(&id("f"), "image/png", 1, 4_097, 1, 1)),
        ("height 0", insert(&id("f"), "image/png", 1, 1, 0, 1)),
        ("height 4097", insert(&id("f"), "image/png", 1, 1, 4_097, 1)),
    ] {
        assert_eq!(refusal(refused), SQLITE_CONSTRAINT_CHECK, "{what}");
    }

    // The keys hold: a use needs its version and its image, and neither goes
    // while the use is there.
    let use_image = |version: i64, sha: &str| {
        conn.execute(
            "INSERT INTO page_version_assets (page_id, version, sha256) \
             VALUES ('p-options', ?1, ?2)",
            rusqlite::params![version, sha],
        )
    };
    use_image(1, &id("a")).unwrap();
    for (what, refused) in [
        ("missing version", use_image(3, &id("a"))),
        ("missing image", use_image(2, &id("f"))),
        (
            "used image",
            conn.execute("DELETE FROM assets WHERE sha256 = ?1", [id("a")]),
        ),
        (
            "used version",
            conn.execute(
                "DELETE FROM page_versions WHERE page_id = 'p-options' AND version = 1",
                [],
            ),
        ),
    ] {
        assert_eq!(refusal(refused), SQLITE_CONSTRAINT_FOREIGNKEY, "{what}");
    }
    assert_eq!(fk_check_rows(&conn), 0);
}

#[test]
fn migration_0012_adds_session_host_and_wake() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let (before, mut sessions_cols) = {
        // A version-11 database holding pages, answers and two sessions, one
        // of them heard from and with a host reference.
        let conn = v8_database(&path);
        for sql in [
            include_str!("../src/migrations/0009_updates.sql"),
            include_str!("../src/migrations/0010_host_ref.sql"),
            include_str!("../src/migrations/0011_assets.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 11).unwrap();
        conn.execute_batch(
            "INSERT INTO sessions (id, folder, records_dir, first_seen_ms, last_seen_ms, turn, \
                                   last_hook_ms, path_env, host_ref) \
             VALUES ('s2', '/g', '/d', 4, 5, 'busy', 5, '/bin', 'ref-2');",
        )
        .unwrap();
        (dump(&conn), columns(&conn, "sessions"))
    };
    for (table, count) in [("sessions", 2), ("pages", 8), ("answers", 5)] {
        let (_, held) = before.iter().find(|(t, _)| t == table).unwrap();
        assert_eq!(held.len(), count, "{table}");
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    // Checks that every row holds the defaults, too.
    assert_eq!(dump_as_v11(&conn), before);
    // Four columns, added last.
    sessions_cols.extend(want_columns(SESSION_HOST_COLUMNS));
    assert_eq!(columns(&conn, "sessions"), sessions_cols);
    assert_eq!(fk_check_rows(&conn), 0);
    // A plain migration: no backup is written.
    assert!(!home.path().join("agent-office.sqlite.pre-v12").exists());

    // A second open changes nothing, values set since included.
    conn.execute(
        "UPDATE sessions SET host = 'host-b', woken_ms = 7, interrupted = 1, \
                             outer_session = 's1' WHERE id = 's2'",
        [],
    )
    .unwrap();
    let set = dump(&conn);
    drop(conn);
    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(dump(&conn), set);
}

/// A version-12 database at `path` built from its scripts: the version-8
/// rows (a page of every type, and answers in every status) with later
/// versions of three pages, an answer whose version has been pruned, one on
/// each page that had none, and an image a version uses.
fn v12_database(path: &std::path::Path) -> Connection {
    let conn = v8_database(path);
    for sql in [
        include_str!("../src/migrations/0009_updates.sql"),
        include_str!("../src/migrations/0010_host_ref.sql"),
        include_str!("../src/migrations/0011_assets.sql"),
        include_str!("../src/migrations/0012_session_host.sql"),
    ] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 12).unwrap();
    conn.execute_batch(
        "UPDATE sessions SET host_ref = 'ref-1' WHERE id = 's1'; \
         UPDATE pages SET current_version = 3 WHERE id IN ('p-report', 'p-blocks'); \
         UPDATE pages SET current_version = 12 WHERE id = 'p-work'; \
         DELETE FROM page_versions WHERE page_id = 'p-work'; \
         INSERT INTO page_versions (page_id, version, data_json, created_ms) \
         VALUES ('p-report', 2, '{\"v\":2}', 206), ('p-report', 3, '{\"v\":3}', 306), \
                ('p-blocks', 2, '{\"v\":2}', 207), ('p-blocks', 3, '{\"v\":3}', 307), \
                ('p-work', 11, '{\"v\":11}', 1105), ('p-work', 12, '{\"v\":12}', 1205); \
         INSERT INTO answers (id, page_id, version, kind, client_id, data_json, anchor_json, \
                              made_ms, made_by_person, status) \
         VALUES ('b1', 'p-work', 1, 'comment', 'c-b1', '{\"text\":\"w\"}', '{\"x\":1}', 401, 1, \
                 'held'), \
                ('b2', 'p-checks', 1, 'message', 'c-b2', '{\"text\":\"c\"}', NULL, 402, 1, 'held'), \
                ('b3', 'p-report', 2, 'message', 'c-b3', '{\"text\":\"r\"}', NULL, 403, 0, 'held'), \
                ('b4', 'p-options', 1, 'answer', 'c-b4', '{}', NULL, 404, 1, 'held'); \
         INSERT INTO assets (sha256, media_type, size, width, height, uploaded_ms, bytes) \
         VALUES (replace(hex(zeroblob(32)), '0', 'a'), 'image/png', 1, 1, 1, 5, zeroblob(1)); \
         INSERT INTO page_version_assets (page_id, version, sha256) \
         SELECT 'p-options', 2, sha256 FROM assets;",
    )
    .unwrap();
    conn
}

#[test]
fn migration_0013_gives_versions_and_answers_their_pages_type() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let (before, versions_cols, answers_cols) = {
        let conn = v12_database(&path);
        (
            dump(&conn),
            columns(&conn, "page_versions"),
            columns(&conn, "answers"),
        )
    };
    for (table, count) in [("pages", 8), ("page_versions", 14), ("answers", 9)] {
        let (_, held) = before.iter().find(|(t, _)| t == table).unwrap();
        assert_eq!(held.len(), count, "{table}");
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(dump_as_v12(&conn), before);
    // One text column on each table, added last.
    for (table, mut want, name) in [
        ("page_versions", versions_cols, "type"),
        ("answers", answers_cols, "page_type"),
    ] {
        want.extend(want_columns(&[(name, "TEXT", true, 0)]));
        let mut now = columns(&conn, table);
        now.retain(|c| (table, c.0.as_str()) != WAKE_MARK);
        assert_eq!(now, want, "{table}");
    }

    // Every version and answer has its page's type. Each page here is named
    // after its type, so this doesn't lean on `pages.type`.
    for (table, column) in TYPE_COLUMNS {
        let mut types: Vec<(String, String)> = rows(
            &conn,
            &format!("SELECT DISTINCT page_id, {column} FROM {table}"),
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        );
        types.sort();
        let want: Vec<(String, String)> = [
            "blocks",
            "checks",
            "decisions",
            "draft",
            "options",
            "plan",
            "report",
            "work",
        ]
        .map(|t| (format!("p-{t}"), t.to_string()))
        .to_vec();
        assert_eq!(types, want, "{table}");
    }
    assert_eq!(fk_check_rows(&conn), 0);
    // A plain migration: no backup is written.
    assert!(!home.path().join("agent-office.sqlite.pre-v13").exists());
}

#[test]
fn migration_adds_settings_table() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let before = {
        // A version-13 database holding pages, a session of another host and
        // Unattended Reopen on.
        let conn = v12_database(&path);
        conn.execute_batch(include_str!("../src/migrations/0013_version_types.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 13).unwrap();
        conn.execute_batch(
            "UPDATE sessions SET host = 'host-b', woken_ms = 7, interrupted = 1, \
                                 outer_session = 's0' WHERE id = 's1';",
        )
        .unwrap();
        dump(&conn)
    };
    for (table, count) in [("sessions", 1), ("pages", 8), ("unattended_setting", 1)] {
        let (_, held) = before.iter().find(|(t, _)| t == table).unwrap();
        assert_eq!(held.len(), count, "{table}");
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    // Checks the table's one row, too.
    assert_eq!(dump_as_v13(&conn), before);
    let unattended: i64 = conn
        .query_row("SELECT is_on FROM unattended_setting", [], |r| r.get(0))
        .unwrap();
    assert_eq!(unattended, 1);
    assert_eq!(columns(&conn, "settings"), want_columns(SETTINGS_COLUMNS));
    assert_eq!(fk_check_rows(&conn), 0);
    // A plain migration: no backup is written.
    assert!(!home.path().join("agent-office.sqlite.pre-v14").exists());

    // A setting is on or off, and has one row.
    for sql in [
        "UPDATE settings SET is_on = 2",
        "INSERT INTO settings (name, is_on, changed_ms) VALUES ('ask_on_pages', 1, 1)",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql}");
    }

    // A second open changes nothing, a setting turned on since included.
    conn.execute("UPDATE settings SET is_on = 1, changed_ms = 9", [])
        .unwrap();
    let (set, schema) = (dump(&conn), schema_sql(&conn));
    drop(conn);
    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(dump(&conn), set);
    assert_eq!(schema_sql(&conn), schema);
}

#[test]
fn migration_0015_adds_the_wake_mark() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    let (before, mut answers_cols) = {
        // A version-14 database with answers in every status, a session that
        // was already woken and the setting on.
        let conn = v12_database(&path);
        for sql in [
            include_str!("../src/migrations/0013_version_types.sql"),
            include_str!("../src/migrations/0014_settings.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 14).unwrap();
        conn.execute_batch(
            "UPDATE sessions SET host = 'host-b', turn = 'idle', last_hook_ms = 6, \
                                 woken_ms = 7 WHERE id = 's1'; \
             UPDATE settings SET is_on = 1, changed_ms = 9;",
        )
        .unwrap();
        (dump(&conn), columns(&conn, "answers"))
    };
    for (table, count) in [
        ("sessions", 1),
        ("pages", 8),
        ("answers", 9),
        ("settings", 1),
    ] {
        let (_, held) = before.iter().find(|(t, _)| t == table).unwrap();
        assert_eq!(held.len(), count, "{table}");
    }

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    // Checks that no answer has a mark, too.
    assert_eq!(dump_as_v14(&conn), before);
    // One column, added last.
    answers_cols.extend(want_columns(&[("woken_ms", "INTEGER", false, 0)]));
    assert_eq!(columns(&conn, "answers"), answers_cols);
    assert_eq!(fk_check_rows(&conn), 0);
    // A plain migration: no backup is written.
    assert!(!home.path().join("agent-office.sqlite.pre-v15").exists());
    drop(conn);

    // The session that was woken before is due one wake more, and only one.
    let store = ao_core::Store::open(&path).unwrap();
    let session = ao_core::model::SessionId("s1".into());
    let mark = store.begin_wake(&session, 100, 1_000).unwrap().unwrap();
    assert_eq!(mark.before, Some(7));
    assert_eq!(store.begin_wake(&session, 100, 2_000).unwrap(), None);
    drop(store);

    // A second open changes nothing, marks included.
    let conn = Connection::open(&path).unwrap();
    let set = dump(&conn);
    drop(conn);
    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 15);
    assert_eq!(dump(&conn), set);
}
