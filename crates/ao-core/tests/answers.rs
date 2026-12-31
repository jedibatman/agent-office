mod common;

use std::path::{Path, PathBuf};

use ao_core::answers::{BatchResult, KEEP_FINISHED_MS, LEASE_MS, SubmitInput};
use ao_core::model::{
    AnswerId, AnswerKind, AnswerStatus, ClaimToken, DeleteBy, Deleted, HostId, PageId, PageType,
    SessionId,
};
use ao_core::replies::ReplyInput;
use ao_core::{Error, PublishInput, Store};
use common::images;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use tempfile::TempDir;

const SESSION_A: &str = "session-a";
const SESSION_B: &str = "session-b";
/// The clock the lease tests run on; unrelated to the wall-clock `made_ms`.
const NOW: i64 = 1_000_000_000;
/// A well-formed token no claim ever gets.
const FOREIGN_TOKEN: &str = "00000000000000000000000000000000";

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

    fn answer_count(&self) -> i64 {
        self.raw()
            .query_row("SELECT count(*) FROM answers", [], |r| r.get(0))
            .unwrap()
    }

    fn publish(&self, page: &str, page_type: PageType, data: Value) -> u32 {
        self.publish_full(page, page_type, data, None, SESSION_A)
    }

    fn publish_full(
        &self,
        page: &str,
        page_type: PageType,
        data: Value,
        state: Option<Value>,
        session: &str,
    ) -> u32 {
        self.store
            .publish(PublishInput {
                id: pid(page),
                page_type,
                title: "A Page".into(),
                data,
                state,
                create_only: false,
                unattended_requested: false,
                session: SessionId(session.into()),
                folder: PathBuf::from("/work/project"),
                records_dir: PathBuf::from("/work/config"),
                host: HostId::parse("host-a").unwrap(),
            })
            .unwrap()
            .version
    }

    // One argument per `SubmitInput` field.
    #[allow(clippy::too_many_arguments)]
    fn submit_with(
        &self,
        page: &str,
        version: u32,
        kind: AnswerKind,
        client_id: &str,
        data: Value,
        anchor: Option<Value>,
        person: bool,
    ) -> Result<AnswerId, Error> {
        self.store.submit_answer(SubmitInput {
            page: pid(page),
            version,
            kind,
            client_id: client_id.into(),
            data,
            anchor,
            made_by_person: person,
        })
    }

    fn submit(
        &self,
        page: &str,
        version: u32,
        kind: AnswerKind,
        data: Value,
        anchor: Option<Value>,
    ) -> Result<AnswerId, Error> {
        let client_id = ulid::Ulid::generate().to_string();
        self.submit_with(page, version, kind, &client_id, data, anchor, true)
    }

    fn message(&self, page: &str, version: u32, person: bool) -> AnswerId {
        let client_id = ulid::Ulid::generate().to_string();
        self.submit_with(
            page,
            version,
            AnswerKind::Message,
            &client_id,
            json!({"text": "hello"}),
            None,
            person,
        )
        .unwrap()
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

    fn answer_row_missing(&self, id: AnswerId) -> bool {
        self.raw()
            .query_row(
                "SELECT 1 FROM answers WHERE id = ?1",
                [id.to_string()],
                |_| Ok(()),
            )
            .optional()
            .unwrap()
            .is_none()
    }

    fn token(&self, id: AnswerId) -> Option<String> {
        self.raw()
            .query_row(
                "SELECT claim_token FROM answers WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn lease(&self, id: AnswerId) -> Option<i64> {
        self.raw()
            .query_row(
                "SELECT lease_until_ms FROM answers WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn set_made_ms(&self, id: AnswerId, ms: i64) {
        self.raw()
            .execute(
                "UPDATE answers SET made_ms = ?2 WHERE id = ?1",
                params![id.to_string(), ms],
            )
            .unwrap();
    }

    fn claim_ids(&self, session: &str, max: usize, now: i64) -> Vec<AnswerId> {
        self.store
            .claim(&SessionId(session.into()), max, now)
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect()
    }

    /// Claims every claimable answer of the session and returns each id
    /// with its token, in delivery order.
    fn claim_tokens(&self, session: &str, now: i64) -> Vec<(AnswerId, ClaimToken)> {
        self.store
            .claim(&SessionId(session.into()), 100, now)
            .unwrap()
            .into_iter()
            .map(|c| (c.id, c.token))
            .collect()
    }

    fn open_run(&self, session: &str) {
        self.raw()
            .execute(
                // Started after any page Stop these tests make, so the run
                // reads as not stopped.
                "INSERT INTO runs (id, session_id, started_ms) VALUES (?1, ?2, 10000)",
                params![ulid::Ulid::generate().to_string(), session],
            )
            .unwrap();
    }

    /// Publishes the next version of an options page with the unattended
    /// request.
    fn publish_requested(&self, page: &str, session: &str) -> u32 {
        self.store
            .publish(PublishInput {
                id: pid(page),
                page_type: PageType::Options,
                title: "A Page".into(),
                data: options_data(),
                state: None,
                create_only: false,
                unattended_requested: true,
                session: SessionId(session.into()),
                folder: PathBuf::from("/work/project"),
                records_dir: PathBuf::from("/work/config"),
                host: HostId::parse("host-a").unwrap(),
            })
            .unwrap()
            .version
    }

    /// Puts `data` in place of what the page's versions hold, for data from
    /// before a check that a publish now makes.
    fn store_data(&self, page: &str, data: &Value) {
        self.raw()
            .execute(
                "UPDATE page_versions SET data_json = ?2 WHERE page_id = ?1",
                params![page, data.to_string()],
            )
            .unwrap();
        assert_eq!(&self.store.page(&pid(page)).unwrap().data, data);
    }

    /// Patches the page's `rewriting`.
    fn rewriting(&self, page: &str, value: Value) {
        self.store
            .patch_state(&pid(page), json!({"rewriting": value}), None)
            .unwrap();
    }

    fn stop(&self, page: &str, ms: i64) {
        self.raw()
            .execute(
                "UPDATE pages SET last_stop_ms = ?2 WHERE id = ?1",
                params![page, ms],
            )
            .unwrap();
    }
}

fn pid(s: &str) -> PageId {
    PageId::parse(s).unwrap()
}

fn session(s: &str) -> SessionId {
    SessionId(s.into())
}

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.json"));
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    f["data"].clone()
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

fn options_answer() -> Value {
    json!({"answers": {"q1": "a"}})
}

/// Picks each question's first option, for a page's version data.
fn first_picks(data: &Value) -> Value {
    let mut picks = serde_json::Map::new();
    for q in data["questions"].as_array().unwrap() {
        picks.insert(
            q["id"].as_str().unwrap().into(),
            q["options"][0]["id"].clone(),
        );
    }
    Value::Object(picks)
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

fn assert_too_large(result: Result<impl std::fmt::Debug, Error>, want: &str) {
    match result {
        Err(Error::TooLarge { what }) => assert_eq!(what, want),
        other => panic!("expected TooLarge{{what:{want:?}}}, got {other:?}"),
    }
}

fn code<T>(result: &Result<T, Error>) -> &'static str {
    match result {
        Ok(_) => "ok",
        Err(e) => e.code(),
    }
}

fn is_lower_hex_128(token: &str) -> bool {
    token.len() == 32
        && token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------------------
// The transition table

#[derive(Debug, Clone, Copy, PartialEq)]
enum From {
    Held,
    ClaimedMatch,
    ClaimedDiffer,
    Taken,
    /// Taken, then acked again with a token that never claimed it.
    TakenOtherToken,
    SetAside,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Claim,
    Renew,
    Ack,
    Release,
    SetAside,
    Expire,
}

/// What happens to the claim token.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    /// Unchanged (and still absent if it was absent).
    Same,
    /// Cleared.
    Cleared,
    /// A new token, unlike the old one.
    Fresh,
}

/// The op's result code: "ok", an error code, or "skipped" for a claim that
/// doesn't return the answer.
type Row = (From, Op, &'static str, AnswerStatus, Tok);

#[test]
fn transition_table() {
    use AnswerStatus as S;
    let table: &[Row] = &[
        (From::Held, Op::Claim, "ok", S::Claimed, Tok::Fresh),
        (From::Held, Op::Renew, "lease_lost", S::Held, Tok::Same),
        (From::Held, Op::Ack, "lease_lost", S::Held, Tok::Same),
        (From::Held, Op::Release, "lease_lost", S::Held, Tok::Same),
        (From::Held, Op::SetAside, "ok", S::SetAside, Tok::Same),
        (From::Held, Op::Expire, "ok", S::Held, Tok::Same),
        (
            From::ClaimedMatch,
            Op::Claim,
            "skipped",
            S::Claimed,
            Tok::Same,
        ),
        (From::ClaimedMatch, Op::Renew, "ok", S::Claimed, Tok::Same),
        (From::ClaimedMatch, Op::Ack, "ok", S::Taken, Tok::Same),
        (From::ClaimedMatch, Op::Release, "ok", S::Held, Tok::Cleared),
        (
            From::ClaimedMatch,
            Op::SetAside,
            "ok",
            S::SetAside,
            Tok::Cleared,
        ),
        (From::ClaimedMatch, Op::Expire, "ok", S::Held, Tok::Cleared),
        (
            From::ClaimedDiffer,
            Op::Claim,
            "skipped",
            S::Claimed,
            Tok::Same,
        ),
        (
            From::ClaimedDiffer,
            Op::Renew,
            "lease_lost",
            S::Claimed,
            Tok::Same,
        ),
        (
            From::ClaimedDiffer,
            Op::Ack,
            "lease_lost",
            S::Claimed,
            Tok::Same,
        ),
        (
            From::ClaimedDiffer,
            Op::Release,
            "lease_lost",
            S::Claimed,
            Tok::Same,
        ),
        (
            From::ClaimedDiffer,
            Op::SetAside,
            "ok",
            S::SetAside,
            Tok::Cleared,
        ),
        (From::ClaimedDiffer, Op::Expire, "ok", S::Held, Tok::Cleared),
        (From::Taken, Op::Claim, "skipped", S::Taken, Tok::Same),
        (From::Taken, Op::Renew, "lease_lost", S::Taken, Tok::Same),
        (From::Taken, Op::Ack, "ok", S::Taken, Tok::Same),
        (From::Taken, Op::Release, "lease_lost", S::Taken, Tok::Same),
        (
            From::Taken,
            Op::SetAside,
            "bad_transition",
            S::Taken,
            Tok::Same,
        ),
        (From::Taken, Op::Expire, "ok", S::Taken, Tok::Same),
        (
            From::TakenOtherToken,
            Op::Ack,
            "lease_lost",
            S::Taken,
            Tok::Same,
        ),
        (From::SetAside, Op::Claim, "skipped", S::SetAside, Tok::Same),
        (
            From::SetAside,
            Op::Renew,
            "lease_lost",
            S::SetAside,
            Tok::Same,
        ),
        (
            From::SetAside,
            Op::Ack,
            "lease_lost",
            S::SetAside,
            Tok::Same,
        ),
        (
            From::SetAside,
            Op::Release,
            "lease_lost",
            S::SetAside,
            Tok::Same,
        ),
        (From::SetAside, Op::SetAside, "ok", S::SetAside, Tok::Same),
        (From::SetAside, Op::Expire, "ok", S::SetAside, Tok::Same),
    ];

    for &(from, op, want_code, want_status, want_tok) in table {
        let cell = format!("{from:?} x {op:?}");
        let h = Home::new();
        h.publish("p", PageType::Options, options_data());
        let id = h.message("p", 1, true);

        // Bring the answer to `from`; `op_token` is the token the op uses.
        let foreign = ClaimToken(FOREIGN_TOKEN.into());
        let op_token = match from {
            From::Held => foreign.clone(),
            From::ClaimedMatch | From::ClaimedDiffer | From::Taken | From::TakenOtherToken => {
                let claimed = h.store.claim(&session(SESSION_A), 1, NOW).unwrap();
                let token = claimed[0].token.clone();
                if matches!(from, From::Taken | From::TakenOtherToken) {
                    let r = h.store.ack(&[(id, token.clone())]).unwrap();
                    assert!(r[0].1.is_ok(), "{cell}: setup ack");
                }
                if matches!(from, From::ClaimedMatch | From::Taken) {
                    token
                } else {
                    foreign.clone()
                }
            }
            From::SetAside => {
                h.store.set_aside(&[id], "setup", NOW).unwrap()[0]
                    .1
                    .as_ref()
                    .unwrap();
                foreign.clone()
            }
        };
        let before_token = h.token(id);
        let before_view = h.store.answers_for_page(&pid("p")).unwrap()[0].clone();
        assert_eq!(
            h.lease(id).is_some(),
            before_token.is_some() && h.status(id) == S::Claimed
        );

        let at = NOW + 1_000;
        let got: &'static str = match op {
            Op::Claim => {
                let ids = h.claim_ids(SESSION_A, 10, at);
                if ids.contains(&id) { "ok" } else { "skipped" }
            }
            Op::Renew => one(h.store.renew(&[(id, op_token)], at), id),
            Op::Ack => one(h.store.ack(&[(id, op_token)]), id),
            Op::Release => one(h.store.release(&[(id, op_token)]), id),
            Op::SetAside => one(h.store.set_aside(&[id], "op", at), id),
            Op::Expire => {
                h.store.expire_leases(NOW + LEASE_MS).unwrap();
                "ok"
            }
        };
        assert_eq!(got, want_code, "{cell}: result");
        assert_eq!(h.status(id), want_status, "{cell}: status");

        let after_token = h.token(id);
        match want_tok {
            Tok::Same => assert_eq!(after_token, before_token, "{cell}: token"),
            Tok::Cleared => assert_eq!(after_token, None, "{cell}: token"),
            Tok::Fresh => {
                let t = after_token.expect("a fresh token");
                assert!(is_lower_hex_128(&t), "{cell}: token format");
                assert_ne!(Some(t), before_token, "{cell}: token");
            }
        }
        // Only a claimed answer has a lease.
        assert_eq!(
            h.lease(id).is_some(),
            want_status == S::Claimed,
            "{cell}: lease"
        );

        let after_view = h.store.answers_for_page(&pid("p")).unwrap()[0].clone();
        match (from, op) {
            (From::ClaimedMatch, Op::Renew) => assert_eq!(h.lease(id), Some(at + LEASE_MS)),
            (From::ClaimedMatch, Op::Ack) => assert!(after_view.taken_ms.is_some()),
            (From::Held | From::ClaimedMatch | From::ClaimedDiffer, Op::SetAside) => {
                assert_eq!(after_view.set_aside_ms, Some(at), "{cell}");
                assert_eq!(after_view.set_aside_reason.as_deref(), Some("op"), "{cell}");
            }
            // Every other cell leaves the view's times and reason alone.
            _ if want_status == before_view.status => {
                assert_eq!(after_view, before_view, "{cell}: view");
            }
            _ => {}
        }
    }
}

fn one(result: Result<BatchResult, Error>, id: AnswerId) -> &'static str {
    let items = result.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].0, id);
    code(&items[0].1)
}

