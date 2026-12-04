//! Session tracking: what the Claude Code hooks report about each session.
//!
//! A hook event records that the session was heard from and moves its turn
//! between busy and idle. A turn left busy with no hook for more than
//! [`STALE_TURN_MS`] reads as idle, since the session may have been closed
//! mid-turn. Whether a `wait` is connected is not stored; the service adds it.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::answers::stored;
use crate::error::Error;
use crate::model::{SessionId, string_enum};
use crate::pages::path_text;
use crate::store::Store;

/// A busy turn with no hook for longer than this reads as idle.
pub const STALE_TURN_MS: i64 = 1_800_000;
/// The longest `PATH` a hook may record, in bytes; a longer one is ignored.
pub const MAX_PATH_ENV_BYTES: usize = 16 * 1024;

string_enum!(
    /// What a hook reported. Stop records `stop_delivered` when it handed
    /// answers to the agent (the turn goes on) and `stop_idle` when it didn't.
    HookEvent, "event" {
        SessionStart => "session_start",
        UserPromptSubmit => "user_prompt_submit",
        PostToolUse => "post_tool_use",
        StopDelivered => "stop_delivered",
        StopIdle => "stop_idle",
    }
);

impl HookEvent {
    /// Parses a wire name, refusing anything else with
    /// `InvalidData{path:"event"}`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        s.parse()
    }

    /// The turn this event leaves, or `None` to keep the current one
    /// (a `session_start` from compaction happens mid-turn).
    fn turn(self, source: Option<&str>) -> Option<Turn> {
        match self {
            HookEvent::SessionStart if source == Some("compact") => None,
            HookEvent::SessionStart | HookEvent::StopIdle => Some(Turn::Idle),
            HookEvent::UserPromptSubmit | HookEvent::PostToolUse | HookEvent::StopDelivered => {
                Some(Turn::Busy)
            }
        }
    }
}

string_enum!(
    /// Whether the session is in the middle of a turn.
    Turn, "turn" {
        Busy => "busy",
        Idle => "idle",
    }
);

/// A session as the store knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStatus {
    pub id: SessionId,
    /// With the stale-turn rule applied.
    pub turn: Turn,
    /// `None` for a session seen only through publishing.
    pub last_hook_ms: Option<i64>,
    pub owns_pages: bool,
    pub held: usize,
    /// The session has an open unattended run.
    pub run_open: bool,
}

impl Store {
    /// Records a hook event: inserts the session or updates its folder,
    /// config dir, `last_seen_ms` and `last_hook_ms`, and sets its turn.
    /// A non-empty `path` (the hook's `PATH`) of at most
    /// [`MAX_PATH_ENV_BYTES`] is stored; an empty, longer or missing one
    /// leaves the stored value as it was.
    /// A bad id or a relative path is refused with `InvalidData` naming
    /// `session`, `folder` or `config_dir`, and nothing is written.
    // One argument per field a hook reports (design D2 fixes this signature).
    #[allow(clippy::too_many_arguments)]
    pub fn record_hook(
        &self,
        id: &SessionId,
        folder: &Path,
        config_dir: &Path,
        event: HookEvent,
        source: Option<&str>,
        path: Option<&str>,
        now_ms: i64,
    ) -> Result<(), Error> {
        SessionId::parse(id.as_str())?;
        let folder = path_text(folder, "folder")?;
        let config_dir = path_text(config_dir, "config_dir")?;
        let turn = event.turn(source).map(Turn::as_str);
        let path = path.filter(|p| !p.is_empty() && p.len() <= MAX_PATH_ENV_BYTES);
        let tx = self.write_tx()?;
        tx.execute(
            "INSERT INTO sessions
                    (id, folder, config_dir, first_seen_ms, last_seen_ms, last_hook_ms, turn,
                     path_env)
             VALUES (?1, ?2, ?3, ?4, ?4, ?4, coalesce(?5, 'idle'), ?6)
             ON CONFLICT (id) DO UPDATE
                SET folder = excluded.folder, config_dir = excluded.config_dir,
                    last_seen_ms = excluded.last_seen_ms, last_hook_ms = excluded.last_hook_ms,
                    turn = coalesce(?5, turn), path_env = coalesce(?6, path_env)",
            params![id.as_str(), folder, config_dir, now_ms, turn, path],
        )?;
        tx.commit()
    }

    /// The session's turn (stale turns read idle), last hook time, whether
    /// it owns a page, its held count, and whether it has an open run.
    /// `NotFound` for an unknown id.
    pub fn session_status(&self, id: &SessionId, now_ms: i64) -> Result<SessionStatus, Error> {
        SessionId::parse(id.as_str())?;
        let (turn, last_hook_ms, owns_pages, run_open) = self
            .conn
            .query_row(
                "SELECT turn, last_hook_ms,
                        EXISTS (SELECT 1 FROM pages WHERE session_id = ?1),
                        EXISTS (SELECT 1 FROM runs WHERE session_id = ?1 AND ended_ms IS NULL)
                   FROM sessions WHERE id = ?1",
                [id.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, bool>(2)?,
                        r.get::<_, bool>(3)?,
                    ))
                },
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        let mut turn: Turn = stored(&turn)?;
        let stale = last_hook_ms.is_none_or(|t| now_ms.saturating_sub(t) > STALE_TURN_MS);
        if stale {
            turn = Turn::Idle;
        }
        Ok(SessionStatus {
            id: id.clone(),
            turn,
            last_hook_ms,
            owns_pages,
            held: self.held_count(id)?,
            run_open,
        })
    }
}
