//! Unattended runs, store side: which sessions may be reopened, opening a
//! run under its limits with the answers it claims, Stop, and closing runs.
//!
//! The runner in the service decides when to start a run and owns its
//! process; everything here is one transaction per call, so a limit or a
//! Stop is never checked against a state that changed in between.

use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::answers::{
    Claimed, Fenced, LEASE_MS, answer_id, answer_row, claim_for_run, fenced_one, set_aside_one,
    starts_sql, stopped_run_sql, unreadable,
};
use crate::error::Error;
use crate::events::Event;
use crate::model::{AnswerId, AnswerStatus, ClaimToken, HostId, SessionId, string_enum};
use crate::store::{Store, WriteTx, stored_json};

/// The set-aside reason for answers a Stop ends.
pub const STOPPED_REASON: &str = "stopped";
/// How long closed runs are kept before pruning.
pub const KEEP_RUNS_MS: i64 = 7 * 24 * 60 * 60 * 1_000;

/// A run's id: a ULID as text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub String);

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

string_enum!(
    /// How a run ended.
    RunOutcome, "outcome" {
        Done => "done",
        AckLost => "ack-lost",
        Failed => "failed",
        TimedOut => "timed-out",
        Stopped => "stopped",
        ServiceRestarted => "service-restarted",
    }
);

impl RunOutcome {
    /// Whether a run that ended this way counts toward an answer's failure
    /// cap. Stopped and restarted runs don't.
    pub fn counts_as_failure(self) -> bool {
        matches!(self, RunOutcome::Failed | RunOutcome::TimedOut)
    }

    /// Whether the session's next run is told this one was cut off.
    pub fn cuts_off(self) -> bool {
        matches!(
            self,
            RunOutcome::Failed
                | RunOutcome::TimedOut
                | RunOutcome::Stopped
                | RunOutcome::ServiceRestarted
        )
    }
}

/// The limits [`Store::open_run`] checks in its transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunLimits {
    /// Most answers one run takes.
    pub max_answers: usize,
    /// Most runs open at once, across sessions.
    pub max_open: usize,
    /// Least time between the starts of two runs of one session.
    pub gap_ms: i64,
}

/// A session that may be reopened: what the runner needs to check the
/// remaining guards and spawn it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunCandidate {
    pub session: SessionId,
    /// The agent host to reopen it with.
    pub host: HostId,
    /// The hook-recorded project folder.
    pub folder: PathBuf,
    /// Where the agent host keeps its records of the session.
    pub records_dir: PathBuf,
    /// The `PATH` its hooks last reported, if any.
    pub path_env: Option<String>,
    /// When its newest Held answer that may start a run was made.
    pub newest_made_ms: i64,
    /// When its most recent run started, if it had one.
    pub last_start_ms: Option<i64>,
}

/// A run just opened, with the answers it claimed: first those that aren't
/// plain comments (or messages in a plain comment's thread), then plain ones
/// that may start a run, then the ones riding along, each in delivery order.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedRun {
    pub run: RunId,
    pub claimed: Vec<Claimed>,
    /// How many of `claimed`, from the start, are the run's lead: the first
    /// of those groups present. Never 0.
    pub lead: usize,
    /// The session's previous run was cut off (see [`RunOutcome::cuts_off`]).
    pub cut_off: bool,
}

/// A run that has no end time yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRun {
    pub run: RunId,
    pub session: SessionId,
    /// The session's agent host; `None` when the session has no row.
    pub host: Option<HostId>,
    /// The run's process id, once spawned.
    pub pid: Option<u32>,
    pub started_ms: i64,
    /// A Stop has landed on it (see [`STOPPED_RUN_SQL`]); it is waiting
    /// out the kill grace.
    pub stopped: bool,
}

/// What a Stop did: the open run it found, if any, and how many answers it
/// set aside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopResult {
    pub run: Option<RunId>,
    pub set_aside: usize,
}

/// What finishing a failed run did with its answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailedRun {
    pub released: usize,
    pub set_aside: usize,
}