#[test]
fn set_aside_answers_are_never_claimed_again() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, true);
    h.store.set_aside(&[id], "not needed", NOW).unwrap();
    assert!(h.claim_ids(SESSION_A, 10, NOW).is_empty());
    h.store.expire_leases(NOW + 10 * LEASE_MS).unwrap();
    assert!(h.claim_ids(SESSION_A, 10, NOW + 10 * LEASE_MS).is_empty());
    let unknown = AnswerId(ulid::Ulid::generate());
    let r = h.store.set_aside(&[unknown, id], "again", NOW).unwrap();
    assert_eq!(code(&r[0].1), "not_found");
    assert_eq!(code(&r[1].1), "ok");
    let view = &h.store.answers_for_page(&pid("p")).unwrap()[0];
    assert_eq!(view.set_aside_reason.as_deref(), Some("not needed"));
    assert_eq!(view.set_aside_ms, Some(NOW));
}

// ---------------------------------------------------------------------------
// Submit

#[test]
fn submit_answer_to_old_version_is_stale() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("p", PageType::Options, options_data());
    let r = h.submit("p", 1, AnswerKind::Answer, options_answer(), None);
    assert!(
        matches!(r, Err(Error::StaleVersion { current: 2 })),
        "{r:?}"
    );
    // A version the page hasn't reached yet is stale too.
    let r = h.submit("p", 3, AnswerKind::Answer, options_answer(), None);
    assert!(
        matches!(r, Err(Error::StaleVersion { current: 2 })),
        "{r:?}"
    );
    assert_eq!(h.answer_count(), 0);
    h.submit("p", 2, AnswerKind::Answer, options_answer(), None)
        .unwrap();
}

#[test]
fn message_to_old_version_is_accepted() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, true);
    let views = h.store.answers_for_page(&pid("p")).unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].id, id);
    assert_eq!(views[0].version, 1);
    assert_eq!(views[0].kind, AnswerKind::Message);
    assert_eq!(views[0].status, AnswerStatus::Held);

    // A comment on an older report version is kept the same way.
    h.publish("r", PageType::Report, fixture("report"));
    h.publish("r", PageType::Report, fixture("report"));
    h.submit(
        "r",
        1,
        AnswerKind::Comment,
        json!({"text": "fix"}),
        Some(anchor()),
    )
    .unwrap();
    assert_eq!(h.store.answers_for_page(&pid("r")).unwrap()[0].version, 1);
}

#[test]
fn message_to_pruned_version_is_version_gone() {
    let h = Home::new();
    for _ in 0..11 {
        h.publish("p", PageType::Options, options_data());
        h.publish("r", PageType::Report, fixture("report"));
    }
    // Versions 2 to 11 are kept; 1 was pruned.
    let r = h.submit("p", 1, AnswerKind::Message, json!({"text": "hi"}), None);
    assert!(matches!(r, Err(Error::VersionGone)), "{r:?}");
    let r = h.submit(
        "r",
        1,
        AnswerKind::Comment,
        json!({"text": "hi"}),
        Some(anchor()),
    );
    assert!(matches!(r, Err(Error::VersionGone)), "{r:?}");
    assert_eq!(h.answer_count(), 0);
    h.submit("p", 2, AnswerKind::Message, json!({"text": "hi"}), None)
        .unwrap();
    // A message to a version the page hasn't reached is refused as stale.
    let r = h.submit("p", 12, AnswerKind::Message, json!({"text": "hi"}), None);
    assert!(
        matches!(r, Err(Error::StaleVersion { current: 11 })),
        "{r:?}"
    );
}

#[test]
fn submit_to_unknown_page_is_not_found() {
    let h = Home::new();
    let r = h.submit("nope", 1, AnswerKind::Message, json!({"text": "hi"}), None);
    assert!(matches!(r, Err(Error::NotFound)), "{r:?}");
}

#[test]
fn resubmit_identical_returns_same_id_even_after_republish() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let first = h
        .submit_with(
            "p",
            1,
            AnswerKind::Answer,
            "c1",
            options_answer(),
            None,
            true,
        )
        .unwrap();
    h.publish("p", PageType::Options, options_data());
    let again = h
        .submit_with(
            "p",
            1,
            AnswerKind::Answer,
            "c1",
            options_answer(),
            None,
            true,
        )
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(h.answer_count(), 1);

    // The same for a comment with its anchor; key order doesn't matter.
    h.publish("r", PageType::Report, fixture("report"));
    let c = h
        .submit_with(
            "r",
            1,
            AnswerKind::Comment,
            "c1",
            json!({"text": "x"}),
            Some(anchor()),
            true,
        )
        .unwrap();
    let reordered: Value =
        serde_json::from_str(r#"{"quote": "Hello", "end": 5, "start": 0}"#).unwrap();
    let c2 = h
        .submit_with(
            "r",
            1,
            AnswerKind::Comment,
            "c1",
            json!({"text": "x"}),
            Some(reordered),
            true,
        )
        .unwrap();
    assert_eq!(c, c2);
}

#[test]
fn submit_while_rewriting_is_refused_in_order() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("p", PageType::Options, options_data());
    let submit = |version, client_id: &str, data: Value, person| {
        h.submit_with(
            "p",
            version,
            AnswerKind::Answer,
            client_id,
            data,
            None,
            person,
        )
    };
    let stored = submit(2, "before", options_answer(), true).unwrap();
    h.rewriting("p", json!(true));

    // A new Submit is refused, whoever made it, and before its shape is read.
    for person in [true, false] {
        let r = submit(2, "new", options_answer(), person);
        assert_eq!(code(&r), "page_rewriting", "{r:?}");
        let r = submit(2, "new", json!({"nope": 1}), person);
        assert_eq!(code(&r), "page_rewriting", "{r:?}");
    }
    // The client id, the size and the version are checked first.
    let again = submit(2, "before", options_answer(), true).unwrap();
    assert_eq!(again, stored);
    let r = submit(2, "before", json!({"answers": {"q1": "b"}}), true);
    assert_eq!(code(&r), "client_id_reused", "{r:?}");
    let big = json!({"answers": {"q1": "a"}, "note": "n".repeat(32 * 1024)});
    assert_too_large(submit(2, "new", big, true), "bytes");
    let r = submit(1, "new", options_answer(), true);
    assert!(
        matches!(r, Err(Error::StaleVersion { current: 2 })),
        "{r:?}"
    );
    assert_eq!(h.answer_count(), 1);

    // The rewrite dropped, the refused Submit goes through as it was sent.
    h.rewriting("p", Value::Null);
    submit(2, "new", options_answer(), true).unwrap();
    assert_eq!(h.answer_count(), 2);
    // Dropped with `false`, too.
    h.rewriting("p", json!(false));
    submit(2, "newer", options_answer(), true).unwrap();
    assert_eq!(h.answer_count(), 3);
}

#[test]
fn comments_and_messages_pass_while_rewriting() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.rewriting("p", json!(true));
    let on_question = json!({"item": {"kind": "question", "id": "q1"}, "quote": "Pick One"});
    let comment = h
        .submit(
            "p",
            1,
            AnswerKind::Comment,
            json!({"text": "hm"}),
            Some(on_question),
        )
        .unwrap();
    let message = h.message("p", 1, true);
    assert_eq!(h.claim_ids(SESSION_A, 10, NOW), [comment, message]);
}

#[test]
fn resubmit_different_payload_is_client_id_reused() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("r", PageType::Report, fixture("report"));
    h.submit_with(
        "p",
        1,
        AnswerKind::Answer,
        "c1",
        options_answer(),
        None,
        true,
    )
    .unwrap();
    h.submit_with(
        "r",
        1,
        AnswerKind::Comment,
        "c1",
        json!({"text": "x"}),
        Some(anchor()),
        true,
    )
    .unwrap();

    let reused = |r: Result<AnswerId, Error>| {
        assert!(matches!(r, Err(Error::ClientIdReused)), "{r:?}");
    };
    // Different data.
    reused(h.submit_with(
        "p",
        1,
        AnswerKind::Answer,
        "c1",
        json!({"answers": {"q1": "b"}}),
        None,
        true,
    ));
    // Different kind.
    reused(h.submit_with(
        "p",
        1,
        AnswerKind::Message,
        "c1",
        json!({"text": "x"}),
        None,
        true,
    ));
    // Different version, after a republish.
    h.publish("p", PageType::Options, options_data());
    reused(h.submit_with(
        "p",
        2,
        AnswerKind::Answer,
        "c1",
        options_answer(),
        None,
        true,
    ));
    // Different anchor.
    reused(h.submit_with(
        "r",
        1,
        AnswerKind::Comment,
        "c1",
        json!({"text": "x"}),
        Some(json!({"start": 0, "end": 4, "quote": "Hell"})),
        true,
    ));
    assert_eq!(h.answer_count(), 2);

    // A client id is scoped to its page.
    h.publish("q", PageType::Options, options_data());
    h.submit_with(
        "q",
        1,
        AnswerKind::Answer,
        "c1",
        options_answer(),
        None,
        true,
    )
    .unwrap();
}

/// A browser (person-made) and an agent (socket) submit can't share a
/// client id on one page, even with the same payload.
#[test]
fn same_client_id_from_other_channel_is_client_id_reused() {
    let h = Home::new();
    h.publish("p", PageType::Checks, json!({}));
    let send = |client: &str, person: bool| {
        h.submit_with(
            "p",
            1,
            AnswerKind::Message,
            client,
            json!({"text": "hello"}),
            None,
            person,
        )
    };
    let by_person = send("c1", true).unwrap();
    let by_agent = send("c2", false).unwrap();
    for (client, person) in [("c1", false), ("c2", true)] {
        let r = send(client, person);
        assert!(matches!(r, Err(Error::ClientIdReused)), "{client}: {r:?}");
    }
    // The same channel still gets its id back.
    assert_eq!(send("c1", true).unwrap(), by_person);
    assert_eq!(send("c2", false).unwrap(), by_agent);
    assert_eq!(h.answer_count(), 2);
}

#[test]
fn rejects_empty_client_id() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    assert_invalid(
        h.submit_with("p", 1, AnswerKind::Answer, "", options_answer(), None, true),
        "client_id",
    );
    assert_invalid(
        h.submit_with(
            "p",
            1,
            AnswerKind::Answer,
            &"x".repeat(129),
            options_answer(),
            None,
            true,
        ),
        "client_id",
    );
}

#[test]
fn message_over_4000_chars_rejected() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("r", PageType::Report, fixture("report"));
    let long = "x".repeat(4001);
    assert_too_large(
        h.submit("p", 1, AnswerKind::Message, json!({"text": long}), None),
        "chars",
    );
    assert_too_large(
        h.submit(
            "r",
            1,
            AnswerKind::Comment,
            json!({"text": long}),
            Some(anchor()),
        ),
        "chars",
    );
    assert_eq!(h.answer_count(), 0);
    // The limit counts characters, not bytes.
    assert_too_large(
        h.submit(
            "p",
            1,
            AnswerKind::Message,
            json!({"text": "é".repeat(4001)}),
            None,
        ),
        "chars",
    );
    h.submit(
        "p",
        1,
        AnswerKind::Message,
        json!({"text": "é".repeat(4000)}),
        None,
    )
    .unwrap();
    h.submit(
        "r",
        1,
        AnswerKind::Comment,
        json!({"text": "x".repeat(4000)}),
        Some(anchor()),
    )
    .unwrap();
}

#[test]
fn comment_quote_over_500_chars_rejected() {
    let h = Home::new();
    h.publish("r", PageType::Report, fixture("report"));
    let quote = "q".repeat(501);
    assert_too_large(
        h.submit(
            "r",
            1,
            AnswerKind::Comment,
            json!({"text": "x"}),
            Some(json!({"start": 0, "end": 501, "quote": quote})),
        ),
        "chars",
    );
    assert_eq!(h.answer_count(), 0);
    h.submit(
        "r",
        1,
        AnswerKind::Comment,
        json!({"text": "x"}),
        Some(json!({"start": 0, "end": 500, "quote": "q".repeat(500)})),
    )
    .unwrap();
}

#[test]
fn comment_offsets_beyond_report_are_accepted() {
    let h = Home::new();
    h.publish("r", PageType::Report, fixture("report"));
    let comment = |a: Value| h.submit("r", 1, AnswerKind::Comment, json!({"text": "x"}), Some(a));
    // Offsets are hints: far past the report's text, or empty there, is fine.
    comment(json!({"start": 100_000, "end": 200_000, "quote": "Hello"})).unwrap();
    comment(json!({"start": 100_000, "end": 100_000, "quote": "Hello"})).unwrap();
    assert_eq!(h.answer_count(), 2);
    // Only `start <= end` is checked.
    assert_invalid(
        comment(json!({"start": 200_001, "end": 200_000, "quote": "Hello"})),
        "anchor.end",
    );
    assert_eq!(h.answer_count(), 2);
}

#[test]
fn comment_anchor_shape_is_checked() {
    let h = Home::new();
    h.publish("r", PageType::Report, fixture("report"));
    let comment = |a: Option<Value>| h.submit("r", 1, AnswerKind::Comment, json!({"text": "x"}), a);
    assert_invalid(comment(None), "anchor");
    assert_invalid(comment(Some(json!([0, 5, "Hello"]))), "anchor");
    assert_invalid(comment(Some(json!({"start": 0, "end": 5}))), "anchor.quote");
    assert_invalid(
        comment(Some(json!({"start": -1, "end": 5, "quote": ""}))),
        "anchor.start",
    );
    assert_invalid(
        comment(Some(json!({"start": 0, "end": 5, "quote": "", "x": 1}))),
        "anchor.x",
    );
    assert_invalid(
        comment(Some(json!({"start": 6, "end": 5, "quote": ""}))),
        "anchor.end",
    );
    // Only a comment carries an anchor.
    h.publish("p", PageType::Options, options_data());
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Message,
            json!({"text": "x"}),
            Some(anchor()),
        ),
        "anchor",
    );
    assert_invalid(
        h.submit("p", 1, AnswerKind::Answer, options_answer(), Some(anchor())),
        "anchor",
    );
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Message,
            json!({"text": "x", "more": 1}),
            None,
        ),
        "more",
    );
    assert_invalid(
        h.submit("p", 1, AnswerKind::Message, json!({}), None),
        "text",
    );
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn answer_over_32_kib_rejected() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let big = json!({"answers": {"q1": "a"}, "note": "n".repeat(32 * 1024)});
    assert_too_large(
        h.submit("p", 1, AnswerKind::Answer, big.clone(), None),
        "bytes",
    );
    assert_eq!(h.answer_count(), 0);

    // Size is checked before the version: a big answer to an old version is
    // TooLarge, not StaleVersion.
    h.publish("p", PageType::Options, options_data());
    assert_too_large(h.submit("p", 1, AnswerKind::Answer, big, None), "bytes");

    // Depth and node limits apply to answer data too.
    let mut deep = json!(1);
    for _ in 0..40 {
        deep = Value::Array(vec![deep]);
    }
    assert_too_large(
        h.submit(
            "p",
            2,
            AnswerKind::Answer,
            json!({"answers": {}, "note": deep}),
            None,
        ),
        "depth",
    );

    // Just under the limit is fine.
    let fits = json!({"answers": {"q1": "a"}, "note": "n".repeat(32 * 1024 - 40)});
    assert!(fits.to_string().len() <= 32 * 1024);
    h.submit("p", 2, AnswerKind::Answer, fits, None).unwrap();
}

