use std::path::{Path, PathBuf};

use ao_core::answers::SubmitInput;
use ao_core::model::{AnswerId, AnswerKind, AnswerStatus, HostId, PageId, PageType, SessionId};
use ao_core::replies::{Replied, ReplyInput};
use ao_core::{Error, PublishInput, Store};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::error::TryRecvError;

const SESSION_A: &str = "session-a";
const SESSION_B: &str = "session-b";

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

    /// A second connection, for rows the store API doesn't show or set.
    fn raw(&self) -> Connection {
        ao_core::open(&self.dir.path().join("agent-office.sqlite")).unwrap()
    }

    fn count(&self, table: &str) -> i64 {
        self.raw()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    fn publish(&self, page: &str, page_type: PageType, data: Value, session: &str) {
        self.store
            .publish(PublishInput {
                id: pid(page),
                page_type,
                title: "A Page".into(),
                data,
                state: None,
                create_only: false,
                unattended_requested: false,
                session: sid(session),
                folder: PathBuf::from("/work/project"),
                records_dir: PathBuf::from("/work/config"),
                host: HostId::parse("host-a").unwrap(),
            })
            .unwrap();
    }

    fn options(&self, page: &str) {
        self.publish(page, PageType::Options, options_data(), SESSION_A);
    }

    fn report(&self, page: &str) {
        self.publish(page, PageType::Report, report_data(), SESSION_A);
    }

    fn submit(
        &self,
        page: &str,
        kind: AnswerKind,
        data: Value,
        anchor: Option<Value>,
        person: bool,
    ) -> Result<AnswerId, Error> {
        self.store.submit_answer(SubmitInput {
            page: pid(page),
            version: 1,
            kind,
            client_id: ulid::Ulid::generate().to_string(),
            data,
            anchor,
            made_by_person: person,
        })
    }

    fn message(&self, page: &str, person: bool) -> AnswerId {
        self.submit(
            page,
            AnswerKind::Message,
            json!({"text": "Can you check this?"}),
            None,
            person,
        )
        .unwrap()
    }

    fn comment(&self, page: &str) -> AnswerId {
        self.submit(
            page,
            AnswerKind::Comment,
            json!({"text": "Why here?"}),
            Some(anchor()),
            true,
        )
        .unwrap()
    }

    fn reply_back(&self, page: &str, thread: AnswerId) -> AnswerId {
        self.submit(
            page,
            AnswerKind::Message,
            json!({"text": "Thanks, and the other one?", "thread": thread.to_string()}),
            None,
            true,
        )
        .unwrap()
    }

    fn reply_as(
        &self,
        session: &str,
        page: &str,
        to: &str,
        client_id: &str,
        text: &str,
    ) -> Result<Replied, Error> {
        self.store.reply(ReplyInput {
            page: pid(page),
            session: sid(session),
            to: to.into(),
            client_id: client_id.into(),
            text: text.into(),
        })
    }

    fn reply(&self, page: &str, to: AnswerId, text: &str) -> Result<Replied, Error> {
        let client_id = ulid::Ulid::generate().to_string();
        self.reply_as(SESSION_A, page, &to.to_string(), &client_id, text)
    }

    fn status(&self, id: AnswerId) -> AnswerStatus {
        self.raw()
            .query_row(
                "SELECT status FROM answers WHERE id = ?1",
                [id.to_string()],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
            .parse()
            .unwrap()
    }

    fn set_made_ms(&self, table: &str, id: &str, ms: i64) {
        self.raw()
            .execute(
                &format!("UPDATE {table} SET made_ms = ?2 WHERE id = ?1"),
                params![id, ms],
            )
            .unwrap();
    }
}

fn pid(s: &str) -> PageId {
    PageId::parse(s).unwrap()
}

fn sid(s: &str) -> SessionId {
    SessionId(s.into())
}

fn options_data() -> Value {
    json!({
        "questions": [{
            "id": "q1",
            "title": "Pick One",
            "options": [{"id": "a", "name": "A"}, {"id": "b", "name": "B"}]
        }]
    })
}

fn report_data() -> Value {
    fixture("report")
}

/// The data of the fixture page `name`.
fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.json"));
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    f["data"].clone()
}

fn anchor() -> Value {
    json!({"start": 0, "end": 5, "quote": "Hello"})
}

