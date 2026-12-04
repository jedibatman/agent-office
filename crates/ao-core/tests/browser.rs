use ao_core::browser::{
    BROWSER_IDLE_MS, PAIR_CODE_TTL_MS, SessionCheck, TOUCH_EVERY_MS, hash_secret,
};
use ao_core::{Error, Store};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

/// The clock these tests run on.
const NOW: i64 = 1_000_000_000_000;

struct Home {
    dir: TempDir,
    store: Store,
}

impl Home {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let store = Store::open(&dir.path().join("agent-office.sqlite")).unwrap();
        Self { dir, store }
    }

    /// A second connection, for rows the store API doesn't show.
    fn raw(&self) -> Connection {
        ao_core::open(&self.dir.path().join("agent-office.sqlite")).unwrap()
    }

    /// Adds `code` at `made` and redeems it at once for `session`.
    fn pair(&self, code: &str, session: &str, made: i64) {
        self.store.add_pair_code(&hash_secret(code), made).unwrap();
        self.store
            .redeem_pair_code(&hash_secret(code), &hash_secret(session), made)
            .unwrap();
    }

    /// Every pair code row: `(code_hash, expires_ms, used_ms)`.
    fn codes(&self) -> Vec<(String, i64, Option<i64>)> {
        let conn = self.raw();
        let mut stmt = conn
            .prepare("SELECT code_hash, expires_ms, used_ms FROM pair_codes ORDER BY code_hash")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// Every browser session row: `(token_hash, created_ms, last_seen_ms)`.
    fn sessions(&self) -> Vec<(String, i64, i64)> {
        let conn = self.raw();
        let mut stmt = conn
            .prepare(
                "SELECT token_hash, created_ms, last_seen_ms FROM browser_sessions
                  ORDER BY token_hash",
            )
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn last_seen(&self, session: &str) -> Option<i64> {
        self.raw()
            .query_row(
                "SELECT last_seen_ms FROM browser_sessions WHERE token_hash = ?1",
                [sha256_hex(session)],
                |r| r.get(0),
            )
            .optional()
            .unwrap()
    }
}

/// SHA-256 as lowercase hex, computed here rather than by the code under test.
fn sha256_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn assert_not_found(result: Result<(), Error>) {
    assert!(
        matches!(result, Err(Error::NotFound)),
        "expected NotFound, got {result:?}"
    );
}

#[test]
fn hash_secret_is_sha256_hex() {
    // Published SHA-256 test vectors, stored as 64 lowercase hex characters.
    let vectors = [
        (
            "",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
    ];
    let h = Home::new();
    for (secret, _) in vectors {
        h.store.add_pair_code(&hash_secret(secret), NOW).unwrap();
    }
    let stored: Vec<String> = h.codes().into_iter().map(|(hash, _, _)| hash).collect();
    let mut want: Vec<String> = vectors.iter().map(|(_, hex)| hex.to_string()).collect();
    want.sort();
    assert_eq!(stored, want);
    // UTF-8 bytes, not anything else.
    h.store.add_pair_code(&hash_secret("é✓"), NOW).unwrap();
    assert!(
        h.codes()
            .iter()
            .any(|(hash, _, _)| *hash == sha256_hex("é✓"))
    );
}

#[test]
fn pair_code_redeems_once() {
    let h = Home::new();
    let expires = h.store.add_pair_code(&hash_secret("code"), NOW).unwrap();
    assert_eq!(expires, NOW + PAIR_CODE_TTL_MS);
    h.store
        .redeem_pair_code(&hash_secret("code"), &hash_secret("first"), NOW + 1)
        .unwrap();
    assert_not_found(h.store.redeem_pair_code(
        &hash_secret("code"),
        &hash_secret("second"),
        NOW + 2,
    ));
    let sessions = h.sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].0, sha256_hex("first"));
    assert_eq!(h.codes()[0].2, Some(NOW + 1));
}

#[test]
fn expired_pair_code_is_refused() {
    let h = Home::new();
    h.store.add_pair_code(&hash_secret("late"), NOW).unwrap();
    h.store.add_pair_code(&hash_secret("just"), NOW).unwrap();
    // A code is good while `expires_ms > now`: 10 minutes is already too late.
    assert_not_found(h.store.redeem_pair_code(
        &hash_secret("late"),
        &hash_secret("s1"),
        NOW + PAIR_CODE_TTL_MS,
    ));
    assert!(h.sessions().is_empty());
    assert!(h.codes().iter().all(|(_, _, used)| used.is_none()));
    h.store
        .redeem_pair_code(
            &hash_secret("just"),
            &hash_secret("s2"),
            NOW + PAIR_CODE_TTL_MS - 1,
        )
        .unwrap();
    assert_eq!(h.sessions().len(), 1);
}

#[test]
fn unknown_pair_code_is_not_found_and_writes_nothing() {
    let h = Home::new();
    h.store.add_pair_code(&hash_secret("real"), NOW).unwrap();
    h.pair("other", "existing", NOW);
    let codes = h.codes();
    let sessions = h.sessions();
    assert_not_found(h.store.redeem_pair_code(
        &hash_secret("never-made"),
        &hash_secret("new"),
        NOW + 1,
    ));
    assert_eq!(h.codes(), codes);
    assert_eq!(h.sessions(), sessions);
}