#[test]
fn answer_ids_must_exist_in_current_version() {
    let h = Home::new();
    h.publish("p", PageType::Options, fixture("options"));
    let answer = |data: Value| h.submit("p", 1, AnswerKind::Answer, data, None);
    // Unknown question id.
    assert_invalid(
        answer(json!({"answers": {"secrets": "library", "order": "after", "zzz": "x"}})),
        "answers[\"zzz\"]",
    );
    // Unknown option id.
    assert_invalid(
        answer(json!({"answers": {"secrets": "nope", "order": "after"}})),
        "answers[\"secrets\"]",
    );
    // `other` names an unknown question.
    assert_invalid(
        answer(json!({"answers": {"secrets": "library", "order": "after"}, "other": {"zzz": "t"}})),
        "other[\"zzz\"]",
    );
    answer(json!({"answers": {"secrets": "library", "order": "after"}})).unwrap();

    // A question removed in version 2 is unknown there.
    h.publish(
        "p",
        PageType::Options,
        json!({"questions": [{"id": "order", "title": "Order", "options": [{"id": "after", "name": "After"}]}]}),
    );
    assert_invalid(
        h.submit(
            "p",
            2,
            AnswerKind::Answer,
            json!({"answers": {"secrets": "library", "order": "after"}}),
            None,
        ),
        "answers[\"secrets\"]",
    );

    h.publish("d", PageType::Decisions, fixture("decisions"));
    assert_invalid(
        h.submit(
            "d",
            1,
            AnswerKind::Answer,
            json!({"decisions": {"nope": {"choice": "Approve"}}}),
            None,
        ),
        "decisions[\"nope\"]",
    );

    h.publish("dr", PageType::Draft, fixture("draft"));
    let picks = first_picks(&fixture("draft"));
    assert_invalid(
        h.submit(
            "dr",
            1,
            AnswerKind::Answer,
            json!({"answers": picks, "drafts": {"nope": {"verdict": "skip", "edited": false}}}),
            None,
        ),
        "drafts[\"nope\"]",
    );
    h.submit(
        "dr",
        1,
        AnswerKind::Answer,
        json!({"answers": picks, "drafts": {"pr": {"verdict": "change", "edited": true, "text": "t", "note": "n"}}}),
        None,
    )
    .unwrap();

    h.publish("pl", PageType::Plan, fixture("plan"));
    let mut answers = first_picks(&fixture("plan"));
    answers["nope"] = json!("x");
    assert_invalid(
        h.submit(
            "pl",
            1,
            AnswerKind::Answer,
            json!({"answers": answers, "verdict": "approve"}),
            None,
        ),
        "answers[\"nope\"]",
    );
    assert_eq!(h.answer_count(), 2);
}

#[test]
fn rejects_payload_that_does_not_match_type() {
    let h = Home::new();
    h.publish("d", PageType::Decisions, fixture("decisions"));
    let answer = |data: Value| h.submit("d", 1, AnswerKind::Answer, data, None);
    assert_invalid(answer(json!({})), "decisions");
    assert_invalid(answer(json!({"answers": {"q1": "a"}})), "answers");
    assert_invalid(answer(json!([])), "data");
    assert_invalid(answer(json!({"decisions": []})), "decisions");
    assert_invalid(
        answer(json!({"decisions": {"delete-pvc": "Approve"}})),
        "decisions[\"delete-pvc\"]",
    );
    assert_invalid(
        answer(json!({"decisions": {"delete-pvc": {"choice": 1}}})),
        "decisions[\"delete-pvc\"].choice",
    );

    h.publish("p", PageType::Options, options_data());
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Answer,
            json!({"answers": {"q1": 1}}),
            None,
        ),
        "answers[\"q1\"]",
    );
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Answer,
            json!({"answers": {"q1": "a"}, "verdict": "approve"}),
            None,
        ),
        "verdict",
    );
    assert_invalid(
        h.submit("p", 1, AnswerKind::Message, json!({"text": 5}), None),
        "text",
    );
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn rejects_verdict_outside_allowed_values() {
    let h = Home::new();
    let plan = fixture("plan");
    h.publish("pl", PageType::Plan, plan.clone());
    let answers = first_picks(&plan);
    let plan_answer = |verdict: Value| {
        h.submit(
            "pl",
            1,
            AnswerKind::Answer,
            json!({"answers": answers, "verdict": verdict}),
            None,
        )
    };
    assert_invalid(plan_answer(json!("maybe")), "verdict");
    assert_invalid(plan_answer(json!("skip")), "verdict");
    assert_invalid(plan_answer(json!({"approve": null})), "verdict");
    plan_answer(json!("changes")).unwrap();

    let draft = fixture("draft");
    h.publish("dr", PageType::Draft, draft.clone());
    let picks = first_picks(&draft);
    let draft_answer = |verdict: &str| {
        h.submit(
            "dr",
            1,
            AnswerKind::Answer,
            json!({"answers": picks, "drafts": {"pr": {"verdict": verdict, "edited": false}}}),
            None,
        )
    };
    assert_invalid(draft_answer("approved"), "drafts[\"pr\"].verdict");
    assert_invalid(draft_answer("changes"), "drafts[\"pr\"].verdict");
    draft_answer("skip").unwrap();
    assert_eq!(h.answer_count(), 2);
}

#[test]
fn decision_choice_must_be_listed() {
    let h = Home::new();
    h.publish("d", PageType::Decisions, fixture("decisions"));
    let all = |choice: &str| {
        json!({"decisions": {
            "delete-pvc": {"choice": choice},
            "evidence": {"choice": "Approve"},
            "split": {"choice": "Reject", "note": "later"},
        }})
    };
    assert_invalid(
        h.submit("d", 1, AnswerKind::Answer, all("Maybe"), None),
        "decisions[\"delete-pvc\"].choice",
    );
    assert_invalid(
        h.submit("d", 1, AnswerKind::Answer, all("approve"), None),
        "decisions[\"delete-pvc\"].choice",
    );
    h.submit("d", 1, AnswerKind::Answer, all("Reject"), None)
        .unwrap();

    // Plain choices replace the defaults.
    h.publish(
        "c",
        PageType::Decisions,
        json!({"confirmOnly": true, "asks": [
            {"id": "x", "name": "X", "change": "c", "choices": ["Ship", "Hold"]}]}),
    );
    assert_invalid(
        h.submit(
            "c",
            1,
            AnswerKind::Answer,
            json!({"decisions": {"x": {"choice": "Approve"}}}),
            None,
        ),
        "decisions[\"x\"].choice",
    );
    h.submit(
        "c",
        1,
        AnswerKind::Answer,
        json!({"decisions": {"x": {"choice": "Hold"}}}),
        None,
    )
    .unwrap();
}

#[test]
fn each_kind_of_ask_takes_its_own_choices() {
    let h = Home::new();
    let mut data = json!({"allowPartial": true, "asks": [
        {"id": "yes-no", "name": "A", "change": "c", "reason": "r", "ifRejected": "n"},
        {"id": "named", "name": "B", "change": "c", "choices": [
            {"name": "Ship It", "effect": "It goes out today."},
            {"name": "Hold It", "effect": "It waits for Friday."}]}
    ]});
    h.publish("d", PageType::Decisions, data.clone());
    // One from before `ifRejected`, which a publish no longer takes.
    let older = json!({"id": "older", "name": "C", "change": "c", "reason": "r"});
    data["asks"].as_array_mut().unwrap().push(older);
    h.store_data("d", &data);

    for (ask, offered) in [
        ("yes-no", &["Approve", "Reject"][..]),
        ("older", &["Approve", "Reject", "Defer"]),
        ("named", &["Ship It"]),
    ] {
        for choice in [
            "Approve",
            "Reject",
            "Defer",
            "Ship It",
            "It goes out today.",
        ] {
            let answer = json!({"decisions": {ask: {"choice": choice}}});
            let result = h.submit("d", 1, AnswerKind::Answer, answer, None);
            if offered.contains(&choice) {
                result.unwrap_or_else(|e| panic!("{ask} takes {choice}: {e:?}"));
            } else {
                assert_invalid(result, &format!("decisions[{ask:?}].choice"));
            }
        }
    }
}

#[test]
fn other_refused_when_question_disallows_it() {
    let h = Home::new();
    h.publish(
        "p",
        PageType::Options,
        json!({"questions": [
            {"id": "closed", "title": "C", "other": false, "options": [{"id": "a", "name": "A"}]},
            {"id": "open", "title": "O", "options": [{"id": "a", "name": "A"}]},
        ]}),
    );
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Answer,
            json!({"answers": {"closed": "a", "open": "a"}, "other": {"closed": "mine"}}),
            None,
        ),
        "other[\"closed\"]",
    );
    // `other` defaults to allowed, and Other text alone answers a question.
    h.submit(
        "p",
        1,
        AnswerKind::Answer,
        json!({"answers": {"closed": "a"}, "other": {"open": "mine"}, "note": "n"}),
        None,
    )
    .unwrap();
    // Plan questions follow the same rule.
    h.publish(
        "pl",
        PageType::Plan,
        json!({"sections": [], "questions": [{"id": "q", "title": "Q", "other": false, "options": [{"id": "a", "name": "A"}]}]}),
    );
    assert_invalid(
        h.submit(
            "pl",
            1,
            AnswerKind::Answer,
            json!({"answers": {"q": "a"}, "other": {"q": "x"}, "verdict": "approve"}),
            None,
        ),
        "other[\"q\"]",
    );
}

#[test]
fn unanswered_required_question_refused_unless_allow_partial() {
    let h = Home::new();
    h.publish(
        "p",
        PageType::Options,
        json!({"questions": [
            {"id": "must", "title": "M", "options": [{"id": "a", "name": "A"}]},
            {"id": "may", "title": "O", "optional": true, "options": [{"id": "a", "name": "A"}]},
        ]}),
    );
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Answer,
            json!({"answers": {"may": "a"}}),
            None,
        ),
        "answers[\"must\"]",
    );
    h.submit(
        "p",
        1,
        AnswerKind::Answer,
        json!({"answers": {"must": "a"}}),
        None,
    )
    .unwrap();

    // Every ask must be decided...
    h.publish("d", PageType::Decisions, fixture("decisions"));
    let some = json!({"decisions": {"delete-pvc": {"choice": "Approve"}}});
    assert_invalid(
        h.submit("d", 1, AnswerKind::Answer, some.clone(), None),
        "decisions[\"evidence\"]",
    );
    // ...unless the page sets allowPartial.
    let mut partial = fixture("decisions");
    partial["allowPartial"] = json!(true);
    h.publish("dp", PageType::Decisions, partial);
    h.submit("dp", 1, AnswerKind::Answer, some, None).unwrap();
    h.submit("dp", 1, AnswerKind::Answer, json!({"decisions": {}}), None)
        .unwrap();

    // Plan and draft questions are required too.
    h.publish(
        "pl",
        PageType::Plan,
        json!({"sections": [], "questions": [{"id": "q", "title": "Q", "options": [{"id": "a", "name": "A"}]}]}),
    );
    assert_invalid(
        h.submit(
            "pl",
            1,
            AnswerKind::Answer,
            json!({"answers": {}, "verdict": "approve"}),
            None,
        ),
        "answers[\"q\"]",
    );
    h.publish("dr", PageType::Draft, fixture("draft"));
    let qid = fixture("draft")["questions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_invalid(
        h.submit("dr", 1, AnswerKind::Answer, json!({"drafts": {}}), None),
        &format!("answers[{qid:?}]"),
    );
}

#[test]
fn comment_kind_accepted_on_every_page_type() {
    let h = Home::new();
    for &page_type in PageType::ALL {
        let page = page_type.as_str();
        let mut data = fixture(page);
        data["summary"] = json!("Hello there.");
        h.publish(page, page_type, data);
        h.comment(
            page,
            1,
            json!({"item": {"kind": "summary"}, "quote": "Hello"}),
        )
        .unwrap();
        let stored = h.answer_count();
        let without_item = h.comment(page, 1, anchor());
        if page_type == PageType::Report {
            without_item.unwrap();
        } else {
            assert_invalid(without_item, "anchor.item");
            assert_eq!(h.answer_count(), stored);
        }
    }
}

#[test]
fn answer_kind_to_checks_page_is_refused() {
    let h = Home::new();
    h.publish("c", PageType::Checks, fixture("checks"));
    h.publish("w", PageType::Work, fixture("work"));
    h.publish("r", PageType::Report, fixture("report"));
    for page in ["c", "w", "r"] {
        assert_invalid(
            h.submit(page, 1, AnswerKind::Answer, options_answer(), None),
            "kind",
        );
    }
    assert_eq!(h.answer_count(), 0);
    // A message is accepted on any page type.
    for page in ["c", "w", "r"] {
        h.message(page, 1, true);
    }
}

#[test]
fn made_ms_is_set_by_the_service() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    h.message("p", 1, false);
    let view = &h.store.answers_for_page(&pid("p")).unwrap()[0];
    assert!(
        view.made_ms >= before,
        "made_ms comes from the service clock"
    );
    assert!(!view.made_by_person);
}

// ---------------------------------------------------------------------------
// Claims

#[test]
fn claim_orders_by_seq() {
    let h = Home::new();
    h.publish("p1", PageType::Options, options_data());
    h.publish("p2", PageType::Options, options_data());
    h.publish_full("pb", PageType::Options, options_data(), None, SESSION_B);
    let mut mine = Vec::new();
    for page in ["p2", "p1", "p2", "pb", "p1", "p2"] {
        let id = h.message(page, 1, true);
        if page != "pb" {
            mine.push(id);
        }
    }

    let first = h.store.claim(&session(SESSION_A), 2, NOW).unwrap();
    assert_eq!(first.iter().map(|c| c.id).collect::<Vec<_>>(), mine[..2]);
    let rest = h.store.claim(&session(SESSION_A), 10, NOW).unwrap();
    assert_eq!(rest.iter().map(|c| c.id).collect::<Vec<_>>(), mine[2..]);
    assert!(h.claim_ids(SESSION_A, 10, NOW).is_empty());
    assert!(h.claim_ids(SESSION_A, 0, NOW).is_empty());

    // Each row has its own well-formed token and a 30 s lease.
    let mut tokens: Vec<String> = first
        .iter()
        .chain(&rest)
        .map(|c| c.token.0.clone())
        .collect();
    assert!(tokens.iter().all(|t| is_lower_hex_128(t)), "{tokens:?}");
    tokens.sort();
    tokens.dedup();
    assert_eq!(tokens.len(), mine.len());
    for c in first.iter().chain(&rest) {
        assert_eq!(h.lease(c.id), Some(NOW + LEASE_MS));
        assert_eq!(c.page.as_str().chars().next(), Some('p'));
        assert_eq!(c.kind, AnswerKind::Message);
        assert_eq!(c.data, json!({"text": "hello"}));
        assert!(c.made_by_person);
    }

    // Session B sees only its own page.
    let b = h.store.claim(&session(SESSION_B), 10, NOW).unwrap();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].page, pid("pb"));
}