/// Sessions with at least one Held answer that may start a run, a hook on
/// record and no open run, while the setting is on; the one whose oldest such
/// answer came first goes first.
const CANDIDATES_SQL: &str = concat!(
    "
SELECT s.id, s.folder, s.records_dir, s.path_env, max(a.made_ms),
       (SELECT max(r.started_ms) FROM runs r WHERE r.session_id = s.id), s.host
  FROM sessions s
  JOIN pages p ON p.session_id = s.id
  JOIN answers a ON a.page_id = p.id
  JOIN unattended_setting u ON u.id = 1
 WHERE u.is_on = 1
   AND s.last_hook_ms IS NOT NULL
   AND a.status = 'held'
   AND NOT EXISTS (SELECT 1 FROM runs r WHERE r.session_id = s.id AND r.ended_ms IS NULL)
   AND ",
    starts_sql!(),
    "
 GROUP BY s.id
 ORDER BY min(a.seq)"
);

/// Reads runs (as `r`) with the columns [`open_run_row`] takes.
macro_rules! open_run_sql {
    () => {
        concat!(
            "SELECT r.id, r.session_id, r.pid, r.started_ms, ",
            stopped_run_sql!(),
            ", s.host FROM runs r LEFT JOIN sessions s ON s.id = r.session_id"
        )
    };
}

