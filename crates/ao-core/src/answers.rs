//! Answers: submitting them, and the fenced claims that deliver each one
//! exactly once.
//!
//! An answer belongs to a session through its page. It moves Held → Claimed
//! → Taken, or to SetAside, as the transition table in add-core-service D3
//! lays out. Every claim gets its own random token and a lease; renew, ack
//! and release work only with the current token, so a claimer whose lease
//! ran out can never take or free an answer someone else now holds.

use std::str::FromStr;

use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Error;
use crate::events::Event;
use crate::model::{
    AnswerId, AnswerKind, AnswerStatus, AnswerView, ClaimToken, HeldSummary, PageId, PageSummary,
    PageType, SessionId,
};
use crate::replies;
use crate::runs::RunOutcome;
use crate::shapes;
use crate::store::{Store, WriteTx, now_ms, stored_json};

/// How long a claim lasts unless it is renewed.
pub const LEASE_MS: i64 = 30_000;
/// How long Taken and SetAside answers are kept before pruning.
pub const KEEP_FINISHED_MS: i64 = 7 * 24 * 60 * 60 * 1_000;
/// Longest client id, in bytes.
pub const MAX_CLIENT_ID_BYTES: usize = 128;

#[derive(Debug, Clone)]
pub struct SubmitInput {
    pub page: PageId,
    pub version: u32,
    pub kind: AnswerKind,
    /// The caller's id for this submit, so a retry returns the same answer.
    pub client_id: String,
    pub data: Value,
    /// What a comment is on, as [`shapes::Anchor`] reads it; absent for other
    /// kinds.
    pub anchor: Option<Value>,
    pub made_by_person: bool,
}

/// One answer handed to a claimer, with the token that fences its claim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Claimed {
    pub id: AnswerId,
    pub token: ClaimToken,
    pub page: PageId,
    pub version: u32,
    pub kind: AnswerKind,
    pub data: Value,
    pub anchor: Option<Value>,
    pub made_ms: i64,
    pub made_by_person: bool,
}

/// Per-item outcomes of a batch call, in the order the items were given.
/// One item's failure never undoes another's success.
pub type BatchResult = Vec<(AnswerId, Result<(), Error>)>;

/// The token-fenced operations.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fenced {
    Renew { now_ms: i64 },
    Ack { now_ms: i64 },
    Release,
}

/// The eligibility predicate for answer `a` on page `p`, with `u` the
/// unattended setting row: the page's current version carries the request
/// (a publish without it withdraws every answer on the page), the answer
/// was made on a version that was current and requested at that moment
/// (`on_requested`, so the person saw the mark when they answered), by a
/// person, after the setting's on time and after the page's last Stop. A
/// missing on time fails it. It doesn't read whether the
/// setting is on now: that gates only the start of a run.
///
/// A macro so that SQL constants (the claim here, run candidates in
/// `runs`) can splice it in with `concat!`; [`ELIGIBLE_SQL`] is the same
/// text as a value.
macro_rules! eligible_sql {
    () => {
        "(p.unattended_requested_version = p.current_version
          AND a.on_requested = 1
          AND a.made_by_person = 1
          AND u.on_ms IS NOT NULL
          AND a.made_ms > u.on_ms
          AND (p.last_stop_ms IS NULL OR a.made_ms > p.last_stop_ms))"
    };
}
pub(crate) use eligible_sql;

/// Whether page `p` is Waiting on You: a question page that is neither closed
/// nor being rewritten and whose current version has no person-made `Answer`
/// that counts. It names nothing but `p` from outside, since `s` is the
/// session in run candidates.
macro_rules! waiting_sql {
    () => {
        "(p.type IN ('options', 'decisions', 'plan', 'draft', 'blocks')
          AND NOT EXISTS (SELECT 1 FROM page_state ps
                           WHERE ps.page_id = p.id
                             AND (json_type(ps.state_json, '$.closed') IS 'true'
                                  OR json_type(ps.state_json, '$.rewriting') IS 'true'))
          AND NOT EXISTS (SELECT 1 FROM answers w
                           WHERE w.page_id = p.id AND w.version = p.current_version
                             AND w.kind = 'answer' AND w.made_by_person = 1
                             AND w.status <> 'set_aside'))"
    };
}
pub(crate) use waiting_sql;