#[test]
fn late_ack_after_reclaim_is_refused() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, true);
    let old = h.claim_tokens(SESSION_A, NOW);
    assert_eq!(h.store.expire_leases(NOW + LEASE_MS).unwrap(), 1);
    let new = h.claim_tokens(SESSION_A, NOW + LEASE_MS + 1);
    assert_eq!(new[0].0, id);
    assert_ne!(new[0].1, old[0].1);

    let r = h.store.ack(&old).unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
    let r = h.store.renew(&old, NOW + LEASE_MS + 2).unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
    assert_eq!(h.status(id), AnswerStatus::Claimed);
    assert_eq!(h.token(id).as_deref(), Some(new[0].1.0.as_str()));

    let r = h.store.ack(&new).unwrap();
    assert_eq!(code(&r[0].1), "ok");
    assert_eq!(h.status(id), AnswerStatus::Taken);
    // Once taken, the old claimer's late ack is still refused.
    let r = h.store.ack(&old).unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
}

#[test]
fn stale_release_does_not_free_new_claim() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, true);
    let old = h.claim_tokens(SESSION_A, NOW);
    h.store.expire_leases(NOW + LEASE_MS).unwrap();
    let new = h.claim_tokens(SESSION_A, NOW + LEASE_MS);

    let r = h.store.release(&old).unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
    assert_eq!(h.status(id), AnswerStatus::Claimed);
    assert!(h.claim_ids(SESSION_A, 10, NOW + LEASE_MS).is_empty());
    assert_eq!(code(&h.store.ack(&new).unwrap()[0].1), "ok");
}

#[test]
fn renew_extends_lease() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, true);
    let claim = h.claim_tokens(SESSION_A, NOW);
    let r = h.store.renew(&claim, NOW + 20_000).unwrap();
    assert_eq!(code(&r[0].1), "ok");
    assert_eq!(h.lease(id), Some(NOW + 20_000 + LEASE_MS));

    // The original lease end passes without effect.
    assert_eq!(h.store.expire_leases(NOW + LEASE_MS).unwrap(), 0);
    assert_eq!(h.status(id), AnswerStatus::Claimed);
    // The renewed one does not.
    assert_eq!(h.store.expire_leases(NOW + 20_000 + LEASE_MS).unwrap(), 1);
    assert_eq!(h.status(id), AnswerStatus::Held);
}

#[test]
fn expired_lease_returns_to_held() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, true);
    let taken = h.message("p", 1, true);
    let set_aside = h.message("p", 1, true);
    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims[1..2]).unwrap();
    h.store.set_aside(&[set_aside], "r", NOW).unwrap();

    assert_eq!(h.store.expire_leases(NOW + LEASE_MS - 1).unwrap(), 0);
    assert_eq!(h.status(id), AnswerStatus::Claimed);
    assert_eq!(h.store.expire_leases(NOW + LEASE_MS).unwrap(), 1);
    assert_eq!(h.status(id), AnswerStatus::Held);
    assert_eq!(h.token(id), None);
    assert_eq!(h.lease(id), None);
    assert_eq!(h.status(taken), AnswerStatus::Taken);
    assert_eq!(h.status(set_aside), AnswerStatus::SetAside);
    assert_eq!(h.claim_ids(SESSION_A, 10, NOW + LEASE_MS), vec![id]);
}

#[test]
fn sweep_with_nothing_to_expire_takes_no_write_lock() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let claimed = h.message("p", 1, true);
    h.claim_ids(SESSION_A, 1, NOW);
    h.message("p", 1, true);
    // Another connection holds the write lock: a sweep that wanted it would
    // wait out the 5 s busy timeout and fail.
    let other = h.raw();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let started = std::time::Instant::now();
    assert_eq!(h.store.expire_leases(NOW + LEASE_MS - 1).unwrap(), 0);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    other.execute_batch("COMMIT").unwrap();
    assert_eq!(h.status(claimed), AnswerStatus::Claimed);
    assert_eq!(h.store.expire_leases(NOW + LEASE_MS).unwrap(), 1);
}

#[test]
fn batch_ack_with_one_lost_lease_acks_the_rest() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let a1 = h.message("p", 1, true);
    let a2 = h.message("p", 1, true);
    let a3 = h.message("p", 1, true);
    let first = h.claim_tokens(SESSION_A, NOW); // all three
    assert_eq!(first.len(), 3);
    // a2's claim is lost: released by someone with its token, then reclaimed.
    h.store.release(&first[1..2]).unwrap();
    let reclaimed = h.claim_tokens(SESSION_A, NOW + 1);
    assert_eq!(reclaimed[0].0, a2);

    let unknown = AnswerId(ulid::Ulid::generate());
    let mut batch = first.clone();
    batch.push((unknown, ClaimToken(FOREIGN_TOKEN.into())));
    let r = h.store.ack(&batch).unwrap();
    let got: Vec<(AnswerId, &str)> = r.iter().map(|(id, res)| (*id, code(res))).collect();
    assert_eq!(
        got,
        vec![
            (a1, "ok"),
            (a2, "lease_lost"),
            (a3, "ok"),
            (unknown, "not_found")
        ]
    );
    assert_eq!(h.status(a1), AnswerStatus::Taken);
    assert_eq!(h.status(a2), AnswerStatus::Claimed);
    assert_eq!(h.status(a3), AnswerStatus::Taken);

    // Renew and release report per item the same way.
    let r = h
        .store
        .renew(&[first[1].clone(), reclaimed[0].clone()], NOW + 2)
        .unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
    assert_eq!(code(&r[1].1), "ok");
    let r = h
        .store
        .release(&[first[0].clone(), reclaimed[0].clone()])
        .unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
    assert_eq!(code(&r[1].1), "ok");
    assert_eq!(h.status(a2), AnswerStatus::Held);
}

#[test]
fn takeover_repoints_held_answers() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let claimed = h.message("p", 1, true);
    let claimed_late = h.message("p", 1, true);
    let held = h.message("p", 1, true);
    // A claims the first two, then B takes the page over.
    let a_claims = h.store.claim(&session(SESSION_A), 2, NOW).unwrap();
    assert_eq!(
        a_claims.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![claimed, claimed_late]
    );
    h.publish_full("p", PageType::Options, options_data(), None, SESSION_B);

    // Held answers follow the page at once; claimed ones stay A's claims.
    assert_eq!(h.store.held_count(&session(SESSION_A)).unwrap(), 0);
    assert_eq!(h.store.held_count(&session(SESSION_B)).unwrap(), 1);
    assert!(h.claim_ids(SESSION_A, 10, NOW + 1).is_empty());
    assert_eq!(h.claim_ids(SESSION_B, 10, NOW + 1), vec![held]);

    // A's ack with its token still takes the first claimed answer.
    let r = h
        .store
        .ack(&[(claimed, a_claims[0].token.clone())])
        .unwrap();
    assert_eq!(code(&r[0].1), "ok");
    assert_eq!(h.status(claimed), AnswerStatus::Taken);

    // The other one's lease runs out: it returns to Held under B.
    h.store.expire_leases(NOW + LEASE_MS).unwrap();
    assert_eq!(h.status(claimed_late), AnswerStatus::Held);
    assert!(h.claim_ids(SESSION_A, 10, NOW + LEASE_MS).is_empty());
    let b = h
        .store
        .claim(&session(SESSION_B), 10, NOW + LEASE_MS)
        .unwrap();
    assert_eq!(
        b.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![claimed_late]
    );
    // A's old token no longer works; B's does.
    let r = h
        .store
        .ack(&[(claimed_late, a_claims[1].token.clone())])
        .unwrap();
    assert_eq!(code(&r[0].1), "lease_lost");
    let r = h.store.ack(&[(claimed_late, b[0].token.clone())]).unwrap();
    assert_eq!(code(&r[0].1), "ok");
}

// ---------------------------------------------------------------------------
// The unattended claim filter (an authorization gate)

/// The setting is turned on at `ON`, and the `ok` page is stopped at
/// `STOPPED`; answers are made at chosen times around them.
const ON: i64 = 2_000;
const STOPPED: i64 = 3_000;

#[test]
fn open_run_filters_claim_to_confirmed_person_made_answers() {
    let h = Home::new();
    // `ok` is requested at its current version and stopped at STOPPED.
    h.publish_requested("ok", SESSION_A);
    h.publish_requested("ok", SESSION_A);
    h.stop("ok", STOPPED);
    // `nostop` is requested and never stopped.
    h.publish_requested("nostop", SESSION_A);
    // `old` was requested at version 1, then republished without it.
    h.publish_requested("old", SESSION_A);
    h.publish("old", PageType::Options, options_data());
    // `plain` never was.
    h.publish("plain", PageType::Options, options_data());

    let at = |page: &str, version: u32, ms: i64, person: bool| {
        let id = h.message(page, version, person);
        h.set_made_ms(id, ms);
        id
    };
    let pass_ok = at("ok", 2, STOPPED + 1, true);
    let pass_nostop = at("nostop", 1, ON + 1, true);
    let blocked = [
        // On version 1 after version 2 was published: not the current,
        // requested version when it was made (branch review, 12/4/2026).
        at("ok", 1, STOPPED + 5, true),
        at("ok", 2, STOPPED + 2, false),   // agent-made
        at("ok", 2, ON - 1, true),         // before turn-on
        at("ok", 2, ON, true),             // at turn-on, not after
        at("ok", 2, ON + 1, true),         // after turn-on, before Stop
        at("ok", 2, STOPPED, true),        // at Stop, not after
        at("nostop", 1, ON, true),         // at turn-on
        at("nostop", 1, ON + 9, false),    // agent-made
        at("old", 2, STOPPED + 1, true),   // current version not requested
        at("old", 1, STOPPED + 1, true),   // nor on the requested version
        at("plain", 1, STOPPED + 1, true), // never requested
    ];
    // A person's Answer-kind answer passes the same way.
    let pass_answer = h
        .submit("ok", 2, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    h.set_made_ms(pass_answer, STOPPED + 10);
    // Another session's answers are never this session's to take.
    h.publish_requested("theirs", SESSION_B);
    let theirs = at("theirs", 1, STOPPED + 1, true);

    h.open_run(SESSION_A);
    // Before the setting was ever turned on, nothing passes.
    assert!(h.claim_ids(SESSION_A, 100, NOW).is_empty());
    h.store.set_unattended(true, ON).unwrap();

    // A small max still reaches past the blocked answers.
    let first = h.claim_ids(SESSION_A, 1, NOW);
    assert_eq!(first, vec![pass_ok]);
    let rest = h.claim_ids(SESSION_A, 100, NOW);
    assert_eq!(rest, vec![pass_nostop, pass_answer]);
    assert!(h.claim_ids(SESSION_A, 100, NOW).is_empty());

    // Everything else stays Held, untouched.
    for id in blocked {
        assert_eq!(h.status(id), AnswerStatus::Held, "{id}");
        assert_eq!(h.token(id), None);
    }
    assert_eq!(
        h.store.held_count(&session(SESSION_A)).unwrap(),
        blocked.len()
    );

    // B has no open run, so its claim is not filtered; A's run doesn't reach it.
    assert_eq!(h.claim_ids(SESSION_B, 100, NOW), vec![theirs]);

    // A run that has ended no longer filters.
    h.raw()
        .execute("UPDATE runs SET ended_ms = 1, outcome = 'done'", [])
        .unwrap();
    let mut all = h.claim_ids(SESSION_A, 100, NOW);
    all.sort();
    let mut want = blocked.to_vec();
    want.sort();
    assert_eq!(all, want);
}

#[test]
fn filter_ignores_setting_turned_off_mid_run() {
    let h = Home::new();
    h.publish_requested("p", SESSION_A);
    h.store.set_unattended(true, ON).unwrap();
    let before_off = h.message("p", 1, true);
    h.set_made_ms(before_off, ON + 1);
    h.open_run(SESSION_A);
    h.store.set_unattended(false, ON + 10).unwrap();

    assert_eq!(h.claim_ids(SESSION_A, 10, NOW), vec![before_off]);
    // The filter reads only the on time, so an answer made after the
    // turn-off passes too; the setting decides only whether runs start.
    let after_off = h.message("p", 1, true);
    h.set_made_ms(after_off, ON + 20);
    assert_eq!(h.claim_ids(SESSION_A, 10, NOW), vec![after_off]);
}

#[test]
fn open_run_of_other_session_does_not_filter() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let id = h.message("p", 1, false);
    h.open_run(SESSION_B);
    assert_eq!(h.claim_ids(SESSION_A, 10, NOW), vec![id]);
}

#[test]
fn close_open_runs_lifts_the_filter() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let agent = h.message("p", 1, false);
    let person = h.message("p", 1, true);
    h.open_run(SESSION_A);
    h.open_run(SESSION_B);
    assert!(h.claim_ids(SESSION_A, 10, NOW).is_empty());

    assert_eq!(h.store.close_open_runs(NOW).unwrap(), 2);
    let runs: Vec<(Option<i64>, Option<String>)> = h
        .raw()
        .prepare("SELECT ended_ms, outcome FROM runs")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(runs, vec![(Some(NOW), Some("service-restarted".into())); 2]);
    assert_eq!(h.claim_ids(SESSION_A, 10, NOW), vec![agent, person]);

    // Closed runs are left alone the next time.
    assert_eq!(h.store.close_open_runs(NOW + 5).unwrap(), 0);
    let ended: Option<i64> = h
        .raw()
        .query_row("SELECT max(ended_ms) FROM runs", [], |r| r.get(0))
        .optional()
        .unwrap()
        .flatten();
    assert_eq!(ended, Some(NOW));
}

// ---------------------------------------------------------------------------
// Read side

#[test]
fn held_count_ignores_claimed() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    for _ in 0..3 {
        h.message("p", 1, true);
    }
    assert_eq!(h.store.held_count(&session(SESSION_A)).unwrap(), 3);
    h.claim_ids(SESSION_A, 1, NOW);
    assert_eq!(h.store.held_count(&session(SESSION_A)).unwrap(), 2);
    assert_eq!(h.store.held_count(&session(SESSION_B)).unwrap(), 0);
}