#[test]
fn redeem_creates_session_with_hash_only() {
    let h = Home::new();
    let code = "pairing-code-secret";
    let token = "session-token-secret";
    h.store.add_pair_code(&hash_secret(code), NOW).unwrap();
    h.store
        .redeem_pair_code(&hash_secret(code), &hash_secret(token), NOW + 5)
        .unwrap();
    assert_eq!(h.sessions(), vec![(sha256_hex(token), NOW + 5, NOW + 5)]);
    assert_eq!(
        h.codes(),
        vec![(sha256_hex(code), NOW + PAIR_CODE_TTL_MS, Some(NOW + 5))]
    );
    // Neither secret is in any column of either table.
    let conn = h.raw();
    for table in ["pair_codes", "browser_sessions"] {
        let mut stmt = conn.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let width = stmt.column_count();
        let cells: Vec<Value> = stmt
            .query_map([], |r| {
                (0..width).map(|i| r.get(i)).collect::<Result<Vec<_>, _>>()
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .concat();
        for cell in cells {
            if let Value::Text(text) = cell {
                assert!(!text.contains(code) && !text.contains(token), "{table}");
            }
        }
    }
}

#[test]
fn session_idle_30_days_is_invalid() {
    let h = Home::new();
    h.pair("c1", "idle", NOW);
    h.pair("c2", "fresh", NOW);
    assert_eq!(
        h.store
            .check_browser_session(&hash_secret("idle"), NOW + BROWSER_IDLE_MS)
            .unwrap(),
        SessionCheck::Invalid
    );
    // An invalid check writes nothing.
    assert_eq!(h.last_seen("idle"), Some(NOW));
    assert_eq!(
        h.store
            .check_browser_session(&hash_secret("fresh"), NOW + BROWSER_IDLE_MS - 1)
            .unwrap(),
        SessionCheck::Refreshed
    );
    assert_eq!(
        h.store
            .check_browser_session(&hash_secret("never-paired"), NOW)
            .unwrap(),
        SessionCheck::Invalid
    );
    assert_eq!(h.sessions().len(), 2);
}

#[test]
fn redeem_rolls_back_when_session_insert_fails() {
    let h = Home::new();
    h.pair("c1", "dup", NOW);
    h.store.add_pair_code(&hash_secret("c2"), NOW).unwrap();
    let result = h
        .store
        .redeem_pair_code(&hash_secret("c2"), &hash_secret("dup"), NOW + 1);
    assert!(matches!(result, Err(Error::Db(_))), "got {result:?}");
    let c2 = h
        .codes()
        .into_iter()
        .find(|(hash, _, _)| *hash == sha256_hex("c2"))
        .unwrap();
    assert_eq!(c2.2, None);
    assert_eq!(h.sessions().len(), 1);
}

#[test]
fn valid_check_takes_no_write_lock() {
    let h = Home::new();
    h.pair("code", "tok", NOW);
    let other = h.raw();
    // Another connection holds the write lock. If the check wanted it, the
    // store's own busy timeout would end the wait with an error, not a hang.
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let result = h
        .store
        .check_browser_session(&hash_secret("tok"), NOW + TOUCH_EVERY_MS - 1);
    other.execute_batch("ROLLBACK").unwrap();
    assert!(matches!(result, Ok(SessionCheck::Valid)), "got {result:?}");
}

#[test]
fn session_use_updates_last_seen_at_most_once_a_minute() {
    let h = Home::new();
    h.pair("code", "tok", NOW);
    let check = |at: i64| {
        h.store
            .check_browser_session(&hash_secret("tok"), at)
            .unwrap()
    };
    assert_eq!(check(NOW + 1), SessionCheck::Valid);
    assert_eq!(check(NOW + TOUCH_EVERY_MS - 1), SessionCheck::Valid);
    assert_eq!(h.last_seen("tok"), Some(NOW));
    assert_eq!(check(NOW + TOUCH_EVERY_MS), SessionCheck::Refreshed);
    assert_eq!(h.last_seen("tok"), Some(NOW + TOUCH_EVERY_MS));
    assert_eq!(check(NOW + TOUCH_EVERY_MS + 1), SessionCheck::Valid);
    assert_eq!(check(NOW + 2 * TOUCH_EVERY_MS - 1), SessionCheck::Valid);
    assert_eq!(h.last_seen("tok"), Some(NOW + TOUCH_EVERY_MS));
    assert_eq!(check(NOW + 2 * TOUCH_EVERY_MS), SessionCheck::Refreshed);
    assert_eq!(h.last_seen("tok"), Some(NOW + 2 * TOUCH_EVERY_MS));
    // `created_ms` never moves.
    assert_eq!(h.sessions()[0].1, NOW);
}

#[test]
fn prune_removes_idle_sessions_and_spent_codes() {
    let h = Home::new();
    // Used code plus a session idle for exactly 30 days.
    h.pair("used-old", "idle", NOW - BROWSER_IDLE_MS);
    // Used code plus a session still in use.
    h.pair("used-new", "active", NOW - 1_000);
    // Expired code: `expires_ms` is now.
    h.store
        .add_pair_code(&hash_secret("expired"), NOW - PAIR_CODE_TTL_MS)
        .unwrap();
    // Live code.
    h.store
        .add_pair_code(&hash_secret("live"), NOW - 1)
        .unwrap();
    assert_eq!(h.store.prune_browser(NOW).unwrap(), 4);
    assert_eq!(
        h.codes(),
        vec![(sha256_hex("live"), NOW - 1 + PAIR_CODE_TTL_MS, None)]
    );
    assert_eq!(
        h.sessions(),
        vec![(sha256_hex("active"), NOW - 1_000, NOW - 1_000)]
    );
    assert_eq!(h.store.prune_browser(NOW).unwrap(), 0);
}

#[test]
fn secret_hash_debug_hides_value() {
    let secret = "abc";
    let hex = sha256_hex(secret);
    let shown = format!("{:?} {:#?}", hash_secret(secret), hash_secret(secret));
    assert!(!shown.contains(&hex), "{shown}");
    assert!(!shown.contains(&hex[..8]), "{shown}");
    assert!(!shown.contains(secret), "{shown}");
}
