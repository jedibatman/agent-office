use std::path::PathBuf;

use ao_core::Error;
use ao_core::model::AnswerStatus;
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
    assert_eq!(user_version(&conn), 5);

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
            ],
        ),
        (
            "sessions",
            &[
                ("id", T, true, 1),
                ("folder", T, true, 0),
                ("config_dir", T, true, 0),
                ("first_seen_ms", I, true, 0),
                ("last_seen_ms", I, true, 0),
                ("turn", T, true, 0),
                ("last_hook_ms", I, false, 0),
                ("path_env", T, false, 0),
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
        let want: Vec<(String, String, bool, i64)> = cols
            .iter()
            .map(|&(n, t, nn, pk)| (n.to_string(), t.to_string(), nn, pk))
            .collect();
        assert_eq!(columns(&conn, table), want, "columns of {table}");
    }

    // Foreign keys: (table, from column, to table, to column). Nothing points
    // at page_versions, so pruning versions never touches answers.
    let mut fks: Vec<(String, String, String, String)> = Vec::new();
    for (table, _) in expected {
        for (from, to_table, to) in rows(
            &conn,
            "SELECT \"from\", \"table\", \"to\" FROM pragma_foreign_key_list(?1)",
            [table],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ) {
            fks.push((table.to_string(), from, to_table, to));
        }
    }
    fks.sort();
    let fk = |t: &str, f: &str| {
        (
            t.to_string(),
            f.to_string(),
            "pages".to_string(),
            "id".to_string(),
        )
    };
    assert_eq!(
        fks,
        [
            fk("answers", "page_id"),
            fk("page_state", "page_id"),
            fk("page_versions", "page_id"),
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
            ("pages_by_session", "pages"),
            ("runs_by_session_started", "runs"),
            ("runs_open_by_session", "runs"),
        ]
    );
    let runs_open = &indexes[3].2;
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
    let mut unique: Vec<String> = rows(
        &conn,
        "SELECT group_concat(ii.name, ',') FROM pragma_index_list('answers') il \
         JOIN pragma_index_info(il.name) ii WHERE il.\"unique\" = 1 GROUP BY il.name",
        [],
        |r| r.get(0),
    );
    unique.sort();
    assert_eq!(unique, ["id", "page_id,client_id"]);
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
            "INSERT INTO sessions (id, folder, config_dir, first_seen_ms, last_seen_ms) \
             VALUES ('s1', 'f', 'c', 1, 2)",
            [],
        )
        .unwrap();
        schema_sql(&conn)
    };

    assert!(before.iter().any(|(name, _)| name == "deleted_pages"));
    assert!(before.iter().any(|(name, _)| name == "unattended_setting"));
    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 5);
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
    assert_eq!(user_version(&conn), 5);
    let row: (String, String, i64, i64, String, Option<i64>) = conn
        .query_row(
            "SELECT folder, config_dir, first_seen_ms, last_seen_ms, turn, last_hook_ms \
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
    assert_eq!(user_version(&conn), 5);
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
    assert_eq!(user_version(&conn), 5);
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
    assert_eq!(user_version(&conn), 5);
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
            | Error::SocketPathTooLong { .. }
            | Error::AlreadyRunning
            | Error::Io(_)
            | Error::Db(_) => {}
        }
    }
    assert_eq!(all.len(), 18, "one sample per Error variant");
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
}

/// The M4 rollback, as the README gives it to run through `sqlite3`.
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
fn readme_rollback_restores_v3_schema() {
    // The fixture is the README's text, word for word.
    let readme = include_str!("../../../README.md");
    let rollback = ROLLBACK_V4.trim();
    assert!(
        readme.contains(rollback),
        "the README's rollback differs from tests/fixtures/rollback_v4.sql"
    );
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

/// The UX polish rollback, as the README and the change's design give it.
const ROLLBACK_V5: &str = include_str!("fixtures/rollback_v5.sql");

#[test]
fn readme_rollback_restores_v4_schema() {
    let rollback = ROLLBACK_V5.trim();
    let readme = include_str!("../../../README.md");
    assert!(
        readme.contains(rollback),
        "the README's rollback differs from tests/fixtures/rollback_v5.sql"
    );
    let design = include_str!("../../../openspec/changes/add-ux-polish/design.md");
    assert!(
        design.contains(rollback),
        "the Migration Plan's rollback differs from tests/fixtures/rollback_v5.sql"
    );
    const TABLES: [&str; 1] = ["pages"];

    let v4 = TempDir::new().unwrap();
    let want = {
        let conn = Connection::open(db_path(&v4)).unwrap();
        for sql in MIGRATIONS_TO_V4 {
            conn.execute_batch(sql).unwrap();
        }
        schema_shape(&conn, &TABLES)
    };

    // A version-5 database as this build makes it, then the rollback through a plain connection.
    let v5 = TempDir::new().unwrap();
    drop(ao_core::open(&db_path(&v5)).unwrap());
    let conn = Connection::open(db_path(&v5)).unwrap();
    assert_eq!(user_version(&conn), 5);
    conn.execute_batch(rollback).unwrap();
    assert_eq!(user_version(&conn), 4);
    let names: Vec<String> = columns(&conn, "pages").into_iter().map(|c| c.0).collect();
    assert!(!names.iter().any(|n| n == "pinned_ms" || n == "updated_ms"));
    assert_eq!(schema_shape(&conn, &TABLES), want);
}