#[test]
fn claim_and_held_refuse_a_bad_session_id() {
    let h = Home::new();
    for bad in ["", "-x", "a\nb"] {
        let bad = SessionId(bad.into());
        for result in [
            h.store.claim(&bad, 1, NOW).map(drop),
            h.store.held_count(&bad).map(drop),
            h.store.held_summary(&bad).map(drop),
        ] {
            match result {
                Err(Error::InvalidData { path }) => assert_eq!(path, "session"),
                other => panic!("expected InvalidData{{session}}, got {other:?}"),
            }
        }
    }
}

#[test]
fn held_summary_lists_pages_with_held_answers() {
    let h = Home::new();
    for page in ["p1", "p2", "p3"] {
        h.publish(page, PageType::Options, options_data());
    }
    h.publish_full("pb", PageType::Options, options_data(), None, SESSION_B);
    let done = h.message("p3", 1, true);
    h.message("pb", 1, true);
    let claims = h.claim_tokens(SESSION_A, NOW);
    assert_eq!(claims[0].0, done);
    h.store.ack(&claims).unwrap();
    h.message("p2", 1, true);
    h.message("p1", 1, true);
    h.message("p2", 1, true);

    let summary = h.store.held_summary(&session(SESSION_A)).unwrap();
    assert_eq!(summary.count, 3);
    assert_eq!(summary.pages, vec![pid("p2"), pid("p1")]);
    assert_eq!(
        summary.count,
        h.store.held_count(&session(SESSION_A)).unwrap()
    );
    let empty = h.store.held_summary(&session("nobody")).unwrap();
    assert_eq!(empty.count, 0);
    assert!(empty.pages.is_empty());
}

#[test]
fn held_summary_lists_pages_being_rewritten() {
    let h = Home::new();
    for page in ["p2", "p1", "p3"] {
        h.publish(page, PageType::Options, options_data());
        h.rewriting(page, json!(true));
    }
    h.publish("open", PageType::Options, options_data());
    h.publish_full("pb", PageType::Options, options_data(), None, SESSION_B);
    h.rewriting("pb", json!(true));
    let rewriting = || h.store.held_summary(&session(SESSION_A)).unwrap().rewriting;
    // With nothing held, by id, and only this session's.
    assert_eq!(rewriting(), vec![pid("p1"), pid("p2"), pid("p3")]);
    // Dropped, or published again, it goes. Closed too, it stays: opening the page would lock it.
    h.rewriting("p1", json!(false));
    h.publish("p2", PageType::Options, options_data());
    h.store
        .patch_state(&pid("p3"), json!({"closed": true}), None)
        .unwrap();
    assert_eq!(rewriting(), vec![pid("p3")]);
}

#[test]
fn answers_for_page_lists_every_status() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let hello = || json!({"text": "hello"});
    let message = |client: &str, person: bool| {
        h.submit_with("p", 1, AnswerKind::Message, client, hello(), None, person)
            .unwrap()
    };
    let claimed = message("c-claimed", false);
    let taken = h
        .submit_with(
            "p",
            1,
            AnswerKind::Answer,
            "c-taken",
            options_answer(),
            None,
            true,
        )
        .unwrap();
    let aside = message("c-aside", true);
    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims[1..2]).unwrap();
    h.store.set_aside(&[aside], "not needed", NOW + 7).unwrap();
    let held = message("c-held", true);

    let views = h.store.answers_for_page(&pid("p")).unwrap();
    let got: Vec<(AnswerId, AnswerStatus)> = views.iter().map(|v| (v.id, v.status)).collect();
    assert_eq!(
        got,
        vec![
            (claimed, AnswerStatus::Claimed),
            (taken, AnswerStatus::Taken),
            (aside, AnswerStatus::SetAside),
            (held, AnswerStatus::Held),
        ]
    );
    assert!(!views[0].made_by_person);
    assert_eq!(views[1].kind, AnswerKind::Answer);
    assert_eq!(views[1].data, options_answer());
    assert!(views[1].taken_ms.is_some());
    assert_eq!(views[2].set_aside_ms, Some(NOW + 7));
    assert_eq!(views[2].set_aside_reason.as_deref(), Some("not needed"));
    assert_eq!(views[3].anchor, None);
    // Each view carries the client id it was submitted with.
    let clients: Vec<&str> = views.iter().map(|v| v.client_id.as_str()).collect();
    assert_eq!(clients, ["c-claimed", "c-taken", "c-aside", "c-held"]);

    // No claim token ever leaves the store in a view.
    let text = serde_json::to_string(&views).unwrap();
    for (_, token) in &claims {
        assert!(!text.contains(&token.0));
    }
    assert!(!text.contains("token"));
    assert!(!text.contains("lease"));

    assert!(matches!(
        h.store.answers_for_page(&pid("nope")),
        Err(Error::NotFound)
    ));
}

#[test]
fn answers_keep_the_type_they_were_made_on() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let answer = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    h.publish("p", PageType::Plan, fixture("plan"));
    let message = h.message("p", 2, true);
    for _ in 0..11 {
        h.publish("p", PageType::Plan, fixture("plan"));
    }
    // Both versions have gone, so only the answers can say.
    for version in [1, 2] {
        let read = h.store.version_data(&pid("p"), version);
        assert!(matches!(read, Err(Error::VersionGone)), "{read:?}");
    }
    let views = h.store.answers_for_page(&pid("p")).unwrap();
    let got: Vec<_> = views
        .iter()
        .map(|v| (v.id, v.version, v.page_type))
        .collect();
    assert_eq!(
        got,
        [(answer, 1, PageType::Options), (message, 2, PageType::Plan)]
    );

    // The store never writes an empty type, and reading one fails.
    h.raw()
        .execute("UPDATE answers SET page_type = '' WHERE version = 1", [])
        .unwrap();
    let read = h.store.answers_for_page(&pid("p"));
    assert!(matches!(read, Err(Error::Db(_))), "{read:?}");
}

#[test]
fn waiting_on_you_ignores_messages_closed_pages_and_nonquestion_types() {
    let h = Home::new();
    // Listed: open question pages with nothing, or only messages or
    // agent-made answers, or a person's answer to an older version only.
    h.publish("open", PageType::Options, options_data());
    h.publish("dec", PageType::Decisions, fixture("decisions"));
    h.publish("plan", PageType::Plan, fixture("plan"));
    h.publish("draft", PageType::Draft, fixture("draft"));
    h.publish("msg", PageType::Options, options_data());
    h.message("msg", 1, true);
    h.publish("agent", PageType::Options, options_data());
    h.submit_with(
        "agent",
        1,
        AnswerKind::Answer,
        "c",
        options_answer(),
        None,
        false,
    )
    .unwrap();
    h.publish("old", PageType::Options, options_data());
    h.submit("old", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    h.publish("old", PageType::Options, options_data());
    // Not listed: closed, answered by a person, or not a question type.
    h.publish_full(
        "closed",
        PageType::Options,
        options_data(),
        Some(json!({"closed": true})),
        SESSION_A,
    );
    h.publish("answered", PageType::Options, options_data());
    h.submit("answered", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    h.publish("checks", PageType::Checks, fixture("checks"));
    h.publish("work", PageType::Work, fixture("work"));
    h.publish("report", PageType::Report, fixture("report"));
    h.message("report", 1, true);
    // A person's answer counts whatever became of it.
    h.publish_full("taken", PageType::Options, options_data(), None, SESSION_B);
    h.submit("taken", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    let claims = h.claim_tokens(SESSION_B, NOW);
    h.store.ack(&claims).unwrap();

    let mut listed: Vec<String> = h
        .store
        .waiting_on_you()
        .unwrap()
        .into_iter()
        .map(|p| p.id.0)
        .collect();
    listed.sort();
    assert_eq!(
        listed,
        ["agent", "dec", "draft", "msg", "old", "open", "plan"]
    );

    // Closing a page by patch takes it off; a new version brings it back.
    h.store
        .patch_state(&pid("open"), json!({"closed": true}), None)
        .unwrap();
    assert!(
        !h.store
            .waiting_on_you()
            .unwrap()
            .iter()
            .any(|p| p.id == pid("open"))
    );
    h.publish("open", PageType::Options, options_data());
    let open = h
        .store
        .waiting_on_you()
        .unwrap()
        .into_iter()
        .find(|p| p.id == pid("open"))
        .unwrap();
    assert_eq!(open.version, 2);
    assert!(!open.closed);
}

#[test]
fn page_being_rewritten_is_not_waiting() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let waiting = || !h.store.waiting_on_you().unwrap().is_empty();
    assert!(waiting());

    // Dropping the rewrite brings the page back.
    h.rewriting("p", json!(true));
    assert!(!waiting());
    h.rewriting("p", Value::Null);
    assert!(waiting());
    h.rewriting("p", json!(false));
    assert!(waiting(), "false reads as absent");

    // So does publishing the next version.
    h.rewriting("p", json!(true));
    assert!(!waiting());
    h.publish("p", PageType::Options, options_data());
    assert!(waiting());
}

#[test]
fn set_aside_answer_keeps_page_waiting() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let answer = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    let waiting = |h: &Home| {
        h.store
            .waiting_on_you()
            .unwrap()
            .iter()
            .any(|p| p.id == pid("p"))
    };
    assert!(!waiting(&h), "a held person-made answer counts");

    // Set aside (held or claimed), it no longer counts.
    h.store.set_aside(&[answer], "stopped", NOW).unwrap();
    assert!(waiting(&h));
    let claimed = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    assert!(!waiting(&h));
    h.claim_ids(SESSION_A, 10, NOW);
    assert!(!waiting(&h), "a claimed answer counts");
    h.store.set_aside(&[claimed], "stopped", NOW).unwrap();
    assert!(waiting(&h));

    // A taken one does.
    h.submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims).unwrap();
    assert!(!waiting(&h));
}

#[test]
fn note_refused_when_page_disallows_it() {
    let h = Home::new();
    let mut data = options_data();
    data["allowNote"] = json!(false);
    h.publish("p", PageType::Options, data);
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Answer,
            json!({"answers": {"q1": "a"}, "note": "n"}),
            None,
        ),
        "note",
    );
    assert_eq!(h.answer_count(), 0);
    h.submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    // Notes are allowed by default.
    h.publish("q", PageType::Options, options_data());
    h.submit(
        "q",
        1,
        AnswerKind::Answer,
        json!({"answers": {"q1": "a"}, "note": "n"}),
        None,
    )
    .unwrap();
}

#[test]
fn prune_removes_only_old_taken_and_set_aside() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let ids: Vec<AnswerId> = (0..6).map(|_| h.message("p", 1, true)).collect();
    let [old_taken, new_taken, old_aside, new_aside, held, claimed] = ids[..] else {
        unreachable!()
    };
    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims[0..2]).unwrap();
    h.store.release(&claims[4..5]).unwrap();
    let base = NOW + 10 * KEEP_FINISHED_MS;
    let raw = h.raw();
    for (id, ms) in [
        (old_taken, base - KEEP_FINISHED_MS - 1),
        (new_taken, base - KEEP_FINISHED_MS),
    ] {
        raw.execute(
            "UPDATE answers SET taken_ms = ?2 WHERE id = ?1",
            params![id.to_string(), ms],
        )
        .unwrap();
    }
    h.store
        .set_aside(&[old_aside], "old", base - KEEP_FINISHED_MS - 1)
        .unwrap();
    h.store
        .set_aside(&[new_aside], "new", base - KEEP_FINISHED_MS)
        .unwrap();
    // Held and claimed answers are never pruned, however old.
    h.set_made_ms(held, 0);
    h.set_made_ms(claimed, 0);

    assert_eq!(h.store.prune(base).unwrap(), 2);
    let left: Vec<AnswerId> = h
        .store
        .answers_for_page(&pid("p"))
        .unwrap()
        .into_iter()
        .map(|v| v.id)
        .collect();
    assert_eq!(left, vec![new_taken, new_aside, held, claimed]);
    assert_eq!(h.status(claimed), AnswerStatus::Claimed);
    assert_eq!(h.store.prune(base).unwrap(), 0);

    // Pruning old page versions never deletes answers.
    for _ in 0..11 {
        h.publish("p", PageType::Options, options_data());
    }
    assert_eq!(h.store.answers_for_page(&pid("p")).unwrap().len(), 4);
}

#[test]
fn prune_keeps_answer_that_keeps_page_off_waiting_on_you() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let kept = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    let by_agent = h
        .submit_with(
            "p",
            1,
            AnswerKind::Answer,
            "agent",
            options_answer(),
            None,
            false,
        )
        .unwrap();
    let message = h.message("p", 1, true);
    let aside = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims[0..3]).unwrap();
    let base = NOW + 10 * KEEP_FINISHED_MS;
    let old = base - KEEP_FINISHED_MS - 1;
    h.store.set_aside(&[aside], "old", old).unwrap();
    h.raw()
        .execute(
            "UPDATE answers SET taken_ms = ?1 WHERE status = 'taken'",
            [old],
        )
        .unwrap();
    let waiting = |h: &Home| -> Vec<PageId> {
        h.store
            .waiting_on_you()
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect()
    };
    assert!(waiting(&h).is_empty());

    // Only the person-made answer to the current version stays.
    assert_eq!(h.store.prune(base).unwrap(), 3);
    for gone in [by_agent, message, aside] {
        assert!(h.answer_row_missing(gone));
    }
    assert_eq!(h.status(kept), AnswerStatus::Taken);
    assert!(waiting(&h).is_empty());
    assert_eq!(h.store.prune(base).unwrap(), 0);

    // Once a newer version is published, it no longer counts, so it goes.
    h.publish("p", PageType::Options, options_data());
    assert_eq!(h.store.prune(base).unwrap(), 1);
    assert!(h.answer_row_missing(kept));
    assert_eq!(waiting(&h), vec![pid("p")]);
}

// ---------------------------------------------------------------------------
// Deleting a page with answers that haven't been delivered

fn session_delete() -> DeleteBy {
    DeleteBy::Session {
        session: session(SESSION_A),
        force: false,
    }
}

fn assert_pending(result: Result<Deleted, Error>, held: u32, claimed: u32) {
    match result {
        Err(Error::AnswersPending {
            held: h,
            claimed: c,
        }) => assert_eq!((h, c), (held, claimed)),
        other => panic!("expected AnswersPending{{{held}, {claimed}}}, got {other:?}"),
    }
}

#[test]
fn delete_refused_while_answer_claimed() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.message("p", 1, true);
    let claims = h.claim_tokens(SESSION_A, NOW);
    assert_eq!(claims.len(), 1);

    assert_pending(h.store.delete_page(&pid("p"), session_delete()), 0, 1);
    assert_pending(
        h.store
            .delete_page(&pid("p"), DeleteBy::Person { held_shown: 0 }),
        0,
        1,
    );
    assert_eq!(h.status(claims[0].0), AnswerStatus::Claimed);
    assert_eq!(
        h.token(claims[0].0).as_deref(),
        Some(claims[0].1.0.as_str())
    );

    // The claimer's ack still works, and then the delete goes through.
    assert_eq!(one(h.store.ack(&claims), claims[0].0), "ok");
    assert_eq!(h.status(claims[0].0), AnswerStatus::Taken);
    h.store.delete_page(&pid("p"), session_delete()).unwrap();
}