fn assert_invalid(result: Result<impl std::fmt::Debug, Error>, want: &str) {
    match result {
        Err(Error::InvalidData { path }) => assert_eq!(path, want),
        other => panic!("expected InvalidData{{path:{want:?}}}, got {other:?}"),
    }
}

/// The page's replies as (to, thread, text).
fn listed(h: &Home, page: &str) -> Vec<(AnswerId, AnswerId, String)> {
    h.store
        .replies_for_page(&pid(page))
        .unwrap()
        .into_iter()
        .map(|r| (r.to, r.thread, r.text))
        .collect()
}

#[test]
fn reply_to_message_is_stored_with_its_thread() {
    let h = Home::new();
    h.options("p");
    let message = h.message("p", true);
    let held = h.store.held_count(&sid(SESSION_A)).unwrap();
    let waiting = h.store.waiting_on_you().unwrap();

    let replied = h.reply("p", message, "Checked: it passes.").unwrap();
    assert_eq!(replied.thread, message);

    let replies = h.store.replies_for_page(&pid("p")).unwrap();
    assert_eq!(replies.len(), 1);
    let r = &replies[0];
    assert_eq!(r.id, replied.id);
    assert_eq!((r.to, r.thread), (message, message));
    assert_eq!(r.text, "Checked: it passes.");
    assert!(r.made_ms > 1_700_000_000_000, "{}", r.made_ms);
    let (session, client_id): (String, String) = h
        .raw()
        .query_row(
            "SELECT session_id, client_id FROM replies WHERE id = ?1",
            [replied.id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(session, SESSION_A);
    assert!(!client_id.is_empty());

    // A reply is not an answer: nothing new is held or waiting.
    assert_eq!(h.store.held_count(&sid(SESSION_A)).unwrap(), held);
    assert_eq!(h.store.waiting_on_you().unwrap(), waiting);
    assert_eq!(h.status(message), AnswerStatus::Held);
    assert_eq!(h.count("answers"), 1);
}

#[test]
fn reply_text_must_be_1_to_4000_chars() {
    let h = Home::new();
    h.options("p");
    let message = h.message("p", true);

    // Characters, not bytes: 4,000 two-byte characters fit.
    let longest = "é".repeat(4_000);
    h.reply("p", message, &longest).unwrap();
    match h.reply("p", message, &"é".repeat(4_001)) {
        Err(Error::TooLarge { what }) => assert_eq!(what, "chars"),
        other => panic!("expected TooLarge{{chars}}, got {other:?}"),
    }
    assert_invalid(h.reply("p", message, ""), "text");
    assert_invalid(h.reply("p", message, "  \n\t\r\n "), "text");
    assert_eq!(listed(&h, "p"), [(message, message, longest)]);
}

#[test]
fn reply_to_report_comment_is_allowed() {
    let h = Home::new();
    h.report("r");
    let comment = h.comment("r");

    let replied = h.reply("r", comment, "Because of the sampling.").unwrap();
    assert_eq!(replied.thread, comment);
    assert_eq!(
        listed(&h, "r"),
        [(comment, comment, "Because of the sampling.".to_string())]
    );

    // Read back, the comment keeps its anchor.
    let read = h
        .store
        .read_thread(&pid("r"), &sid(SESSION_A), &comment.to_string())
        .unwrap();
    let entries = serde_json::to_value(&read.entries).unwrap();
    assert_eq!(entries[0]["kind"], "comment");
    assert_eq!(entries[0]["anchor"], anchor());
    assert_eq!(entries[1]["kind"], "reply");
}

#[test]
fn reply_to_comment_on_every_page_type() {
    let h = Home::new();
    for &page_type in PageType::ALL {
        let page = page_type.as_str();
        let mut data = fixture(page);
        data["summary"] = json!("Hello there.");
        h.publish(page, page_type, data, SESSION_A);
        let anchor = json!({"item": {"kind": "summary"}, "quote": "Hello there."});
        let comment = |person: bool| {
            h.submit(
                page,
                AnswerKind::Comment,
                json!({"text": "Why here?"}),
                Some(anchor.clone()),
                person,
            )
            .unwrap()
        };
        let by_person = comment(true);
        let replied = h.reply(page, by_person, "Because.").unwrap();
        assert_eq!(replied.thread, by_person, "{page}");
        assert_eq!(
            listed(&h, page),
            [(by_person, by_person, "Because.".to_string())]
        );

        // An agent's comment starts no thread.
        let by_agent = comment(false);
        assert_invalid(h.reply(page, by_agent, "Hi"), "to");
        assert_invalid(
            h.store
                .read_thread(&pid(page), &sid(SESSION_A), &by_agent.to_string()),
            "answer",
        );
    }
}

#[test]
fn reply_to_reply_back_joins_the_thread() {
    let h = Home::new();
    h.options("p");
    let first = h.message("p", true);
    h.reply("p", first, "Done.").unwrap();
    let back = h.reply_back("p", first);

    let replied = h.reply("p", back, "That one too.").unwrap();
    assert_eq!(replied.thread, first);
    let replies = h.store.replies_for_page(&pid("p")).unwrap();
    assert_eq!((replies[1].to, replies[1].thread), (back, first));
}

#[test]
fn reply_targets_refused() {
    let h = Home::new();
    h.options("p");
    h.options("other");
    let submit = h
        .submit(
            "p",
            AnswerKind::Answer,
            json!({"answers": {"q1": "a"}}),
            None,
            true,
        )
        .unwrap();
    let by_agent = h.message("p", false);
    let elsewhere = h.message("other", true);
    let no_answer = AnswerId(ulid::Ulid::generate());

    for to in [submit, by_agent, elsewhere, no_answer] {
        assert_invalid(h.reply("p", to, "Hi"), "to");
    }
    for to in ["", "nope", "01ARZ3NDEKTSV4RRFFQ69G5FA"] {
        assert_invalid(h.reply_as(SESSION_A, "p", to, "c-bad", "Hi"), "to");
    }
    assert_eq!(h.count("replies"), 0);
}

#[test]
fn reply_by_other_session_is_not_owner() {
    let h = Home::new();
    h.options("p");
    let message = h.message("p", true);
    let to = message.to_string();

    let r = h.reply_as(SESSION_B, "p", &to, "c1", "Hi");
    assert!(matches!(r, Err(Error::NotOwner)), "{r:?}");
    let r = h.reply_as(SESSION_A, "nope", &to, "c2", "Hi");
    assert!(matches!(r, Err(Error::NotFound)), "{r:?}");
    // Checked before the text and the target.
    let r = h.reply_as(SESSION_B, "p", "nope", "c3", "");
    assert!(matches!(r, Err(Error::NotOwner)), "{r:?}");
    let r = h.reply_as(SESSION_A, "nope", "nope", "c4", "");
    assert!(matches!(r, Err(Error::NotFound)), "{r:?}");
    assert_eq!(h.count("replies"), 0);
}

#[test]
fn reply_resend_returns_same_id() {
    let h = Home::new();
    h.options("p");
    let message = h.message("p", true);
    let other = h.message("p", true);
    let to = message.to_string();

    let first = h.reply_as(SESSION_A, "p", &to, "c1", "Done.").unwrap();
    let again = h.reply_as(SESSION_A, "p", &to, "c1", "Done.").unwrap();
    assert_eq!(again, first);
    assert_eq!(h.count("replies"), 1);

    let reused =
        |r: Result<Replied, Error>| assert!(matches!(r, Err(Error::ClientIdReused)), "{r:?}");
    reused(h.reply_as(SESSION_A, "p", &to, "c1", "Done!"));
    reused(h.reply_as(SESSION_A, "p", &other.to_string(), "c1", "Done."));
    reused(h.reply_as(SESSION_B, "p", &to, "c1", "Done."));
    assert_eq!(h.count("replies"), 1);

    // Bad client ids are refused before anything else.
    assert_invalid(h.reply_as(SESSION_A, "p", &to, "", "Done."), "client_id");
    assert_invalid(
        h.reply_as(SESSION_A, "p", &to, &"c".repeat(129), "Done."),
        "client_id",
    );
    h.reply_as(SESSION_A, "p", &to, &"c".repeat(128), "Done.")
        .unwrap();
}

#[test]
fn replies_for_page_lists_in_order() {
    let h = Home::new();
    h.options("p");
    let one = h.message("p", true);
    let two = h.message("p", true);
    let r1 = h.reply("p", one, "First.").unwrap();
    let r2 = h.reply("p", two, "Second.").unwrap();
    let back = h.reply_back("p", one);
    let r3 = h.reply("p", back, "Third.").unwrap();

    let replies = h.store.replies_for_page(&pid("p")).unwrap();
    let ids: Vec<_> = replies.iter().map(|r| r.id).collect();
    assert_eq!(ids, [r1.id, r2.id, r3.id]);
    assert_eq!(
        listed(&h, "p"),
        [
            (one, one, "First.".to_string()),
            (two, two, "Second.".to_string()),
            (back, one, "Third.".to_string()),
        ]
    );
    // No client id or session reaches a reader.
    let wire = serde_json::to_value(&replies[0]).unwrap();
    let mut keys: Vec<&str> = wire
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(keys, ["id", "made_ms", "text", "thread", "to"]);
    assert_eq!(wire["id"], r1.id.to_string());
    assert_eq!(wire["to"], one.to_string());

    assert!(matches!(
        h.store.replies_for_page(&pid("nope")),
        Err(Error::NotFound)
    ));
}

#[test]
fn read_thread_returns_entries_in_order() {
    let h = Home::new();
    h.options("p");
    let first = h.message("p", true);
    let r1 = h.reply("p", first, "One.").unwrap();
    let r2 = h.reply("p", first, "Two.").unwrap();
    let back = h.reply_back("p", first);
    // Another thread on the page, which must not leak in.
    let other = h.message("p", true);
    h.reply("p", other, "Elsewhere.").unwrap();
    // The reply-back shares a millisecond with the second reply: the
    // owner's entry comes first.
    h.set_made_ms("answers", &first.to_string(), 100);
    h.set_made_ms("replies", &r1.id.to_string(), 200);
    h.set_made_ms("replies", &r2.id.to_string(), 300);
    h.set_made_ms("answers", &back.to_string(), 300);
    let statuses = (h.status(first), h.status(back));
    let mut rx = h.store.subscribe();

    let by_first = h
        .store
        .read_thread(&pid("p"), &sid(SESSION_A), &first.to_string())
        .unwrap();
    let by_back = h
        .store
        .read_thread(&pid("p"), &sid(SESSION_A), &back.to_string())
        .unwrap();
    assert_eq!(by_first.thread, first);
    assert_eq!(by_back.thread, first);
    assert_eq!(by_first.entries, by_back.entries);

    let entries = serde_json::to_value(&by_first.entries).unwrap();
    assert_eq!(
        entries,
        json!([
            {"id": first.to_string(), "kind": "message", "by_person": true, "made_ms": 100,
             "text": "Can you check this?"},
            {"id": r1.id.to_string(), "kind": "reply", "by_person": false, "made_ms": 200,
             "text": "One.", "to": first.to_string()},
            {"id": back.to_string(), "kind": "message", "by_person": true, "made_ms": 300,
             "text": "Thanks, and the other one?"},
            {"id": r2.id.to_string(), "kind": "reply", "by_person": false, "made_ms": 300,
             "text": "Two.", "to": first.to_string()},
        ])
    );

    // Reading changes nothing and sends nothing.
    assert_eq!((h.status(first), h.status(back)), statuses);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));

    // A message nobody replied to reads alone.
    let alone = h.message("p", true);
    let read = h
        .store
        .read_thread(&pid("p"), &sid(SESSION_A), &alone.to_string())
        .unwrap();
    assert_eq!(read.thread, alone);
    assert_eq!(read.entries.len(), 1);
}

#[test]
fn read_thread_refuses_other_ids() {
    let h = Home::new();
    h.options("p");
    h.options("other");
    let first = h.message("p", true);
    h.reply("p", first, "Done.").unwrap();
    let submit = h
        .submit(
            "p",
            AnswerKind::Answer,
            json!({"answers": {"q1": "a"}}),
            None,
            true,
        )
        .unwrap();
    let by_agent = h.message("p", false);
    let elsewhere = h.message("other", true);
    let no_answer = AnswerId(ulid::Ulid::generate()).to_string();

    let read = |page: &str, session: &str, answer: &str| {
        h.store.read_thread(&pid(page), &sid(session), answer)
    };
    for answer in [
        submit.to_string(),
        by_agent.to_string(),
        no_answer,
        elsewhere.to_string(),
        "nope".to_string(),
    ] {
        assert_invalid(read("p", SESSION_A, &answer), "answer");
    }
    let first = first.to_string();
    assert!(matches!(read("p", SESSION_B, &first), Err(Error::NotOwner)));
    assert!(matches!(
        read("nope", SESSION_A, &first),
        Err(Error::NotFound)
    ));
}