/// Whether answer `a` is plain: a comment without `ask`, or a message whose
/// thread is one. `ask` is only ever stored as `true`, which `json_extract`
/// gives as 1; a missing one is NULL, hence `IS NOT`.
macro_rules! plain_sql {
    () => {
        "((a.kind = 'comment' AND json_extract(a.data_json, '$.ask') IS NOT 1)
          OR (a.kind = 'message'
              AND EXISTS (SELECT 1 FROM answers t
                           WHERE t.id = json_extract(a.data_json, '$.thread')
                             AND t.kind = 'comment'
                             AND json_extract(t.data_json, '$.ask') IS NOT 1)))"
    };
}
pub(crate) use plain_sql;

/// Whether answer `a` may start a run: it is eligible ([`eligible_sql`]),
/// and not a plain one on a page Waiting on You. Such a plain one rides
/// along: a run may claim it, but none starts for it. On a page being
/// rewritten one may start a run, since no Submit can come to carry it
/// (rewriting-state-and-sent-threads D13).
macro_rules! starts_sql {
    () => {
        concat!(
            "(",
            $crate::answers::eligible_sql!(),
            " AND NOT (",
            $crate::answers::plain_sql!(),
            " AND ",
            $crate::answers::waiting_sql!(),
            "))"
        )
    };
}
pub(crate) use starts_sql;

/// Whether run `r` was stopped: a Stop recorded its time on the run.
/// Stop doesn't close a run (the runner does, after the kill grace), so
/// this marks an open run that is ending. It is kept on the run, not read
/// from pages, whose Stop times move with them to another session. Shared
/// by the claim filter, which gives such a run nothing more, and by the
/// open-run reads the page view uses.
macro_rules! stopped_run_sql {
    () => {
        "(r.stopped_ms IS NOT NULL)"
    };
}
pub(crate) use stopped_run_sql;

/// See [`stopped_run_sql`].
pub const STOPPED_RUN_SQL: &str = stopped_run_sql!();

/// True for an answer (the `answers` row) that no open run lists.
macro_rules! not_in_open_run_sql {
    () => {
        "NOT EXISTS (SELECT 1 FROM runs r, json_each(r.answer_ids_json) j
                     WHERE r.ended_ms IS NULL AND j.value = answers.id)"
    };
}

/// See [`eligible_sql`]. Used by the claim filter and, through
/// [`starts_sql`], by run candidates, so a run starts only for answers its
/// own claims may take.
pub const ELIGIBLE_SQL: &str = eligible_sql!();

/// The columns [`claimed_row`] reads.
macro_rules! claimed_columns_sql {
    () => {
        "seq, id, claim_token, page_id, version, kind, data_json, anchor_json, made_ms,
          made_by_person"
    };
}