impl Store {
    /// Sessions a run may start for, as far as the store can tell: the
    /// setting is on, the session has reported a hook and has no open run,
    /// and it holds at least one answer that passes
    /// [`ELIGIBLE_SQL`](crate::answers::ELIGIBLE_SQL) and isn't just riding
    /// along: a plain comment, or a message in one's thread, on a page
    /// Waiting on You. Slots and the gap are checked by
    /// [`open_run`](Self::open_run).
    pub fn run_candidates(&self) -> Result<Vec<RunCandidate>, Error> {
        let mut stmt = self.conn.prepare(CANDIDATES_SQL)?;
        let rows = stmt.query_map([], |r| {
            Ok(RunCandidate {
                session: SessionId(r.get(0)?),
                folder: PathBuf::from(r.get::<_, String>(1)?),
                records_dir: PathBuf::from(r.get::<_, String>(2)?),
                path_env: r.get(3)?,
                newest_made_ms: r.get(4)?,
                last_start_ms: r.get(5)?,
                host: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Opens a run for the session and claims its answers, in one
    /// transaction. Returns `None`, writing nothing, unless: the setting is
    /// on; the session has reported a hook; fewer than `max_open` runs are
    /// open; the session has none open; its last run started at least
    /// `gap_ms` before `now_ms`; and it holds at least one answer that may
    /// start a run. It claims at most `max_answers`, all eligible, in the
    /// order [`OpenedRun`] gives. Every
    /// claimed id is listed on the run before the commit, so a Stop at any
    /// later moment finds them. Sends `RunChanged{open: true}`, then the
    /// claimed answers' `AnswerChanged`.
    pub fn open_run(
        &self,
        session: &SessionId,
        limits: RunLimits,
        now_ms: i64,
    ) -> Result<Option<OpenedRun>, Error> {
        SessionId::parse(session.as_str())?;
        if limits.max_answers == 0 {
            return Ok(None);
        }
        let tx = self.write_tx()?;
        if !may_open(&tx, session, limits, now_ms)? {
            return Ok(None);
        }
        // A failed run with neither pid nor exit code never started its
        // process (no answer fit its text, or the spawn failed), and nor did
        // one a service shutdown closed before it spawned, so neither cut
        // anything off and both are passed over.
        let cut_off: bool = tx
            .query_row(
                "SELECT outcome FROM runs
                  WHERE session_id = ?1 AND ended_ms IS NOT NULL
                    AND NOT (outcome IN ('failed', 'service-restarted')
                             AND pid IS NULL AND exit_code IS NULL)
                  ORDER BY started_ms DESC, ended_ms DESC
                  LIMIT 1",
                [session.as_str()],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten()
            .and_then(|o| o.parse::<RunOutcome>().ok())
            .is_some_and(RunOutcome::cuts_off);
        let run = insert_run(&tx, session, now_ms)?;
        let (claimed, lead) = claim_for_run(&tx, session, limits.max_answers, now_ms)?;
        if claimed.is_empty() {
            // Dropping the transaction rolls the run back and sends nothing.
            return Ok(None);
        }
        let ids: Vec<AnswerId> = claimed.iter().map(|c| c.id).collect();
        write_answer_ids(&tx, &run, &ids)?;
        tx.commit()?;
        Ok(Some(OpenedRun {
            run,
            claimed,
            lead,
            cut_off,
        }))
    }

    /// Narrows the run's answer list to those of `ids` it already holds;
    /// it never adds one. `NotFound` for an unknown run.
    pub fn set_run_answers(&self, run: &RunId, ids: &[AnswerId]) -> Result<(), Error> {
        let tx = self.write_tx()?;
        let keep: HashSet<AnswerId> = ids.iter().copied().collect();
        let listed = read_answer_ids(&tx, run)?.ok_or(Error::NotFound)?;
        let narrowed: Vec<AnswerId> = listed.into_iter().filter(|id| keep.contains(id)).collect();
        write_answer_ids(&tx, run, &narrowed)?;
        tx.commit()
    }

    /// Records the run's process id. `NotFound` for an unknown run.
    pub fn set_run_pid(&self, run: &RunId, pid: u32) -> Result<(), Error> {
        let tx = self.write_tx()?;
        let n = tx.execute(
            "UPDATE runs SET pid = ?2 WHERE id = ?1",
            params![run.0, pid],
        )?;
        if n == 0 {
            return Err(Error::NotFound);
        }
        tx.commit()
    }

    /// Closes an open run with its exit code and outcome, sending
    /// `RunChanged{open: false}`. It acks, releases and sets aside nothing.
    /// A run already closed is left as it is; an unknown one is `NotFound`.
    pub fn close_run(
        &self,
        run: &RunId,
        exit_code: Option<i32>,
        outcome: RunOutcome,
        now_ms: i64,
    ) -> Result<(), Error> {
        let tx = self.write_tx()?;
        close_in(&tx, run, exit_code, outcome, now_ms)?;
        tx.commit()
    }

    /// Every open run, oldest first.
    pub fn open_runs(&self) -> Result<Vec<OpenRun>, Error> {
        let mut stmt = self.conn.prepare(concat!(
            open_run_sql!(),
            " WHERE r.ended_ms IS NULL ORDER BY r.started_ms, r.id"
        ))?;
        let rows = stmt.query_map([], open_run_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The session's open run, if it has one.
    pub fn open_run_for(&self, session: &SessionId) -> Result<Option<OpenRun>, Error> {
        Ok(self
            .conn
            .query_row(
                concat!(
                    open_run_sql!(),
                    " WHERE r.session_id = ?1 AND r.ended_ms IS NULL"
                ),
                [session.as_str()],
                open_run_row,
            )
            .optional()?)
    }

    /// How many closed runs that listed the answer ended `failed` or
    /// `timed-out`.
    pub fn failed_run_count(&self, answer: &AnswerId) -> Result<u32, Error> {
        failed_count(&self.conn, answer)
    }

    /// Closes a failed or timed-out run and, in the same transaction, deals
    /// with each answer it still holds (by token): set aside once its
    /// failure count, this run included, reaches `failure_cap`, else
    /// released. An answer the run no longer holds is left alone. Nothing
    /// can claim an answer in between.
    pub fn finish_failed_run(
        &self,
        run: &RunId,
        tokens: &[(AnswerId, ClaimToken)],
        exit_code: Option<i32>,
        outcome: RunOutcome,
        failure_cap: u32,
        now_ms: i64,
    ) -> Result<FailedRun, Error> {
        let tx = self.write_tx()?;
        close_in(&tx, run, exit_code, outcome, now_ms)?;
        let reason = format!("unattended runs failed {failure_cap} times");
        let mut done = FailedRun {
            released: 0,
            set_aside: 0,
        };
        for (id, token) in tokens {
            if failed_count(&tx, id)? >= failure_cap {
                let held_by_run = answer_row(&tx, id)?.filter(|row| {
                    row.status == AnswerStatus::Claimed
                        && row.token.as_deref() == Some(token.0.as_str())
                });
                if let Some(row) = held_by_run
                    && set_aside_one(&tx, id, &row, &reason, now_ms)?.is_ok()
                {
                    done.set_aside += 1;
                }
            } else if fenced_one(&tx, id, token, Fenced::Release)?.is_ok() {
                done.released += 1;
            }
        }
        tx.commit()?;
        Ok(done)
    }

    /// A test hook: opens a run for the session that holds no answers,
    /// sending `RunChanged{open: true}`. `RunOpen` if it already has one.
    #[doc(hidden)]
    pub fn open_bare_run(&self, session: &SessionId, now_ms: i64) -> Result<RunId, Error> {
        SessionId::parse(session.as_str())?;
        let tx = self.write_tx()?;
        if has_open_run(&tx, session)? {
            return Err(Error::RunOpen);
        }
        let run = insert_run(&tx, session, now_ms)?;
        tx.commit()?;
        Ok(run)
    }

    /// Stops the session's open run, in one transaction: sets
    /// `last_stop_ms = now_ms` on every page it owns, and sets aside, with
    /// reason `stopped`, each Claimed answer listed on the run and each Held
    /// or Claimed answer on its pages made at or before `now_ms`, eligible
    /// or not, a Claimed one only if its claim began (or was last renewed)
    /// after the run started. These cover answers the run's own hooks took
    /// and haven't acked, and answers the runner left out of its input and
    /// hasn't released yet; answers already Taken stay Taken. It records
    /// the Stop's time on the run (the first, if repeated); from then on
    /// the run claims nothing more (see [`STOPPED_RUN_SQL`]). It doesn't
    /// close the run; the runner does. With no open run it changes nothing
    /// and returns `run: None`.
    pub fn stop_session(&self, session: &SessionId, now_ms: i64) -> Result<StopResult, Error> {
        SessionId::parse(session.as_str())?;
        let tx = self.write_tx()?;
        let run: Option<String> = tx
            .query_row(
                "SELECT id FROM runs WHERE session_id = ?1 AND ended_ms IS NULL",
                [session.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        let Some(run) = run.map(RunId) else {
            return Ok(StopResult {
                run: None,
                set_aside: 0,
            });
        };
        tx.execute(
            "UPDATE pages SET last_stop_ms = ?2 WHERE session_id = ?1",
            params![session.as_str(), now_ms],
        )?;
        // A repeated Stop keeps the first time.
        let started_ms: i64 = tx.query_row(
            "UPDATE runs SET stopped_ms = coalesce(stopped_ms, ?2) WHERE id = ?1
          RETURNING started_ms",
            params![run.0, now_ms],
            |r| r.get(0),
        )?;

        // The run's own answers: only those it still has Claimed.
        let listed = read_answer_ids(&tx, &run)?.unwrap_or_default();
        // Then every answer on its pages, made by now, not yet finished. A
        // claim counts only if it began (or was last renewed) once the run
        // had started: an older one belongs to an attended claimer from
        // before a take-over, not to this run.
        let waiting: Vec<AnswerId> = {
            let mut stmt = tx.prepare(
                "SELECT a.id FROM answers a JOIN pages p ON p.id = a.page_id
                  WHERE p.session_id = ?1 AND a.made_ms <= ?2
                    AND (a.status = 'held'
                         OR (a.status = 'claimed' AND a.lease_until_ms - ?3 >= ?4))
                  ORDER BY a.seq",
            )?;
            stmt.query_map(
                params![session.as_str(), now_ms, LEASE_MS, started_ms],
                |r| r.get::<_, String>(0),
            )?
            .map(|id| answer_id(&id?))
            .collect::<Result<_, Error>>()?
        };
        let mut set_aside = 0;
        for (id, open) in listed
            .iter()
            .map(|id| (id, &[AnswerStatus::Claimed][..]))
            .chain(
                waiting
                    .iter()
                    .map(|id| (id, &[AnswerStatus::Held, AnswerStatus::Claimed][..])),
            )
        {
            // An answer already set aside here reads SetAside and is
            // skipped, so none is counted twice.
            if let Some(row) = answer_row(&tx, id)?
                && open.contains(&row.status)
                && set_aside_one(&tx, id, &row, STOPPED_REASON, now_ms)?.is_ok()
            {
                set_aside += 1;
            }
        }
        tx.commit()?;
        Ok(StopResult {
            run: Some(run),
            set_aside,
        })
    }

    /// Deletes closed runs that ended more than 7 days before `now_ms`.
    /// Open runs are never pruned. Returns how many were deleted.
    pub fn prune_runs(&self, now_ms: i64) -> Result<usize, Error> {
        let tx = self.write_tx()?;
        let n = tx.execute(
            "DELETE FROM runs WHERE ended_ms IS NOT NULL AND ended_ms < ?1",
            [now_ms.saturating_sub(KEEP_RUNS_MS)],
        )?;
        tx.commit()?;
        Ok(n)
    }
}

/// The checks `open_run` makes before it writes anything.
fn may_open(
    tx: &WriteTx<'_>,
    session: &SessionId,
    limits: RunLimits,
    now_ms: i64,
) -> Result<bool, Error> {
    let on: bool = tx
        .query_row(
            "SELECT is_on FROM unattended_setting WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false);
    if !on {
        return Ok(false);
    }
    let hooked: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM sessions WHERE id = ?1 AND last_hook_ms IS NOT NULL)",
        [session.as_str()],
        |r| r.get(0),
    )?;
    if !hooked || has_open_run(tx, session)? {
        return Ok(false);
    }
    let open: i64 = tx.query_row(
        "SELECT count(*) FROM runs WHERE ended_ms IS NULL",
        [],
        |r| r.get(0),
    )?;
    if usize::try_from(open).unwrap_or(usize::MAX) >= limits.max_open {
        return Ok(false);
    }
    let last_start: Option<i64> = tx.query_row(
        "SELECT max(started_ms) FROM runs WHERE session_id = ?1",
        [session.as_str()],
        |r| r.get(0),
    )?;
    Ok(last_start.is_none_or(|t| t.saturating_add(limits.gap_ms) <= now_ms))
}

fn has_open_run(tx: &WriteTx<'_>, session: &SessionId) -> Result<bool, Error> {
    Ok(tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM runs WHERE session_id = ?1 AND ended_ms IS NULL)",
        [session.as_str()],
        |r| r.get(0),
    )?)
}

/// Inserts an open run with a new id and queues `RunChanged{open: true}`.
fn insert_run(tx: &WriteTx<'_>, session: &SessionId, now_ms: i64) -> Result<RunId, Error> {
    let run = RunId(ulid::Ulid::generate().to_string());
    tx.execute(
        "INSERT INTO runs (id, session_id, started_ms) VALUES (?1, ?2, ?3)",
        params![run.0, session.as_str(), now_ms],
    )?;
    tx.emit(Event::RunChanged {
        session: session.clone(),
        run: run.0.clone(),
        open: true,
    });
    Ok(run)
}

/// Closes the run if it is open and queues `RunChanged{open: false}`.
fn close_in(
    tx: &WriteTx<'_>,
    run: &RunId,
    exit_code: Option<i32>,
    outcome: RunOutcome,
    now_ms: i64,
) -> Result<(), Error> {
    let session: Option<String> = tx
        .query_row(
            "UPDATE runs SET ended_ms = ?2, exit_code = ?3, outcome = ?4
              WHERE id = ?1 AND ended_ms IS NULL
          RETURNING session_id",
            params![run.0, now_ms, exit_code, outcome.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    match session {
        Some(session) => {
            tx.emit(Event::RunChanged {
                session: SessionId(session),
                run: run.0.clone(),
                open: false,
            });
            Ok(())
        }
        None => {
            let exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM runs WHERE id = ?1)",
                [&run.0],
                |r| r.get(0),
            )?;
            if exists { Ok(()) } else { Err(Error::NotFound) }
        }
    }
}

fn failed_count(conn: &rusqlite::Connection, answer: &AnswerId) -> Result<u32, Error> {
    Ok(conn.query_row(
        "SELECT count(*) FROM runs r
          WHERE r.ended_ms IS NOT NULL AND r.outcome IN (?2, ?3)
            AND EXISTS (SELECT 1 FROM json_each(r.answer_ids_json) j WHERE j.value = ?1)",
        params![
            answer.to_string(),
            RunOutcome::Failed.as_str(),
            RunOutcome::TimedOut.as_str()
        ],
        |r| r.get(0),
    )?)
}

/// The run's answer list, or `None` for an unknown run.
fn read_answer_ids(tx: &WriteTx<'_>, run: &RunId) -> Result<Option<Vec<AnswerId>>, Error> {
    let text: Option<String> = tx
        .query_row(
            "SELECT answer_ids_json FROM runs WHERE id = ?1",
            [&run.0],
            |r| r.get(0),
        )
        .optional()?;
    let Some(text) = text else {
        return Ok(None);
    };
    let Value::Array(items) = stored_json(&text)? else {
        return Err(unreadable("stored run answer list is unreadable"));
    };
    items
        .iter()
        .map(|v| {
            v.as_str()
                .ok_or_else(|| unreadable("stored run answer list is unreadable"))
                .and_then(answer_id)
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

fn write_answer_ids(tx: &WriteTx<'_>, run: &RunId, ids: &[AnswerId]) -> Result<(), Error> {
    let list = Value::from(ids.iter().map(ToString::to_string).collect::<Vec<_>>());
    tx.execute(
        "UPDATE runs SET answer_ids_json = ?2 WHERE id = ?1",
        params![run.0, list.to_string()],
    )?;
    Ok(())
}

fn open_run_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<OpenRun> {
    Ok(OpenRun {
        run: RunId(r.get(0)?),
        session: SessionId(r.get(1)?),
        pid: r.get(2)?,
        started_ms: r.get(3)?,
        stopped: r.get(4)?,
        host: r.get(5)?,
    })
}