#[test]
fn session_delete_refused_while_answer_held() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let held = h.message("p", 1, true);

    assert_pending(h.store.delete_page(&pid("p"), session_delete()), 1, 0);
    assert_eq!(h.status(held), AnswerStatus::Held);
    assert!(h.store.page(&pid("p")).is_ok());

    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims).unwrap();
    let deleted = h.store.delete_page(&pid("p"), session_delete()).unwrap();
    assert_eq!(deleted.discarded, 0);
    assert!(h.answer_row_missing(held));
}

#[test]
fn person_delete_discards_exactly_the_held_answers_shown() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    // A Taken one goes too, but isn't counted as discarded.
    let taken = h.message("p", 1, false);
    let claims = h.claim_tokens(SESSION_A, NOW);
    h.store.ack(&claims).unwrap();
    assert_eq!(h.status(taken), AnswerStatus::Taken);
    let first = h.message("p", 1, true);
    let second = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();

    let deleted = h
        .store
        .delete_page(&pid("p"), DeleteBy::Person { held_shown: 2 })
        .unwrap();
    assert_eq!(
        deleted,
        Deleted {
            id: pid("p"),
            last_version: 1,
            discarded: 2,
        }
    );
    for id in [first, second, taken] {
        assert!(h.answer_row_missing(id));
    }
    assert_eq!(h.answer_count(), 0);
    assert!(matches!(h.store.page(&pid("p")), Err(Error::NotFound)));
}

#[test]
fn person_delete_with_stale_held_count_is_refused() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let a = h.message("p", 1, true);
    let b = h.message("p", 1, true);

    assert_pending(
        h.store
            .delete_page(&pid("p"), DeleteBy::Person { held_shown: 1 }),
        2,
        0,
    );
    assert_eq!(h.status(a), AnswerStatus::Held);
    assert_eq!(h.status(b), AnswerStatus::Held);
    assert_eq!(h.answer_count(), 2);
    assert!(h.store.page(&pid("p")).is_ok());
}

// ---------------------------------------------------------------------------
// Block pages

fn opts(ids: &[&str]) -> Value {
    Value::Array(
        ids.iter()
            .map(|id| json!({"id": id, "name": id.to_uppercase()}))
            .collect(),
    )
}

/// One input of each type: `keep` takes no Other text, `size` does.
fn every_input_page() -> Value {
    json!({"blocks": [
        {"type": "text", "body": "Pick what to keep."},
        {"type": "choice", "id": "keep", "label": "Keep", "options": opts(&["a", "b"])},
        {"type": "choice", "id": "size", "label": "Size", "other": true, "options": opts(&["s", "m"])},
        {"type": "multi", "id": "tags", "label": "Tags", "min": 2, "max": 3,
         "options": opts(&["gpu", "cpu", "tpu", "npu"])},
        {"type": "field", "id": "why", "label": "Why", "maxLength": 10},
        {"type": "number", "id": "epochs", "label": "Epochs", "min": 1, "max": 50, "step": 0.5},
        {"type": "date", "id": "start", "label": "Start", "min": "2026-01-01", "max": "2026-12-31"},
        {"type": "toggle", "id": "more", "label": "More"},
        {"type": "group", "title": "Checkpoints", "blocks": [
            {"type": "rows", "id": "checkpoints", "label": "Checkpoints", "columns": ["Step"],
             "rows": [{"id": "s1000", "cells": [1000]}, {"id": "s2000", "cells": [2000]}],
             "choices": ["Keep", "Delete"], "note": true}
        ]}
    ]})
}

/// A valid answer to [`every_input_page`]: a value for every input, and
/// Other text for `size`.
fn every_input_answer() -> Value {
    json!({
        "values": {
            "keep": "a",
            "tags": ["gpu", "tpu"],
            "why": "éééééééééé",
            "epochs": 2.5,
            "start": "2026-02-28",
            "more": false,
            "checkpoints": {
                "s1000": {"choice": "Keep", "note": "best so far"},
                "s2000": {"choice": "Delete"}
            }
        },
        "other": {"size": "Extra large"},
        "note": "Thanks."
    })
}

/// [`every_input_answer`] with `values[key]` replaced (or removed, for
/// `null`).
fn with_value(key: &str, value: Value) -> Value {
    let mut answer = every_input_answer();
    let values = answer["values"].as_object_mut().unwrap();
    if value.is_null() {
        values.remove(key);
    } else {
        values.insert(key.into(), value);
    }
    answer
}

/// `more` decides whether `extra` (required), the `why` choice and the
/// group holding `later` are shown.
fn show_if_page() -> Value {
    json!({"blocks": [
        {"type": "toggle", "id": "more", "label": "More"},
        {"type": "field", "id": "extra", "label": "Extra",
         "showIf": {"input": "more", "equals": true}},
        {"type": "choice", "id": "why", "label": "Why", "other": true, "optional": true,
         "options": opts(&["a"]), "showIf": {"input": "more", "equals": true}},
        {"type": "group", "title": "Later", "showIf": {"input": "more", "equals": true},
         "blocks": [{"type": "number", "id": "later", "label": "Later", "optional": true}]}
    ]})
}

#[test]
fn accepts_block_answer_for_every_input_type() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, every_input_page());
    let answer = every_input_answer();
    let id = h
        .submit("b", 1, AnswerKind::Answer, answer.clone(), None)
        .unwrap();
    let claimed = h.store.claim(&session(SESSION_A), 10, NOW).unwrap();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].id, id);
    assert_eq!(claimed[0].data, answer);

    // Optional inputs may be left out; a number on a step counted from
    // `min`, and `max` itself, are accepted.
    h.publish(
        "o",
        PageType::Blocks,
        json!({"blocks": [
            {"type": "choice", "id": "c", "label": "C", "optional": true, "options": opts(&["a"])},
            {"type": "number", "id": "n", "label": "N", "optional": true,
             "min": 0.1, "max": 1.1, "step": 0.2},
        ]}),
    );
    h.submit("o", 1, AnswerKind::Answer, json!({"values": {}}), None)
        .unwrap();
    for n in [0.1, 0.7, 1.1] {
        h.submit(
            "o",
            1,
            AnswerKind::Answer,
            json!({"values": {"n": n}}),
            None,
        )
        .unwrap();
    }
}

#[test]
fn rejects_blank_block_values() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, every_input_page());
    let answer = |data: Value| h.submit("b", 1, AnswerKind::Answer, data, None);
    assert_invalid(answer(with_value("why", json!(""))), "values[\"why\"]");
    assert_invalid(answer(with_value("tags", json!([]))), "values[\"tags\"]");
    assert_invalid(
        answer(with_value("checkpoints", json!({}))),
        "values[\"checkpoints\"]",
    );
    assert_invalid(
        answer(with_value(
            "checkpoints",
            json!({"s1000": {"choice": "Keep", "note": ""}, "s2000": {"choice": "Keep"}}),
        )),
        "values[\"checkpoints\"][\"s1000\"].note",
    );
    let mut blank_other = every_input_answer();
    blank_other["other"]["size"] = json!("");
    assert_invalid(answer(blank_other), "other[\"size\"]");
    // `null` is blank too: refused at its key, never read as absent.
    assert_invalid(answer(json!({"values": {"why": null}})), "values[\"why\"]");
    assert_invalid(
        answer(with_value(
            "checkpoints",
            json!({"s1000": {"choice": "Keep", "note": null}, "s2000": {"choice": "Keep"}}),
        )),
        "values[\"checkpoints\"][\"s1000\"].note",
    );
    let mut null_note = every_input_answer();
    null_note["note"] = Value::Null;
    assert_invalid(answer(null_note), "note");
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn rejects_unknown_or_doubled_block_keys() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, every_input_page());
    let answer = |data: Value| h.submit("b", 1, AnswerKind::Answer, data, None);
    assert_invalid(answer(with_value("nope", json!("a"))), "values[\"nope\"]");

    let mut other = every_input_answer();
    other["other"]["keep"] = json!("No Other on this choice");
    assert_invalid(answer(other), "other[\"keep\"]");
    let mut other = every_input_answer();
    other["other"]["tags"] = json!("Not a choice");
    assert_invalid(answer(other), "other[\"tags\"]");
    let mut other = every_input_answer();
    other["other"]["nope"] = json!("Unknown");
    assert_invalid(answer(other), "other[\"nope\"]");

    // A value and Other text for the same choice.
    assert_invalid(answer(with_value("size", json!("s"))), "other[\"size\"]");

    // Keys are checked before values: a bad value elsewhere doesn't mask an
    // unknown key.
    let mut both = with_value("epochs", json!(99));
    both["values"]["nope"] = json!(1);
    assert_invalid(answer(both), "values[\"nope\"]");

    // Content blocks and groups have ids but take no value.
    h.publish(
        "c",
        PageType::Blocks,
        json!({"blocks": [
            {"type": "text", "id": "intro", "body": "Hello."},
            {"type": "group", "id": "details", "title": "Details", "blocks": [
                {"type": "toggle", "id": "t", "label": "T", "optional": true}
            ]}
        ]}),
    );
    for key in ["intro", "details"] {
        assert_invalid(
            h.submit(
                "c",
                1,
                AnswerKind::Answer,
                json!({"values": {key: "x"}}),
                None,
            ),
            &format!("values[\"{key}\"]"),
        );
    }
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn rejects_block_values_out_of_bounds() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, every_input_page());
    let answer = |data: Value| h.submit("b", 1, AnswerKind::Answer, data, None);
    let rows = |v: Value| with_value("checkpoints", v);
    let cases = [
        (with_value("keep", json!("z")), "values[\"keep\"]"),
        (with_value("keep", json!(["a"])), "values[\"keep\"]"),
        (with_value("epochs", json!(51)), "values[\"epochs\"]"),
        (with_value("epochs", json!(0.5)), "values[\"epochs\"]"),
        (with_value("epochs", json!(2.3)), "values[\"epochs\"]"),
        (with_value("epochs", json!("2")), "values[\"epochs\"]"),
        (with_value("why", json!("ééééééééééé")), "values[\"why\"]"),
        (with_value("why", json!(5)), "values[\"why\"]"),
        (with_value("tags", json!(["gpu"])), "values[\"tags\"]"),
        (
            with_value("tags", json!(["gpu", "cpu", "tpu", "npu"])),
            "values[\"tags\"]",
        ),
        (
            with_value("tags", json!(["gpu", "gpu"])),
            "values[\"tags\"][1]",
        ),
        (
            with_value("tags", json!(["gpu", "x"])),
            "values[\"tags\"][1]",
        ),
        (with_value("tags", json!("gpu")), "values[\"tags\"]"),
        (
            with_value("start", json!("2026-02-31")),
            "values[\"start\"]",
        ),
        (
            with_value("start", json!("2027-01-01")),
            "values[\"start\"]",
        ),
        (with_value("start", json!("2026-1-01")), "values[\"start\"]"),
        (with_value("more", json!("yes")), "values[\"more\"]"),
        (
            rows(json!({"s1000": {"choice": "Maybe"}, "s2000": {"choice": "Keep"}})),
            "values[\"checkpoints\"][\"s1000\"].choice",
        ),
        (
            rows(
                json!({"s1000": {"choice": "Keep"}, "s2000": {"choice": "Keep"}, "s9": {"choice": "Keep"}}),
            ),
            "values[\"checkpoints\"][\"s9\"]",
        ),
        (
            rows(json!({"s1000": {"choice": "Keep"}})),
            "values[\"checkpoints\"][\"s2000\"]",
        ),
        (
            rows(json!({"s1000": "Keep", "s2000": {"choice": "Keep"}})),
            "values[\"checkpoints\"][\"s1000\"]",
        ),
        (
            rows(
                json!({"s1000": {"choice": "Keep", "colour": "red"}, "s2000": {"choice": "Keep"}}),
            ),
            "values[\"checkpoints\"][\"s1000\"].colour",
        ),
        (
            rows(json!({"s1000": {"note": "n"}, "s2000": {"choice": "Keep"}})),
            "values[\"checkpoints\"][\"s1000\"].choice",
        ),
        (
            rows(
                json!({"s1000": {"choice": "Keep", "note": "x".repeat(4_001)}, "s2000": {"choice": "Keep"}}),
            ),
            "values[\"checkpoints\"][\"s1000\"].note",
        ),
        (rows(json!([])), "values[\"checkpoints\"]"),
    ];
    for (data, path) in cases {
        assert_invalid(answer(data), path);
    }
    let mut long_other = every_input_answer();
    long_other["other"]["size"] = json!("é".repeat(4_001));
    assert_invalid(answer(long_other), "other[\"size\"]");
    assert_eq!(h.answer_count(), 0);

    // At the limits: 4,000 code points of Other text and of a row note.
    let mut at_limit = rows(json!({
        "s1000": {"choice": "Keep", "note": "é".repeat(4_000)},
        "s2000": {"choice": "Keep"}
    }));
    at_limit["other"]["size"] = json!("é".repeat(4_000));
    answer(at_limit).unwrap();

    // A row note needs `note` on its rows input.
    h.publish(
        "n",
        PageType::Blocks,
        json!({"blocks": [
            {"type": "rows", "id": "r", "label": "R", "columns": ["A"], "optional": true,
             "rows": [{"id": "x", "cells": ["1"]}, {"id": "y", "cells": ["2"]}], "choices": ["Keep"]}
        ]}),
    );
    assert_invalid(
        h.submit(
            "n",
            1,
            AnswerKind::Answer,
            json!({"values": {"r": {"x": {"choice": "Keep", "note": "n"}}}}),
            None,
        ),
        "values[\"r\"][\"x\"].note",
    );
    // An optional rows input takes any subset of its rows.
    h.submit(
        "n",
        1,
        AnswerKind::Answer,
        json!({"values": {"r": {"y": {"choice": "Keep"}}}}),
        None,
    )
    .unwrap();
}

#[test]
fn block_answer_respects_show_if() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, show_if_page());
    let answer = |data: Value| h.submit("b", 1, AnswerKind::Answer, data, None);
    // Hidden inputs take no value and no Other text.
    assert_invalid(
        answer(json!({"values": {"more": false, "extra": "x"}})),
        "values[\"extra\"]",
    );
    assert_invalid(
        answer(json!({"values": {"more": false}, "other": {"why": "Because"}})),
        "other[\"why\"]",
    );
    assert_invalid(
        answer(json!({"values": {"more": false, "later": 3}})),
        "values[\"later\"]",
    );
    // An unset toggle is not false: everything it guards stays hidden, and
    // the toggle itself is required.
    assert_invalid(
        answer(json!({"values": {"extra": "x"}})),
        "values[\"extra\"]",
    );
    assert_invalid(answer(json!({"values": {}})), "values[\"more\"]");
    // Shown and required, but left out.
    assert_invalid(
        answer(json!({"values": {"more": true}})),
        "values[\"extra\"]",
    );
    assert_eq!(h.answer_count(), 0);

    answer(json!({"values": {"more": false}})).unwrap();
    answer(json!({"values": {"more": true, "extra": "x"}})).unwrap();
    answer(
        json!({"values": {"more": true, "extra": "x", "later": 3}, "other": {"why": "Because"}}),
    )
    .unwrap();
}

