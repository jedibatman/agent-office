//! Agent replies, and the threads they make.
//!
//! An agent answers a person's message or comment in place with a reply. A
//! reply is not an answer: it is never held, claimed or delivered. A thread
//! is the person's first message or comment, then the agent's replies and
//! the person's reply-back messages (messages whose data names the thread)
//! in time order. Threads are one level deep: a reply to a reply-back joins
//! the reply-back's thread.

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::answers::{MAX_CLIENT_ID_BYTES, answer_id, stored, unreadable};
use crate::error::Error;
use crate::events::Event;
use crate::model::{AnswerId, AnswerKind, PageId, ReplyId, ReplyView, SessionId};
use crate::shapes::MAX_TEXT_CHARS;
use crate::store::{Store, now_ms, stored_json};

#[derive(Debug, Clone)]
pub struct ReplyInput {
    pub page: PageId,
    /// The session replying; it must own the page.
    pub session: SessionId,
    /// The id of the answer replied to, as the agent got it.
    pub to: String,
    /// The caller's id for this reply, so a retry returns the same reply.
    pub client_id: String,
    pub text: String,
}

/// A stored reply: its id and the thread it joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replied {
    pub id: ReplyId,
    pub thread: AnswerId,
}

/// One entry of a thread as an agent reads it back. `kind` is `message`,
/// `comment` or `reply`; `to` is set on a reply, `anchor` on a comment, and
/// `ask` (always true) on a comment that is an Ask. It carries no status
/// and no client id.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreadEntry {
    pub id: String,
    pub kind: &'static str,
    pub by_person: bool,
    pub made_ms: i64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<AnswerId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<bool>,
}

/// A thread: its first entry's id, and every entry in thread order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreadRead {
    pub thread: AnswerId,
    pub entries: Vec<ThreadEntry>,
}