/// Claims up to `?2` Held answers of session `?1` in `seq` order, giving
/// each its own token (SQLite evaluates `randomblob` once per row) and a
/// lease until `?3`.
///
/// While the session has an open run, only answers that pass
/// [`ELIGIBLE_SQL`] are claimed, and none at all once a Stop has landed on
/// that run ([`STOPPED_RUN_SQL`]): its process may live on through the kill
/// grace, and an answer made after the Stop is eligible. The filter sits
/// inside the subquery, so filtered answers never use up the limit. The
/// setting row is joined loosely: were it missing, the filter would fail
/// closed and ordinary claims would go on.
const CLAIM_SQL: &str = concat!(
    "
UPDATE answers
   SET status = 'claimed', claim_token = lower(hex(randomblob(16))), lease_until_ms = ?3
 WHERE seq IN (
       SELECT a.seq
         FROM answers a
         JOIN pages p ON p.id = a.page_id
         LEFT JOIN unattended_setting u ON u.id = 1
        WHERE a.status = 'held'
          AND p.session_id = ?1
          AND NOT EXISTS (SELECT 1 FROM runs r
                           WHERE r.session_id = ?1 AND r.ended_ms IS NULL AND ",
    stopped_run_sql!(),
    ")
          AND (NOT EXISTS (SELECT 1 FROM runs r
                            WHERE r.session_id = ?1 AND r.ended_ms IS NULL)
               OR ",
    eligible_sql!(),
    ")
        ORDER BY a.seq
        LIMIT ?2)
RETURNING ",
    claimed_columns_sql!()
);

/// What a run being opened for session `?1` claims, up to `?2` answers, all
/// eligible: first what isn't plain (class 0), then plain ones that may
/// start a run (1), then those riding along (2), each in `seq` order. So
/// older comments never crowd out the Submit or Ask a run starts for.
const RUN_ORDER_SQL: &str = concat!(
    "
SELECT a.seq,
       CASE WHEN NOT ",
    plain_sql!(),
    " THEN 0
            WHEN ",
    starts_sql!(),
    " THEN 1
            ELSE 2 END AS class
  FROM answers a
  JOIN pages p ON p.id = a.page_id
  JOIN unattended_setting u ON u.id = 1
 WHERE a.status = 'held'
   AND p.session_id = ?1
   AND ",
    eligible_sql!(),
    "
 ORDER BY class, a.seq
 LIMIT ?2"
);
/// The class in [`RUN_ORDER_SQL`] that starts no run.
const RIDES_ALONG: i64 = 2;

impl Store {
    /// Stores an answer, checking in order: (1) client-id dedupe, (2) size
    /// limits, (3) version, (4) for an `Answer`, that the page isn't being
    /// rewritten, (5) payload shape, and for a message naming `thread`, that
    /// thread (see [`replies::check_reply_back`]); then (6) sets `made_ms`
    /// from the service clock, or just after the session's last wake if the
    /// clock is behind that. Returns the new id, or the existing one for
    /// an identical resubmit.
    pub fn submit_answer(&self, input: SubmitInput) -> Result<AnswerId, Error> {
        let anchor = input.anchor.filter(|a| !a.is_null());
        if input.client_id.is_empty() || input.client_id.len() > MAX_CLIENT_ID_BYTES {
            return Err(Error::InvalidData {
                path: "client_id".into(),
            });
        }
        let tx = self.write_tx()?;

        // 1. Dedupe, before anything else, so a retry after a republish
        // still gets its id rather than StaleVersion.
        // Who made it counts too, so a socket submit can never be handed a
        // person-made answer's id, or the reverse.
        let existing: Option<(String, String, u32, String, Option<String>, bool)> = tx
            .query_row(
                "SELECT id, kind, version, data_json, anchor_json, made_by_person
                   FROM answers WHERE page_id = ?1 AND client_id = ?2",
                params![input.page.as_str(), input.client_id],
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
            .optional()?;
        if let Some((id, kind, version, data_json, anchor_json, person)) = existing {
            let stored_anchor = anchor_json.as_deref().map(stored_json).transpose()?;
            let same = kind == input.kind.as_str()
                && version == input.version
                && person == input.made_by_person
                && stored_json(&data_json)? == input.data
                && stored_anchor == anchor;
            return if same {
                answer_id(&id)
            } else {
                Err(Error::ClientIdReused)
            };
        }

        // 2. Size limits.
        let (data_json, anchor_json) =
            shapes::encode_answer(input.kind, &input.data, anchor.as_ref())?;

        // 3. Version. An Answer must answer the current version. A message
        // or comment may name any version that still exists.
        type Page = (u32, String, Option<u32>, bool, Option<i64>);
        let (current, owner, requested, rewriting, woken_ms): Page = tx
            .query_row(
                "SELECT p.current_version, p.session_id, p.unattended_requested_version,
                        json_type(s.state_json, '$.rewriting') IS 'true',
                        (SELECT woken_ms FROM sessions WHERE id = p.session_id)
                   FROM pages p JOIN page_state s ON s.page_id = p.id
                  WHERE p.id = ?1",
                [input.page.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        if input.version > current || (input.kind == AnswerKind::Answer && input.version != current)
        {
            return Err(Error::StaleVersion { current });
        }
        let (page_type, version_data): (String, String) = tx
            .query_row(
                "SELECT type, data_json FROM page_versions WHERE page_id = ?1 AND version = ?2",
                params![input.page.as_str(), input.version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::VersionGone)?;

        // 4. No Answer while the agent makes the next version, whoever made
        // it (rewriting-state-and-sent-threads D10).
        if rewriting && input.kind == AnswerKind::Answer {
            return Err(Error::PageRewriting);
        }

        // 5. Payload shape, against the answered version as its own type,
        // which the page may have changed since, then the thread a
        // reply-back names.
        let page_type: PageType = stored(&page_type)?;
        shapes::check_answer(
            page_type,
            &stored_json(&version_data)?,
            input.kind,
            &input.data,
            anchor.as_ref(),
        )?;
        if input.kind == AnswerKind::Message
            && let Some(thread) = input.data.get("thread")
        {
            replies::check_reply_back(&tx, &input.page, input.made_by_person, thread)?;
        }

        // 6. The service sets the time, and records whether the answered
        // version is current and asks for unattended reopen right now. The
        // time is always after the session's last wake, even when the clock
        // stepped back, or the answer would count as covered by that wake
        // and cause none.
        let made_ms = woken_ms.map_or_else(now_ms, |woken| now_ms().max(woken.saturating_add(1)));
        let on_requested = input.version == current && requested == Some(current);
        let id = AnswerId(ulid::Ulid::generate());
        tx.execute(
            "INSERT INTO answers (id, page_id, version, kind, client_id, data_json, anchor_json,
                                  made_ms, made_by_person, status, on_requested, page_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'held', ?10, ?11)",
            params![
                id.to_string(),
                input.page.as_str(),
                input.version,
                input.kind.as_str(),
                input.client_id,
                data_json,
                anchor_json,
                made_ms,
                input.made_by_person,
                on_requested,
                page_type.as_str(),
            ],
        )?;
        tx.emit(Event::AnswerChanged {
            answer: id,
            page: input.page,
            session: SessionId(owner),
            status: AnswerStatus::Held,
        });
        tx.commit()?;
        Ok(id)
    }

    /// Claims up to `max` Held answers on the session's pages, oldest first
    /// (by `seq`), each with its own token and a lease until
    /// `now_ms + LEASE_MS`. Filtered while the session has an open run; see
    /// [`CLAIM_SQL`].
    pub fn claim(
        &self,
        session: &SessionId,
        max: usize,
        now_ms: i64,
    ) -> Result<Vec<Claimed>, Error> {
        SessionId::parse(session.as_str())?;
        if max == 0 {
            return Ok(Vec::new());
        }
        let tx = self.write_tx()?;
        let claimed = claim_in(&tx, session, max, now_ms)?;
        tx.commit()?;
        Ok(claimed)
    }

    /// Extends each claim's lease to `now_ms + LEASE_MS`. Only the current
    /// claimer's token works; anything else is `LeaseLost`.
    pub fn renew(
        &self,
        items: &[(AnswerId, ClaimToken)],
        now_ms: i64,
    ) -> Result<BatchResult, Error> {
        self.fenced(items, Fenced::Renew { now_ms })
    }

    /// Marks each claimed answer Taken. Acking again with the token that
    /// took it changes nothing and succeeds; any other token is `LeaseLost`.
    pub fn ack(&self, items: &[(AnswerId, ClaimToken)]) -> Result<BatchResult, Error> {
        self.fenced(items, Fenced::Ack { now_ms: now_ms() })
    }

    /// Returns each claimed answer to Held, clearing its token.
    pub fn release(&self, items: &[(AnswerId, ClaimToken)]) -> Result<BatchResult, Error> {
        self.fenced(items, Fenced::Release)
    }

    /// Marks Held or Claimed answers SetAside with `reason` and `now_ms`.
    /// They stay in the store and are never delivered again. A SetAside
    /// answer is left as it is; a Taken one is `BadTransition`.
    pub fn set_aside(
        &self,
        ids: &[AnswerId],
        reason: &str,
        now_ms: i64,
    ) -> Result<BatchResult, Error> {
        let tx = self.write_tx()?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let outcome = match answer_row(&tx, id)? {
                Some(row) => set_aside_one(&tx, id, &row, reason, now_ms)?,
                None => Err(Error::NotFound),
            };
            out.push((*id, outcome));
        }
        tx.commit()?;
        Ok(out)
    }

    /// Returns every Claimed answer whose lease ended at or before `now_ms`
    /// to Held, with its token cleared, under the page's current owner.
    /// An answer listed on an open run is skipped: a sleep longer than the
    /// lease must not free it for a second delivery while the run lives
    /// (the run's finish, Stop, or the next start's `close_open_runs` ends
    /// its claim). Returns how many. When nothing is due, it returns after
    /// one read and never takes the write lock, so the idle sweep costs no
    /// transaction.
    pub fn expire_leases(&self, now_ms: i64) -> Result<usize, Error> {
        let due: bool = self.conn.query_row(
            concat!(
                "SELECT EXISTS (SELECT 1 FROM answers
                             WHERE status = 'claimed' AND lease_until_ms <= ?1 AND ",
                not_in_open_run_sql!(),
                ")"
            ),
            [now_ms],
            |r| r.get(0),
        )?;
        if !due {
            return Ok(0);
        }
        let tx = self.write_tx()?;
        let mut expired: Vec<(i64, String, String, String)> = {
            let mut stmt = tx.prepare(concat!(
                "UPDATE answers SET status = 'held', claim_token = NULL, lease_until_ms = NULL
                  WHERE status = 'claimed' AND lease_until_ms <= ?1 AND ",
                not_in_open_run_sql!(),
                "
              RETURNING seq, id, page_id,
                        (SELECT session_id FROM pages WHERE pages.id = answers.page_id)"
            ))?;
            stmt.query_map([now_ms], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<_, _>>()?
        };
        expired.sort_by_key(|(seq, ..)| *seq);
        for (_, id, page, session) in &expired {
            tx.emit(Event::AnswerChanged {
                answer: answer_id(id)?,
                page: PageId(page.clone()),
                session: SessionId(session.clone()),
                status: AnswerStatus::Held,
            });
        }
        tx.commit()?;
        Ok(expired.len())
    }

    /// How many answers on the session's pages are Held. Claimed answers
    /// don't count.
    pub fn held_count(&self, session: &SessionId) -> Result<usize, Error> {
        SessionId::parse(session.as_str())?;
        let n: i64 = self.conn.query_row(
            "SELECT count(*) FROM answers a JOIN pages p ON p.id = a.page_id
              WHERE a.status = 'held' AND p.session_id = ?1",
            [&session.0],
            |r| r.get(0),
        )?;
        Ok(n as usize)
    }

    /// The held count plus the pages with Held answers, in the order their
    /// first Held answer arrived, and the session's pages being rewritten, by
    /// id. A closed one counts: it would be locked again once opened.
    pub fn held_summary(&self, session: &SessionId) -> Result<HeldSummary, Error> {
        SessionId::parse(session.as_str())?;
        let mut stmt = self.conn.prepare(
            "SELECT a.page_id, count(*) FROM answers a JOIN pages p ON p.id = a.page_id
              WHERE a.status = 'held' AND p.session_id = ?1
              GROUP BY a.page_id
              ORDER BY min(a.seq)",
        )?;
        let rows = stmt.query_map([&session.0], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        let mut summary = HeldSummary {
            count: 0,
            pages: Vec::new(),
            rewriting: Vec::new(),
        };
        for row in rows {
            let (page, n) = row?;
            summary.count += n as usize;
            summary.pages.push(PageId(page));
        }
        let mut stmt = self.conn.prepare(
            "SELECT p.id FROM pages p JOIN page_state s ON s.page_id = p.id
              WHERE p.session_id = ?1 AND json_type(s.state_json, '$.rewriting') IS 'true'
              ORDER BY p.id",
        )?;
        summary.rewriting = stmt
            .query_map([&session.0], |r| r.get(0).map(PageId))?
            .collect::<Result<_, _>>()?;
        Ok(summary)
    }

    /// Every answer of the page in delivery order, in any status, with its
    /// client id and without claim tokens.
    pub fn answers_for_page(&self, page: &PageId) -> Result<Vec<AnswerView>, Error> {
        let exists = self
            .conn
            .query_row("SELECT 1 FROM pages WHERE id = ?1", [page.as_str()], |_| {
                Ok(())
            })
            .optional()?;
        if exists.is_none() {
            return Err(Error::NotFound);
        }
        let mut stmt = self.conn.prepare(
            "SELECT id, client_id, version, kind, data_json, anchor_json, made_ms, made_by_person,
                    status, taken_ms, set_aside_ms, set_aside_reason, page_type
               FROM answers WHERE page_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt.query_map([page.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, u32>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, bool>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, String>(12)?,
            ))
        })?;
        rows.map(|row| {
            let (
                id,
                client_id,
                version,
                kind,
                data,
                anchor,
                made_ms,
                person,
                status,
                taken,
                aside,
                reason,
                page_type,
            ) = row?;
            Ok(AnswerView {
                id: answer_id(&id)?,
                client_id,
                page: page.clone(),
                version,
                page_type: stored(&page_type)?,
                kind: stored(&kind)?,
                data: stored_json(&data)?,
                anchor: anchor.as_deref().map(stored_json).transpose()?,
                made_ms,
                made_by_person: person,
                status: stored(&status)?,
                taken_ms: taken,
                set_aside_ms: aside,
                set_aside_reason: reason,
            })
        })
        .collect()
    }

    /// Question pages (options, decisions, plan, draft, blocks) that are
    /// neither closed nor being rewritten and whose current version has no
    /// person-made `Answer`-kind answer that is Held, Claimed or Taken.
    /// Set-aside answers, messages, comments and agent-made answers don't
    /// count (owner decision 12/3/2026).
    pub fn waiting_on_you(&self) -> Result<Vec<PageSummary>, Error> {
        self.page_summaries(waiting_sql!(), [])
    }

    /// Deletes Taken and SetAside answers that finished more than 7 days
    /// before `now_ms`. Held and Claimed answers are never pruned. A Taken,
    /// person-made `Answer` to its page's current version is kept, since it
    /// keeps the page off Waiting on You (decided 12/3/2026); it goes once a
    /// newer version is published. Kept until their page is deleted: every
    /// comment, whoever made it (decided 12/23/2026), and thread entries
    /// (decided 12/10/2026), which are an answer some reply names as its
    /// thread and a reply-back message (one whose data names a thread).
    /// Every reply and reply-back points only at such answers, so none is
    /// left pointing nowhere. Returns how many were deleted.
    pub fn prune(&self, now_ms: i64) -> Result<usize, Error> {
        let cutoff = now_ms.saturating_sub(KEEP_FINISHED_MS);
        let tx = self.write_tx()?;
        let n = tx.execute(
            "DELETE FROM answers
              WHERE ((status = 'taken' AND taken_ms < ?1
                      AND NOT (kind = 'answer' AND made_by_person = 1
                               AND version = (SELECT current_version FROM pages
                                               WHERE pages.id = answers.page_id)))
                     OR (status = 'set_aside' AND set_aside_ms < ?1))
                AND kind <> 'comment'
                AND NOT EXISTS (SELECT 1 FROM replies r WHERE r.thread_id = answers.id)
                AND NOT (kind = 'message' AND json_extract(data_json, '$.thread') IS NOT NULL)",
            [cutoff],
        )?;
        tx.commit()?;
        Ok(n)
    }

    /// Closes every open run with the outcome `service-restarted`, lifting
    /// the unattended claim filter, and sends `RunChanged` for each. The service calls this at startup,
    /// before it serves anything. Returns how many runs were closed.
    pub fn close_open_runs(&self, now_ms: i64) -> Result<usize, Error> {
        let tx = self.write_tx()?;
        let closed: Vec<(String, String)> = {
            let mut stmt = tx.prepare(
                "UPDATE runs SET ended_ms = ?1, outcome = ?2 WHERE ended_ms IS NULL
              RETURNING id, session_id",
            )?;
            stmt.query_map(
                params![now_ms, RunOutcome::ServiceRestarted.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .collect::<Result<_, _>>()?
        };
        for (run, session) in &closed {
            tx.emit(Event::RunChanged {
                session: SessionId(session.clone()),
                run: run.clone(),
                open: false,
            });
        }
        tx.commit()?;
        Ok(closed.len())
    }

    /// Applies one fenced operation to each item, in one transaction.
    /// Per-item refusals are reported, never rolled back together; only a
    /// database error fails the whole call.
    fn fenced(&self, items: &[(AnswerId, ClaimToken)], op: Fenced) -> Result<BatchResult, Error> {
        let tx = self.write_tx()?;
        let mut out = Vec::with_capacity(items.len());
        for (id, token) in items {
            out.push((*id, fenced_one(&tx, id, token, op)?));
        }
        tx.commit()?;
        Ok(out)
    }
}

/// Claims up to `max` Held answers of the session inside `tx`, queueing an
/// `AnswerChanged` for each; see [`CLAIM_SQL`]. The caller commits.
pub(crate) fn claim_in(
    tx: &WriteTx<'_>,
    session: &SessionId,
    max: usize,
    now_ms: i64,
) -> Result<Vec<Claimed>, Error> {
    let limit = i64::try_from(max).unwrap_or(i64::MAX);
    let mut rows: Vec<(i64, Claimed)> = {
        let mut stmt = tx.prepare(CLAIM_SQL)?;
        let rows = stmt.query_and_then(
            params![session.0, limit, now_ms.saturating_add(LEASE_MS)],
            claimed_row,
        )?;
        rows.collect::<Result<_, Error>>()?
    };
    // RETURNING gives no order; delivery order is `seq`.
    rows.sort_by_key(|(seq, _)| *seq);
    let claimed: Vec<Claimed> = rows.into_iter().map(|(_, c)| c).collect();
    emit_claimed(tx, session, &claimed);
    Ok(claimed)
}

/// Claims for a run being opened, inside `tx`: up to `max` answers in the
/// order of [`RUN_ORDER_SQL`], queueing an `AnswerChanged` for each. Returns
/// them with the length of the run's lead, which is the first class present;
/// or nothing at all when no answer may start a run. The caller commits.
pub(crate) fn claim_for_run(
    tx: &WriteTx<'_>,
    session: &SessionId,
    max: usize,
    now_ms: i64,
) -> Result<(Vec<Claimed>, usize), Error> {
    let limit = i64::try_from(max).unwrap_or(i64::MAX);
    let order: Vec<(i64, i64)> = {
        let mut stmt = tx.prepare(RUN_ORDER_SQL)?;
        let rows = stmt.query_map(params![session.0, limit], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let Some((_, first)) = order.first().filter(|(_, class)| *class != RIDES_ALONG) else {
        return Ok((Vec::new(), 0));
    };
    let lead = order.iter().filter(|(_, class)| class == first).count();
    let mut stmt = tx.prepare(concat!(
        "UPDATE answers
            SET status = 'claimed', claim_token = lower(hex(randomblob(16))), lease_until_ms = ?2
          WHERE seq = ?1
      RETURNING ",
        claimed_columns_sql!()
    ))?;
    let lease_until_ms = now_ms.saturating_add(LEASE_MS);
    let claimed = order
        .iter()
        .map(|(seq, _)| {
            let (_, claimed) =
                stmt.query_row(params![seq, lease_until_ms], |r| Ok(claimed_row(r)))??;
            Ok(claimed)
        })
        .collect::<Result<Vec<_>, Error>>()?;
    emit_claimed(tx, session, &claimed);
    Ok((claimed, lead))
}

/// Reads one row of [`claimed_columns_sql`]: its `seq` and the claim.
fn claimed_row(r: &rusqlite::Row<'_>) -> Result<(i64, Claimed), Error> {
    let anchor: Option<String> = r.get(7)?;
    Ok((
        r.get(0)?,
        Claimed {
            id: answer_id(&r.get::<_, String>(1)?)?,
            token: ClaimToken(r.get(2)?),
            page: PageId(r.get(3)?),
            version: r.get(4)?,
            kind: stored(&r.get::<_, String>(5)?)?,
            data: stored_json(&r.get::<_, String>(6)?)?,
            anchor: anchor.as_deref().map(stored_json).transpose()?,
            made_ms: r.get(8)?,
            made_by_person: r.get(9)?,
        },
    ))
}

/// Queues an `AnswerChanged` for each claim, in order.
fn emit_claimed(tx: &WriteTx<'_>, session: &SessionId, claimed: &[Claimed]) {
    for c in claimed {
        tx.emit(Event::AnswerChanged {
            answer: c.id,
            page: c.page.clone(),
            session: session.clone(),
            status: AnswerStatus::Claimed,
        });
    }
}

/// One cell of the transition table for renew, ack or release. The outer
/// error is a database failure; the inner one is this item's refusal.
pub(crate) fn fenced_one(
    tx: &WriteTx<'_>,
    answer: &AnswerId,
    token: &ClaimToken,
    op: Fenced,
) -> Result<Result<(), Error>, Error> {
    let Some(row) = answer_row(tx, answer)? else {
        return Ok(Err(Error::NotFound));
    };
    if row.token.as_deref() != Some(token.0.as_str()) {
        return Ok(Err(Error::LeaseLost));
    }
    let id = answer.to_string();
    match (row.status, op) {
        (AnswerStatus::Claimed, Fenced::Renew { now_ms }) => {
            tx.execute(
                "UPDATE answers SET lease_until_ms = ?2 WHERE id = ?1",
                params![id, now_ms.saturating_add(LEASE_MS)],
            )?;
        }
        // The token stays on a Taken answer, so only the claimer that took
        // it can ack it again.
        (AnswerStatus::Claimed, Fenced::Ack { now_ms }) => {
            tx.execute(
                "UPDATE answers SET status = 'taken', taken_ms = ?2, lease_until_ms = NULL
                  WHERE id = ?1",
                params![id, now_ms],
            )?;
            row.emit(tx, *answer, AnswerStatus::Taken);
        }
        (AnswerStatus::Taken, Fenced::Ack { .. }) => {}
        (AnswerStatus::Claimed, Fenced::Release) => {
            tx.execute(
                "UPDATE answers SET status = 'held', claim_token = NULL, lease_until_ms = NULL
                  WHERE id = ?1",
                [&id],
            )?;
            row.emit(tx, *answer, AnswerStatus::Held);
        }
        _ => return Ok(Err(Error::LeaseLost)),
    }
    Ok(Ok(()))
}

/// Sets one answer aside inside `tx` if it is Held or Claimed, queueing its
/// event. Already SetAside is left as it is; Taken is refused. The outer
/// error is a database failure; the inner one is this item's refusal.
pub(crate) fn set_aside_one(
    tx: &WriteTx<'_>,
    id: &AnswerId,
    row: &AnswerRow,
    reason: &str,
    now_ms: i64,
) -> Result<Result<(), Error>, Error> {
    Ok(match row.status {
        AnswerStatus::Held | AnswerStatus::Claimed => {
            tx.execute(
                "UPDATE answers
                    SET status = 'set_aside', claim_token = NULL, lease_until_ms = NULL,
                        set_aside_ms = ?2, set_aside_reason = ?3
                  WHERE id = ?1",
                params![id.to_string(), now_ms, reason],
            )?;
            row.emit(tx, *id, AnswerStatus::SetAside);
            Ok(())
        }
        AnswerStatus::SetAside => Ok(()),
        AnswerStatus::Taken => Err(Error::BadTransition {
            from: AnswerStatus::Taken,
            op: "set_aside",
        }),
    })
}

/// What a fenced or set-aside operation needs to know about one answer.
pub(crate) struct AnswerRow {
    pub(crate) status: AnswerStatus,
    pub(crate) token: Option<String>,
    page: PageId,
    /// The page's current owner.
    session: SessionId,
}

impl AnswerRow {
    /// Queues this answer's `AnswerChanged` with its new status.
    fn emit(&self, tx: &WriteTx<'_>, answer: AnswerId, status: AnswerStatus) {
        tx.emit(Event::AnswerChanged {
            answer,
            page: self.page.clone(),
            session: self.session.clone(),
            status,
        });
    }
}

pub(crate) fn answer_row(tx: &Transaction<'_>, id: &AnswerId) -> Result<Option<AnswerRow>, Error> {
    let row: Option<(String, Option<String>, String, String)> = tx
        .query_row(
            "SELECT a.status, a.claim_token, a.page_id, p.session_id
               FROM answers a JOIN pages p ON p.id = a.page_id
              WHERE a.id = ?1",
            [id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    row.map(|(status, token, page, session)| {
        Ok(AnswerRow {
            status: stored(&status)?,
            token,
            page: PageId(page),
            session: SessionId(session),
        })
    })
    .transpose()
}

pub(crate) fn answer_id(text: &str) -> Result<AnswerId, Error> {
    ulid::Ulid::from_string(text)
        .map(AnswerId)
        .map_err(|_| unreadable("stored answer id is unreadable"))
}

/// Parses an enum the store wrote earlier. A failure means the database was
/// changed outside the store, so it is a database error, not bad input.
pub(crate) fn stored<T: FromStr>(text: &str) -> Result<T, Error> {
    text.parse()
        .map_err(|_| unreadable("stored value is unreadable"))
}

pub(crate) fn unreadable(what: &'static str) -> Error {
    Error::Db(rusqlite::Error::FromSqlConversionFailure(
        0,
        Type::Text,
        what.into(),
    ))
}