#[test]
fn block_answer_checks_types_before_visibility() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, show_if_page());
    assert_invalid(
        h.submit(
            "b",
            1,
            AnswerKind::Answer,
            json!({"values": {"more": "yes", "extra": "x"}}),
            None,
        ),
        "values[\"more\"]",
    );
    // A bad value on a hidden input is named for its type, too.
    assert_invalid(
        h.submit(
            "b",
            1,
            AnswerKind::Answer,
            json!({"values": {"more": false, "later": "three"}}),
            None,
        ),
        "values[\"later\"]",
    );
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn block_note_refused_when_page_disallows_it() {
    let h = Home::new();
    let mut data = every_input_page();
    data["allowNote"] = json!(false);
    h.publish("b", PageType::Blocks, data);
    assert_invalid(
        h.submit("b", 1, AnswerKind::Answer, every_input_answer(), None),
        "note",
    );
    assert_eq!(h.answer_count(), 0);
    let mut answer = every_input_answer();
    answer.as_object_mut().unwrap().remove("note");
    h.submit("b", 1, AnswerKind::Answer, answer, None).unwrap();
}

#[test]
fn answer_kind_accepted_on_block_pages() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, every_input_page());
    h.submit("b", 1, AnswerKind::Answer, every_input_answer(), None)
        .unwrap();
    // A payload of another type's shape is refused at its fields.
    assert_invalid(
        h.submit("b", 1, AnswerKind::Answer, options_answer(), None),
        "answers",
    );
    assert_invalid(
        h.submit("b", 1, AnswerKind::Answer, json!({"other": {}}), None),
        "values",
    );
    assert_invalid(
        h.submit("b", 1, AnswerKind::Answer, json!({"values": []}), None),
        "values",
    );
    assert_invalid(
        h.submit(
            "b",
            1,
            AnswerKind::Answer,
            json!({"values": {}, "other": {"size": 1}}),
            None,
        ),
        "other[\"size\"]",
    );
    assert_eq!(h.answer_count(), 1);
}

#[test]
fn waiting_on_you_lists_block_pages() {
    let h = Home::new();
    h.publish("b", PageType::Blocks, every_input_page());
    let waiting = |h: &Home| {
        h.store
            .waiting_on_you()
            .unwrap()
            .iter()
            .any(|p| p.id == pid("b"))
    };
    assert!(waiting(&h));
    h.message("b", 1, true);
    assert!(waiting(&h), "a message doesn't count");
    h.submit("b", 1, AnswerKind::Answer, every_input_answer(), None)
        .unwrap();
    assert!(!waiting(&h));
}

#[test]
fn show_if_cases_match_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/show_if_cases.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(
        fixture["about"].is_string(),
        "the fixture says what it holds"
    );
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 40, "the fixture covers the scenario list");
    let mut names = std::collections::HashSet::new();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        assert!(names.insert(name), "case names are unique: {name}");
        // The blocks go through the same parse and publish checks as a page.
        let page =
            match ao_core::shapes::parse_data(PageType::Blocks, &json!({"blocks": case["blocks"]}))
            {
                Ok(ao_core::shapes::PageData::Blocks(page)) => page,
                other => panic!("{name}: {other:?}"),
            };
        let values: std::collections::BTreeMap<String, Value> =
            serde_json::from_value(case["values"].clone()).unwrap();
        let other: ao_core::shapes::Picks =
            serde_json::from_value(case.get("other").cloned().unwrap_or(json!({}))).unwrap();
        let visible = ao_core::shapes::visible_inputs(&page.blocks, &values, &other);
        let want: std::collections::HashSet<&str> = case["visible"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(visible, want, "{name}");
    }
}

// ---------------------------------------------------------------------------
// Comments on items, and Asks

impl Home {
    fn comment(&self, page: &str, version: u32, anchor: Value) -> Result<AnswerId, Error> {
        self.submit(
            page,
            version,
            AnswerKind::Comment,
            json!({"text": "Why?"}),
            Some(anchor),
        )
    }

    fn stored_anchor(&self, id: AnswerId) -> Value {
        let text: String = self
            .raw()
            .query_row(
                "SELECT anchor_json FROM answers WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

/// An anchor on a part's text from its start, cut to the longest quote.
fn part_anchor(item: &Value, part: &str, text: &str) -> Value {
    let text: String = text.chars().take(500).collect();
    json!({
        "item": item,
        "part": part,
        "start": 0,
        "end": text.encode_utf16().count(),
        "quote": text,
    })
}

/// Every item kind with every part the item table gives it, as
/// `option.pros`, a block's by its type; the kind alone for a whole item.
const ITEM_PARTS: &[&str] = &[
    "summary",
    "summary.summary",
    "question",
    "question.title",
    "question.why",
    "option",
    "option.name",
    "option.summary",
    "option.why",
    "option.pros",
    "option.cons",
    "option.cost",
    "ask",
    "ask.name",
    "ask.change",
    "ask.reason",
    "ask.ifRejected",
    "ask.risk",
    "ask.choices",
    "section",
    "section.heading",
    "section.body",
    "draft",
    "draft.name",
    "draft.why",
    "draft.text",
    "input",
    "input.label",
    "input.help",
    "input.cells",
    "block",
    "block.body",
    "block.caption",
    "block.cells",
    "block.source",
    "block.patch",
    "step",
    "step.name",
    "step.detail",
    "result",
    "result.heading",
    "result.text",
    "result.rows",
];

#[test]
fn comment_items_match_the_shared_cases() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/comment_items.json");
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let h = Home::new();
    // The image the blocks page names.
    h.store.add_asset(&images::png(4, 4, None)).unwrap();
    let part_names: std::collections::BTreeSet<&str> = ITEM_PARTS
        .iter()
        .filter_map(|p| p.split_once('.').map(|(_, part)| part))
        .collect();
    let mut types = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for case in &cases {
        let page = case["type"].as_str().unwrap();
        let page_type: PageType = page.parse().unwrap();
        types.push(page_type);
        h.publish_full(
            page,
            page_type,
            case["data"].clone(),
            Some(case["state"].clone()),
            SESSION_A,
        );

        for info in case["items"].as_array().unwrap() {
            let item = &info["item"];
            let kind = item["kind"].as_str().unwrap();
            let parts = info["parts"].as_object().unwrap();
            seen.insert(kind.to_owned());
            let mut anchors = vec![json!({"item": item, "quote": info["name"]})];
            for (part, text) in parts {
                seen.insert(format!("{kind}.{part}"));
                anchors.push(part_anchor(item, part, text.as_str().unwrap()));
            }
            for anchor in anchors {
                let id = h
                    .comment(page, 1, anchor.clone())
                    .unwrap_or_else(|e| panic!("{page} {anchor}: {e:?}"));
                assert_eq!(h.stored_anchor(id), anchor);
            }
            // Any part the item doesn't list is refused, except on live
            // text, where only the name is checked.
            if kind == "step" || kind == "result" {
                continue;
            }
            for part in part_names.iter().filter(|p| !parts.contains_key(**p)) {
                let anchor = part_anchor(item, part, "x");
                match h.comment(page, 1, anchor.clone()) {
                    Err(Error::InvalidData { path }) if path == "anchor.part" => {}
                    other => panic!("{page} {anchor}: {other:?}"),
                }
            }
        }

        let stored = h.answer_count();
        for refused in case["refused"].as_array().unwrap() {
            let (anchor, want) = (&refused["anchor"], refused["path"].as_str().unwrap());
            match h.comment(page, 1, anchor.clone()) {
                Err(Error::InvalidData { path }) if path == want => {}
                other => panic!("{page} {anchor}: wanted {want}, got {other:?}"),
            }
        }
        assert_eq!(h.answer_count(), stored, "{page}: a refusal stores nothing");
    }
    assert_eq!(types.len(), PageType::ALL.len());
    assert!(PageType::ALL.iter().all(|t| types.contains(t)));
    let table: std::collections::BTreeSet<String> =
        ITEM_PARTS.iter().map(|p| p.to_string()).collect();
    assert_eq!(seen, table, "the fixture covers the item table");
}

#[test]
fn comment_item_is_checked_in_the_version_named() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let mut second = options_data();
    second["questions"][0]["options"]
        .as_array_mut()
        .unwrap()
        .pop();
    h.publish("p", PageType::Options, second);
    let dropped = json!({"item": {"kind": "option", "of": "q1", "id": "b"}, "quote": "B"});
    h.comment("p", 1, dropped.clone()).unwrap();
    assert_invalid(h.comment("p", 2, dropped), "anchor.item");
    assert_eq!(h.answer_count(), 1);
}

#[test]
fn comment_on_the_version_before_a_type_change_is_accepted() {
    let h = Home::new();
    h.publish("p", PageType::Decisions, fixture("decisions"));
    h.publish("p", PageType::Report, fixture("report"));
    let on_ask = json!({"item": {"kind": "ask", "id": "split"}, "quote": "Split Metrics"});
    let on_body = anchor();
    let first = h.comment("p", 1, on_ask.clone()).unwrap();
    let second = h.comment("p", 2, on_body.clone()).unwrap();
    let message = h.message("p", 1, true);
    let made_on = |id: AnswerId| {
        let views = h.store.answers_for_page(&pid("p")).unwrap();
        let view = views.into_iter().find(|v| v.id == id).unwrap();
        (view.version, view.page_type)
    };
    assert_eq!(made_on(first), (1, PageType::Decisions));
    assert_eq!(made_on(second), (2, PageType::Report));
    assert_eq!(made_on(message), (1, PageType::Decisions));

    // Each version takes only what its own type has.
    assert_invalid(h.comment("p", 1, on_body), "anchor.item");
    assert_invalid(h.comment("p", 2, on_ask), "anchor.item");
    assert_eq!(h.answer_count(), 3);
}

#[test]
fn submit_on_the_version_before_a_type_change_is_stale() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    // To a type that takes no `Answer`, and then to one that takes another.
    for (version, page_type) in [(2, PageType::Report), (3, PageType::Decisions)] {
        h.publish("p", page_type, fixture(page_type.as_str()));
        let r = h.submit("p", 1, AnswerKind::Answer, options_answer(), None);
        assert!(
            matches!(r, Err(Error::StaleVersion { current }) if current == version),
            "{r:?}"
        );
    }
    // Nor does the old type's answer fit the new version.
    let r = h.submit("p", 3, AnswerKind::Answer, options_answer(), None);
    assert_invalid(r, "answers");
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn comment_part_and_offsets_come_together() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let item = json!({"kind": "option", "of": "q1", "id": "a"});
    assert_invalid(
        h.comment("p", 1, json!({"item": item, "part": "name", "quote": "A"})),
        "anchor.start",
    );
    assert_invalid(
        h.comment(
            "p",
            1,
            json!({"item": item, "start": 0, "end": 1, "quote": "A"}),
        ),
        "anchor.part",
    );
    assert_eq!(h.answer_count(), 0);
    h.comment("p", 1, json!({"item": item, "quote": "A"}))
        .unwrap();
}

#[test]
fn comment_on_a_step_not_in_state_is_accepted() {
    let h = Home::new();
    let state = json!({"steps": {"build": {"name": "Build", "state": "running"}}});
    h.publish_full("c", PageType::Checks, json!({}), Some(state), SESSION_A);
    h.store
        .patch_state(&pid("c"), json!({"steps": {"build": null}}), None)
        .unwrap();
    let on_step = json!({"item": {"kind": "step", "id": "build"}, "quote": "Build"});
    h.comment("c", 1, on_step.clone()).unwrap();
    // The longest a comment may name; the fixture has one longer.
    let longest = "é".repeat(200);
    h.comment(
        "c",
        1,
        json!({"item": {"kind": "step", "id": longest}, "quote": "Build"}),
    )
    .unwrap();

    h.publish("p", PageType::Options, options_data());
    assert_invalid(h.comment("p", 1, on_step), "anchor.item");
    assert_eq!(h.answer_count(), 2);
}

#[test]
fn comment_code_line_only_on_code() {
    let h = Home::new();
    let data = json!({"blocks": [
        {"type": "code", "id": "run", "language": "sh", "source": "one\ntwo"},
        {"type": "diff", "id": "change", "patch": "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b"},
        {"type": "choice", "id": "keep", "label": "Keep?", "options": [{"id": "a", "name": "one"}]}
    ]});
    h.publish("b", PageType::Blocks, data);
    let on = |item: Value, part: &str, code: Value| {
        let mut anchor = part_anchor(&item, part, "one");
        anchor["code"] = code;
        h.comment("b", 1, anchor)
    };
    let source = |code: Value| on(json!({"kind": "block", "id": "run"}), "source", code);
    let patch = |code: Value| on(json!({"kind": "block", "id": "change"}), "patch", code);

    source(json!({"line": 1})).unwrap();
    patch(json!({"file": "x", "side": "new", "line": 1})).unwrap();
    // Nothing is checked against the code itself.
    patch(json!({"file": "y", "side": "old", "line": 900, "last": 901})).unwrap();
    assert_eq!(h.answer_count(), 3);

    let option = json!({"kind": "option", "of": "keep", "id": "a"});
    assert_invalid(on(option, "name", json!({"line": 1})), "anchor.code");
    assert_invalid(source(json!({"line": 0})), "anchor.code");
    assert_invalid(patch(json!({"side": "new", "line": 1})), "anchor.code");
    assert_invalid(source(json!({"line": 2, "last": 2})), "anchor.code");
    assert_eq!(h.answer_count(), 3);
}

#[test]
fn ask_is_stored_and_delivered() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let anchor = json!({"item": {"kind": "question", "id": "q1"}, "quote": "Pick One"});
    for data in [
        json!({"text": "Why?", "ask": true}),
        json!({"text": "Too long."}),
    ] {
        h.submit("p", 1, AnswerKind::Comment, data, Some(anchor.clone()))
            .unwrap();
    }
    let taken = h.store.claim(&session(SESSION_A), 10, NOW).unwrap();
    assert_eq!(taken.len(), 2);
    assert_eq!(taken[0].data, json!({"text": "Why?", "ask": true}));
    assert_eq!(taken[1].data, json!({"text": "Too long."}));
    assert_eq!(taken[0].anchor.as_ref(), Some(&anchor));
}

