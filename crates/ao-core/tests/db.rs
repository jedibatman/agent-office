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

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
        .unwrap();
    stmt.query_map([table], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn open_creates_schema_v1() {
    let home = TempDir::new().unwrap();
    let conn = ao_core::open(&db_path(&home)).unwrap();
    assert_eq!(user_version(&conn), 1);

    let expected: &[(&str, &[&str])] = &[
        (
            "pages",
            &[
                "id",
                "type",
                "title",
                "session_id",
                "current_version",
                "created_ms",
                "unattended_requested_version",
                "confirmed_version",
                "confirmed_ms",
                "last_stop_ms",
            ],
        ),
        (
            "page_versions",
            &["page_id", "version", "data_json", "created_ms"],
        ),
        ("page_state", &["page_id", "state_json", "revision"]),
        (
            "answers",
            &[
                "seq",
                "id",
                "page_id",
                "version",
                "kind",
                "client_id",
                "data_json",
                "anchor_json",
                "made_ms",
                "made_by_person",
                "status",
                "claim_token",
                "lease_until_ms",
                "taken_ms",
                "set_aside_ms",
                "set_aside_reason",
            ],
        ),
        (
            "sessions",
            &[
                "id",
                "folder",
                "config_dir",
                "first_seen_ms",
                "last_seen_ms",
            ],
        ),
        (
            "runs",
            &[
                "id",
                "session_id",
                "started_ms",
                "ended_ms",
                "exit_code",
                "outcome",
                "answer_ids_json",
            ],
        ),
        (
            "browser_sessions",
            &["token_hash", "created_ms", "last_seen_ms"],
        ),
        ("pair_codes", &["code_hash", "expires_ms", "used_ms"]),
    ];

    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .unwrap();
    let mut tables: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    tables.sort();
    let mut want: Vec<String> = expected.iter().map(|(t, _)| t.to_string()).collect();
    want.sort();
    assert_eq!(tables, want);

    for (table, cols) in expected {
        assert_eq!(columns(&conn, table), *cols, "columns of {table}");
    }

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
    let mut unique: Vec<String> = conn
        .prepare(
            "SELECT group_concat(ii.name, ',') FROM pragma_index_list('answers') il \
             JOIN pragma_index_info(il.name) ii WHERE il.\"unique\" = 1 GROUP BY il.name",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    unique.sort();
    assert_eq!(unique, ["id", "page_id,client_id"]);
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

    let conn = ao_core::open(&path).unwrap();
    assert_eq!(user_version(&conn), 1);
    assert_eq!(schema_sql(&conn), before);
    let n: i64 = conn
        .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn open_refuses_a_newer_schema() {
    let home = TempDir::new().unwrap();
    let path = db_path(&home);
    {
        let conn = ao_core::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
    }
    assert!(matches!(ao_core::open(&path), Err(Error::Io(_))));
}

/// Fails to compile when a variant is added without a code below.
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
            | Error::SocketPathTooLong { .. }
            | Error::AlreadyRunning
            | Error::Io(_)
            | Error::Db(_) => {}
        }
    }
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
}
