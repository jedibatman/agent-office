//! Session tracking: what the agent host's lifecycle signals report about
//! each session.
//!
//! A signal records that the session was heard from and moves its turn
//! between busy and idle. A turn left busy with no signal for more than
//! [`STALE_TURN_MS`] reads as idle, since the session may have been closed
//! mid-turn. Whether a `wait` is connected is not stored; the service adds it.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use rusqlite::{OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::answers::stored;
use crate::error::Error;
use crate::events::Event;
use crate::model::{
    HostId, OwnerStatus, PageHost, PageId, PageSummary, QuietPage, QuietSession, SessionId,
    string_enum,
};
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
/// The rule for labelling a session, given its agent host and its folder:
/// the label, or `None` to use the default.
pub type LabelRule = Box<dyn Fn(&HostId, &str) -> Option<String> + Send>;
/// The rule for the control that opens a session, given the session's agent
/// host and host reference: the control's text, or `None` when the host
/// can't open a session from that reference.
pub type OpenLabelRule = Box<dyn Fn(&HostId, &str) -> Option<String> + Send>;

/// The longest `PATH` a hook may record, in bytes; a longer one is ignored.
pub const MAX_PATH_ENV_BYTES: usize = 16 * 1024;
/// The longest host reference a signal may carry, in characters.
pub const MAX_HOST_REF_CHARS: usize = 128;

/// The pages that make a session worth reconnecting, as a
/// [`Store::page_summaries`] filter: any page with a Held answer, and any
/// page that isn't closed. A checks page can't be closed, so it counts only
/// while a step is pending or running, and a work page, which stays open for
/// good, never counts by itself (add-session-reconnect D2).
const QUIET_PAGE_SQL: &str = "
    EXISTS (SELECT 1 FROM answers a WHERE a.page_id = p.id AND a.status = 'held')
    OR CASE p.type
       WHEN 'work' THEN 0
       WHEN 'checks' THEN EXISTS (
            SELECT 1 FROM json_each(s.state_json, '$.steps') step
             WHERE json_extract(step.value, '$.state') IN ('pending', 'running'))
       ELSE json_type(s.state_json, '$.closed') IS NOT 'true'
       END";

string_enum!(
    /// A lifecycle signal from the session's agent host. `stop_delivered`
    /// means the end of a turn handed answers to the agent (the turn goes
    /// on); `stop_idle` means it didn't. `interrupt` means the owner cut the
    /// turn short, which the session remembers until its turn is set again.
    Signal, "signal" {
        Start => "start",
        Prompt => "prompt",
        Step => "step",
        StopDelivered => "stop_delivered",
        StopIdle => "stop_idle",
        Interrupt => "interrupt",
    }
);

impl Signal {
    /// Parses a wire name, refusing anything else with
    /// `InvalidData{path:"signal"}`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        s.parse()
    }

    /// The turn this signal leaves.
    fn turn(self) -> Turn {
        match self {
            Signal::Start | Signal::StopIdle | Signal::Interrupt => Turn::Idle,
            Signal::Prompt | Signal::Step | Signal::StopDelivered => Turn::Busy,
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

/// Which of two sessions runs inside the other, by their hooks' records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inner {
    Is(SessionId),
    /// Neither names the other, or one was never heard, which could be the
    /// one inside.
    Unknown,
    /// Each names the other.
    Contradiction,
}

/// A session's host, its host reference, and the latest hook time of any
/// session of that host with the same reference.
type HostRef = (HostId, Option<String>, Option<i64>);

/// A session that is due a wake: it has sent a signal, its stored turn is
/// idle and wasn't interrupted, it has no open run, and it has a Held answer
/// no wake has covered. The 30-minute rule doesn't apply, since a turn
/// that only went quiet may still be running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeCandidate {
    pub session: SessionId,
    pub host: HostId,
    pub records_dir: PathBuf,
    /// The `PATH` its hooks last reported.
    pub path_env: Option<String>,
    pub last_hook_ms: i64,
    /// The last wake.
    pub woken_ms: Option<i64>,
}

