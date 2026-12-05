//! Session tracking: what the Claude Code hooks report about each session.
//!
//! A hook event records that the session was heard from and moves its turn
//! between busy and idle. A turn left busy with no hook for more than
//! [`STALE_TURN_MS`] reads as idle, since the session may have been closed
//! mid-turn. Whether a `wait` is connected is not stored; the service adds it.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::str::FromStr;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::answers::stored;
use crate::error::Error;
use crate::events::Event;
use crate::model::{OwnerStatus, SessionId, string_enum};
use crate::pages::path_text;
use crate::store::Store;

/// A busy turn with no hook for longer than this reads as idle.
pub const STALE_TURN_MS: i64 = 1_800_000;
/// The refresh window. A busy hook in a different window (of the epoch,
/// `ms.div_euclid(TURN_REFRESH_MS)`) from the session's previous hook sends
/// `SessionChanged` even though the turn stays busy, so a browser's last
/// hook time never falls far behind during a long turn. Hooks arrive seconds
/// apart in a long turn, so a gap rule would rarely fire; a window rule
/// fires once per window.
pub const TURN_REFRESH_MS: i64 = 300_000;
/// The longest session label, in characters.
pub const MAX_LABEL_CHARS: usize = 64;
/// How many characters of the id label a session with no usable folder.
const ID_LABEL_CHARS: usize = 8;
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
    /// Sends `SessionChanged` after commit when the turn after the hook
    /// differs from the turn read just before it (stale rule applied, idle
    /// for a new session), or when it is busy and falls in a different
    /// [`TURN_REFRESH_MS`] window from the previous hook (or there was none).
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
        let before: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT turn, last_hook_ms FROM sessions WHERE id = ?1",
                [id.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (stored_turn, last_hook_ms) = match before {
            Some((turn, last_hook_ms)) => (stored::<Turn>(&turn)?, last_hook_ms),
            None => (Turn::Idle, None),
        };
        let turn_before = read_turn(stored_turn, last_hook_ms, now_ms);
        let turn_after = event.turn(source).unwrap_or(stored_turn);
        let window = |ms: i64| ms.div_euclid(TURN_REFRESH_MS);
        let refresh =
            turn_after == Turn::Busy && last_hook_ms.is_none_or(|t| window(t) != window(now_ms));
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
        if turn_after != turn_before || refresh {
            tx.emit(Event::SessionChanged {
                session: id.clone(),
                turn: turn_after,
            });
        }
        tx.commit()
    }

    /// What the browser is told about each of `ids`: its label, its turn
    /// with the stale rule applied at `now_ms`, its last hook time, and
    /// whether it has an open run. An id with no row is labelled from its
    /// id and reads idle, with no hook and no run. Ids that fail the id
    /// format are refused with `InvalidData{path:"session"}`.
    pub fn owner_statuses(
        &self,
        ids: &[SessionId],
        now_ms: i64,
    ) -> Result<BTreeMap<SessionId, OwnerStatus>, Error> {
        for id in ids {
            SessionId::parse(id.as_str())?;
        }
        let wanted: Vec<&str> = ids.iter().map(SessionId::as_str).collect();
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.folder, s.turn, s.last_hook_ms,
                    EXISTS (SELECT 1 FROM runs r WHERE r.session_id = s.id AND r.ended_ms IS NULL)
               FROM sessions s
              WHERE s.id IN (SELECT value FROM json_each(?1))",
        )?;
        let rows = stmt.query_map([serde_json::Value::from(wanted).to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, bool>(4)?,
            ))
        })?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (id, folder, turn, last_hook_ms, run_open) = row?;
            let id = SessionId(id);
            let status = OwnerStatus {
                label: session_label(&folder, &id),
                turn: read_turn(stored(&turn)?, last_hook_ms, now_ms),
                last_hook_ms,
                run_open,
            };
            out.insert(id, status);
        }
        for id in ids {
            out.entry(id.clone()).or_insert_with(|| OwnerStatus {
                label: id_label(id),
                turn: Turn::Idle,
                last_hook_ms: None,
                run_open: false,
            });
        }
        Ok(out)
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
        Ok(SessionStatus {
            id: id.clone(),
            turn: read_turn(stored(&turn)?, last_hook_ms, now_ms),
            last_hook_ms,
            owns_pages,
            held: self.held_count(id)?,
            run_open,
        })
    }
}

/// The turn as read at `now_ms`: a stored turn with no hook for more than
/// [`STALE_TURN_MS`], or no hook at all, reads idle.
fn read_turn(stored: Turn, last_hook_ms: Option<i64>, now_ms: i64) -> Turn {
    let stale = last_hook_ms.is_none_or(|t| now_ms.saturating_sub(t) > STALE_TURN_MS);
    if stale { Turn::Idle } else { stored }
}

/// The label the browser shows for a session, made from its folder alone
/// (no file system access). A folder inside `<repo>/.claude/worktrees/<name>`
/// is labelled `<repo>`; any other folder by its last component; a folder
/// with no components by the first 8 characters of the session id. At most
/// [`MAX_LABEL_CHARS`] characters.
pub fn session_label(folder: &str, id: &SessionId) -> String {
    let parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    let worktree_repo = parts
        .windows(4)
        .find(|w| w[1] == ".claude" && w[2] == "worktrees")
        .map(|w| w[0]);
    match worktree_repo.or(parts.last().copied()) {
        Some(label) => label.chars().take(MAX_LABEL_CHARS).collect(),
        None => id_label(id),
    }
}

fn id_label(id: &SessionId) -> String {
    id.as_str().chars().take(ID_LABEL_CHARS).collect()
}