impl Store {
    /// Stores the session's reply to an answer on its page, checking in
    /// order: (1) the client id, then dedupe (the same session, target and
    /// text under the client id returns the stored reply; anything else is
    /// `ClientIdReused`); (2) the page exists and the session owns it;
    /// (3) the text is 1 to 4,000 characters and not only white space;
    /// (4) the target is a person's message or comment on the page
    /// (`InvalidData{path:"to"}` otherwise). The thread is the target, or
    /// the thread a reply-back target names. Sends one `ReplyAdded` after
    /// commit; a dedupe hit sends none.
    pub fn reply(&self, input: ReplyInput) -> Result<Replied, Error> {
        if input.client_id.is_empty() || input.client_id.len() > MAX_CLIENT_ID_BYTES {
            return Err(invalid("client_id"));
        }
        let tx = self.write_tx()?;

        // 1. Dedupe, first, so a retry always gets its reply back.
        let existing: Option<(String, String, String, String, String)> = tx
            .query_row(
                "SELECT id, thread_id, session_id, to_id, text
                   FROM replies WHERE page_id = ?1 AND client_id = ?2",
                params![input.page.as_str(), input.client_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        if let Some((id, thread, session, to, text)) = existing {
            let same = session == input.session.0
                && parse_id(&input.to).is_some_and(|t| t.to_string() == to)
                && text == input.text;
            return if same {
                Ok(Replied {
                    id: reply_id(&id)?,
                    thread: answer_id(&thread)?,
                })
            } else {
                Err(Error::ClientIdReused)
            };
        }

        // 2. The page and its owner.
        check_owner(&tx, &input.page, &input.session)?;

        // 3. The text.
        if input.text.chars().count() > MAX_TEXT_CHARS {
            return Err(Error::TooLarge { what: "chars" });
        }
        if input.text.trim().is_empty() {
            return Err(invalid("text"));
        }

        // 4. The target, and the thread it puts the reply in.
        let to = parse_id(&input.to).ok_or_else(|| invalid("to"))?;
        let target = answer_on_page(&tx, &input.page, to)?.ok_or_else(|| invalid("to"))?;
        let thread = match target.role()? {
            Role::Starts => to,
            Role::ReplyBack(first) => first,
            Role::Other => return Err(invalid("to")),
        };

        let id = ReplyId(ulid::Ulid::generate());
        tx.execute(
            "INSERT INTO replies (id, page_id, to_id, thread_id, session_id, client_id, text,
                                  made_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id.to_string(),
                input.page.as_str(),
                to.to_string(),
                thread.to_string(),
                input.session.as_str(),
                input.client_id,
                input.text,
                now_ms(),
            ],
        )?;
        tx.emit(Event::ReplyAdded {
            reply: id,
            page: input.page,
            thread,
            session: input.session,
        });
        tx.commit()?;
        Ok(Replied { id, thread })
    }

    /// Every reply on the page in the order stored, without client ids or
    /// sessions. `NotFound` for an unknown page.
    pub fn replies_for_page(&self, page: &PageId) -> Result<Vec<ReplyView>, Error> {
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
            "SELECT id, to_id, thread_id, text, made_ms
               FROM replies WHERE page_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt.query_map([page.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (id, to, thread, text, made_ms) = row?;
            Ok(ReplyView {
                id: reply_id(&id)?,
                to: answer_id(&to)?,
                thread: answer_id(&thread)?,
                text,
                made_ms,
            })
        })
        .collect()
    }

    /// The thread `answer` starts or belongs to, for the session that owns
    /// the page: the first entry, then the replies and reply-backs by
    /// `made_ms`. At the same millisecond the person's entry comes first;
    /// two of one kind keep their stored order. `NotFound` for an unknown
    /// page, `NotOwner` for another session's, and `InvalidData{path:
    /// "answer"}` for an id that is not a thread's first entry or a
    /// reply-back on this page. Reads only: it claims nothing and sends no
    /// event.
    pub fn read_thread(
        &self,
        page: &PageId,
        session: &SessionId,
        answer: &str,
    ) -> Result<ThreadRead, Error> {
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        check_owner(&tx, page, session)?;
        let refused = || invalid("answer");
        let asked = parse_id(answer).ok_or_else(refused)?;
        let asked = answer_on_page(&tx, page, asked)?.ok_or_else(refused)?;
        let first = match asked.role()? {
            Role::Starts => asked,
            // Pruning keeps a comment, and a message with replies, so it is
            // always there.
            Role::ReplyBack(first) => answer_on_page(&tx, page, first)?
                .ok_or_else(|| unreadable("a thread's first entry is missing"))?,
            Role::Other => return Err(refused()),
        };
        let thread = first.id;

        // Reply-backs ahead of replies, so a stable sort by time puts the
        // person's entry first at the same millisecond.
        let mut rest: Vec<ThreadEntry> = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, data_json, made_ms FROM answers
                  WHERE page_id = ?1 AND kind = 'message' AND made_by_person = 1
                    AND json_extract(data_json, '$.thread') = ?2
                  ORDER BY seq",
            )?;
            let rows = stmt.query_map(params![page.as_str(), thread.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?;
            for row in rows {
                let (id, data, made_ms) = row?;
                rest.push(ThreadEntry {
                    id: answer_id(&id)?.to_string(),
                    kind: AnswerKind::Message.as_str(),
                    by_person: true,
                    made_ms,
                    text: text_of(&stored_json(&data)?)?,
                    to: None,
                    anchor: None,
                    ask: None,
                });
            }
        }
        {
            let mut stmt = tx.prepare(
                "SELECT id, to_id, text, made_ms FROM replies
                  WHERE page_id = ?1 AND thread_id = ?2
                  ORDER BY seq",
            )?;
            let rows = stmt.query_map(params![page.as_str(), thread.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?;
            for row in rows {
                let (id, to, text, made_ms) = row?;
                rest.push(ThreadEntry {
                    id: reply_id(&id)?.to_string(),
                    kind: "reply",
                    by_person: false,
                    made_ms,
                    text,
                    to: Some(answer_id(&to)?),
                    anchor: None,
                    ask: None,
                });
            }
        }
        rest.sort_by_key(|e| e.made_ms);
        tx.commit()?;

        let mut entries = Vec::with_capacity(rest.len() + 1);
        entries.push(ThreadEntry {
            id: first.id.to_string(),
            kind: first.kind.as_str(),
            by_person: first.by_person,
            made_ms: first.made_ms,
            text: text_of(&first.data)?,
            to: None,
            anchor: first.anchor,
            ask: first.data.get("ask").and_then(Value::as_bool),
        });
        entries.extend(rest);
        Ok(ThreadRead { thread, entries })
    }
}

/// Submit rule 4 for a message that names `thread` (a reply-back): the
/// message is a person's, and `thread` is the id, in its stored form, of an
/// answer on the same page that can start a thread and, if it is a message,
/// has at least one reply: another message does the same job until then. A
/// comment needs none. Anything else is `InvalidData{path:"thread"}`.
pub(crate) fn check_reply_back(
    tx: &Transaction<'_>,
    page: &PageId,
    by_person: bool,
    thread: &Value,
) -> Result<(), Error> {
    let refused = || invalid("thread");
    if !by_person {
        return Err(refused());
    }
    let text = thread.as_str().ok_or_else(refused)?;
    let id = parse_id(text)
        .filter(|id| id.to_string() == text)
        .ok_or_else(refused)?;
    let first = answer_on_page(tx, page, id)?.ok_or_else(refused)?;
    if first.role()? != Role::Starts {
        return Err(refused());
    }
    if first.kind == AnswerKind::Comment {
        return Ok(());
    }
    let replied: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM replies WHERE thread_id = ?1)",
        [text],
        |r| r.get(0),
    )?;
    if replied { Ok(()) } else { Err(refused()) }
}

/// What an answer is to threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// It can start a thread: a person's message or comment.
    Starts,
    /// A person's reply-back message, in the thread this names.
    ReplyBack(AnswerId),
    /// A Submit, or anything an agent made.
    Other,
}