impl WakeCandidate {
    /// Whether its last wake is still out: less than `out_ms` from `now_ms`,
    /// with no signal since. One dated further ahead means the clock stepped
    /// back, and holds nothing up.
    pub fn wake_out(&self, out_ms: i64, now_ms: i64) -> bool {
        self.woken_ms.is_some_and(|woken| {
            self.last_hook_ms <= woken && now_ms.saturating_sub(woken).saturating_abs() < out_ms
        })
    }
}

/// A wake recorded by [`Store::begin_wake`], for [`Store::cancel_wake`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeMark {
    pub at_ms: i64,
    /// The wake recorded before this one.
    pub before: Option<i64>,
}

/// The sessions due a wake (see [`WakeCandidate`]), in the order their
/// answers arrived. `?1` is a JSON list of hosts, or null for any; `?2` a
/// session, or null for all.
const WAKE_SQL: &str = "
    SELECT s.id, s.host, s.records_dir, s.path_env, s.last_hook_ms, s.woken_ms
      FROM sessions s
      JOIN pages p ON p.session_id = s.id
      JOIN answers a ON a.page_id = p.id AND a.status = 'held' AND a.woken_ms IS NULL
     WHERE (?1 IS NULL OR s.host IN (SELECT value FROM json_each(?1)))
       AND (?2 IS NULL OR s.id = ?2)
       AND s.last_hook_ms IS NOT NULL
       AND s.turn = 'idle' AND NOT s.interrupted
       AND NOT EXISTS (SELECT 1 FROM runs r WHERE r.session_id = s.id AND r.ended_ms IS NULL)
     GROUP BY s.id
     ORDER BY min(a.seq)";

/// A [`WAKE_SQL`] row.
fn wake_row(r: &Row<'_>) -> rusqlite::Result<WakeCandidate> {
    Ok(WakeCandidate {
        session: SessionId(r.get(0)?),
        host: r.get(1)?,
        records_dir: PathBuf::from(r.get::<_, String>(2)?),
        path_env: r.get(3)?,
        last_hook_ms: r.get(4)?,
        woken_ms: r.get(5)?,
    })
}