#[test]
fn ask_accepts_only_true() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let anchor = json!({"item": {"kind": "question", "id": "q1"}, "quote": "Pick One"});
    for ask in [json!(false), json!(null), json!("yes")] {
        let data = json!({"text": "Why?", "ask": ask});
        assert_invalid(
            h.submit("p", 1, AnswerKind::Comment, data, Some(anchor.clone())),
            "ask",
        );
    }
    assert_invalid(
        h.submit(
            "p",
            1,
            AnswerKind::Message,
            json!({"text": "Why?", "ask": true}),
            None,
        ),
        "ask",
    );
    let mut answer = options_answer();
    answer["ask"] = json!(true);
    assert_invalid(h.submit("p", 1, AnswerKind::Answer, answer, None), "ask");
    assert_eq!(h.answer_count(), 0);
}

// ---------------------------------------------------------------------------
// Threads: reply-backs and keeping threads

impl Home {
    /// The owning session's reply to `to`.
    fn reply(&self, page: &str, to: AnswerId) -> ao_core::model::ReplyId {
        self.store
            .reply(ReplyInput {
                page: pid(page),
                session: session(SESSION_A),
                to: to.to_string(),
                client_id: ulid::Ulid::generate().to_string(),
                text: "Done.".into(),
            })
            .unwrap()
            .id
    }

    fn threaded(&self, page: &str, thread: Value, person: bool) -> Result<AnswerId, Error> {
        let client_id = ulid::Ulid::generate().to_string();
        self.submit_with(
            page,
            1,
            AnswerKind::Message,
            &client_id,
            json!({"text": "And this?", "thread": thread}),
            None,
            person,
        )
    }

    fn reply_count(&self) -> i64 {
        self.raw()
            .query_row("SELECT count(*) FROM replies", [], |r| r.get(0))
            .unwrap()
    }
}

#[test]
fn reply_back_message_names_its_thread() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let first = h.message("p", 1, true);
    h.reply("p", first);
    h.store.ack(&h.claim_tokens(SESSION_A, NOW)).unwrap();

    let data = json!({"text": "And this?", "thread": first.to_string()});
    let back = h
        .submit_with(
            "p",
            1,
            AnswerKind::Message,
            "back",
            data.clone(),
            None,
            true,
        )
        .unwrap();
    assert_eq!(h.status(back), AnswerStatus::Held);
    // A resend with the same thread is the same answer.
    let again = h
        .submit_with(
            "p",
            1,
            AnswerKind::Message,
            "back",
            data.clone(),
            None,
            true,
        )
        .unwrap();
    assert_eq!(again, back);

    let taken = h.store.claim(&session(SESSION_A), 10, NOW).unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].id, back);
    assert_eq!(taken[0].data, data);
}

#[test]
fn reply_back_refused_for_a_bad_thread() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("other", PageType::Options, options_data());
    let first = h.message("p", 1, true);
    h.reply("p", first);
    let back = h.threaded("p", json!(first.to_string()), true).unwrap();
    h.reply("p", back);
    // Another page's thread, with a reply, is still not this page's.
    let elsewhere = h.message("other", 1, true);
    h.reply("other", elsewhere);
    let unreplied = h.message("p", 1, true);
    let submit = h
        .submit("p", 1, AnswerKind::Answer, options_answer(), None)
        .unwrap();
    let by_agent = h.message("p", 1, false);
    let answers = h.answer_count();

    for thread in [
        json!(AnswerId(ulid::Ulid::generate()).to_string()),
        json!(elsewhere.to_string()),
        json!(unreplied.to_string()),
        json!(submit.to_string()),
        json!(by_agent.to_string()),
        json!(back.to_string()),
        json!(first.to_string().to_lowercase()),
        json!("nope"),
        json!(null),
        json!(7),
    ] {
        assert_invalid(h.threaded("p", thread.clone(), true), "thread");
    }
    assert_eq!(h.answer_count(), answers);
}

#[test]
fn reply_back_to_an_unanswered_comment() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let anchor = json!({"item": {"kind": "question", "id": "q1"}, "quote": "Pick One"});
    let taken = h.comment("p", 1, anchor.clone()).unwrap();
    h.store.ack(&h.claim_tokens(SESSION_A, NOW)).unwrap();
    let set_aside = h.comment("p", 1, anchor.clone()).unwrap();
    h.store.set_aside(&[set_aside], "stopped", NOW).unwrap();
    let claimed = h.comment("p", 1, anchor.clone()).unwrap();
    let tokens = h.claim_tokens(SESSION_A, NOW);
    let held = h.comment("p", 1, anchor).unwrap();
    assert_eq!(h.status(claimed), AnswerStatus::Claimed);

    let to_set_aside = h.threaded("p", json!(set_aside.to_string()), true).unwrap();
    let to_claimed = h.threaded("p", json!(claimed.to_string()), true).unwrap();
    h.store.ack(&tokens).unwrap();
    let to_held = h.threaded("p", json!(held.to_string()), true).unwrap();
    let to_taken = h.threaded("p", json!(taken.to_string()), true).unwrap();
    assert_eq!(h.reply_count(), 0);
    assert_eq!(h.status(to_held), AnswerStatus::Held);
    assert_eq!(h.status(to_taken), AnswerStatus::Held);

    let delivered = h.store.claim(&session(SESSION_A), 10, NOW).unwrap();
    let ids: Vec<AnswerId> = delivered.iter().map(|c| c.id).collect();
    assert_eq!(ids, [held, to_set_aside, to_claimed, to_held, to_taken]);
    let threads: Vec<_> = delivered[1..]
        .iter()
        .map(|c| c.data["thread"].clone())
        .collect();
    assert_eq!(
        threads,
        [set_aside, claimed, held, taken].map(|id| json!(id.to_string()))
    );
}

#[test]
fn reply_back_rules_are_the_same_on_every_page_type() {
    let h = Home::new();
    for &page_type in PageType::ALL {
        let page = page_type.as_str();
        let mut data = fixture(page);
        data["summary"] = json!("Hello there.");
        h.publish(page, page_type, data);
        let anchor = json!({"item": {"kind": "summary"}, "quote": "Hello there."});

        // A person's comment needs no reply first; a message does.
        let comment = h.comment(page, 1, anchor.clone()).unwrap();
        h.threaded(page, json!(comment.to_string()), true).unwrap();
        let message = h.message(page, 1, true);
        assert_invalid(h.threaded(page, json!(message.to_string()), true), "thread");
        h.reply(page, message);
        h.threaded(page, json!(message.to_string()), true).unwrap();

        // An agent's comment starts no thread.
        let by_agent = h
            .submit_with(
                page,
                1,
                AnswerKind::Comment,
                "agent",
                json!({"text": "Look here."}),
                Some(anchor),
                false,
            )
            .unwrap();
        assert_invalid(
            h.threaded(page, json!(by_agent.to_string()), true),
            "thread",
        );
    }
}

#[test]
fn agent_message_cannot_name_a_thread() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let first = h.message("p", 1, true);
    h.reply("p", first);
    let answers = h.answer_count();

    assert_invalid(h.threaded("p", json!(first.to_string()), false), "thread");
    assert_eq!(h.answer_count(), answers);
    // The same thread from a person is fine.
    h.threaded("p", json!(first.to_string()), true).unwrap();
}

#[test]
fn comment_with_thread_is_refused() {
    let h = Home::new();
    h.publish("r", PageType::Report, fixture("report"));
    let comment = h
        .submit(
            "r",
            1,
            AnswerKind::Comment,
            json!({"text": "Why?"}),
            Some(anchor()),
        )
        .unwrap();
    h.reply("r", comment);
    let answers = h.answer_count();

    let r = h.submit(
        "r",
        1,
        AnswerKind::Comment,
        json!({"text": "And?", "thread": comment.to_string()}),
        Some(anchor()),
    );
    assert_invalid(r, "thread");
    assert_eq!(h.answer_count(), answers);
}

#[test]
fn prune_keeps_threads_until_page_delete() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    h.publish("r", PageType::Report, fixture("report"));
    let first = h.message("p", 1, true);
    h.reply("p", first);
    let back = h.threaded("p", json!(first.to_string()), true).unwrap();
    h.reply("p", back);
    // No reply points at this one: only the prune rule keeps it.
    let unanswered_back = h.threaded("p", json!(first.to_string()), true).unwrap();
    let unthreaded = h.message("p", 1, true);
    let comment = h
        .submit(
            "r",
            1,
            AnswerKind::Comment,
            json!({"text": "Why?"}),
            Some(anchor()),
        )
        .unwrap();
    h.reply("r", comment);
    // A reply-back in the comment's thread, on the report.
    let comment_back = h.threaded("r", json!(comment.to_string()), true).unwrap();

    // Eight days on: the messages Taken, the comment set aside.
    let base = NOW + 10 * KEEP_FINISHED_MS;
    let old = base - KEEP_FINISHED_MS - 24 * 60 * 60 * 1_000;
    let claims: Vec<_> = h
        .claim_tokens(SESSION_A, NOW)
        .into_iter()
        .filter(|(id, _)| *id != comment)
        .collect();
    h.store.ack(&claims).unwrap();
    h.store.set_aside(&[comment], "old", old).unwrap();
    h.raw()
        .execute(
            "UPDATE answers SET taken_ms = ?1 WHERE status = 'taken'",
            [old],
        )
        .unwrap();

    assert_eq!(h.store.prune(base).unwrap(), 1);
    assert!(h.answer_row_missing(unthreaded));
    assert_eq!(h.status(first), AnswerStatus::Taken);
    assert_eq!(h.status(back), AnswerStatus::Taken);
    assert_eq!(h.status(unanswered_back), AnswerStatus::Taken);
    assert_eq!(h.status(comment), AnswerStatus::SetAside);
    assert_eq!(h.status(comment_back), AnswerStatus::Taken);
    assert_eq!(h.reply_count(), 3);
    let violations: i64 = h
        .raw()
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(violations, 0);
    assert_eq!(h.store.prune(base + 365 * KEEP_FINISHED_MS).unwrap(), 0);

    // They go with their pages.
    for page in ["p", "r"] {
        h.store.delete_page(&pid(page), session_delete()).unwrap();
    }
    assert_eq!(h.reply_count(), 0);
    assert_eq!(h.answer_count(), 0);
}

#[test]
fn prune_keeps_unanswered_comments() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let anchor = json!({"item": {"kind": "question", "id": "q1"}, "quote": "Pick One"});
    let taken = h.comment("p", 1, anchor.clone()).unwrap();
    let by_agent = h
        .submit_with(
            "p",
            1,
            AnswerKind::Comment,
            "agent",
            json!({"text": "Look here."}),
            Some(anchor.clone()),
            false,
        )
        .unwrap();
    // The comment it names has no reply, so nothing else keeps either.
    let back = h.threaded("p", json!(taken.to_string()), true).unwrap();
    let message = h.message("p", 1, true);
    h.store.ack(&h.claim_tokens(SESSION_A, NOW)).unwrap();
    let aside = h.comment("p", 1, anchor).unwrap();

    let base = NOW + 10 * KEEP_FINISHED_MS;
    let old = base - KEEP_FINISHED_MS - 24 * 60 * 60 * 1_000;
    h.store.set_aside(&[aside], "old", old).unwrap();
    h.raw()
        .execute(
            "UPDATE answers SET taken_ms = ?1 WHERE status = 'taken'",
            [old],
        )
        .unwrap();

    assert_eq!(h.store.prune(base).unwrap(), 1);
    assert!(h.answer_row_missing(message));
    for kept in [taken, by_agent, back] {
        assert_eq!(h.status(kept), AnswerStatus::Taken);
    }
    assert_eq!(h.status(aside), AnswerStatus::SetAside);
    assert_eq!(h.store.prune(base + 365 * KEEP_FINISHED_MS).unwrap(), 0);

    // They go with their page.
    h.store.delete_page(&pid("p"), session_delete()).unwrap();
    assert_eq!(h.answer_count(), 0);
}

// ---------------------------------------------------------------------------
// Reasons for recommendations

/// A page published before recommended options had to say why
/// (require-recommendation-reasons D3) is still answered and commented on.
#[test]
fn page_without_whys_still_takes_answers_and_comments() {
    let h = Home::new();
    h.publish("p", PageType::Options, options_data());
    let data = json!({"questions": [{"id": "q1", "title": "Pick One", "options": [
        {"id": "a", "name": "A", "recommended": true}, {"id": "b", "name": "B"}]}]});
    h.store_data("p", &data);
    let picked = h
        .submit(
            "p",
            1,
            AnswerKind::Answer,
            json!({"answers": {"q1": "a"}}),
            None,
        )
        .unwrap();
    let option = json!({"kind": "option", "of": "q1", "id": "a"});
    let comment = h
        .comment("p", 1, json!({"item": option, "quote": "A"}))
        .unwrap();
    for id in [picked, comment] {
        assert_eq!(h.status(id), AnswerStatus::Held);
    }
}

/// Pages published before asks named their choices and drafts their pick
/// (separate-yes-no-from-choices D8, D9) are still read, answered and
/// commented on.
#[test]
fn decisions_stored_before_named_choices_still_work() {
    let h = Home::new();
    h.publish("d", PageType::Decisions, fixture("decisions"));
    let asks = json!({"asks": [
        {"id": "older", "name": "Older", "change": "c", "reason": "r"},
        {"id": "plain", "name": "Plain", "change": "c", "choices": ["Ship", "Hold"]}]});
    h.store_data("d", &asks);
    h.publish("dr", PageType::Draft, fixture("draft"));
    let drafts = json!({"drafts": [
        {"id": "a", "target": "PR", "name": "A", "text": "T"},
        {"id": "b", "target": "Chat", "name": "B", "text": "T", "why": "w"}]});
    h.store_data("dr", &drafts);

    let decisions = json!({"decisions": {
        "older": {"choice": "Defer"}, "plain": {"choice": "Hold"}}});
    let verdicts = json!({"drafts": {
        "a": {"verdict": "approve", "edited": false},
        "b": {"verdict": "skip", "edited": false}}});
    let item = |kind: &str, id: &str| json!({"kind": kind, "id": id});
    let ids = [
        h.submit("d", 1, AnswerKind::Answer, decisions, None),
        h.submit("dr", 1, AnswerKind::Answer, verdicts, None),
        h.comment(
            "d",
            1,
            json!({"item": item("ask", "older"), "part": "reason",
                   "start": 0, "end": 1, "quote": "r"}),
        ),
        h.comment(
            "d",
            1,
            json!({"item": item("ask", "plain"), "quote": "Plain"}),
        ),
        h.comment("dr", 1, json!({"item": item("draft", "a"), "quote": "A"})),
    ]
    .map(Result::unwrap);
    for id in ids {
        assert_eq!(h.status(id), AnswerStatus::Held);
    }
    // Neither has the part: a draft without a `why`, and plain choices.
    for (page, item, part) in [
        ("dr", item("draft", "a"), "why"),
        ("d", item("ask", "plain"), "choices"),
    ] {
        assert_invalid(
            h.comment(page, 1, part_anchor(&item, part, "w")),
            "anchor.part",
        );
    }
    let claimed = h.claim_ids(SESSION_A, 10, NOW);
    assert_eq!(claimed, ids, "all go to their session");
}