/// An answer as threads see it.
struct Entry {
    id: AnswerId,
    kind: AnswerKind,
    by_person: bool,
    data: Value,
    anchor: Option<Value>,
    made_ms: i64,
}

impl Entry {
    fn role(&self) -> Result<Role, Error> {
        if !self.by_person {
            return Ok(Role::Other);
        }
        Ok(match self.kind {
            AnswerKind::Message => {
                match self.data.get("thread") {
                    None => Role::Starts,
                    Some(thread) => Role::ReplyBack(thread.as_str().map_or_else(
                        || Err(unreadable("stored thread is unreadable")),
                        answer_id,
                    )?),
                }
            }
            AnswerKind::Comment => Role::Starts,
            AnswerKind::Answer => Role::Other,
        })
    }
}

/// Checks that the page exists (`NotFound`) and `session` owns it
/// (`NotOwner`).
fn check_owner(tx: &Transaction<'_>, page: &PageId, session: &SessionId) -> Result<(), Error> {
    let owner: String = tx
        .query_row(
            "SELECT session_id FROM pages WHERE id = ?1",
            [page.as_str()],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    if owner != session.0 {
        return Err(Error::NotOwner);
    }
    Ok(())
}

fn answer_on_page(
    tx: &Transaction<'_>,
    page: &PageId,
    id: AnswerId,
) -> Result<Option<Entry>, Error> {
    let row: Option<(String, bool, String, Option<String>, i64)> = tx
        .query_row(
            "SELECT kind, made_by_person, data_json, anchor_json, made_ms
               FROM answers WHERE id = ?1 AND page_id = ?2",
            params![id.to_string(), page.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    row.map(|(kind, by_person, data, anchor, made_ms)| {
        Ok(Entry {
            id,
            kind: stored(&kind)?,
            by_person,
            data: stored_json(&data)?,
            anchor: anchor.as_deref().map(stored_json).transpose()?,
            made_ms,
        })
    })
    .transpose()
}

/// A message's or comment's stored text.
fn text_of(data: &Value) -> Result<String, Error> {
    data.get("text")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| unreadable("stored text is unreadable"))
}

fn parse_id(text: &str) -> Option<AnswerId> {
    ulid::Ulid::from_string(text).ok().map(AnswerId)
}

fn reply_id(text: &str) -> Result<ReplyId, Error> {
    ulid::Ulid::from_string(text)
        .map(ReplyId)
        .map_err(|_| unreadable("stored reply id is unreadable"))
}

fn invalid(path: &str) -> Error {
    Error::InvalidData { path: path.into() }
}