/// The hosts as the JSON list the queries take.
fn host_list(hosts: &[HostId]) -> String {
    let ids: Vec<&str> = hosts.iter().map(HostId::as_str).collect();
    serde_json::Value::from(ids).to_string()
}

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
    /// Records a lifecycle signal: inserts the session or updates its host,
    /// folder, records folder, `last_seen_ms` and `last_hook_ms`, and sets
    /// its turn and whether that turn was interrupted, unless `keep_turn`
    /// asks to leave both as they were. The host that runs the hooks knows itself for certain, so it replaces
    /// whatever was stored (serve-several-agent-hosts D3).
    /// Sends `SessionChanged` after commit when the turn after the signal
    /// differs from the turn read just before it (stale rule applied, idle
    /// for a new session), or when it is busy and falls in a different
    /// [`TURN_REFRESH_MS`] window from the previous hook (or there was none),
    /// or when the signal changes the stored turn, whether that turn was
    /// interrupted, the stored host or the host reference. The stored turn
    /// counts by itself, since the service decides by it whether to wake a
    /// session, whatever a stale one reads as.
    /// A non-empty `path` (the session's `PATH`) of at most
    /// [`MAX_PATH_ENV_BYTES`] is stored; an empty, longer or missing one
    /// leaves the stored value as it was.
    /// `host_ref` is the opaque reference the agent host gives the session;
    /// a missing one leaves the stored value as it was, unless the signal
    /// changes the host: a reference means nothing without its host
    /// (serve-several-agent-hosts D14).
    /// `outer` is another host's session that the hook found in its
    /// environment, so this one runs inside it. It is stored on every call,
    /// a missing one included, for [`Self::inner_session`] alone, and sends
    /// no event.
    /// A bad id, a relative path or a malformed reference is refused with
    /// `InvalidData` naming `session`, `folder`, `records_dir`, `host_ref`
    /// or `outer_session`, and nothing is written.
    // One argument per field a signal carries.
    #[allow(clippy::too_many_arguments)]
    pub fn record_signal(
        &self,
        id: &SessionId,
        host: &HostId,
        folder: &Path,
        records_dir: &Path,
        signal: Signal,
        keep_turn: bool,
        path: Option<&str>,
        host_ref: Option<&str>,
        outer: Option<&SessionId>,
        now_ms: i64,
    ) -> Result<(), Error> {
        SessionId::parse(id.as_str())?;
        if let Some(outer) = outer {
            SessionId::parse(outer.as_str()).map_err(|_| Error::InvalidData {
                path: "outer_session".into(),
            })?;
        }
        let folder = path_text(folder, "folder")?;
        let records_dir = path_text(records_dir, "records_dir")?;
        check_host_ref(host_ref)?;
        let new_turn = (!keep_turn).then(|| signal.turn());
        let turn = new_turn.map(Turn::as_str);
        let interrupted = (!keep_turn).then_some(signal == Signal::Interrupt);
        let path = path.filter(|p| !p.is_empty() && p.len() <= MAX_PATH_ENV_BYTES);
        let tx = self.write_tx()?;
        let before = tx
            .query_row(
                "SELECT turn, last_hook_ms, host_ref, host, interrupted
                   FROM sessions WHERE id = ?1",
                [id.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, HostId>(3)?,
                        r.get::<_, bool>(4)?,
                    ))
                },
            )
            .optional()?;
        let (stored_turn, last_hook_ms, stored_ref, stored_host, was_interrupted) = match before {
            Some((turn, last_hook_ms, host_ref, host, interrupted)) => (
                stored::<Turn>(&turn)?,
                last_hook_ms,
                host_ref,
                Some(host),
                interrupted,
            ),
            None => (Turn::Idle, None, None, None, false),
        };
        let turn_before = read_turn(stored_turn, last_hook_ms, now_ms);
        let turn_after = new_turn.unwrap_or(stored_turn);
        let turn_changed = turn_after != turn_before || turn_after != stored_turn;
        let mark_changed = interrupted.is_some_and(|now| now != was_interrupted);
        let window = |ms: i64| ms.div_euclid(TURN_REFRESH_MS);
        let refresh =
            turn_after == Turn::Busy && last_hook_ms.is_none_or(|t| window(t) != window(now_ms));
        let ref_changed = host_ref.is_some() && host_ref != stored_ref.as_deref();
        let host_changed = stored_host.is_some_and(|stored| stored != *host);
        tx.execute(
            "INSERT INTO sessions
                    (id, folder, records_dir, first_seen_ms, last_seen_ms, last_hook_ms, turn,
                     path_env, host_ref, host, interrupted, outer_session)
             VALUES (?1, ?2, ?3, ?4, ?4, ?4, coalesce(?5, 'idle'), ?6, ?7, ?8,
                     coalesce(?9, 0), ?10)
             ON CONFLICT (id) DO UPDATE
                SET folder = excluded.folder, records_dir = excluded.records_dir,
                    last_seen_ms = excluded.last_seen_ms, last_hook_ms = excluded.last_hook_ms,
                    turn = coalesce(?5, turn), path_env = coalesce(?6, path_env),
                    host_ref = CASE WHEN host = excluded.host
                                    THEN coalesce(?7, host_ref) ELSE ?7 END,
                    host = excluded.host, interrupted = coalesce(?9, interrupted),
                    outer_session = excluded.outer_session",
            params![
                id.as_str(),
                folder,
                records_dir,
                now_ms,
                turn,
                path,
                host_ref,
                host.as_str(),
                interrupted,
                outer.map(SessionId::as_str)
            ],
        )?;
        if turn_changed || mark_changed || refresh || ref_changed || host_changed {
            tx.emit(Event::SessionChanged {
                session: id.clone(),
                turn: turn_after,
            });
        }
        tx.commit()
    }

    /// Which of `a` and `b` runs inside the other: the one whose last hook
    /// named the other, when the other's didn't name it back and both have
    /// been heard.
    pub fn inner_session(&self, a: &SessionId, b: &SessionId) -> Result<Inner, Error> {
        // The session it names as outside, if it was ever heard.
        let outer = |id: &SessionId| -> Result<Option<Option<SessionId>>, Error> {
            Ok(self
                .conn
                .query_row(
                    "SELECT outer_session FROM sessions
                      WHERE id = ?1 AND last_hook_ms IS NOT NULL",
                    [id.as_str()],
                    |r| Ok(r.get::<_, Option<String>>(0)?.map(SessionId)),
                )
                .optional()?)
        };
        let (Some(outside_a), Some(outside_b)) = (outer(a)?, outer(b)?) else {
            return Ok(Inner::Unknown);
        };
        let a_names_b = outside_a.as_ref() == Some(b);
        let b_names_a = outside_b.as_ref() == Some(a);
        Ok(match (a_names_b, b_names_a) {
            (true, false) => Inner::Is(a.clone()),
            (false, true) => Inner::Is(b.clone()),
            (true, true) => Inner::Contradiction,
            (false, false) => Inner::Unknown,
        })
    }

    /// What the browser is told about each of `ids`: its label, its turn
    /// with the stale rule applied at `now_ms`, its last hook time, whether
    /// it has an open run, and the open label the rule gives for its host
    /// and host reference. An id with no row is labelled from its id
    /// and reads idle, with no hook, run or open label. Ids that fail the id
    /// format are refused with `InvalidData{path:"session"}`. The store
    /// can't tell what reaches a session, so `not_listening_since_ms` is
    /// `None`.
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
                    EXISTS (SELECT 1 FROM runs r WHERE r.session_id = s.id AND r.ended_ms IS NULL),
                    s.host, s.host_ref, s.records_dir, s.interrupted, s.woken_ms,
                    (SELECT min(a.made_ms) FROM answers a JOIN pages p ON p.id = a.page_id
                      WHERE p.session_id = s.id AND a.status = 'held')
               FROM sessions s
              WHERE s.id IN (SELECT value FROM json_each(?1))",
        )?;
        let rows = stmt.query_map([serde_json::Value::from(wanted).to_string()], |r| {
            let id = SessionId(r.get(0)?);
            let folder: String = r.get(1)?;
            let turn: String = r.get(2)?;
            let last_hook_ms: Option<i64> = r.get(3)?;
            let host: HostId = r.get(5)?;
            let host_ref: Option<String> = r.get(6)?;
            let woken_ms: Option<i64> = r.get(9)?;
            let oldest_held_ms: Option<i64> = r.get(10)?;
            let status = OwnerStatus {
                label: session_label(&folder, &id, &host, self.label_rule.as_ref()),
                // Set below, where a bad stored turn can be reported.
                turn: Turn::Idle,
                last_hook_ms,
                run_open: r.get(4)?,
                open_label: self
                    .open_label_rule
                    .as_ref()
                    .zip(host_ref)
                    .and_then(|(rule, host_ref)| rule(&host, &host_ref)),
                not_listening_since_ms: None,
                host: Some(host),
                records_dir: Some(PathBuf::from(r.get::<_, String>(7)?)),
                interrupted: r.get(8)?,
                waiting_since_ms: oldest_held_ms.map(|made| {
                    made.max(woken_ms.unwrap_or(made))
                        .max(last_hook_ms.unwrap_or(made))
                }),
            };
            Ok((id, turn, status))
        })?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (id, turn, mut status) = row?;
            status.turn = read_turn(stored(&turn)?, status.last_hook_ms, now_ms);
            out.insert(id, status);
        }
        for id in ids {
            out.entry(id.clone()).or_insert_with(|| OwnerStatus {
                label: id_label(id),
                turn: Turn::Idle,
                last_hook_ms: None,
                run_open: false,
                open_label: None,
                not_listening_since_ms: None,
                host: None,
                records_dir: None,
                interrupted: false,
                waiting_since_ms: None,
            });
        }
        Ok(out)
    }

    /// The host of the session that owns the page and its host reference:
    /// no reference when it has none, neither when the session has no row.
    /// `NotFound` for a page that doesn't exist.
    pub fn page_host(&self, id: &PageId) -> Result<PageHost, Error> {
        self.conn
            .query_row(
                "SELECT s.host, s.host_ref
                   FROM pages p LEFT JOIN sessions s ON s.id = p.session_id
                  WHERE p.id = ?1",
                [id.as_str()],
                |r| {
                    Ok(PageHost {
                        host: r.get(0)?,
                        host_ref: r.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or(Error::NotFound)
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

    /// The sessions that could need a reconnect: those with no open run that
    /// own a page that isn't closed (a checks page only while a step is
    /// pending or running, a work page never) or any page with a Held
    /// answer. Read in one transaction that writes nothing; latest
    /// `last_hook_ms` first, those with none last, then by id. Whether each
    /// has a wait connected is for the service to check.
    pub fn quiet_candidates(&self, now_ms: i64) -> Result<Vec<QuietSession>, Error> {
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        let mut owned: BTreeMap<SessionId, Vec<PageSummary>> = BTreeMap::new();
        for page in self.page_summaries(QUIET_PAGE_SQL, [])? {
            owned.entry(page.session.clone()).or_default().push(page);
        }
        let ids: Vec<SessionId> = owned.keys().cloned().collect();
        let mut owners = self.owner_statuses(&ids, now_ms)?;
        let mut hosts = self.host_refs()?;
        // A read: there is nothing to keep.
        tx.rollback()?;
        let mut found = Vec::new();
        for (id, pages) in owned {
            // `owner_statuses` has an entry for every id it is given.
            let owner = owners.remove(&id).ok_or(Error::NotFound)?;
            if owner.run_open {
                continue;
            }
            // An owner with no row has no host and no reference.
            let (host, host_ref, ref_last_hook_ms) = match hosts.remove(&id) {
                Some((host, host_ref, latest)) => (Some(host), host_ref, latest),
                None => (None, None, None),
            };
            found.push(QuietSession {
                label: owner.label,
                turn: owner.turn,
                last_hook_ms: owner.last_hook_ms,
                // Every page with a Held answer qualifies, so this is all
                // of the session's.
                held: pages.iter().map(|p| p.held as usize).sum(),
                host,
                host_ref,
                // `None` is before any time.
                ref_moved_on: ref_last_hook_ms > owner.last_hook_ms,
                pages: pages
                    .into_iter()
                    .map(|p| QuietPage {
                        id: p.id,
                        title: p.title,
                    })
                    .collect(),
                id,
            });
        }
        // Stable, so equal times stay in id order.
        found.sort_by_key(|s| Reverse(s.last_hook_ms));
        Ok(found)
    }

    /// The sessions of these hosts that are due a wake, in the order their
    /// answers arrived. Whether a wake is still out is for the
    /// caller to ask ([`WakeCandidate::wake_out`]) and for
    /// [`Self::begin_wake`] to check.
    pub fn wake_candidates(&self, hosts: &[HostId]) -> Result<Vec<WakeCandidate>, Error> {
        let mut stmt = self.conn.prepare(WAKE_SQL)?;
        let rows = stmt.query_map(params![host_list(hosts), None::<&str>], wake_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Records a wake of the session, if it is still due one and none is out
    /// (`out_ms`). `None`, writing nothing, if not. It marks every Held
    /// answer no wake has covered yet, so none of them causes another; a
    /// Claimed one is left out, since a hook is delivering it. The check and
    /// the record are one transaction, so of two callers at once only one
    /// gets a [`WakeMark`].
    pub fn begin_wake(
        &self,
        session: &SessionId,
        out_ms: i64,
        now_ms: i64,
    ) -> Result<Option<WakeMark>, Error> {
        SessionId::parse(session.as_str())?;
        let tx = self.write_tx()?;
        let due = tx
            .query_row(WAKE_SQL, params![None::<&str>, session.as_str()], wake_row)
            .optional()?;
        let Some(candidate) = due.filter(|c| !c.wake_out(out_ms, now_ms)) else {
            return Ok(None);
        };
        tx.execute(
            "UPDATE sessions SET woken_ms = ?2 WHERE id = ?1",
            params![session.as_str(), now_ms],
        )?;
        tx.execute(
            "UPDATE answers SET woken_ms = ?2
              WHERE status = 'held' AND woken_ms IS NULL
                AND page_id IN (SELECT id FROM pages WHERE session_id = ?1)",
            params![session.as_str(), now_ms],
        )?;
        tx.commit()?;
        Ok(Some(WakeMark {
            at_ms: now_ms,
            before: candidate.woken_ms,
        }))
    }

    /// Takes back a wake that was never sent: clears the marks it left, so
    /// its answers are due one again, and restores the session's earlier
    /// time, unless another wake was recorded since.
    pub fn cancel_wake(&self, session: &SessionId, mark: &WakeMark) -> Result<(), Error> {
        SessionId::parse(session.as_str())?;
        let tx = self.write_tx()?;
        tx.execute(
            "UPDATE sessions SET woken_ms = ?3 WHERE id = ?1 AND woken_ms = ?2",
            params![session.as_str(), mark.at_ms, mark.before],
        )?;
        tx.execute(
            "UPDATE answers SET woken_ms = NULL
              WHERE woken_ms = ?2
                AND page_id IN (SELECT id FROM pages WHERE session_id = ?1)",
            params![session.as_str(), mark.at_ms],
        )?;
        tx.commit()
    }

    /// The sessions of these hosts with a Held answer, by id, whatever their
    /// turn and whether woken or not.
    pub fn sessions_holding(&self, hosts: &[HostId]) -> Result<Vec<SessionId>, Error> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT s.id
               FROM sessions s
               JOIN pages p ON p.session_id = s.id
               JOIN answers a ON a.page_id = p.id AND a.status = 'held'
              WHERE s.host IN (SELECT value FROM json_each(?1))
              ORDER BY s.id",
        )?;
        let rows = stmt.query_map([host_list(hosts)], |r| r.get(0).map(SessionId))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every session's host and host reference, and, for one that has a
    /// reference, the latest hook time of any session of that host sharing
    /// it.
    fn host_refs(&self) -> Result<BTreeMap<SessionId, HostRef>, Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, host, host_ref,
                    CASE WHEN host_ref IS NOT NULL
                         THEN max(last_hook_ms) OVER (PARTITION BY host, host_ref) END
               FROM sessions",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((SessionId(r.get(0)?), (r.get(1)?, r.get(2)?, r.get(3)?)))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// Refuses a host reference that isn't 1 to [`MAX_HOST_REF_CHARS`] of
/// `A-Za-z0-9_-` with `InvalidData{path:"host_ref"}`.
fn check_host_ref(host_ref: Option<&str>) -> Result<(), Error> {
    let ok = host_ref.is_none_or(|r| {
        (1..=MAX_HOST_REF_CHARS).contains(&r.len())
            && r.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    });
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidData {
            path: "host_ref".into(),
        })
    }
}

/// The turn as read at `now_ms`: a stored turn with no hook for more than
/// [`STALE_TURN_MS`], or no hook at all, reads idle.
fn read_turn(stored: Turn, last_hook_ms: Option<i64>, now_ms: i64) -> Turn {
    let stale = last_hook_ms.is_none_or(|t| now_ms.saturating_sub(t) > STALE_TURN_MS);
    if stale { Turn::Idle } else { stored }
}

/// The label the browser shows for a session, made from its host and folder
/// alone (no file system access): the label `rule` gives for them (an
/// empty one counts as none), else the
/// folder's last component, else (a folder with no components) the first 8
/// characters of the session id. At most [`MAX_LABEL_CHARS`] characters.
pub fn session_label(
    folder: &str,
    id: &SessionId,
    host: &HostId,
    rule: Option<&LabelRule>,
) -> String {
    let label = rule
        .and_then(|rule| rule(host, folder))
        .filter(|label| !label.is_empty())
        .or_else(|| {
            folder
                .split('/')
                .rfind(|p| !p.is_empty())
                .map(str::to_owned)
        });
    match label {
        Some(label) => label.chars().take(MAX_LABEL_CHARS).collect(),
        None => id_label(id),
    }
}

fn id_label(id: &SessionId) -> String {
    id.as_str().chars().take(ID_LABEL_CHARS).collect()
}
