//! Pairing codes and browser sessions.
//!
//! The store keeps only the SHA-256 hash of each pairing code and session
//! token. None of these calls send events: browser sessions are in no view.

use std::fmt;
use std::fmt::Write as _;

use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::error::Error;
use crate::store::Store;

/// How long a pairing code can be redeemed after it is made.
pub const PAIR_CODE_TTL_MS: i64 = 10 * 60 * 1_000;
/// A browser session ends once it has gone this long unused.
pub const BROWSER_IDLE_MS: i64 = 30 * 24 * 60 * 60 * 1_000;
/// The least time between two writes of a session's `last_seen_ms`.
pub const TOUCH_EVERY_MS: i64 = 60_000;

/// The stored form of a pairing code or session token: SHA-256 as 64
/// lowercase hex characters. Made only by [`hash_secret`], and never shown
/// by `Debug`.
pub struct SecretHash(String);

impl fmt::Debug for SecretHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretHash(..)")
    }
}

/// SHA-256 of the secret's UTF-8 bytes.
pub fn hash_secret(secret: &str) -> SecretHash {
    let digest = Sha256::digest(secret.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest.iter() {
        // Writing to a String cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    SecretHash(hex)
}

/// The result of checking a browser session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCheck {
    /// Unknown, or unused for [`BROWSER_IDLE_MS`].
    Invalid,
    /// Valid; `last_seen_ms` was left alone.
    Valid,
    /// Valid, and `last_seen_ms` was just written.
    Refreshed,
}

impl Store {
    /// Stores a new pairing code's hash. Returns when it expires.
    pub fn add_pair_code(&self, code: &SecretHash, now_ms: i64) -> Result<i64, Error> {
        let expires_ms = now_ms.saturating_add(PAIR_CODE_TTL_MS);
        let tx = self.write_tx()?;
        tx.execute(
            "INSERT INTO pair_codes (code_hash, expires_ms, used_ms) VALUES (?1, ?2, NULL)",
            params![code.0, expires_ms],
        )?;
        tx.commit()?;
        Ok(expires_ms)
    }

    /// Spends an unused, unexpired pairing code and creates the browser
    /// session, in one transaction. Any other code is `NotFound` and nothing
    /// is written.
    pub fn redeem_pair_code(
        &self,
        code: &SecretHash,
        session: &SecretHash,
        now_ms: i64,
    ) -> Result<(), Error> {
        let tx = self.write_tx()?;
        let spent = tx.execute(
            "UPDATE pair_codes SET used_ms = ?2
              WHERE code_hash = ?1 AND used_ms IS NULL AND expires_ms > ?2",
            params![code.0, now_ms],
        )?;
        if spent == 0 {
            return Err(Error::NotFound);
        }
        tx.execute(
            "INSERT INTO browser_sessions (token_hash, created_ms, last_seen_ms)
             VALUES (?1, ?2, ?2)",
            params![session.0, now_ms],
        )?;
        tx.commit()
    }

    /// Checks a browser session, writing `last_seen_ms` at most once every
    /// [`TOUCH_EVERY_MS`]. A check that writes nothing takes no write lock.
    pub fn check_browser_session(
        &self,
        session: &SecretHash,
        now_ms: i64,
    ) -> Result<SessionCheck, Error> {
        let last_seen: Option<i64> = self
            .conn
            .query_row(
                "SELECT last_seen_ms FROM browser_sessions WHERE token_hash = ?1",
                [&session.0],
                |r| r.get(0),
            )
            .optional()?;
        let Some(last_seen) = last_seen else {
            return Ok(SessionCheck::Invalid);
        };
        if last_seen.saturating_add(BROWSER_IDLE_MS) <= now_ms {
            return Ok(SessionCheck::Invalid);
        }
        if now_ms.saturating_sub(last_seen) < TOUCH_EVERY_MS {
            return Ok(SessionCheck::Valid);
        }
        // Write only over the row just read; if it changed or went in
        // between, treat the session as gone.
        let tx = self.write_tx()?;
        let touched = tx.execute(
            "UPDATE browser_sessions SET last_seen_ms = ?2
              WHERE token_hash = ?1 AND last_seen_ms = ?3",
            params![session.0, now_ms, last_seen],
        )?;
        if touched == 0 {
            return Ok(SessionCheck::Invalid);
        }
        tx.commit()?;
        Ok(SessionCheck::Refreshed)
    }

    /// Deletes browser sessions idle for [`BROWSER_IDLE_MS`] and pairing
    /// codes that are used or expired. Returns how many rows were deleted.
    pub fn prune_browser(&self, now_ms: i64) -> Result<usize, Error> {
        let idle_since = now_ms.saturating_sub(BROWSER_IDLE_MS);
        let tx = self.write_tx()?;
        let sessions = tx.execute(
            "DELETE FROM browser_sessions WHERE last_seen_ms <= ?1",
            [idle_since],
        )?;
        let codes = tx.execute(
            "DELETE FROM pair_codes WHERE used_ms IS NOT NULL OR expires_ms <= ?1",
            [now_ms],
        )?;
        tx.commit()?;
        Ok(sessions + codes)
    }
}
