mod common;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ao_core::answers::SubmitInput;
use ao_core::assets::AssetId;
use ao_core::error::TypeChangeRefusal;
use ao_core::model::{
    AnswerId, AnswerKind, DeleteBy, Deleted, HostId, PageId, PageType, SessionId,
};
use ao_core::replies::ReplyInput;
use ao_core::shapes::{self, MAX_CODE_BYTES, MAX_CODE_LINES, MAX_LANGUAGE_CHARS, PageData};
use ao_core::{Error, Event, PublishInput, Store};
use rusqlite::Connection;
use rusqlite::types::Value as SqlValue;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::error::TryRecvError;

use common::images;

const SESSION_A: &str = "session-a";
const SESSION_B: &str = "session-b";

/// The agent host the tests' sessions run in, unless one says otherwise.
const HOST_A: &str = "host-a";
const HOST_B: &str = "host-b";

fn host(id: &str) -> HostId {
    HostId::parse(id).unwrap()
}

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

    /// A second connection, for checking rows the store API doesn't show.
    fn raw(&self) -> Connection {
        ao_core::open(&self.dir.path().join("agent-office.sqlite")).unwrap()
    }

    fn count(&self, table: &str) -> i64 {
        self.raw()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    /// Every row of the tables a publish or a delete touches, for
    /// before-and-after checks.
    fn dump(&self) -> Vec<(String, Vec<String>)> {
        let conn = self.raw();
        [
            "pages",
            "page_versions",
            "page_state",
            "answers",
            "deleted_pages",
            "runs",
            "sessions",
            "assets",
            "page_version_assets",
        ]
        .iter()
        .map(|table| {
            let mut stmt = conn
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
                .unwrap();
            let n = stmt.column_count();
            let rows = stmt
                .query_map([], |r| {
                    (0..n)
                        .map(|i| r.get::<_, SqlValue>(i).map(|v| format!("{v:?}")))
                        .collect::<Result<Vec<_>, _>>()
                        .map(|cols| cols.join("|"))
                })
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            (table.to_string(), rows)
        })
        .collect()
    }

    /// Rows of the page in a page table, by `page_id` (or `id` for pages).
    fn page_rows(&self, table: &str, page: &str) -> i64 {
        let column = if table == "pages" { "id" } else { "page_id" };
        self.raw()
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE {column} = ?1"),
                [page],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn deleted_records(&self) -> Vec<(String, u32)> {
        let conn = self.raw();
        let mut stmt = conn
            .prepare("SELECT id, last_version FROM deleted_pages ORDER BY id")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn submit(&self, page: &str, version: u32, kind: AnswerKind) -> Result<AnswerId, Error> {
        let data = match kind {
            AnswerKind::Answer => json!({"answers": {"q1": "a"}}),
            _ => json!({"text": "hello"}),
        };
        self.store.submit_answer(SubmitInput {
            page: id(page),
            version,
            kind,
            client_id: ulid::Ulid::generate().to_string(),
            data,
            anchor: None,
            made_by_person: true,
        })
    }

    /// Claims and acks every claimable answer of the session.
    fn take_all(&self, session: &str) {
        let claims: Vec<_> = self
            .store
            .claim(&SessionId(session.into()), 100, 1)
            .unwrap()
            .into_iter()
            .map(|c| (c.id, c.token))
            .collect();
        for (_, outcome) in self.store.ack(&claims).unwrap() {
            outcome.unwrap();
        }
    }

    fn assert_empty(&self) {
        for table in [
            "pages",
            "page_versions",
            "page_state",
            "sessions",
            "page_version_assets",
        ] {
            assert_eq!(self.count(table), 0, "{table} should be empty");
        }
    }

    /// Adds a square PNG and returns its id.
    fn add_image(&self, side: u32) -> String {
        let png = images::png(side, side, None);
        self.store.add_asset(&png).unwrap().asset.as_str().into()
    }

    fn holds_image(&self, asset: &str) -> bool {
        self.raw()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM assets WHERE sha256 = ?1)",
                [asset],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// The images each kept version of the page uses, sorted.
    fn image_uses(&self, page: &str) -> Vec<(u32, String)> {
        self.raw()
            .prepare(
                "SELECT version, sha256 FROM page_version_assets
                  WHERE page_id = ?1 ORDER BY version, sha256",
            )
            .unwrap()
            .query_map([page], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn assert_foreign_keys_hold(&self) {
        assert_eq!(self.count("pragma_foreign_key_check"), 0);
    }

    /// The publish fails at `path`, writes no row and sends no event.
    fn assert_publish_writes_nothing(&self, input: PublishInput, path: &str) {
        let mut rx = self.store.subscribe();
        let position = self.store.position();
        let before = self.dump();
        assert_invalid(self.store.publish(input), path);
        assert_eq!(self.dump(), before, "{path}");
        assert!(
            matches!(rx.try_recv(), Err(TryRecvError::Empty)),
            "{path}: an event was sent"
        );
        assert_eq!(self.store.position(), position, "{path}");
        self.assert_foreign_keys_hold();
    }
}

fn id(s: &str) -> PageId {
    PageId::parse(s).unwrap()
}

fn input(page: &str, page_type: PageType, data: Value, state: Option<Value>) -> PublishInput {
    PublishInput {
        id: id(page),
        page_type,
        title: "A Page".into(),
        data,
        state,
        create_only: false,
        unattended_requested: false,
        session: SessionId(SESSION_A.into()),
        folder: PathBuf::from("/work/project"),
        records_dir: PathBuf::from("/work/config"),
        host: host(HOST_A),
    }
}

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn fixture_input(name: &str) -> PublishInput {
    let f = fixture(name);
    let page_type: PageType = f["type"].as_str().unwrap().parse().unwrap();
    let mut i = input(name, page_type, f["data"].clone(), f.get("state").cloned());
    i.title = f["title"].as_str().unwrap().to_owned();
    i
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

fn work_row(name: &str) -> Value {
    json!({"name": name, "stage": "Planning", "updated": "2026-12-02T15:40:00Z"})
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

/// `levels` nested arrays around a number: `[[[1]]]` is three levels.
fn nested(levels: usize) -> Value {
    let mut v = json!(1);
    for _ in 0..levels {
        v = Value::Array(vec![v]);
    }
    v
}

#[test]
fn publish_new_page_is_version_1_with_seeded_state() {
    let home = Home::new();
    let state = json!({"status": "Waiting on you"});
    let published = home
        .store
        .publish(input(
            "p1",
            PageType::Options,
            options_data(),
            Some(state.clone()),
        ))
        .unwrap();
    assert_eq!(published.id, id("p1"));
    assert_eq!(published.version, 1);
    assert_eq!(published.took_over_from, None);

    let page = home.store.page(&id("p1")).unwrap();
    assert_eq!(page.page_type, PageType::Options);
    assert_eq!(page.title, "A Page");
    assert_eq!(page.session, SessionId(SESSION_A.into()));
    assert_eq!(page.version, 1);
    assert_eq!(page.data, options_data());
    assert_eq!(page.state, state);
    assert_eq!(page.revision, 1);
    assert_eq!(page.unattended_requested_version, None);
    assert!(!page.unattended_requested);
    assert!(page.created_ms > 0);

    // The session row is written on publish.
    let (folder, config): (String, String) = home
        .raw()
        .query_row(
            "SELECT folder, records_dir FROM sessions WHERE id = ?1",
            [SESSION_A],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (folder.as_str(), config.as_str()),
        ("/work/project", "/work/config")
    );

    // Without seeded state, the state starts empty, still at revision 1.
    home.store
        .publish(input("p2", PageType::Checks, json!({}), None))
        .unwrap();
    let page = home.store.page(&id("p2")).unwrap();
    assert_eq!(page.state, json!({}));
    assert_eq!(page.revision, 1);

    // A never-deleted id starts at 1 even when another id was deleted, and
    // the other id's record stays.
    home.store
        .publish(input("gone", PageType::Checks, json!({}), None))
        .unwrap();
    home.store
        .publish(input("gone", PageType::Checks, json!({}), None))
        .unwrap();
    home.store
        .delete_page(&id("gone"), session_delete(SESSION_A))
        .unwrap();
    let published = home
        .store
        .publish(input("p3", PageType::Checks, json!({}), None))
        .unwrap();
    assert_eq!(published.version, 1);
    assert_eq!(home.deleted_records(), [("gone".to_string(), 2)]);
}

#[test]
fn publishes_every_adapted_it_pages_example() {
    let names = [
        "options",
        "decisions",
        "plan",
        "draft",
        "checks",
        "work",
        "report",
        "blocks",
    ];
    // One fixture per page type.
    let types: Vec<PageType> = names
        .iter()
        .map(|n| fixture(n)["type"].as_str().unwrap().parse().unwrap())
        .collect();
    for t in PageType::ALL {
        assert_eq!(types.iter().filter(|x| *x == t).count(), 1, "{t}");
    }

    let home = Home::new();
    for name in names {
        let i = fixture_input(name);
        let (data, state) = (i.data.clone(), i.state.clone());
        let published = home
            .store
            .publish(i)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(published.version, 1);
        let page = home.store.page(&id(name)).unwrap();
        assert_eq!(page.data, data, "{name}");
        assert_eq!(page.state, state.unwrap_or_else(|| json!({})), "{name}");
    }
}

#[test]
fn republish_work_page_keeps_state() {
    let home = Home::new();
    let state = json!({"items": {"11791": work_row("Visitor sign-in")}});
    home.store
        .publish(input(
            "work-status",
            PageType::Work,
            json!({}),
            Some(state.clone()),
        ))
        .unwrap();
    let published = home
        .store
        .publish(input(
            "work-status",
            PageType::Work,
            json!({"summary": "Everything in flight."}),
            Some(json!({"items": {}})),
        ))
        .unwrap();
    assert_eq!(published.version, 2);
    let page = home.store.page(&id("work-status")).unwrap();
    assert_eq!(page.state, state);
    assert_eq!(page.revision, 1);

    // Checks pages keep their state too.
    let checks =
        json!({"order": ["a"], "steps": {"a": {"name": "A", "state": "pass"}}, "status": "Done"});
    home.store
        .publish(input(
            "c",
            PageType::Checks,
            json!({}),
            Some(checks.clone()),
        ))
        .unwrap();
    home.store
        .publish(input("c", PageType::Checks, json!({}), None))
        .unwrap();
    let page = home.store.page(&id("c")).unwrap();
    assert_eq!(page.state, checks);
    assert_eq!(page.revision, 1);
}

#[test]
fn republish_reopens_closed_question_page() {
    let home = Home::new();
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    let result = json!({"heading": "Done", "text": "Applied.", "rows": [
        {"name": "Secret Source", "url": "https://example.com/1", "outcome": "Applied"}
    ]});
    let revision = home
        .store
        .patch_state(
            &id("p"),
            json!({"status": "Applied", "result": result, "closed": true, "updated": "2026-12-02T16:10:00Z"}),
            None,
        )
        .unwrap();
    assert_eq!(revision, 2);
    let summary = home.store.pages().unwrap().remove(0);
    assert!(summary.closed);

    let published = home
        .store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    assert_eq!(published.version, 2);
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.state, json!({"updated": "2026-12-02T16:10:00Z"}));
    assert_eq!(page.revision, 3);
    assert!(!home.store.pages().unwrap()[0].closed);

    // A report page reopens the same way.
    home.store
        .publish(input(
            "r",
            PageType::Report,
            json!({"format": "markdown", "body": "# Hi"}),
            Some(json!({"status": "Read", "closed": true})),
        ))
        .unwrap();
    home.store
        .publish(input(
            "r",
            PageType::Report,
            json!({"format": "html", "body": "<p>Hi</p>"}),
            None,
        ))
        .unwrap();
    let page = home.store.page(&id("r")).unwrap();
    assert_eq!(page.state, json!({}));
    assert_eq!(page.revision, 2);
}

#[test]
fn republish_clears_rewriting() {
    let home = Home::new();
    let report = json!({"format": "markdown", "body": "# Hi"});
    let updated = "2026-12-28T10:00:00Z";
    for (page, t, data, state, kept) in [
        (
            "p",
            PageType::Options,
            options_data(),
            json!({"rewriting": true, "status": "Redoing it", "updated": updated}),
            json!({"updated": updated}),
        ),
        (
            "r",
            PageType::Report,
            report,
            json!({"rewriting": true}),
            json!({}),
        ),
    ] {
        home.store
            .publish(input(page, t, data.clone(), None))
            .unwrap();
        home.store.patch_state(&id(page), state, None).unwrap();
        home.store.publish(input(page, t, data, None)).unwrap();
        let view = home.store.page(&id(page)).unwrap();
        assert_eq!(view.state, kept, "{page}");
        assert_eq!((view.version, view.revision), (2, 3), "{page}");
    }
}

#[test]
fn create_only_on_existing_page_is_exists() {
    let home = Home::new();
    let mut first = input("p", PageType::Options, options_data(), None);
    first.create_only = true;
    home.store.publish(first).unwrap();

    let mut data = options_data();
    data["summary"] = json!("Changed");
    let mut second = input("p", PageType::Options, data, None);
    second.create_only = true;
    second.title = "Another Title".into();
    second.session = SessionId(SESSION_B.into());
    assert!(matches!(home.store.publish(second), Err(Error::Exists)));

    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.version, 1);
    assert_eq!(page.title, "A Page");
    assert_eq!(page.data, options_data());
    assert_eq!(page.session, SessionId(SESSION_A.into()));
    assert_eq!(home.count("page_versions"), 1);
}

#[test]
fn publish_from_other_session_takes_over_and_repoints() {
    let home = Home::new();
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    home.store
        .publish(input("other", PageType::Options, options_data(), None))
        .unwrap();

    // Answers are written directly here; the answer API arrives in group 3.
    // Ids are ULID text, as the store writes them.
    let aid = |n: u32| format!("{n:0>26}");
    let raw = home.raw();
    for (n, page, status, token) in [
        (1, "p", "held", None),
        (2, "p", "claimed", Some("00ff")),
        (3, "p", "taken", None),
        (4, "other", "held", None),
    ] {
        raw.execute(
            "INSERT INTO answers (id, page_id, version, kind, client_id, data_json, made_ms,
                                  made_by_person, status, claim_token, lease_until_ms)
             VALUES (?1, ?2, 1, 'answer', ?1, '{}', 1, 1, ?3, ?4, ?5)",
            rusqlite::params![aid(n), page, status, token, token.map(|_| i64::MAX)],
        )
        .unwrap();
    }

    let mut takeover = input("p", PageType::Options, options_data(), None);
    takeover.session = SessionId(SESSION_B.into());
    let published = home.store.publish(takeover).unwrap();
    assert_eq!(published.took_over_from, Some(SessionId(SESSION_A.into())));
    assert_eq!(
        home.store.page(&id("p")).unwrap().session,
        SessionId(SESSION_B.into())
    );

    let owners: Vec<(String, String, String, Option<String>)> = raw
        .prepare(
            "SELECT a.id, a.status, p.session_id, a.claim_token
               FROM answers a JOIN pages p ON p.id = a.page_id ORDER BY a.id",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let s = |x: &str| x.to_owned();
    assert_eq!(
        owners,
        vec![
            (aid(1), s("held"), s(SESSION_B), None),
            (aid(2), s("claimed"), s(SESSION_B), Some(s("00ff"))),
            (aid(3), s("taken"), s(SESSION_B), None),
            (aid(4), s("held"), s(SESSION_A), None),
        ]
    );

    // Publishing again from the owner is not a take-over.
    let mut again = input("p", PageType::Options, options_data(), None);
    again.session = SessionId(SESSION_B.into());
    assert_eq!(home.store.publish(again).unwrap().took_over_from, None);
}

/// A Held message on page `p`, submitted through the store.
fn held_message(home: &Home) -> ao_core::model::AnswerId {
    home.store
        .submit_answer(ao_core::SubmitInput {
            page: id("p"),
            version: home.store.page(&id("p")).unwrap().version,
            kind: ao_core::model::AnswerKind::Message,
            client_id: ulid::Ulid::generate().to_string(),
            data: json!({"text": "hi"}),
            anchor: None,
            made_by_person: true,
        })
        .unwrap()
}

fn open_run(home: &Home, session: &str) {
    home.raw()
        .execute(
            "INSERT INTO runs (id, session_id, started_ms) VALUES (?1, ?2, 1)",
            rusqlite::params![ulid::Ulid::generate().to_string(), session],
        )
        .unwrap();
}

#[test]
fn takeover_refused_while_owner_run_is_open() {
    let home = Home::new();
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    held_message(&home);
    open_run(&home, SESSION_A);

    let mut data = options_data();
    data["summary"] = json!("Changed");
    let mut takeover = input("p", PageType::Options, data, None);
    takeover.session = SessionId(SESSION_B.into());
    takeover.title = "Taken".into();
    let r = home.store.publish(takeover);
    assert!(matches!(r, Err(Error::RunOpen)), "{r:?}");

    // Nothing changed: same owner, version, title, data and held answers.
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.session, SessionId(SESSION_A.into()));
    assert_eq!(page.version, 1);
    assert_eq!(page.title, "A Page");
    assert_eq!(page.data, options_data());
    assert_eq!(home.count("page_versions"), 1);
    let a = SessionId(SESSION_A.into());
    let b = SessionId(SESSION_B.into());
    assert_eq!(home.store.held_count(&a).unwrap(), 1);
    assert_eq!(home.store.held_count(&b).unwrap(), 0);
    let sessions: i64 = home
        .raw()
        .query_row(
            "SELECT count(*) FROM sessions WHERE id = ?1",
            [SESSION_B],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(sessions, 0, "a refused publish records no session");

    // The owner may still republish during its own run.
    let published = home
        .store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    assert_eq!(published.version, 2);
    assert_eq!(published.took_over_from, None);

    // Another session's open run doesn't block a take-over of this page.
    home.store
        .publish(input("q", PageType::Options, options_data(), None))
        .unwrap();
    let mut other = input("q", PageType::Options, options_data(), None);
    other.session = SessionId("session-c".into());
    open_run(&home, SESSION_B);
    home.raw()
        .execute(
            "UPDATE runs SET ended_ms = 2 WHERE session_id = ?1",
            [SESSION_A],
        )
        .unwrap();
    assert_eq!(
        home.store.publish(other).unwrap().took_over_from,
        Some(SessionId(SESSION_A.into()))
    );
}

#[test]
fn takeover_allowed_after_run_closes() {
    let home = Home::new();
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    held_message(&home);
    open_run(&home, SESSION_A);
    let mut takeover = input("p", PageType::Options, options_data(), None);
    takeover.session = SessionId(SESSION_B.into());
    assert!(matches!(
        home.store.publish(takeover.clone()),
        Err(Error::RunOpen)
    ));

    assert_eq!(home.store.close_open_runs(5).unwrap(), 1);
    let published = home.store.publish(takeover).unwrap();
    assert_eq!(published.version, 2);
    assert_eq!(published.took_over_from, Some(SessionId(SESSION_A.into())));
    assert_eq!(
        home.store.held_count(&SessionId(SESSION_B.into())).unwrap(),
        1
    );
    assert_eq!(
        home.store.held_count(&SessionId(SESSION_A.into())).unwrap(),
        0
    );
}

#[test]
fn keeps_last_10_versions() {
    let home = Home::new();
    for n in 1..=12 {
        let published = home
            .store
            .publish(input(
                "p",
                PageType::Checks,
                json!({"summary": format!("round {n}")}),
                None,
            ))
            .unwrap();
        assert_eq!(published.version, n);
    }
    let versions: Vec<u32> = home
        .raw()
        .prepare("SELECT version FROM page_versions WHERE page_id = 'p' ORDER BY version")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(versions, (3..=12).collect::<Vec<_>>());
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.version, 12);
    assert_eq!(page.data, json!({"summary": "round 12"}));
}

#[test]
fn version_data_reads_kept_versions_only() {
    let home = Home::new();
    let total = ao_core::pages::VERSIONS_KEPT + 2;
    for n in 1..=total {
        home.store
            .publish(input(
                "p",
                PageType::Checks,
                json!({"summary": format!("round {n}")}),
                None,
            ))
            .unwrap();
    }
    let before = home.dump();
    let oldest_kept = total - ao_core::pages::VERSIONS_KEPT + 1;
    assert_eq!(
        home.store.version_data(&id("p"), oldest_kept).unwrap(),
        (
            PageType::Checks,
            json!({"summary": format!("round {oldest_kept}")})
        )
    );
    assert_eq!(
        home.store.version_data(&id("p"), total).unwrap(),
        (
            PageType::Checks,
            json!({"summary": format!("round {total}")})
        )
    );
    // Pruned, never published, and no version 0.
    for gone in [1, oldest_kept - 1, total + 1, 0] {
        assert!(
            matches!(
                home.store.version_data(&id("p"), gone),
                Err(Error::VersionGone)
            ),
            "version {gone}"
        );
    }
    assert!(matches!(
        home.store.version_data(&id("nope"), 1),
        Err(Error::NotFound)
    ));
    // Read-only: nothing changed.
    assert_eq!(home.dump(), before);
}

#[test]
fn rejects_data_over_512_kib_without_partial_write() {
    let home = Home::new();
    let data = json!({"summary": "x".repeat(512 * 1024)});
    assert_too_large(
        home.store.publish(input("p", PageType::Checks, data, None)),
        "bytes",
    );
    home.assert_empty();

    // Just under the limit is accepted.
    let overhead = json!({"summary": ""}).to_string().len();
    let data = json!({"summary": "x".repeat(512 * 1024 - overhead)});
    home.store
        .publish(input("p", PageType::Checks, data, None))
        .unwrap();
}

#[test]
fn rejects_depth_over_32() {
    let home = Home::new();
    // The data object is level 1, so 31 arrays inside it make 32 levels.
    let mut deep = json!({"questions": [], "summary": "s"});
    deep["extra"] = nested(31);
    assert_too_large(
        home.store.publish(input(
            "p",
            PageType::Options,
            json!({"x": nested(32)}),
            None,
        )),
        "depth",
    );
    home.assert_empty();
    // 32 levels passes the limit check and fails only on shape.
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, deep, None)),
        "extra",
    );
    // The same limit applies to seeded state.
    assert_too_large(
        home.store.publish(input(
            "p",
            PageType::Work,
            json!({}),
            Some(json!({"items": nested(32)})),
        )),
        "depth",
    );
    home.assert_empty();
}

#[test]
fn rejects_more_than_20000_nodes() {
    let home = Home::new();
    // The object, the array and 20,000 strings make 20,002 nodes.
    let order: Vec<Value> = (0..20_000).map(|_| json!("s")).collect();
    assert_too_large(
        home.store.publish(input(
            "p",
            PageType::Checks,
            json!({}),
            Some(json!({"order": order})),
        )),
        "nodes",
    );
    let pros: Vec<Value> = (0..20_000).map(|_| json!("x")).collect();
    let data = json!({"questions": [{"id": "q", "title": "Q", "options": [{"id": "a", "name": "A", "pros": pros}]}]});
    assert_too_large(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "nodes",
    );
    home.assert_empty();

    // Exactly 20,000 nodes is allowed: the object, the array and 19,998 strings.
    let order: Vec<Value> = (0..19_998).map(|_| json!("s")).collect();
    home.store
        .publish(input(
            "p",
            PageType::Checks,
            json!({}),
            Some(json!({"order": order})),
        ))
        .unwrap();
}

#[test]
fn rejects_state_over_512_kib() {
    let home = Home::new();
    let big = json!({"status": "x".repeat(512 * 1024)});
    assert_too_large(
        home.store
            .publish(input("p", PageType::Options, options_data(), Some(big))),
        "bytes",
    );
    home.assert_empty();

    home.store
        .publish(input(
            "p",
            PageType::Options,
            options_data(),
            Some(json!({"status": "x".repeat(300 * 1024)})),
        ))
        .unwrap();
    // Each part is under the limit, but the merged state is not.
    assert_too_large(
        home.store
            .patch_state(&id("p"), json!({"updated": "y".repeat(300 * 1024)}), None),
        "bytes",
    );
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.revision, 1);
    assert!(page.state.get("updated").is_none());
}

#[test]
fn rejects_options_with_duplicate_ids() {
    let home = Home::new();
    let data = json!({"questions": [{
        "id": "q1", "title": "Q",
        "options": [{"id": "a", "name": "A"}, {"id": "a", "name": "Also A"}]
    }]});
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "questions[0].options[1].id",
    );
    let data = json!({"questions": [
        {"id": "q1", "title": "Q", "options": []},
        {"id": "q1", "title": "Q again", "options": []}
    ]});
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "questions[1].id",
    );
    let data = json!({"questions": [{"id": "", "title": "Q", "options": []}]});
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "questions[0].id",
    );
    home.assert_empty();
}

#[test]
fn rejects_missing_required_field_names_path() {
    let home = Home::new();
    let data = json!({"questions": [{"id": "q1", "title": "Q"}]});
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "questions[0].options",
    );
    // Unknown fields name their path too, including dropped it-pages fields.
    let mut data = options_data();
    data["version"] = json!("v1");
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "version",
    );
    let mut data = options_data();
    data["questions"][0]["options"][1]["colour"] = json!("red");
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "questions[0].options[1].colour",
    );
    // A wrong type names the field.
    let data = json!({"questions": [{"id": "q1", "title": 7, "options": []}]});
    assert_invalid(
        home.store
            .publish(input("p", PageType::Options, data, None)),
        "questions[0].title",
    );
    // Data must be an object, and so must every nested shape: an array
    // never stands in for one.
    assert_invalid(
        home.store
            .publish(input("p", PageType::Checks, json!([]), None)),
        "data",
    );
    assert_invalid(
        home.store.publish(input(
            "p",
            PageType::Checks,
            json!(["s", null, null, null]),
            None,
        )),
        "data",
    );
    assert_invalid(
        home.store.publish(input(
            "p",
            PageType::Checks,
            json!({"item": ["n", "https://example.com"]}),
            None,
        )),
        "item",
    );
    // An enum value must be one of its strings, not an object.
    assert_invalid(
        home.store.publish(input(
            "p",
            PageType::Checks,
            json!({}),
            Some(json!({"steps": {"a": {"name": "A", "state": {"pass": null}}}})),
        )),
        r#"steps["a"].state"#,
    );
    home.assert_empty();
}

#[test]
fn report_requires_format() {
    let home = Home::new();
    assert_invalid(
        home.store
            .publish(input("r", PageType::Report, json!({"body": "# Hi"}), None)),
        "format",
    );
    assert_invalid(
        home.store.publish(input(
            "r",
            PageType::Report,
            json!({"format": "pdf", "body": "# Hi"}),
            None,
        )),
        "format",
    );
    home.assert_empty();
    home.store
        .publish(input(
            "r",
            PageType::Report,
            json!({"format": "markdown", "body": "# Hi"}),
            None,
        ))
        .unwrap();
}

#[test]
fn rejects_title_over_200_chars() {
    let home = Home::new();
    let mut i = input("p", PageType::Options, options_data(), None);
    i.title = "é".repeat(201);
    assert_invalid(home.store.publish(i), "title");
    home.assert_empty();

    // 200 characters is fine, even when it is more than 200 bytes.
    let mut i = input("p", PageType::Options, options_data(), None);
    i.title = "é".repeat(200);
    home.store.publish(i).unwrap();
}

#[test]
fn rejects_bad_session_id() {
    let home = Home::new();
    let long = "s".repeat(129);
    for bad in [
        "",
        "-x",
        "--exec=evil",
        "a\nb",
        "a b",
        "../x",
        "a/b",
        "é",
        long.as_str(),
    ] {
        let mut i = input("p", PageType::Checks, json!({}), None);
        i.session = SessionId(bad.into());
        assert_invalid(home.store.publish(i), "session");
        home.assert_empty();
        assert!(SessionId::parse(bad).is_err(), "{bad:?}");
    }
    // Ids in use today still pass: plain names, UUIDs, 128 characters.
    let max = "s".repeat(128);
    for (n, good) in [
        "session-a",
        "3f2a9c1e-7b4d-4e8a-9f60-1c2d3e4f5a6b",
        "Session_B-2",
        max.as_str(),
    ]
    .into_iter()
    .enumerate()
    {
        let mut i = input(&format!("p{n}"), PageType::Checks, json!({}), None);
        i.session = SessionId::parse(good).unwrap();
        home.store.publish(i).unwrap();
    }
}

#[test]
fn rejects_relative_or_empty_folder() {
    let home = Home::new();
    for (folder, records_dir, want) in [
        ("rel/dir", "/work/config", "folder"),
        ("", "/work/config", "folder"),
        ("/work/project", "", "records_dir"),
        ("/work/project", "config", "records_dir"),
    ] {
        let mut i = input("p", PageType::Checks, json!({}), None);
        i.folder = PathBuf::from(folder);
        i.records_dir = PathBuf::from(records_dir);
        assert_invalid(home.store.publish(i), want);
        home.assert_empty();
    }
}

#[test]
fn rejects_url_with_disallowed_scheme() {
    let home = Home::new();
    let data = json!({"asks": [
        {"id": "a", "name": "Fine", "change": "c", "url": "https://example.com"},
        {"id": "b", "name": "Bad", "change": "c", "url": "javascript:alert(1)"}
    ]});
    assert_invalid(
        home.store
            .publish(input("d", PageType::Decisions, data, None)),
        "asks[1].url",
    );
    for bad in [
        "JavaScript:x",
        " javascript:x",
        "data:text/html,x",
        "/relative",
        "ftp://x",
    ] {
        let data = json!({"item": {"name": "n", "url": bad}});
        assert_invalid(
            home.store.publish(input("c", PageType::Checks, data, None)),
            "item.url",
        );
    }
    // State is checked too, including pageUrl and nested pr links.
    let mut row = work_row("w");
    row["pageUrl"] = json!("file:///etc/passwd");
    assert_invalid(
        home.store.publish(input(
            "w",
            PageType::Work,
            json!({}),
            Some(json!({"items": {"k": row}})),
        )),
        r#"items["k"].pageUrl"#,
    );
    let mut row = work_row("w");
    row["pr"] = json!({"name": "PR", "url": "vbscript:x"});
    assert_invalid(
        home.store.publish(input(
            "w",
            PageType::Work,
            json!({}),
            Some(json!({"items": {"k": row}})),
        )),
        r#"items["k"].pr.url"#,
    );
    home.assert_empty();

    for good in [
        "http://x",
        "HTTPS://example.com/a",
        "mailto:someone@example.com",
    ] {
        let data = json!({"item": {"name": "n", "url": good}});
        home.store
            .publish(input("c", PageType::Checks, data, None))
            .unwrap();
    }
    home.store
        .publish(input("w", PageType::Work, json!({}), None))
        .unwrap();
    let mut row = work_row("w");
    row["url"] = json!("javascript:x");
    assert_invalid(
        home.store
            .patch_state(&id("w"), json!({"items": {"a.b": row}}), None),
        r#"items["a.b"].url"#,
    );
}

#[test]
fn rejects_check_step_with_unknown_state() {
    let home = Home::new();
    let state = json!({"steps": {"flux": {"name": "Flux", "state": "maybe"}}});
    assert_invalid(
        home.store
            .publish(input("c", PageType::Checks, json!({}), Some(state))),
        r#"steps["flux"].state"#,
    );
    home.assert_empty();

    home.store
        .publish(input("c", PageType::Checks, json!({}), None))
        .unwrap();
    assert_invalid(
        home.store.patch_state(
            &id("c"),
            json!({"steps": {"s.v.c": {"name": "Svc", "state": "done"}}}),
            None,
        ),
        r#"steps["s.v.c"].state"#,
    );
    for state in ["pending", "running", "pass", "fail", "skipped"] {
        home.store
            .patch_state(
                &id("c"),
                json!({"steps": {"svc": {"name": "Svc", "state": state}}}),
                None,
            )
            .unwrap();
    }
}

#[test]
fn rewriting_is_state_on_question_pages_and_reports_only() {
    let home = Home::new();
    for t in PageType::ALL {
        let mut page = fixture_input(t.as_str());
        page.state = None;
        let page_id = page.id.clone();
        home.store.publish(page).unwrap();
        let patch = |value: Value| {
            home.store
                .patch_state(&page_id, json!({"rewriting": value}), None)
        };
        if matches!(t, PageType::Checks | PageType::Work) {
            for value in [true, false] {
                assert_invalid(patch(json!(value)), "rewriting");
            }
            assert_eq!(home.store.page(&page_id).unwrap().state, json!({}), "{t}");
            continue;
        }
        for value in [true, false] {
            patch(json!(value)).unwrap_or_else(|e| panic!("{t}: {e}"));
            assert_eq!(
                home.store.page(&page_id).unwrap().state,
                json!({"rewriting": value}),
                "{t}"
            );
        }
        assert_invalid(patch(json!("yes")), "rewriting");
        patch(Value::Null).unwrap();
        assert_eq!(home.store.page(&page_id).unwrap().state, json!({}), "{t}");
        // A stored null, as a seed may hold, reads as absent.
        match shapes::parse_state(*t, &json!({"rewriting": null})).unwrap() {
            shapes::PageState::Question(s) => assert!(!s.rewriting),
            shapes::PageState::Report(s) => assert!(!s.rewriting),
            other => panic!("{t}: {other:?}"),
        }
    }
}

#[test]
fn defaults_are_applied_in_validation_not_stored() {
    let home = Home::new();
    let options = json!({"questions": [{
        "id": "q", "title": "Q", "options": [{"id": "a", "name": "A"}]
    }]});
    let decisions = json!({"asks": [
        {"id": "a", "name": "A", "change": "c", "reason": "r", "ifRejected": "n"}]});
    // Published before `ifRejected`.
    let older = json!({"asks": [{"id": "a", "name": "A", "change": "c"}]});
    let work = json!({"summary": "s"});

    match shapes::parse_data(PageType::Options, &options).unwrap() {
        PageData::Options(d) => {
            assert!(d.allow_note);
            assert!(d.questions[0].other);
        }
        other => panic!("{other:?}"),
    }
    for (data, buttons) in [
        (&decisions, &["Approve", "Reject"][..]),
        (&older, &["Approve", "Reject", "Defer"]),
    ] {
        match shapes::parse_data(PageType::Decisions, data).unwrap() {
            PageData::Decisions(d) => assert_eq!(d.asks[0].buttons(), buttons),
            other => panic!("{other:?}"),
        }
    }
    match shapes::parse_data(PageType::Work, &work).unwrap() {
        PageData::Work(d) => assert_eq!((d.done_days, d.stale_hours), (14, 48)),
        other => panic!("{other:?}"),
    }
    // Set values win over defaults.
    let set = json!({"allowNote": false, "questions": [{
        "id": "q", "title": "Q", "other": false, "options": []
    }]});
    match shapes::parse_data(PageType::Options, &set).unwrap() {
        PageData::Options(d) => assert!(!d.allow_note && !d.questions[0].other),
        other => panic!("{other:?}"),
    }

    for (page, t, data) in [
        ("o", PageType::Options, options),
        ("d", PageType::Decisions, decisions),
        ("w", PageType::Work, work),
    ] {
        home.store
            .publish(input(page, t, data.clone(), None))
            .unwrap();
        assert_eq!(home.store.page(&id(page)).unwrap().data, data);
    }
}

#[test]
fn pages_lists_every_page() {
    let home = Home::new();
    assert!(home.store.pages().unwrap().is_empty());
    home.store
        .publish(input("a-options", PageType::Options, options_data(), None))
        .unwrap();
    home.store
        .publish(input("a-options", PageType::Options, options_data(), None))
        .unwrap();
    home.store
        .publish(input("b-checks", PageType::Checks, json!({}), None))
        .unwrap();
    let mut work = input("c-work", PageType::Work, json!({}), None);
    work.session = SessionId(SESSION_B.into());
    work.title = "Work Status".into();
    home.store.publish(work).unwrap();

    let mut pages = home.store.pages().unwrap();
    pages.sort_by(|a, b| a.id.cmp(&b.id));
    let got: Vec<(&str, PageType, u32, &str, &str, u64, bool)> = pages
        .iter()
        .map(|p| {
            (
                p.id.as_str(),
                p.page_type,
                p.version,
                p.title.as_str(),
                p.session.0.as_str(),
                p.revision,
                p.closed,
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "a-options",
                PageType::Options,
                2,
                "A Page",
                SESSION_A,
                1,
                false
            ),
            (
                "b-checks",
                PageType::Checks,
                1,
                "A Page",
                SESSION_A,
                1,
                false
            ),
            (
                "c-work",
                PageType::Work,
                1,
                "Work Status",
                SESSION_B,
                1,
                false
            ),
        ]
    );
    assert!(pages.iter().all(|p| p.created_ms > 0));
}

#[test]
fn patch_state_merges_and_bumps_revision() {
    let home = Home::new();
    home.store
        .publish(input(
            "c",
            PageType::Checks,
            json!({}),
            Some(json!({
                "status": "Running",
                "order": ["a", "b"],
                "steps": {"a": {"name": "A", "state": "running", "detail": "d"}}
            })),
        ))
        .unwrap();
    let revision = home
        .store
        .patch_state(
            &id("c"),
            json!({
                "order": ["b"],
                "steps": {"a": {"state": "pass", "detail": null}, "b": {"name": "B", "state": "pending"}}
            }),
            Some(1),
        )
        .unwrap();
    assert_eq!(revision, 2);
    let page = home.store.page(&id("c")).unwrap();
    assert_eq!(page.revision, 2);
    assert_eq!(
        page.state,
        json!({
            "status": "Running",
            "order": ["b"],
            "steps": {"a": {"name": "A", "state": "pass"}, "b": {"name": "B", "state": "pending"}}
        })
    );
    assert_eq!(page.version, 1);
    assert!(matches!(
        home.store.patch_state(&id("missing"), json!({}), None),
        Err(Error::NotFound)
    ));
}

#[test]
fn patch_state_with_stale_if_revision_fails() {
    let home = Home::new();
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    home.store
        .patch_state(&id("p"), json!({"status": "One"}), Some(1))
        .unwrap();
    match home
        .store
        .patch_state(&id("p"), json!({"status": "Two"}), Some(1))
    {
        Err(Error::RevisionMismatch { current }) => assert_eq!(current, 2),
        other => panic!("expected RevisionMismatch, got {other:?}"),
    }
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.state, json!({"status": "One"}));
    assert_eq!(page.revision, 2);
}

#[test]
fn null_in_patch_deletes_work_row_only() {
    let home = Home::new();
    let state = json!({"items": {
        "11791": work_row("Visitor sign-in"),
        "11457": work_row("Trace sampling"),
        "11394": work_row("Retire CloudConsole")
    }});
    home.store
        .publish(input("work-status", PageType::Work, json!({}), Some(state)))
        .unwrap();
    home.store
        .patch_state(&id("work-status"), json!({"items": {"11457": null}}), None)
        .unwrap();
    let page = home.store.page(&id("work-status")).unwrap();
    assert_eq!(
        page.state,
        json!({"items": {
            "11791": work_row("Visitor sign-in"),
            "11394": work_row("Retire CloudConsole")
        }})
    );
    assert_eq!(page.revision, 2);
}

#[test]
fn patch_state_rejecting_bad_shape_writes_nothing() {
    let home = Home::new();
    let state = json!({"items": {"k": work_row("w")}});
    home.store
        .publish(input("w", PageType::Work, json!({}), Some(state.clone())))
        .unwrap();
    // Removing a required field breaks the row.
    assert_invalid(
        home.store
            .patch_state(&id("w"), json!({"items": {"k": {"stage": null}}}), None),
        r#"items["k"].stage"#,
    );
    // An unknown top-level field.
    assert_invalid(
        home.store
            .patch_state(&id("w"), json!({"order": ["k"]}), None),
        "order",
    );
    // A patch that replaces the whole state with a non-object.
    assert_invalid(home.store.patch_state(&id("w"), json!([1]), None), "state");
    // A question page's `closed` must be a boolean.
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    assert_invalid(
        home.store
            .patch_state(&id("p"), json!({"closed": "yes"}), None),
        "closed",
    );

    let page = home.store.page(&id("w")).unwrap();
    assert_eq!(page.state, state);
    assert_eq!(page.revision, 1);
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.state, json!({}));
    assert_eq!(page.revision, 1);
}

/// The types whose new version opens a round, which a page may change
/// between.
const ROUND_TYPES: [PageType; 6] = [
    PageType::Options,
    PageType::Decisions,
    PageType::Plan,
    PageType::Draft,
    PageType::Report,
    PageType::Blocks,
];

/// A publish of page `p` as `page_type`, with its fixture's data and no
/// state.
fn as_type(page_type: PageType, session: &str) -> PublishInput {
    let data = fixture(page_type.as_str())["data"].clone();
    let mut i = input("p", page_type, data, None);
    i.session = SessionId(session.into());
    i
}

/// The publish fails with `TypeChangeRefused`, writes no row and sends no
/// event.
#[track_caller]
fn assert_type_refused(
    home: &Home,
    input: PublishInput,
    want: PageType,
    want_why: TypeChangeRefusal,
) {
    let mut rx = home.store.subscribe();
    let before = home.dump();
    match home.store.publish(input) {
        Err(Error::TypeChangeRefused { current, why }) => {
            assert_eq!((current, why), (want, want_why));
        }
        other => panic!("expected TypeChangeRefused, got {other:?}"),
    }
    assert_eq!(home.dump(), before);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn page_changes_between_every_pair_of_round_types() {
    for from in ROUND_TYPES {
        for to in ROUND_TYPES.into_iter().filter(|to| *to != from) {
            let home = Home::new();
            home.store.publish(as_type(from, SESSION_A)).unwrap();
            let next = as_type(to, SESSION_A);
            let data = next.data.clone();
            let published = home
                .store
                .publish(next)
                .unwrap_or_else(|e| panic!("{from} to {to}: {e}"));
            assert_eq!(published.version, 2, "{from} to {to}");
            assert_eq!(published.changed_type_from, Some(from), "{from} to {to}");
            assert_eq!(published.took_over_from, None);

            let page = home.store.page(&id("p")).unwrap();
            assert_eq!((page.page_type, page.version), (to, 2));
            assert_eq!(page.data, data);
            let listed = home.store.pages().unwrap();
            assert_eq!(listed.len(), 1);
            assert_eq!((listed[0].page_type, listed[0].version), (to, 2));
        }
    }
}

#[test]
fn same_type_reports_no_type_change() {
    for page_type in ROUND_TYPES {
        let home = Home::new();
        // The first version, the owner's next one, and a take-over.
        for session in [SESSION_A, SESSION_A, SESSION_B] {
            let published = home.store.publish(as_type(page_type, session)).unwrap();
            assert_eq!(published.changed_type_from, None, "{page_type}");
        }
        assert_eq!(home.store.page(&id("p")).unwrap().page_type, page_type);
    }
}

#[test]
fn type_change_checks_data_as_the_new_type() {
    let home = Home::new();
    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    home.assert_publish_writes_nothing(
        input("p", PageType::Plan, options_data(), None),
        "sections",
    );
    // The checks only a publish makes run as the new type too.
    let no_reason = ask("a", json!({"ifRejected": "It stays."}));
    assert_unclear(
        &home,
        PageType::Decisions,
        json!({"asks": [no_reason]}),
        "asks[0].reason",
    );
    let mut no_why = as_type(PageType::Plan, SESSION_A);
    no_why.data["questions"][0]["options"][0]["why"] = Value::Null;
    let before = home.dump();
    match home.store.publish(no_why) {
        Err(Error::MissingWhy { path }) => assert_eq!(path, "questions[0].options[0].why"),
        other => panic!("expected MissingWhy, got {other:?}"),
    }
    assert_eq!(home.dump(), before);

    let page = home.store.page(&id("p")).unwrap();
    assert_eq!((page.page_type, page.version), (PageType::Options, 1));
    assert_eq!(page.data, options_data());
}

#[test]
fn checks_and_work_pages_keep_their_type() {
    let live = [PageType::Checks, PageType::Work];
    for from in PageType::ALL.iter().copied() {
        let home = Home::new();
        let f = fixture(from.as_str());
        home.store
            .publish(input("p", from, f["data"].clone(), f.get("state").cloned()))
            .unwrap();
        for to in PageType::ALL.iter().copied().filter(|to| *to != from) {
            if !live.contains(&from) && !live.contains(&to) {
                continue;
            }
            // The same answer whoever asks, and whatever the owner is doing.
            assert_type_refused(
                &home,
                as_type(to, SESSION_A),
                from,
                TypeChangeRefusal::LiveRows,
            );
            assert_type_refused(
                &home,
                as_type(to, SESSION_B),
                from,
                TypeChangeRefusal::LiveRows,
            );
        }
        let page = home.store.page(&id("p")).unwrap();
        assert_eq!((page.page_type, page.version), (from, 1));
        assert_eq!(page.state, f.get("state").cloned().unwrap_or(json!({})));
    }

    // An id that must be new is refused for that first.
    let home = Home::new();
    home.store
        .publish(as_type(PageType::Work, SESSION_A))
        .unwrap();
    let mut create_only = as_type(PageType::Options, SESSION_A);
    create_only.create_only = true;
    assert!(matches!(
        home.store.publish(create_only),
        Err(Error::Exists)
    ));
}

#[test]
fn other_session_cannot_change_a_type() {
    let home = Home::new();
    home.store
        .publish(as_type(PageType::Options, SESSION_A))
        .unwrap();
    let refuse = || {
        assert_type_refused(
            &home,
            as_type(PageType::Plan, SESSION_B),
            PageType::Options,
            TypeChangeRefusal::NotOwner,
        );
    };
    refuse();
    // The type is checked before the owner's open run.
    open_run(&home, SESSION_A);
    refuse();
    home.store.close_open_runs(5).unwrap();
    assert_eq!(
        home.store.page(&id("p")).unwrap().session,
        SessionId(SESSION_A.into())
    );

    let taken = home
        .store
        .publish(as_type(PageType::Options, SESSION_B))
        .unwrap();
    assert_eq!(taken.version, 2);
    assert_eq!(taken.took_over_from, Some(SessionId(SESSION_A.into())));
    assert_eq!(taken.changed_type_from, None);

    let changed = home
        .store
        .publish(as_type(PageType::Plan, SESSION_B))
        .unwrap();
    assert_eq!(changed.version, 3);
    assert_eq!(changed.took_over_from, None);
    assert_eq!(changed.changed_type_from, Some(PageType::Options));
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.page_type, PageType::Plan);
    assert_eq!(page.session, SessionId(SESSION_B.into()));
}

#[test]
fn earlier_version_reads_with_its_own_type() {
    let home = Home::new();
    let options = as_type(PageType::Options, SESSION_A);
    let plan = as_type(PageType::Plan, SESSION_A);
    let want = [
        (PageType::Options, options.data.clone()),
        (PageType::Plan, plan.data.clone()),
    ];
    home.store.publish(options).unwrap();
    home.store.publish(plan).unwrap();
    for (version, want) in (1..).zip(want) {
        let read = home.store.version_data(&id("p"), version).unwrap();
        assert_eq!(read, want, "version {version}");
    }

    // The store never writes an empty type, and reading one fails.
    home.raw()
        .execute("UPDATE page_versions SET type = '' WHERE version = 1", [])
        .unwrap();
    let read = home.store.version_data(&id("p"), 1);
    assert!(matches!(read, Err(Error::Db(_))), "{read:?}");
}

#[test]
fn type_change_empties_the_state() {
    let home = Home::new();
    let patch = |patch: Value| home.store.patch_state(&id("p"), patch, None).unwrap();
    let read = || {
        let page = home.store.page(&id("p")).unwrap();
        (page.page_type, page.state, page.revision)
    };
    home.store
        .publish(as_type(PageType::Options, SESSION_A))
        .unwrap();
    assert_eq!(patch(json!({"updated": "2026-12-31T10:00:00Z"})), 2);

    // `updated` belongs to question pages: left behind, it would make every
    // later patch of the report fail.
    let mut rx = home.store.subscribe();
    home.store
        .publish(as_type(PageType::Report, SESSION_A))
        .unwrap();
    assert_eq!(read(), (PageType::Report, json!({}), 3));
    match rx.try_recv().unwrap().event {
        Event::PageChanged {
            version, revision, ..
        } => assert_eq!((version, revision), (2, 3)),
        other => panic!("expected PageChanged, got {other:?}"),
    }
    patch(json!({"status": "Read", "closed": true}));
    let charts = json!({"loss": {"series": [{"name": "train", "y": [2, 1]}]}});
    assert_eq!(patch(json!({"charts": charts})), 5);

    // And `charts` to reports. State given with a later version is ignored,
    // as for any page that exists.
    let mut decisions = as_type(PageType::Decisions, SESSION_A);
    decisions.state = Some(json!({"status": "Seed"}));
    home.store.publish(decisions).unwrap();
    assert_eq!(read(), (PageType::Decisions, json!({}), 6));
    patch(json!({"status": "Waiting", "closed": true}));

    // Every field goes, those a new version clears anyway included.
    home.store
        .publish(as_type(PageType::Plan, SESSION_A))
        .unwrap();
    assert_eq!(read(), (PageType::Plan, json!({}), 8));
    // With nothing to empty, the revision stays.
    home.store
        .publish(as_type(PageType::Blocks, SESSION_A))
        .unwrap();
    assert_eq!(read(), (PageType::Blocks, json!({}), 8));
}

#[test]
fn unattended_request_is_cleared_by_plain_republish() {
    let home = Home::new();
    let requested = |page: &str| {
        let mut i = input(page, PageType::Options, options_data(), None);
        i.unattended_requested = true;
        i
    };
    let read = |home: &Home| {
        let page = home.store.page(&id("p")).unwrap();
        (
            page.version,
            page.unattended_requested_version,
            page.unattended_requested,
        )
    };
    home.store.publish(requested("p")).unwrap();
    assert_eq!(read(&home), (1, Some(1), true));

    home.store
        .publish(input("p", PageType::Options, options_data(), None))
        .unwrap();
    assert_eq!(read(&home), (2, None, false));

    // Asking again records the new version, and each version asks anew.
    home.store.publish(requested("p")).unwrap();
    assert_eq!(read(&home), (3, Some(3), true));
    home.store.publish(requested("p")).unwrap();
    assert_eq!(read(&home), (4, Some(4), true));

    // A request left behind on an older version (as a version-3 database
    // may hold) doesn't make the page requested.
    home.raw()
        .execute(
            "UPDATE pages SET unattended_requested_version = 3 WHERE id = 'p'",
            [],
        )
        .unwrap();
    assert_eq!(read(&home), (4, Some(3), false));
}

#[test]
fn takeover_without_request_clears_it() {
    let home = Home::new();
    let mut first = input("p", PageType::Options, options_data(), None);
    first.unattended_requested = true;
    home.store.publish(first).unwrap();
    assert!(home.store.page(&id("p")).unwrap().unattended_requested);

    let mut takeover = input("p", PageType::Options, options_data(), None);
    takeover.session = SessionId(SESSION_B.into());
    let published = home.store.publish(takeover).unwrap();
    assert_eq!(published.took_over_from, Some(SessionId(SESSION_A.into())));
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.version, 2);
    assert_eq!(page.unattended_requested_version, None);
    assert!(!page.unattended_requested);

    // A take-over that asks records its own version.
    let mut again = input("p", PageType::Options, options_data(), None);
    again.session = SessionId("session-c".into());
    again.unattended_requested = true;
    home.store.publish(again).unwrap();
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.unattended_requested_version, Some(3));
    assert!(page.unattended_requested);
}

/// The session's stored folder and config dir.
fn session_paths(home: &Home, session: &str) -> (String, String) {
    home.raw()
        .query_row(
            "SELECT folder, records_dir FROM sessions WHERE id = ?1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

fn publish_from(home: &Home, page: &str, folder: &str, config: &str) {
    let mut i = input(page, PageType::Checks, json!({}), None);
    i.folder = PathBuf::from(folder);
    i.records_dir = PathBuf::from(config);
    home.store.publish(i).unwrap();
}

#[test]
fn publish_does_not_move_hook_recorded_folder() {
    let home = Home::new();
    home.store
        .record_signal(
            &SessionId(SESSION_A.into()),
            &host(HOST_A),
            Path::new("/p"),
            Path::new("/c"),
            ao_core::Signal::Start,
            false,
            None,
            None,
            None,
            1,
        )
        .unwrap();
    publish_from(&home, "x", "/p/sub", "/c2");
    assert_eq!(session_paths(&home, SESSION_A), ("/p".into(), "/c".into()));
    publish_from(&home, "y", "/elsewhere", "/c3");
    assert_eq!(session_paths(&home, SESSION_A), ("/p".into(), "/c".into()));

    // Hooks still move them.
    home.store
        .record_signal(
            &SessionId(SESSION_A.into()),
            &host(HOST_A),
            Path::new("/p2"),
            Path::new("/c4"),
            ao_core::Signal::StopIdle,
            false,
            None,
            None,
            None,
            2,
        )
        .unwrap();
    assert_eq!(
        session_paths(&home, SESSION_A),
        ("/p2".into(), "/c4".into())
    );
}

#[test]
fn publish_sets_folder_before_any_hook() {
    let home = Home::new();
    publish_from(&home, "x", "/q", "/c");
    assert_eq!(session_paths(&home, SESSION_A), ("/q".into(), "/c".into()));
    publish_from(&home, "y", "/q/sub", "/c2");
    assert_eq!(
        session_paths(&home, SESSION_A),
        ("/q/sub".into(), "/c2".into())
    );
}

#[test]
fn publish_sets_host_with_the_folder() {
    let home = Home::new();
    let publish = |page: &str, folder: &str, from: &str| {
        let mut i = input(page, PageType::Checks, json!({}), None);
        i.folder = PathBuf::from(folder);
        i.host = host(from);
        home.store.publish(i).unwrap();
    };
    let stored = || -> (String, String) {
        home.raw()
            .query_row(
                "SELECT folder, host FROM sessions WHERE id = ?1",
                [SESSION_A],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    publish("x", "/q", HOST_A);
    assert_eq!(stored(), ("/q".into(), HOST_A.into()));
    publish("y", "/r", HOST_B);
    assert_eq!(stored(), ("/r".into(), HOST_B.into()));

    home.store
        .record_signal(
            &SessionId(SESSION_A.into()),
            &host(HOST_A),
            Path::new("/p"),
            Path::new("/c"),
            ao_core::Signal::Start,
            false,
            None,
            None,
            None,
            1,
        )
        .unwrap();
    assert_eq!(stored(), ("/p".into(), HOST_A.into()));
    publish("z", "/r", HOST_B);
    assert_eq!(stored(), ("/p".into(), HOST_A.into()));
}

#[test]
fn state_seed_with_explicit_nulls_uses_defaults() {
    let home = Home::new();
    let report = json!({"format": "markdown", "body": "# Hi"});
    let cases = [
        (
            "o",
            PageType::Options,
            options_data(),
            json!({"closed": null, "status": null, "result": null}),
        ),
        (
            "c",
            PageType::Checks,
            json!({}),
            json!({"order": null, "steps": null}),
        ),
        ("w", PageType::Work, json!({}), json!({"items": null})),
        ("r", PageType::Report, report, json!({"closed": null})),
    ];
    for (page, t, data, state) in cases {
        match shapes::parse_state(t, &state).unwrap() {
            shapes::PageState::Question(s) => assert!(!s.closed && s.result.is_none()),
            shapes::PageState::Checks(s) => assert!(s.order.is_empty() && s.steps.is_empty()),
            shapes::PageState::Work(s) => assert!(s.items.is_empty()),
            shapes::PageState::Report(s) => assert!(!s.closed),
        }
        home.store
            .publish(input(page, t, data.clone(), Some(state.clone())))
            .unwrap_or_else(|e| panic!("{page}: {e}"));
        // A republish validates its state the same way, then ignores it.
        home.store
            .publish(input(page, t, data, Some(state.clone())))
            .unwrap_or_else(|e| panic!("{page}: {e}"));
    }
    assert!(home.store.pages().unwrap().iter().all(|p| !p.closed));
    // Patching a null in deletes the key, as before.
    home.store
        .patch_state(&id("w"), json!({"items": {"k": work_row("w")}}), None)
        .unwrap();
    assert_eq!(
        home.store.page(&id("w")).unwrap().state,
        json!({"items": {"k": work_row("w")}})
    );
}

#[test]
fn text_depth_scan_skips_strings() {
    let ok = |text: &str, max| shapes::check_text_depth(text.as_bytes(), max).is_ok();
    assert!(ok(r#"[1]"#, 1));
    assert!(!ok(r#"[[1]]"#, 1));
    assert!(!ok(r#"{"a": {"b": 1}}"#, 1));
    // Brackets in strings, after escaped quotes and backslashes, don't count.
    assert!(ok(r#"["[[[{{{"]"#, 1));
    assert!(ok(r#"["a\"[[[["]"#, 1));
    assert!(ok(r#"["a\\", "b"]"#, 1));
    assert!(!ok(r#"["a\\", ["b"]]"#, 1));
    // Exactly the limit passes; one more is refused.
    let deep = |n: usize| format!("{}1{}", "[".repeat(n), "]".repeat(n));
    assert!(ok(&deep(shapes::MAX_DEPTH), shapes::MAX_DEPTH));
    assert!(matches!(
        shapes::check_text_depth(deep(200).as_bytes(), shapes::MAX_DEPTH),
        Err(Error::TooLarge { what: "depth" })
    ));
}

// ---------------------------------------------------------------------------
// Deleting pages

fn session_delete(session: &str) -> DeleteBy {
    DeleteBy::Session {
        session: SessionId(session.into()),
        force: false,
    }
}

fn person_delete(held_shown: u32) -> DeleteBy {
    DeleteBy::Person { held_shown }
}

/// Publishes `page` as an options page `versions` times, owned by session A.
fn publish_versions(home: &Home, page: &str, versions: u32) {
    for _ in 0..versions {
        home.store
            .publish(input(page, PageType::Options, options_data(), None))
            .unwrap();
    }
}

fn work_input(page: &str) -> PublishInput {
    input(
        page,
        PageType::Work,
        json!({}),
        Some(json!({"items": {"r1": work_row("Row")}})),
    )
}

#[test]
fn delete_removes_page_versions_state_and_answers() {
    let home = Home::new();
    publish_versions(&home, "p", 3);
    home.store
        .patch_state(&id("p"), json!({"status": "Working"}), None)
        .unwrap();
    // A Taken message and a set-aside Answer, which leaves the page waiting.
    home.submit("p", 3, AnswerKind::Message).unwrap();
    home.take_all(SESSION_A);
    let aside = home.submit("p", 3, AnswerKind::Answer).unwrap();
    home.store.set_aside(&[aside], "not needed", 1).unwrap();
    // Another page, which must be left alone.
    publish_versions(&home, "other", 1);
    home.submit("other", 1, AnswerKind::Message).unwrap();
    // The session's closed run.
    home.raw()
        .execute(
            "INSERT INTO runs (id, session_id, started_ms, ended_ms, outcome, answer_ids_json)
             VALUES ('r1', ?1, 1, 2, 'done', ?2)",
            rusqlite::params![SESSION_A, format!("[\"{aside}\"]")],
        )
        .unwrap();
    let listed = |home: &Home| home.store.pages().unwrap().iter().any(|p| p.id == id("p"));
    let waiting = |home: &Home| {
        home.store
            .waiting_on_you()
            .unwrap()
            .iter()
            .any(|p| p.id == id("p"))
    };
    assert!(listed(&home) && waiting(&home));
    let before = home.dump();
    let table = |dump: &[(String, Vec<String>)], name: &str| {
        dump.iter().find(|(t, _)| t == name).unwrap().1.clone()
    };

    let deleted = home
        .store
        .delete_page(&id("p"), session_delete(SESSION_A))
        .unwrap();
    assert_eq!(
        deleted,
        Deleted {
            id: id("p"),
            last_version: 3,
            discarded: 0,
        }
    );
    for t in ["pages", "page_versions", "page_state", "answers"] {
        assert_eq!(home.page_rows(t, "p"), 0, "{t}");
    }
    let after = home.dump();
    assert_eq!(table(&after, "runs"), table(&before, "runs"));
    assert_eq!(home.page_rows("pages", "other"), 1);
    assert_eq!(home.page_rows("answers", "other"), 1);
    assert_eq!(home.deleted_records(), [("p".to_string(), 3)]);
    assert!(!listed(&home));
    assert!(!waiting(&home));
    assert!(matches!(home.store.page(&id("p")), Err(Error::NotFound)));
    assert!(matches!(
        home.store.answers_for_page(&id("p")),
        Err(Error::NotFound)
    ));
}

#[test]
fn delete_unknown_page_is_not_found() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    let mut rx = home.store.subscribe();
    let before = home.dump();
    for by in [session_delete(SESSION_A), person_delete(0)] {
        let r = home.store.delete_page(&id("nope"), by);
        assert!(matches!(r, Err(Error::NotFound)), "{r:?}");
    }
    assert_eq!(home.dump(), before);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn refused_delete_changes_nothing() {
    type Setup = fn(&Home);
    let cases: [(&str, Setup, DeleteBy, &str); 5] = [
        (
            "not owner",
            |h| {
                // A held answer that the owner and work checks must stop before.
                h.submit("p", 2, AnswerKind::Message).unwrap();
            },
            session_delete(SESSION_B),
            "not_owner",
        ),
        (
            "protected",
            |h| {
                // A held answer that the owner and work checks must stop before.
                h.submit("p", 2, AnswerKind::Message).unwrap();
            },
            session_delete(SESSION_A),
            "protected",
        ),
        (
            "session with held",
            |h| {
                h.submit("p", 2, AnswerKind::Message).unwrap();
            },
            DeleteBy::Session {
                session: SessionId(SESSION_A.into()),
                force: true,
            },
            "answers_pending: held=1 claimed=0",
        ),
        (
            "claimed",
            |h| {
                h.submit("p", 2, AnswerKind::Message).unwrap();
                h.store.claim(&SessionId(SESSION_A.into()), 1, 1).unwrap();
            },
            person_delete(0),
            "answers_pending: held=0 claimed=1",
        ),
        (
            "person wrong count",
            |h| {
                h.submit("p", 2, AnswerKind::Message).unwrap();
            },
            person_delete(0),
            "answers_pending: held=1 claimed=0",
        ),
    ];
    for (name, setup, by, want) in cases {
        let home = Home::new();
        // A deleted id already on record, which must stay as it is.
        publish_versions(&home, "gone", 1);
        home.store
            .delete_page(&id("gone"), session_delete(SESSION_A))
            .unwrap();
        // The page under test: a work page at version 2, with patched state
        // and a Taken message. Being a work page, a session's delete without
        // force stops at `Protected` before the answers are counted.
        home.store.publish(work_input("p")).unwrap();
        home.store.publish(work_input("p")).unwrap();
        home.store
            .patch_state(&id("p"), json!({"items": {"r2": work_row("Two")}}), None)
            .unwrap();
        home.submit("p", 2, AnswerKind::Message).unwrap();
        home.take_all(SESSION_A);
        setup(&home);

        let mut rx = home.store.subscribe();
        let position = home.store.position();
        let before = home.dump();
        let r = home.store.delete_page(&id("p"), by);
        match &r {
            Err(e) => assert_eq!(e.to_string(), want, "{name}"),
            Ok(d) => panic!("{name}: expected {want}, deleted {d:?}"),
        }
        assert_eq!(home.dump(), before, "{name}");
        assert!(
            matches!(rx.try_recv(), Err(TryRecvError::Empty)),
            "{name}: an event was sent"
        );
        assert_eq!(home.store.position(), position, "{name}");
    }
}

#[test]
fn delete_by_other_session_is_not_owner() {
    let home = Home::new();
    publish_versions(&home, "p", 2);
    let r = home.store.delete_page(&id("p"), session_delete(SESSION_B));
    assert!(matches!(r, Err(Error::NotOwner)), "{r:?}");
    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(
        (page.version, page.session),
        (2, SessionId(SESSION_A.into()))
    );
    assert!(home.deleted_records().is_empty());
}

#[test]
fn delete_work_page_needs_force() {
    let home = Home::new();
    home.store.publish(work_input("w")).unwrap();
    let r = home.store.delete_page(&id("w"), session_delete(SESSION_A));
    assert!(matches!(r, Err(Error::Protected)), "{r:?}");
    assert_eq!(home.page_rows("pages", "w"), 1);
    assert!(home.deleted_records().is_empty());

    let deleted = home
        .store
        .delete_page(
            &id("w"),
            DeleteBy::Session {
                session: SessionId(SESSION_A.into()),
                force: true,
            },
        )
        .unwrap();
    assert_eq!((deleted.last_version, deleted.discarded), (1, 0));
    assert!(matches!(home.store.page(&id("w")), Err(Error::NotFound)));
}

#[test]
fn person_delete_ignores_owner_and_work_protection() {
    let home = Home::new();
    home.store.publish(work_input("w")).unwrap();
    let deleted = home.store.delete_page(&id("w"), person_delete(0)).unwrap();
    assert_eq!(
        deleted,
        Deleted {
            id: id("w"),
            last_version: 1,
            discarded: 0,
        }
    );
    assert!(matches!(home.store.page(&id("w")), Err(Error::NotFound)));
    assert_eq!(home.deleted_records(), [("w".to_string(), 1)]);
}

#[test]
fn republish_after_delete_continues_numbering() {
    let home = Home::new();
    publish_versions(&home, "p", 4);
    home.store
        .patch_state(&id("p"), json!({"status": "Old"}), None)
        .unwrap();
    home.submit("p", 4, AnswerKind::Answer).unwrap();
    home.take_all(SESSION_A);
    home.store
        .delete_page(&id("p"), session_delete(SESSION_A))
        .unwrap();

    let seed = json!({"status": "New"});
    let mut again = input("p", PageType::Options, options_data(), Some(seed.clone()));
    again.unattended_requested = true;
    let published = home.store.publish(again).unwrap();
    assert_eq!(published.version, 5);
    assert_eq!(published.took_over_from, None);

    let page = home.store.page(&id("p")).unwrap();
    assert_eq!(page.version, 5);
    assert_eq!(page.state, seed);
    assert_eq!(page.revision, 1);
    assert_eq!(page.unattended_requested_version, Some(5));
    let versions: Vec<u32> = {
        let conn = home.raw();
        let mut stmt = conn
            .prepare("SELECT version FROM page_versions WHERE page_id = 'p'")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(versions, [5]);
    assert!(home.store.answers_for_page(&id("p")).unwrap().is_empty());
    assert!(home.deleted_records().is_empty());

    // From here it numbers on as usual.
    publish_versions(&home, "p", 1);
    assert_eq!(home.store.page(&id("p")).unwrap().version, 6);
}

#[test]
fn create_only_after_delete_succeeds() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    home.store
        .delete_page(&id("p"), session_delete(SESSION_A))
        .unwrap();
    let mut create = input("p", PageType::Options, options_data(), None);
    create.create_only = true;
    let published = home.store.publish(create).unwrap();
    assert_eq!(published.version, 2);
    assert!(home.deleted_records().is_empty());
}

#[test]
fn answer_for_deleted_page_version_is_stale_after_republish() {
    let home = Home::new();
    publish_versions(&home, "p", 2);
    home.store
        .delete_page(&id("p"), session_delete(SESSION_A))
        .unwrap();
    publish_versions(&home, "p", 1);
    assert_eq!(home.store.page(&id("p")).unwrap().version, 3);

    let r = home.submit("p", 2, AnswerKind::Answer);
    assert!(
        matches!(r, Err(Error::StaleVersion { current: 3 })),
        "{r:?}"
    );
    let r = home.submit("p", 2, AnswerKind::Message);
    assert!(matches!(r, Err(Error::VersionGone)), "{r:?}");
    assert!(home.store.answers_for_page(&id("p")).unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Change time and pins

/// The wall clock in milliseconds, as the store reads it.
fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// Waits long enough that the next store call reads a later millisecond.
fn tick() {
    std::thread::sleep(std::time::Duration::from_millis(5));
}

/// Runs `action` and returns the wall clock just before and just after it.
fn timed(action: impl FnOnce()) -> (i64, i64) {
    let before = wall_ms();
    action();
    (before, wall_ms())
}

fn summary(home: &Home, page: &str) -> ao_core::model::PageSummary {
    home.store
        .pages()
        .unwrap()
        .into_iter()
        .find(|p| p.id.as_str() == page)
        .unwrap()
}

/// The page's `updated_ms`, checking that its view and summary agree.
fn updated_ms(home: &Home, page: &str) -> i64 {
    let view = home.store.page(&id(page)).unwrap().updated_ms;
    assert_eq!(
        summary(home, page).updated_ms,
        view,
        "view and summary of {page}"
    );
    view
}

fn pin(home: &Home, page: &str, pinned: bool) -> Option<i64> {
    home.store.set_pinned(&id(page), pinned).unwrap()
}

/// Every `PagePinned` event waiting on the receiver, as (page, pinned).
fn pin_events(rx: &mut tokio::sync::broadcast::Receiver<ao_core::Envelope>) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(env) => {
                if let ao_core::Event::PagePinned { page, pinned } = env.event {
                    out.push((page.0, pinned));
                }
            }
            Err(TryRecvError::Empty) => return out,
            Err(e) => panic!("unexpected receive error: {e:?}"),
        }
    }
}

#[test]
fn page_summary_has_change_time_pin_and_counts() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    publish_versions(&home, "q", 1);
    tick();
    let (before, after) = timed(|| {
        home.store
            .patch_state(&id("p"), json!({"status": "Working"}), None)
            .unwrap();
    });
    tick();
    pin(&home, "p", true).unwrap();
    // Two messages: one stays Held, the other is Claimed.
    home.submit("p", 1, AnswerKind::Message).unwrap();
    home.submit("p", 1, AnswerKind::Message).unwrap();
    let claimed = home
        .store
        .claim(&SessionId(SESSION_A.into()), 1, wall_ms())
        .unwrap();
    assert_eq!(claimed.len(), 1);

    let view = home.store.page(&id("p")).unwrap();
    assert!((before..=after).contains(&view.updated_ms), "{view:?}");
    assert!(view.updated_ms > view.created_ms);
    let p = summary(&home, "p");
    assert_eq!(p.updated_ms, view.updated_ms);
    assert!(p.pinned_ms.is_some());
    assert_eq!((p.held, p.claimed), (1, 1));

    let q = summary(&home, "q");
    assert_eq!((q.pinned_ms, q.held, q.claimed), (None, 0, 0));
    assert_eq!(q.updated_ms, home.store.page(&id("q")).unwrap().updated_ms);

    // Waiting on You is built from the same summaries.
    let wire = serde_json::to_value(&p).unwrap();
    for key in ["updated_ms", "pinned_ms", "held", "claimed"] {
        assert!(wire.get(key).is_some(), "{key} missing from {wire}");
    }
    let q_wire = serde_json::to_value(&q).unwrap();
    assert_eq!(q_wire["pinned_ms"], Value::Null);
    let waiting = home.store.waiting_on_you().unwrap();
    let q_waiting = waiting.iter().find(|s| s.id.as_str() == "q").unwrap();
    assert_eq!(q_waiting, &q);
}

#[test]
fn publish_and_patch_set_updated_ms() {
    let home = Home::new();
    let mut last = 0;
    type Step = fn(&Home);
    let steps: [(&str, Step); 3] = [
        ("publish", |h| publish_versions(h, "p", 1)),
        ("patch", |h| {
            h.store
                .patch_state(&id("p"), json!({"status": "Working"}), None)
                .unwrap();
        }),
        ("republish", |h| publish_versions(h, "p", 1)),
    ];
    for (step, action) in steps {
        tick();
        let (before, after) = timed(|| action(&home));
        let t = updated_ms(&home, "p");
        assert!(
            (before..=after).contains(&t),
            "{step}: {t} not in {before}..={after}"
        );
        assert!(t > last, "{step}: {t} did not go up from {last}");
        last = t;
    }
}

#[test]
fn answers_and_pins_leave_updated_ms() {
    let home = Home::new();
    let (before, after) = timed(|| publish_versions(&home, "p", 1));
    let published = updated_ms(&home, "p");
    assert!((before..=after).contains(&published));
    tick();
    home.submit("p", 1, AnswerKind::Message).unwrap();
    home.take_all(SESSION_A);
    pin(&home, "p", true).unwrap();
    pin(&home, "p", false);
    assert_eq!(updated_ms(&home, "p"), published);
}

#[test]
fn pin_sets_and_clears_pinned_ms() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    let mut rx = home.store.subscribe();

    let (before, after) = timed(|| {
        pin(&home, "p", true);
    });
    let first = summary(&home, "p").pinned_ms.unwrap();
    assert!((before..=after).contains(&first));
    tick();
    assert_eq!(pin(&home, "p", true), Some(first));
    assert_eq!(summary(&home, "p").pinned_ms, Some(first));

    assert_eq!(pin(&home, "p", false), None);
    assert_eq!(summary(&home, "p").pinned_ms, None);
    // Unpinning an unpinned page changes nothing either.
    assert_eq!(pin(&home, "p", false), None);

    assert_eq!(
        pin_events(&mut rx),
        [("p".to_string(), true), ("p".to_string(), false)]
    );
    // Nothing else was sent: the publish's PageChanged, then the two pins.
    assert_eq!(home.store.position().1, 3);
}

#[test]
fn pin_survives_republish_and_takeover() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    let pinned = pin(&home, "p", true).unwrap();
    tick();
    publish_versions(&home, "p", 1);
    assert_eq!(summary(&home, "p").pinned_ms, Some(pinned));
    let mut takeover = input("p", PageType::Options, options_data(), None);
    takeover.session = SessionId(SESSION_B.into());
    assert!(
        home.store
            .publish(takeover)
            .unwrap()
            .took_over_from
            .is_some()
    );
    let p = summary(&home, "p");
    assert_eq!(
        (p.session.0.as_str(), p.pinned_ms),
        (SESSION_B, Some(pinned))
    );
}

#[test]
fn recreated_page_starts_unpinned() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    pin(&home, "p", true).unwrap();
    home.store.delete_page(&id("p"), person_delete(0)).unwrap();
    publish_versions(&home, "p", 1);
    assert_eq!(summary(&home, "p").pinned_ms, None);
}

#[test]
fn pin_unknown_page_is_not_found() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    let mut rx = home.store.subscribe();
    let before = home.dump();
    for pinned in [true, false] {
        let r = home.store.set_pinned(&id("nope"), pinned);
        assert!(matches!(r, Err(Error::NotFound)), "{r:?}");
    }
    assert_eq!(home.dump(), before);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
}

// ---- Previews ----

#[test]
fn previews_read_pages_in_order_with_missing() {
    let home = Home::new();
    publish_versions(&home, "a", 1);
    home.store
        .publish(input("b", PageType::Checks, json!({}), None))
        .unwrap();
    publish_versions(&home, "c", 2);
    home.store
        .patch_state(&id("c"), json!({"status": "Working"}), None)
        .unwrap();
    let mut rx = home.store.subscribe();
    let before = home.dump();

    let asked = [id("c"), id("nope"), id("a"), id("c"), id("nope"), id("b")];
    let previews = home.store.previews(&asked).unwrap();

    // Each id once, at its first position; unknown ids in `missing`.
    let order: Vec<&str> = previews.pages.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(order, ["c", "a", "b"]);
    assert_eq!(previews.missing, [id("nope")]);
    assert_eq!((previews.boot, previews.seq), home.store.position());
    for preview in &previews.pages {
        let view = home.store.page(&preview.id).unwrap();
        assert_eq!(preview.page_type, view.page_type);
        assert_eq!(preview.title, view.title);
        assert_eq!(preview.session, view.session);
        assert_eq!(preview.version, view.version);
        assert_eq!(preview.data, view.data);
        assert_eq!(preview.state, view.state);
        assert_eq!(preview.revision, view.revision);
        assert_eq!(preview.created_ms, view.created_ms);
        assert_eq!(preview.updated_ms, view.updated_ms);
    }
    assert_eq!(previews.pages[0].version, 2);
    assert_eq!(previews.pages[0].state, json!({"status": "Working"}));

    // Nothing asked, nothing found.
    let none = home.store.previews(&[]).unwrap();
    assert!(none.pages.is_empty() && none.missing.is_empty());
    // A read: nothing written, nothing sent.
    assert_eq!(home.dump(), before);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn page_summary_and_preview_say_rewriting() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    publish_versions(&home, "q", 1);
    // What the summary and the preview of `p`, then of `q`, say.
    let said = || {
        let previews = home.store.previews(&[id("p"), id("q")]).unwrap();
        let said = previews.pages.iter();
        said.map(|p| (summary(&home, p.id.as_str()).rewriting, p.rewriting))
            .collect::<Vec<_>>()
    };
    assert_eq!(said(), [(false, false), (false, false)]);
    home.store
        .patch_state(&id("p"), json!({"rewriting": true}), None)
        .unwrap();
    assert_eq!(said(), [(true, true), (false, false)]);
    home.store
        .patch_state(&id("p"), json!({"rewriting": false}), None)
        .unwrap();
    assert_eq!(said(), [(false, false), (false, false)]);
}

#[test]
fn previews_carry_owner_counts_and_pin() {
    let home = Home::new();
    let mut p = input("p", PageType::Options, options_data(), None);
    p.folder = PathBuf::from("/u/repos/alpha-folder");
    p.records_dir = PathBuf::from("/u/alpha-config-dir");
    home.store.publish(p).unwrap();
    let mut q = input("q", PageType::Options, options_data(), None);
    q.session = SessionId(SESSION_B.into());
    home.store.publish(q).unwrap();
    home.store
        .record_signal(
            &SessionId(SESSION_A.into()),
            &host(HOST_A),
            Path::new("/u/repos/alpha-folder"),
            Path::new("/u/alpha-config-dir"),
            ao_core::Signal::Prompt,
            false,
            None,
            None,
            None,
            wall_ms(),
        )
        .unwrap();
    pin(&home, "p", true).unwrap();
    home.submit("p", 1, AnswerKind::Message).unwrap();
    home.submit("p", 1, AnswerKind::Message).unwrap();
    let claimed = home
        .store
        .claim(&SessionId(SESSION_A.into()), 1, wall_ms())
        .unwrap();
    assert_eq!(claimed.len(), 1);
    home.store
        .patch_state(&id("p"), json!({"closed": true}), None)
        .unwrap();

    let previews = home.store.previews(&[id("p"), id("q")]).unwrap();
    let owners = home
        .store
        .owner_statuses(
            &[SessionId(SESSION_A.into()), SessionId(SESSION_B.into())],
            wall_ms(),
        )
        .unwrap();
    for preview in &previews.pages {
        // Closed, pin and counts as the listing gives them.
        let listed = summary(&home, preview.id.as_str());
        assert_eq!(
            (
                preview.closed,
                preview.pinned_ms,
                preview.held,
                preview.claimed
            ),
            (listed.closed, listed.pinned_ms, listed.held, listed.claimed),
            "{}",
            preview.id
        );
        assert_eq!(preview.owner, owners[&preview.session], "{}", preview.id);
    }
    let p = &previews.pages[0];
    assert!(p.closed);
    assert!(p.pinned_ms.is_some());
    assert_eq!((p.held, p.claimed), (1, 1));
    assert_eq!(p.owner.label, "alpha-folder");
    assert_eq!(p.owner.turn, ao_core::Turn::Busy);
    let q = &previews.pages[1];
    assert!(!q.closed);
    assert_eq!((q.pinned_ms, q.held, q.claimed), (None, 0, 0));

    // On the wire: the page view's fields plus these, and nothing private.
    let wire = serde_json::to_value(&previews).unwrap();
    let mut top: Vec<&str> = wire
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    top.sort_unstable();
    assert_eq!(top, ["boot", "missing", "pages", "seq"]);
    let mut fields: Vec<&str> = wire["pages"][0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "claimed",
            "closed",
            "created_ms",
            "data",
            "held",
            "id",
            "owner",
            "page_type",
            "pinned_ms",
            "revision",
            "rewriting",
            "session",
            "state",
            "title",
            "updated_ms",
            "version",
        ]
    );
    let text = wire.to_string();
    for secret in [
        "/u/",
        "alpha-config-dir",
        "/work/",
        "token",
        "client_id",
        "hello",
    ] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

// ---- block pages ----

fn blocks(list: Value) -> Value {
    json!({"blocks": list})
}

fn publish_blocks(home: &Home, list: Value) -> Result<ao_core::Published, Error> {
    home.store
        .publish(input("b", PageType::Blocks, blocks(list), None))
}

fn toggle(id: &str) -> Value {
    json!({"type": "toggle", "id": id, "label": "Toggle"})
}

fn text_block() -> Value {
    json!({"type": "text", "body": "Words."})
}

fn opts(ids: &[&str]) -> Value {
    Value::Array(
        ids.iter()
            .map(|id| json!({"id": id, "name": id.to_uppercase()}))
            .collect(),
    )
}

/// Each `(blocks, path)` publish fails at `path`, and nothing is written.
fn assert_blocks_invalid(cases: Vec<(Value, &str)>) {
    let home = Home::new();
    for (list, path) in cases {
        assert_invalid(publish_blocks(&home, list), path);
    }
    home.assert_empty();
}

// ---------------------------------------------------------------------------
// Report charts

/// A Markdown report whose body is `blocks`, each a chart spec in its own
/// ```` ```chart ```` block, with a line of prose between them.
fn chart_body(blocks: &[Value]) -> String {
    let mut body = String::from("# Run\n\nSome text.\n\n");
    for block in blocks {
        body.push_str(&format!("```chart\n{block}\n```\n\nMore text.\n\n"));
    }
    body
}

fn markdown_report(page: &str, body: &str, state: Option<Value>) -> PublishInput {
    input(
        page,
        PageType::Report,
        json!({"format": "markdown", "body": body}),
        state,
    )
}

fn line_chart(chart: &str) -> Value {
    json!({"id": chart, "type": "line", "title": "Loss",
           "series": [{"name": "train", "x": [0, 1, 2], "y": [2.3, 1.4, 1.1]}]})
}

/// Publishes a one-chart report built from `spec` on a fresh store and
/// expects `InvalidData` at `want`, with nothing written.
fn assert_chart_invalid(spec: Value, want: &str) {
    let home = Home::new();
    let body = chart_body(&[line_chart("first"), spec]);
    let want = want.replace("charts[0]", "charts[1]");
    assert_invalid(home.store.publish(markdown_report("r", &body, None)), &want);
    home.assert_empty();
}

#[test]
fn publishes_block_page_with_every_block_type() {
    let home = Home::new();
    let i = fixture_input("blocks");
    let data = i.data.clone();
    let kinds: HashSet<String> = {
        fn walk(list: &Value, out: &mut HashSet<String>, depth: usize, max: &mut usize) {
            for b in list.as_array().unwrap() {
                out.insert(b["type"].as_str().unwrap().to_owned());
                if b["type"] == "group" {
                    *max = (*max).max(depth + 1);
                    walk(&b["blocks"], out, depth + 1, max);
                }
            }
        }
        let mut out = HashSet::new();
        let mut max = 0;
        walk(&data["blocks"], &mut out, 0, &mut max);
        assert!(max >= 2, "the fixture holds a group in a group");
        out
    };
    for t in [
        "text", "callout", "table", "code", "diff", "group", "choice", "multi", "field", "number",
        "date", "toggle", "rows",
    ] {
        assert!(kinds.contains(t), "the fixture holds a {t} block");
    }
    home.store.publish(i).unwrap();
    assert_eq!(home.store.page(&id("blocks")).unwrap().data, data);

    match shapes::parse_data(PageType::Blocks, &data).unwrap() {
        PageData::Blocks(page) => {
            assert_eq!(page.blocks.len(), data["blocks"].as_array().unwrap().len());
            assert!(matches!(page.blocks[6], shapes::Block::Group(_)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rejects_unknown_block_type_naming_its_path() {
    let mut colour = toggle("t");
    colour["colour"] = json!("red");
    assert_blocks_invalid(vec![
        (
            json!([text_block(), text_block(), {"type": "chart", "points": []}]),
            "blocks[2].type",
        ),
        (
            json!([{"type": "group", "title": "G", "blocks": [toggle("a"), colour]}]),
            "blocks[0].blocks[1].colour",
        ),
        (json!([{"body": "no type"}]), "blocks[0].type"),
        (json!([{"type": 7}]), "blocks[0].type"),
        (json!([text_block(), "text"]), "blocks[1]"),
        (json!([]), "blocks"),
    ]);
    let home = Home::new();
    assert_invalid(
        home.store
            .publish(input("b", PageType::Blocks, json!({}), None)),
        "blocks",
    );
}

#[test]
fn rejects_bad_content_blocks() {
    assert_blocks_invalid(vec![
        (
            json!([{"type": "callout", "tone": "danger", "body": "x"}]),
            "blocks[0].tone",
        ),
        (
            json!([{"type": "table", "columns": ["A", "B"], "rows": [["a", 1], ["b"]]}]),
            "blocks[0].rows[1]",
        ),
        (
            json!([{"type": "table", "columns": ["A"], "rows": [[true]]}]),
            "blocks[0].rows[0][0]",
        ),
        (
            json!([{"type": "table", "columns": [], "rows": []}]),
            "blocks[0].columns",
        ),
        (
            json!([{"type": "group", "title": "G", "blocks": []}]),
            "blocks[0].blocks",
        ),
        (json!([{"type": "text"}]), "blocks[0].body"),
    ]);
}

fn code(language: &str, source: &str) -> Value {
    json!({"type": "code", "language": language, "source": source})
}

fn diff(patch: &str) -> Value {
    json!({"type": "diff", "patch": patch})
}

#[test]
fn rejects_bad_code_and_diff_blocks() {
    let mut no_language = code("rust", "fn main() {}");
    no_language.as_object_mut().unwrap().remove("language");
    let mut lines = code("rust", "fn main() {}");
    lines["lines"] = json!(1);
    let mut blank_title = diff("+a\n");
    blank_title["title"] = json!(" ");
    let mut long_title = code("rust", "fn main() {}");
    long_title["title"] = json!("t".repeat(201));
    let mut with_language = diff("+a\n");
    with_language["language"] = json!("diff");
    assert_blocks_invalid(vec![
        (json!([no_language]), "blocks[0].language"),
        (json!([code(&"l".repeat(41), "x")]), "blocks[0].language"),
        (json!([code(" \t", "x")]), "blocks[0].language"),
        (json!([code("rust", " \n\t")]), "blocks[0].source"),
        (json!([lines]), "blocks[0].lines"),
        (json!([diff("  \n")]), "blocks[0].patch"),
        (json!([blank_title]), "blocks[0].title"),
        (json!([long_title]), "blocks[0].title"),
        (json!([with_language]), "blocks[0].language"),
        (
            json!([{"type": "group", "title": "G", "blocks": [text_block(), code("rust", "")]}]),
            "blocks[0].blocks[1].source",
        ),
    ]);
}

#[test]
fn code_and_diff_blocks_take_any_language_and_patch_text() {
    let home = Home::new();
    let mut titled = code(&"é".repeat(40), "IDENTIFICATION DIVISION.\n");
    titled["title"] = json!("t".repeat(200));
    let list = json!([
        code("cobol-85", "IDENTIFICATION DIVISION.\n"),
        titled,
        diff("this is not\na unified diff\n"),
        {"type": "diff", "id": "d", "patch": "+only added\n", "title": "Changes", "showIf": {"input": "t", "equals": true}},
        toggle("t"),
    ]);
    let list = {
        // The diff with a showIf comes after the toggle it names.
        let mut v = list.as_array().unwrap().clone();
        let d = v.remove(3);
        v.push(d);
        Value::Array(v)
    };
    publish_blocks(&home, list.clone()).unwrap();
    assert_eq!(home.store.page(&id("b")).unwrap().data, blocks(list));
}

#[test]
fn rejects_code_and_diff_blocks_over_limits() {
    let over_bytes = format!("{}a", "é".repeat(MAX_CODE_BYTES / 2));
    let over_lines = "a\n".repeat(MAX_CODE_LINES) + "a";
    assert_eq!(over_bytes.len(), MAX_CODE_BYTES + 1);
    assert_blocks_invalid(vec![
        (json!([code("rust", &over_bytes)]), "blocks[0].source"),
        (json!([code("rust", &over_lines)]), "blocks[0].source"),
        (json!([diff(&over_lines)]), "blocks[0].patch"),
        (json!([diff(&over_bytes)]), "blocks[0].patch"),
    ]);
    // Two blocks each at the cap fit their own limits but not the page's 512 KiB.
    let at_cap = "a".repeat(MAX_CODE_BYTES);
    let home = Home::new();
    assert_too_large(
        publish_blocks(&home, json!([code("rust", &at_cap), diff(&at_cap)])),
        "bytes",
    );
    home.assert_empty();
}

#[test]
fn code_block_at_its_limits_publishes() {
    assert_eq!(MAX_CODE_BYTES, 262_144);
    assert_eq!(MAX_CODE_LINES, 5_000);
    assert_eq!(MAX_LANGUAGE_CHARS, 40);
    let home = Home::new();
    // 5,000 lines, the last ending in a line break, which starts no line of its own.
    let lines = "a\n".repeat(MAX_CODE_LINES);
    publish_blocks(&home, json!([code("rust", &lines), diff(&lines)])).unwrap();
    // 262,144 bytes of two-byte characters on one line.
    let bytes = "é".repeat(MAX_CODE_BYTES / 2);
    assert_eq!(bytes.len(), MAX_CODE_BYTES);
    publish_blocks(&home, json!([code("rust", &bytes)])).unwrap();
    assert_eq!(home.store.page(&id("b")).unwrap().version, 2);
}

#[test]
fn rejects_blank_block_display_text() {
    let choice = |name: &str| {
        json!([{"type": "choice", "id": "c", "label": "C",
                "options": [{"id": "a", "name": "A"}, {"id": "b", "name": name}]}])
    };
    assert_blocks_invalid(vec![
        (
            json!([{"type": "toggle", "id": "t", "label": " "}]),
            "blocks[0].label",
        ),
        (
            json!([{"type": "field", "id": "f", "label": "\t\n"}]),
            "blocks[0].label",
        ),
        (
            json!([{"type": "group", "title": "", "blocks": [toggle("t")]}]),
            "blocks[0].title",
        ),
        (
            json!([{"type": "group", "title": "  ", "blocks": [toggle("t")]}]),
            "blocks[0].title",
        ),
        (
            json!([{"type": "group", "title": "G", "blocks": [{"type": "text", "body": " "}]}]),
            "blocks[0].blocks[0].body",
        ),
        (
            json!([{"type": "callout", "tone": "info", "body": ""}]),
            "blocks[0].body",
        ),
        (choice(""), "blocks[0].options[1].name"),
        (choice(" "), "blocks[0].options[1].name"),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"],
                    "choices": ["Keep", " "], "rows": [{"id": "x", "cells": ["a"]}]}]),
            "blocks[0].choices[1]",
        ),
    ]);
    // Text around the words is fine.
    let home = Home::new();
    publish_blocks(
        &home,
        json!([{"type": "group", "title": " G ", "blocks": [
            {"type": "toggle", "id": "t", "label": " Label "},
            {"type": "text", "body": " Words. "}
        ]}]),
    )
    .unwrap();
}

#[test]
fn block_defaults_apply_in_validation_not_storage() {
    let home = Home::new();
    let data = blocks(json!([
        {"type": "multi", "id": "m", "label": "Pick", "options": opts(&["a", "b", "c"])},
        {"type": "field", "id": "f", "label": "Say"},
        {"type": "number", "id": "n", "label": "How many"},
        {"type": "choice", "id": "c", "label": "One", "options": opts(&["a"])},
        {"type": "group", "title": "G", "blocks": [text_block()]},
        {"type": "rows", "id": "r", "label": "Rows", "columns": ["A"],
         "rows": [{"id": "x", "cells": ["1"]}], "choices": ["Keep"]},
    ]));
    match shapes::parse_data(PageType::Blocks, &data).unwrap() {
        PageData::Blocks(page) => {
            assert!(page.data.allow_note);
            let [
                shapes::Block::Multi(m),
                shapes::Block::Field(f),
                shapes::Block::Number(n),
                shapes::Block::Choice(c),
                shapes::Block::Group(g),
                shapes::Block::Rows(r),
            ] = &page.blocks[..]
            else {
                panic!("{:?}", page.blocks)
            };
            assert_eq!((m.min, m.max_picks()), (1, 3));
            assert!(!m.optional);
            assert_eq!(f.max_length, 4_000);
            assert!(!f.multiline);
            assert_eq!(n.control, shapes::NumberControl::Box);
            assert!(!c.other);
            assert!(!g.folded);
            assert!(!r.note);
        }
        other => panic!("{other:?}"),
    }
    home.store
        .publish(input("b", PageType::Blocks, data.clone(), None))
        .unwrap();
    assert_eq!(home.store.page(&id("b")).unwrap().data, data);

    // The defaults apply when answering: every option fits the multi's
    // default `max`, any length fits `maxLength`'s default, and a note is
    // allowed.
    let answer = |values: Value| {
        home.store.submit_answer(SubmitInput {
            page: id("b"),
            version: 1,
            kind: AnswerKind::Answer,
            client_id: ulid::Ulid::generate().to_string(),
            data: json!({"values": values, "note": "n"}),
            anchor: None,
            made_by_person: true,
        })
    };
    let mut values = json!({
        "m": ["a", "b", "c"],
        "f": "x".repeat(4_000),
        "n": 12.5,
        "c": "a",
        "r": {"x": {"choice": "Keep"}},
    });
    answer(values.clone()).unwrap();
    // ... and `min` defaults to 1, while a blank multi is still refused.
    values["m"] = json!(["b"]);
    answer(values.clone()).unwrap();
    values["m"] = json!([]);
    assert_invalid(answer(values), "values[\"m\"]");
    assert_eq!(home.store.page(&id("b")).unwrap().data, data);
}

#[test]
fn rejects_bad_block_ids() {
    let group_dup = json!([
        toggle("same"),
        {"type": "group", "title": "G", "blocks": [text_block(), toggle("same")]},
    ]);
    let content_dup = json!([
        {"type": "text", "id": "same", "body": "x"},
        toggle("same"),
    ]);
    assert_blocks_invalid(vec![
        (
            json!([{"type": "toggle", "label": "No id"}]),
            "blocks[0].id",
        ),
        (group_dup, "blocks[1].blocks[1].id"),
        (content_dup, "blocks[1].id"),
        (json!([toggle("Upper")]), "blocks[0].id"),
        (json!([toggle("")]), "blocks[0].id"),
        (json!([toggle(&"a".repeat(65))]), "blocks[0].id"),
        (
            json!([{"type": "choice", "id": "c", "label": "C", "options": opts(&["a", "b", "a"])}]),
            "blocks[0].options[2].id",
        ),
        (
            json!([{"type": "multi", "id": "m", "label": "M", "options": opts(&["a", "B"])}]),
            "blocks[0].options[1].id",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep"],
                    "rows": [{"id": "x", "cells": ["1"]}, {"id": "x", "cells": ["2"]}]}]),
            "blocks[0].rows[1].id",
        ),
    ]);
    // The longest id and every allowed character publish.
    let home = Home::new();
    publish_blocks(&home, json!([toggle(&"a".repeat(64)), toggle("a-z_0-9")])).unwrap();
}

#[test]
fn rejects_block_page_over_limits() {
    let many = |n: usize, f: &dyn Fn(usize) -> Value| Value::Array((0..n).map(f).collect());
    let nested = json!([{"type": "group", "title": "1", "blocks": [
        {"type": "group", "title": "2", "blocks": [
            {"type": "group", "title": "3", "blocks": [
                {"type": "group", "title": "4", "blocks": [text_block()]}
            ]}
        ]}
    ]}]);
    let long_label = |n: usize| json!([{"type": "toggle", "id": "t", "label": "x".repeat(n)}]);
    assert_blocks_invalid(vec![
        (many(301, &|_| text_block()), "blocks"),
        (many(101, &|i| toggle(&format!("t{i}"))), "blocks"),
        (
            {
                let mut list = many(100, &|i| toggle(&format!("t{i}")));
                list.as_array_mut()
                    .unwrap()
                    .push(json!({"type": "group", "title": "G", "blocks": [toggle("inner")]}));
                list
            },
            "blocks",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep"],
                    "rows": [{"id": "x", "cells": [2e15]}]}]),
            "blocks[0].rows[0].cells[0]",
        ),
        (nested, "blocks[0].blocks[0].blocks[0].blocks[0]"),
        (
            json!([{"type": "choice", "id": "c", "label": "C",
                    "options": many(51, &|i| json!({"id": format!("o{i}"), "name": "O"}))}]),
            "blocks[0].options",
        ),
        (
            json!([{"type": "table", "columns": ["A", "B"], "rows": [["a"]]}]),
            "blocks[0].rows[0]",
        ),
        (
            json!([{"type": "table", "columns": many(21, &|i| json!(i.to_string())), "rows": []}]),
            "blocks[0].columns",
        ),
        (
            json!([{"type": "table", "columns": ["A"], "rows": many(501, &|_| json!(["a"]))}]),
            "blocks[0].rows",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep"],
                    "rows": many(201, &|i| json!({"id": format!("r{i}"), "cells": ["a"]}))}]),
            "blocks[0].rows",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"],
                    "choices": many(9, &|i| json!(format!("c{i}"))),
                    "rows": [{"id": "x", "cells": ["a"]}]}]),
            "blocks[0].choices",
        ),
        (long_label(201), "blocks[0].label"),
        (long_label(0), "blocks[0].label"),
        (
            json!([{"type": "number", "id": "n", "label": "N", "max": 2e15}]),
            "blocks[0].max",
        ),
        (
            json!([{"type": "table", "columns": ["A"], "rows": [[-2e15]]}]),
            "blocks[0].rows[0][0]",
        ),
        (
            json!([{"type": "number", "id": "n", "label": "N", "unit": "u".repeat(25)}]),
            "blocks[0].unit",
        ),
        (
            json!([{"type": "field", "id": "f", "label": "F", "maxLength": 4_001}]),
            "blocks[0].maxLength",
        ),
        (
            json!([{"type": "field", "id": "f", "label": "F", "maxLength": 0}]),
            "blocks[0].maxLength",
        ),
    ]);

    // At the limits, a page publishes; labels count code points, not bytes.
    let home = Home::new();
    let emoji = "\u{1F600}".repeat(200);
    publish_blocks(
        &home,
        json!([{"type": "toggle", "id": "t", "label": emoji}]),
    )
    .unwrap();
    let mut list = many(200, &|_| text_block());
    for i in 0..100 {
        list.as_array_mut().unwrap().push(toggle(&format!("t{i}")));
    }
    publish_blocks(&home, list).unwrap();
    publish_blocks(
        &home,
        json!([{"type": "group", "title": "1", "blocks": [
            {"type": "group", "title": "2", "blocks": [
                {"type": "group", "title": "3", "blocks": [toggle("deep")]}
            ]}
        ]}]),
    )
    .unwrap();
    publish_blocks(
        &home,
        json!([{"type": "number", "id": "n", "label": "N", "min": -1e15, "max": 1e15}]),
    )
    .unwrap();
}

#[test]
fn rejects_unanswerable_block_inputs() {
    let number = |extra: Value| {
        let mut n = json!({"type": "number", "id": "n", "label": "N"});
        n.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        json!([n])
    };
    assert_blocks_invalid(vec![
        (number(json!({"min": 5, "max": 1})), "blocks[0].max"),
        (
            json!([{"type": "multi", "id": "m", "label": "M", "min": 3, "options": opts(&["a", "b"])}]),
            "blocks[0].min",
        ),
        (
            json!([{"type": "multi", "id": "m", "label": "M", "min": 0, "options": opts(&["a", "b"])}]),
            "blocks[0].min",
        ),
        (
            json!([{"type": "multi", "id": "m", "label": "M", "max": 3, "options": opts(&["a", "b"])}]),
            "blocks[0].max",
        ),
        (
            json!([{"type": "multi", "id": "m", "label": "M", "min": 2, "max": 1, "options": opts(&["a", "b"])}]),
            "blocks[0].min",
        ),
        (
            json!([{"type": "choice", "id": "c", "label": "C", "options": []}]),
            "blocks[0].options",
        ),
        (
            number(json!({"min": 0, "step": 1, "default": 2.5})),
            "blocks[0].default",
        ),
        (
            number(json!({"min": 0, "max": 3, "default": 4})),
            "blocks[0].default",
        ),
        (number(json!({"step": 0})), "blocks[0].step"),
        (number(json!({"step": -1})), "blocks[0].step"),
        (
            number(json!({"control": "slider", "min": 0})),
            "blocks[0].max",
        ),
        (
            number(json!({"control": "slider", "max": 9})),
            "blocks[0].min",
        ),
        (number(json!({"control": "dial"})), "blocks[0].control"),
        // Without `min`, steps count from 0: the highest step under `max`
        // is -1.2e15, past the number limit, so no value can be given.
        (number(json!({"max": -7e14, "step": 6e14})), "blocks[0].max"),
        (
            json!([{"type": "group", "title": "G", "folded": true, "blocks": [
                {"type": "toggle", "id": "t", "label": "T", "default": true}
            ]}]),
            "blocks[0].blocks[0].default",
        ),
        (
            json!([{"type": "group", "title": "G", "folded": true, "blocks": [
                {"type": "group", "title": "Inner", "blocks": [
                    {"type": "number", "id": "n", "label": "N", "default": 1}
                ]}
            ]}]),
            "blocks[0].blocks[0].blocks[0].default",
        ),
        (
            json!([{"type": "group", "title": "G", "folded": true, "blocks": [
                {"type": "date", "id": "d", "label": "D", "default": "2026-12-08"}
            ]}]),
            "blocks[0].blocks[0].default",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep", ""],
                    "rows": [{"id": "x", "cells": ["a"]}]}]),
            "blocks[0].choices[1]",
        ),
        (
            json!([{"type": "date", "id": "d", "label": "D", "min": "2026-02-31"}]),
            "blocks[0].min",
        ),
        (
            json!([{"type": "date", "id": "d", "label": "D", "default": "2026-13-01"}]),
            "blocks[0].default",
        ),
        (
            json!([{"type": "date", "id": "d", "label": "D", "min": "2026-12-10", "max": "2026-12-01"}]),
            "blocks[0].max",
        ),
        (
            json!([{"type": "date", "id": "d", "label": "D", "max": "2026-12-01", "default": "2026-12-02"}]),
            "blocks[0].default",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep", "Keep"],
                    "rows": [{"id": "x", "cells": ["a"]}]}]),
            "blocks[0].choices[1]",
        ),
        (
            json!([{"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep"],
                    "rows": [{"id": "x", "cells": ["a", "b"]}]}]),
            "blocks[0].rows[0].cells",
        ),
    ]);
    // Leap days are calendar dates; an open group's defaults are allowed.
    let home = Home::new();
    publish_blocks(
        &home,
        json!([
            {"type": "date", "id": "d", "label": "D", "min": "2028-02-29", "default": "2028-02-29"},
            {"type": "number", "id": "n", "label": "N", "max": -6e14, "step": 6e14},
            {"type": "number", "id": "m", "label": "M", "max": -0.3, "step": 0.1},
            {"type": "group", "title": "G", "blocks": [
                {"type": "toggle", "id": "t", "label": "T", "default": true}
            ]},
        ]),
    )
    .unwrap();
}

#[test]
fn step_check_uses_float_tolerance() {
    let home = Home::new();
    publish_blocks(
        &home,
        json!([
            {"type": "number", "id": "a", "label": "A", "min": 0.1, "step": 0.1, "default": 0.3},
            {"type": "number", "id": "b", "label": "B", "min": 0, "max": 10.0, "default": 10},
            {"type": "number", "id": "c", "label": "C", "step": 0.25, "default": -0.75},
        ]),
    )
    .unwrap();
}

#[test]
fn rejects_show_if_on_later_or_unknown_input() {
    let later = json!([
        {"type": "text", "body": "x", "showIf": {"input": "t", "answered": true}},
        toggle("t"),
    ]);
    let itself = json!([
        {"type": "toggle", "id": "t", "label": "T", "showIf": {"input": "t", "answered": true}},
    ]);
    let unknown = json!([
        toggle("t"),
        {"type": "text", "body": "x", "showIf": {"input": "nope", "answered": true}},
    ]);
    let content = json!([
        {"type": "text", "id": "words", "body": "x"},
        {"type": "text", "body": "x", "showIf": {"input": "words", "answered": true}},
    ]);
    let inside_own_group = json!([
        {"type": "group", "title": "G", "showIf": {"input": "t", "equals": true},
         "blocks": [toggle("t")]},
    ]);
    assert_blocks_invalid(vec![
        (later, "blocks[0].showIf.input"),
        (itself, "blocks[0].showIf.input"),
        (unknown, "blocks[1].showIf.input"),
        (content, "blocks[1].showIf.input"),
        (inside_own_group, "blocks[0].showIf.input"),
    ]);
    // An input inside an earlier group counts.
    let home = Home::new();
    publish_blocks(
        &home,
        json!([
            {"type": "group", "title": "G", "blocks": [toggle("t")]},
            {"type": "text", "body": "x", "showIf": {"input": "t", "equals": true}},
        ]),
    )
    .unwrap();
}

#[test]
fn rejects_show_if_form_that_does_not_fit_input() {
    let page = |cond: Value| {
        json!([
            {"type": "choice", "id": "c", "label": "C", "options": opts(&["a", "b"])},
            {"type": "multi", "id": "m", "label": "M", "options": opts(&["x", "y"])},
            {"type": "number", "id": "n", "label": "N"},
            {"type": "date", "id": "d", "label": "D"},
            toggle("t"),
            {"type": "field", "id": "f", "label": "F"},
            {"type": "rows", "id": "r", "label": "R", "columns": ["A"], "choices": ["Keep"],
             "rows": [{"id": "x", "cells": ["a"]}]},
            {"type": "text", "body": "x", "showIf": cond},
        ])
    };
    let at = |field: &'static str| -> &'static str {
        match field {
            "" => "blocks[7].showIf",
            "equals" => "blocks[7].showIf.equals",
            "in" => "blocks[7].showIf.in",
            "in0" => "blocks[7].showIf.in[0]",
            "in1" => "blocks[7].showIf.in[1]",
            "includes" => "blocks[7].showIf.includes",
            "answered" => "blocks[7].showIf.answered",
            "input" => "blocks[7].showIf.input",
            other => panic!("{other}"),
        }
    };
    assert_blocks_invalid(vec![
        (page(json!({"input": "m", "equals": "x"})), at("equals")),
        (page(json!({"input": "c", "includes": "a"})), at("includes")),
        (page(json!({"input": "c", "equals": "z"})), at("equals")),
        (page(json!({"input": "c", "in": ["a", "z"]})), at("in1")),
        (page(json!({"input": "n", "in": ["3"]})), at("in0")),
        (page(json!({"input": "n", "equals": 2e15})), at("equals")),
        (
            page(json!({"input": "d", "equals": "2026-02-31"})),
            at("equals"),
        ),
        (page(json!({"input": "t", "equals": "true"})), at("equals")),
        (page(json!({"input": "f", "equals": "x"})), at("equals")),
        (page(json!({"input": "r", "in": ["Keep"]})), at("in")),
        (page(json!({"input": "c", "in": []})), at("in")),
        (page(json!({"input": "m", "includes": "z"})), at("includes")),
        (
            page(json!({"input": "t", "answered": "yes"})),
            at("answered"),
        ),
        (
            page(json!({"input": "t", "equals": {"a": 1}})),
            at("equals"),
        ),
        // A present `null` is a test, and a broken one: never read as absent.
        (page(json!({"input": "t", "equals": null})), at("equals")),
        (
            page(json!({"input": "t", "equals": null, "answered": true})),
            at("equals"),
        ),
        (
            page(json!({"input": "c", "in": null, "answered": true})),
            at("in"),
        ),
        (
            page(json!({"input": "m", "includes": null, "answered": true})),
            at("includes"),
        ),
        (
            page(json!({"input": "t", "equals": true, "answered": null})),
            at("answered"),
        ),
        (page(json!({"input": "t"})), at("")),
        (
            page(json!({"input": "t", "equals": true, "answered": true})),
            at(""),
        ),
        (
            page(json!({"input": "t", "matches": true})),
            "blocks[7].showIf.matches",
        ),
        (page(json!({"equals": true})), at("input")),
    ]);
    // Every form on every input it fits.
    let home = Home::new();
    for cond in [
        json!({"input": "c", "equals": "a"}),
        json!({"input": "c", "in": ["a", "b"]}),
        json!({"input": "c", "answered": false}),
        json!({"input": "m", "includes": "y"}),
        json!({"input": "m", "answered": true}),
        json!({"input": "n", "equals": 3}),
        json!({"input": "n", "in": [1, 2.5]}),
        json!({"input": "d", "equals": "2026-12-06"}),
        json!({"input": "d", "in": ["2026-12-06"]}),
        json!({"input": "t", "equals": false}),
        json!({"input": "t", "in": [true]}),
        json!({"input": "f", "answered": true}),
        json!({"input": "r", "answered": true}),
    ] {
        publish_blocks(&home, page(cond.clone())).unwrap_or_else(|e| panic!("{cond}: {e}"));
    }
}

#[test]
fn block_page_takes_question_state_and_republish_clears_it() {
    let home = Home::new();
    let data = blocks(json!([toggle("t")]));
    home.store
        .publish(input("b", PageType::Blocks, data.clone(), None))
        .unwrap();
    let result = json!({"heading": "Done", "text": "Applied.", "rows": []});
    home.store
        .patch_state(
            &id("b"),
            json!({"status": "Applied", "result": result, "closed": true, "updated": "2026-12-06T10:00:00Z"}),
            None,
        )
        .unwrap();
    assert!(home.store.pages().unwrap()[0].closed);
    assert_invalid(
        home.store.patch_state(
            &id("b"),
            json!({"steps": {"a": {"name": "A", "state": "pass"}}}),
            None,
        ),
        "steps",
    );

    let published = home
        .store
        .publish(input("b", PageType::Blocks, data, None))
        .unwrap();
    assert_eq!(published.version, 2);
    let page = home.store.page(&id("b")).unwrap();
    assert_eq!(page.state, json!({"updated": "2026-12-06T10:00:00Z"}));
    assert!(!home.store.pages().unwrap()[0].closed);
}

#[test]
fn publishes_markdown_report_with_chart_blocks() {
    let home = Home::new();
    let line = json!({
        "id": "loss", "type": "line", "title": "Training Loss",
        "x": {"label": "Step"},
        "y": {"label": "Loss", "unit": "nats", "scale": "log", "min": 0.1, "max": 10},
        "series": [
            {"name": "train", "x": [0, 100, 200], "y": [2.31, 1.42, 1.10]},
            {"name": "validation", "x": [0, 100, 200], "y": [2.35, 1.61, null]}
        ]
    });
    let bar = json!({
        "id": "suites", "type": "bar", "title": "Test Time",
        "x": {"label": "Suite", "unit": "s"},
        "series": [
            {"name": "before", "x": ["unit", "e2e"], "y": [12, 140]},
            {"name": "after", "x": ["unit", "e2e"], "y": [11, null]}
        ]
    });
    let scatter = json!({"id": "spread", "type": "scatter", "title": "Spread"});
    // Multi-line JSON inside a list item and inside a blockquote: the
    // block's text arrives as several events, all of them kept.
    let listed = json!({"id": "listed", "type": "line", "title": "Listed",
                        "series": [{"name": "a", "x": [1, 2], "y": [3, 4]}]});
    let quoted = json!({"id": "quoted", "type": "bar", "title": "Quoted",
                        "series": [{"name": "a", "x": ["p", "q"], "y": [1, 2]}]});
    let prefixed = |spec: &Value, first: &str, rest: &str| {
        let fenced = format!(
            "```chart\n{}\n```",
            serde_json::to_string_pretty(spec).unwrap()
        );
        fenced
            .lines()
            .enumerate()
            .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { rest }))
            .collect::<String>()
    };
    let in_list = prefixed(&listed, "- ", "  ");
    let in_quote = prefixed(&quoted, "> ", "> ");
    // A tilde fence and words after `chart` in the info string count too.
    let body = format!(
        "# Run\n\n```chart\n{line}\n```\n\n~~~chart extra words\n{bar}\n~~~\n\n```chart\n{scatter}\n```\n\n{in_list}\n{in_quote}"
    );
    home.store
        .publish(markdown_report("r", &body, None))
        .unwrap();
    let page = home.store.page(&id("r")).unwrap();
    assert_eq!(page.data, json!({"format": "markdown", "body": body}));

    let found = shapes::chart_blocks(&body);
    assert_eq!(
        found.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4]
    );
    assert_eq!(serde_json::from_str::<Value>(&found[1].1).unwrap(), bar);
    assert_eq!(serde_json::from_str::<Value>(&found[3].1).unwrap(), listed);
    assert_eq!(serde_json::from_str::<Value>(&found[4].1).unwrap(), quoted);
}

#[test]
fn rejects_chart_block_naming_its_path() {
    let home = Home::new();
    let bad = json!({"id": "two", "type": "line", "title": "Two",
                     "series": [{"name": "a", "y": "1,2"}]});
    let body = chart_body(&[line_chart("one"), bad]);
    assert_invalid(
        home.store.publish(markdown_report("r", &body, None)),
        "body.charts[1].series[0].y",
    );
    home.assert_empty();
}

#[test]
fn rejects_chart_block_that_is_not_json() {
    for text in ["not json", "[1, 2]", "\"loss\"", "{\"id\": \"a\""] {
        let home = Home::new();
        let body = format!("# Run\n\n```chart\n{text}\n```\n");
        assert_invalid(
            home.store.publish(markdown_report("r", &body, None)),
            "body.charts[0]",
        );
        home.assert_empty();
    }
    // Deep text is refused by the depth scan before it is parsed, still
    // naming the block. The nesting sits inside an otherwise valid spec and
    // under serde_json's own limit, so without the scan the error would name
    // `body.charts[0].series[0].y[0]` instead.
    let home = Home::new();
    let deep = format!(
        r#"{{"id": "a", "type": "line", "title": "T", "series": [{{"name": "s", "y": {}1{}}}]}}"#,
        "[".repeat(40),
        "]".repeat(40)
    );
    let body = format!("```chart\n{deep}\n```\n");
    assert_invalid(
        home.store.publish(markdown_report("r", &body, None)),
        "body.charts[0]",
    );
    home.assert_empty();
}

#[test]
fn html_report_chart_markup_is_not_checked() {
    let home = Home::new();
    home.store
        .publish(input(
            "h",
            PageType::Report,
            json!({"format": "html", "body": "<pre><code class=\"language-chart\">not json</code></pre>\n\n```chart\nnot json\n```\n"}),
            None,
        ))
        .unwrap();
    // Other fenced blocks, a tab after `chart`, an indented block and a
    // `chart-like` word are all left alone.
    let body = "```json\nnot json\n```\n\n```chart\tx\nnot json\n```\n\n    not json\n\n```charts\nnot json\n```\n";
    home.store
        .publish(markdown_report("m", body, None))
        .unwrap();
    assert!(shapes::chart_blocks(body).is_empty());
}

#[test]
fn chart_numbers_parse_like_the_browser() {
    // Long decimals round to the nearest double, as the browser's
    // `JSON.parse` does: the second x is the same double as
    // 0.5438068417439497, one below the first, so the line runs backwards.
    let home = Home::new();
    let line = "```chart\n{\"id\": \"c\", \"type\": \"line\", \"title\": \"L\", \"series\": [{\"name\": \"a\", \"x\": [0.5438068417439498, 0.5438068417439496957385246], \"y\": [1, 2]}]}\n```\n";
    assert_invalid(
        home.store.publish(markdown_report("r", line, None)),
        "body.charts[0].series[0].x[1]",
    );
    // The same two spellings as axis bounds are equal, so min isn't below max.
    let axis = "```chart\n{\"id\": \"c\", \"type\": \"line\", \"title\": \"L\", \"x\": {\"min\": 0.5438068417439497, \"max\": 0.5438068417439496957385246}, \"series\": [{\"name\": \"a\", \"y\": [1, 2]}]}\n```\n";
    assert_invalid(
        home.store.publish(markdown_report("s", axis, None)),
        "body.charts[0].x.min",
    );
    home.assert_empty();
}

#[test]
fn rejects_bad_chart_spec_fields() {
    // Two blocks sharing an id: the second is named.
    let home = Home::new();
    let body = chart_body(&[line_chart("loss"), line_chart("loss")]);
    assert_invalid(
        home.store.publish(markdown_report("r", &body, None)),
        "body.charts[1].id",
    );
    home.assert_empty();

    let with = |patch: Value| {
        let mut spec = line_chart("loss");
        shapes::merge_patch(&mut spec, &patch);
        spec
    };
    let long = |n: usize| "a".repeat(n);
    let cases = [
        (with(json!({"id": "Loss"})), "body.charts[0].id"),
        (with(json!({"id": ""})), "body.charts[0].id"),
        (with(json!({"id": "loss_1"})), "body.charts[0].id"),
        (with(json!({"id": long(65)})), "body.charts[0].id"),
        (with(json!({"id": null})), "body.charts[0].id"),
        (with(json!({"type": "pie"})), "body.charts[0].type"),
        (with(json!({"title": ""})), "body.charts[0].title"),
        (with(json!({"title": long(201)})), "body.charts[0].title"),
        (with(json!({"title": null})), "body.charts[0].title"),
        (
            with(json!({"y": {"min": 5, "max": 1}})),
            "body.charts[0].y.min",
        ),
        (
            with(json!({"y": {"min": 1, "max": 1}})),
            "body.charts[0].y.min",
        ),
        (
            with(json!({"x": {"label": long(81)}})),
            "body.charts[0].x.label",
        ),
        (
            with(json!({"y": {"unit": long(25)}})),
            "body.charts[0].y.unit",
        ),
        (
            with(json!({"y": {"scale": "squared"}})),
            "body.charts[0].y.scale",
        ),
        (
            with(json!({"y": {"colour": "red"}})),
            "body.charts[0].y.colour",
        ),
        (
            json!({"id": "b", "type": "bar", "title": "B", "x": {"scale": "linear"}}),
            "body.charts[0].x.scale",
        ),
        (
            json!({"id": "b", "type": "bar", "title": "B", "x": {"min": 0}}),
            "body.charts[0].x.min",
        ),
        (with(json!({"colour": "red"})), "body.charts[0].colour"),
        (
            with(json!({"series": [{"name": "a", "y": [1], "colour": "red"}]})),
            "body.charts[0].series[0].colour",
        ),
    ];
    for (spec, want) in cases {
        assert_chart_invalid(spec, want);
    }

    // At the limits, every field passes.
    let home = Home::new();
    let edge = json!({"id": long(64), "type": "line", "title": long(200),
                      "x": {"label": long(80), "unit": long(24), "min": -1, "max": 1},
                      "y": {"scale": "linear"}});
    home.store
        .publish(markdown_report("r", &chart_body(&[edge]), None))
        .unwrap();
}

#[test]
fn rejects_chart_series_breaking_type_rules() {
    let series = |name: &str, x: Value, y: Value| json!({"name": name, "x": x, "y": y});
    let chart = |kind: &str, list: Vec<Value>| json!({"id": "c", "type": kind, "title": "C", "series": list});
    let four: Vec<Value> = (0..4)
        .map(|i| series(&format!("s{i}"), json!([1]), json!([1])))
        .collect();
    let nine: Vec<Value> = (0..9)
        .map(|i| series(&format!("s{i}"), json!([1]), json!([1])))
        .collect();
    let categories: Vec<String> = (0..101).map(|i| format!("c{i}")).collect();
    let cases = [
        // Too many series for the type.
        (chart("scatter", four.clone()), "body.charts[0].series"),
        (chart("line", nine), "body.charts[0].series"),
        // A line's x going down.
        (
            chart(
                "line",
                vec![series("a", json!([0, 2, 1]), json!([1, 2, 3]))],
            ),
            "body.charts[0].series[0].x[2]",
        ),
        // Bar series of different lengths, or different x.
        (
            chart(
                "bar",
                vec![
                    json!({"name": "a", "y": [1, 2]}),
                    json!({"name": "b", "y": [1, 2, 3]}),
                ],
            ),
            "body.charts[0].series[1].y",
        ),
        (
            chart(
                "bar",
                vec![
                    series("a", json!(["p", "q"]), json!([1, 2])),
                    series("b", json!(["p", "r"]), json!([1, 2])),
                ],
            ),
            "body.charts[0].series[1].x",
        ),
        // x shorter than y.
        (
            chart("line", vec![series("a", json!([0, 1]), json!([1, 2, 3]))]),
            "body.charts[0].series[0].x",
        ),
        // x of the wrong kind for the type, or mixed.
        (
            chart("line", vec![series("a", json!(["p", "q"]), json!([1, 2]))]),
            "body.charts[0].series[0].x",
        ),
        (
            chart("bar", vec![series("a", json!([1, 2]), json!([1, 2]))]),
            "body.charts[0].series[0].x",
        ),
        (
            chart("bar", vec![series("a", json!([1]), json!([1]))]),
            "body.charts[0].series[0].x",
        ),
        (
            chart("scatter", vec![series("a", json!([1, "q"]), json!([1, 2]))]),
            "body.charts[0].series[0].x",
        ),
        // Categories and names: 1–80 characters; names unique.
        (
            chart("bar", vec![series("a", json!(["p", ""]), json!([1, 2]))]),
            "body.charts[0].series[0].x[1]",
        ),
        (
            chart("line", vec![series("", json!([1]), json!([1]))]),
            "body.charts[0].series[0].name",
        ),
        (
            chart(
                "line",
                vec![
                    series("a", json!([1]), json!([1])),
                    series("a", json!([1]), json!([1])),
                ],
            ),
            "body.charts[0].series[1].name",
        ),
        // y holds numbers or null only.
        (
            chart("line", vec![json!({"name": "a", "y": [1, "2"]})]),
            "body.charts[0].series[0].y[1]",
        ),
        (
            chart("line", vec![json!({"name": "a"})]),
            "body.charts[0].series[0].y",
        ),
        // One bar series leaving `x` out and another listing it, even as
        // the positions "1", "2", is a different `x`.
        (
            chart(
                "bar",
                vec![
                    json!({"name": "a", "y": [1, 2]}),
                    series("b", json!(["1", "2"]), json!([1, 2])),
                ],
            ),
            "body.charts[0].series[1].x",
        ),
        // More than 100 bar categories.
        (
            chart(
                "bar",
                vec![series("a", json!(categories), json!(vec![1; 101]))],
            ),
            "body.charts[0].series[0].y",
        ),
        // More than 50,000 points.
        (
            chart("line", vec![json!({"name": "a", "y": vec![1; 50_001]})]),
            "body.charts[0].series[0].y",
        ),
    ];
    for (spec, want) in cases {
        assert_chart_invalid(spec, want);
    }

    // The same shapes inside the limits pass: 3 scatter series, a flat
    // line x, 100 bar categories, gaps and 50,000 points.
    let home = Home::new();
    let ok = [
        chart("scatter", four[..3].to_vec()),
        json!({"id": "l", "type": "line", "title": "L", "series": [
            series("a", json!([0, 1, 1, 2]), json!([1, null, 2, 3])),
            json!({"name": "b", "y": vec![1; 50_000]})
        ]}),
        json!({"id": "b", "type": "bar", "title": "B", "series": [
            series("a", json!(categories[..100]), json!(vec![1; 100])),
            series("b", json!(categories[..100]), json!(vec![2; 100]))
        ]}),
    ];
    home.store
        .publish(markdown_report("r", &chart_body(&ok), None))
        .unwrap();
}

#[test]
fn report_chart_state_patches_and_replaces_series() {
    let home = Home::new();
    let spec = json!({"id": "loss", "type": "line", "title": "Loss"});
    home.store
        .publish(markdown_report("r", &chart_body(&[spec]), None))
        .unwrap();
    let first = json!([{"name": "train", "x": [0, 1], "y": [2.3, 1.4]}]);
    let second = json!([
        {"name": "train", "x": [0, 1, 2], "y": [2.3, 1.4, null]},
        {"name": "tags", "x": ["a", "b"], "y": [1, 2]}
    ]);
    let revision = home
        .store
        .patch_state(
            &id("r"),
            json!({"charts": {"loss": {"series": first}}}),
            None,
        )
        .unwrap();
    assert_eq!(revision, 2);
    let revision = home
        .store
        .patch_state(
            &id("r"),
            json!({"charts": {"loss": {"series": second}}}),
            Some(2),
        )
        .unwrap();
    assert_eq!(revision, 3);
    let page = home.store.page(&id("r")).unwrap();
    assert_eq!(page.state, json!({"charts": {"loss": {"series": second}}}));
    assert_eq!(page.revision, 3);
    match shapes::parse_state(PageType::Report, &page.state).unwrap() {
        shapes::PageState::Report(s) => assert_eq!(s.charts["loss"].series.len(), 2),
        other => panic!("expected report state, got {other:?}"),
    }
    // `null` removes a chart's state.
    home.store
        .patch_state(&id("r"), json!({"charts": {"loss": null}}), None)
        .unwrap();
    assert_eq!(
        home.store.page(&id("r")).unwrap().state,
        json!({"charts": {}})
    );
}

#[test]
fn rejects_bad_chart_state_naming_its_path() {
    let home = Home::new();
    let state =
        json!({"charts": {"loss": {"series": [{"name": "train", "x": [0, 1], "y": [2, 1]}]}}});
    home.store
        .publish(markdown_report(
            "r",
            &chart_body(&[line_chart("loss")]),
            Some(state.clone()),
        ))
        .unwrap();
    let series = |s: Value| json!({"charts": {"loss": {"series": [s]}}});
    let nine: Vec<Value> = (0..9)
        .map(|i| json!({"name": format!("s{i}"), "y": [1]}))
        .collect();
    let cases = [
        (
            series(json!({"name": "train", "x": [0], "y": [2, 1]})),
            r#"charts["loss"].series[0].x"#,
        ),
        (
            series(json!({"name": "train", "y": "2,1"})),
            r#"charts["loss"].series[0].y"#,
        ),
        (
            json!({"charts": {"Loss": {"series": []}}}),
            r#"charts["Loss"]"#,
        ),
        (json!({"charts": {"": {"series": []}}}), r#"charts[""]"#),
        (
            series(json!({"name": "train", "x": [0, "b"], "y": [2, 1]})),
            r#"charts["loss"].series[0].x"#,
        ),
        (
            series(json!({"name": "train", "x": ["a", ""], "y": [2, 1]})),
            r#"charts["loss"].series[0].x[1]"#,
        ),
        (
            series(json!({"name": "", "y": [2, 1]})),
            r#"charts["loss"].series[0].name"#,
        ),
        (
            json!({"charts": {"loss": {"series": [{"name": "a", "y": []}, {"name": "a", "y": []}]}}}),
            r#"charts["loss"].series[1].name"#,
        ),
        (
            json!({"charts": {"loss": {"series": nine}}}),
            r#"charts["loss"].series"#,
        ),
        (
            json!({"charts": {"loss": {"series": [], "type": "bar"}}}),
            r#"charts["loss"].type"#,
        ),
        (
            json!({"charts": {"loss": {"series": null}}}),
            r#"charts["loss"].series"#,
        ),
        (json!({"charts": ["loss"]}), "charts"),
    ];
    for (patch, want) in cases {
        assert_invalid(home.store.patch_state(&id("r"), patch, None), want);
    }
    let page = home.store.page(&id("r")).unwrap();
    assert_eq!(page.state, state);
    assert_eq!(page.revision, 1);

    // A bad seed is refused at publish too, and nothing is written.
    let fresh = Home::new();
    assert_invalid(
        fresh.store.publish(markdown_report(
            "r",
            "# Hi",
            Some(json!({"charts": {"Loss": {"series": []}}})),
        )),
        r#"charts["Loss"]"#,
    );
    fresh.assert_empty();
}

#[test]
fn republish_report_keeps_chart_state() {
    let home = Home::new();
    let charts = json!({"loss": {"series": [{"name": "train", "y": [2, 1]}]}});
    let body = chart_body(&[line_chart("loss")]);
    home.store
        .publish(markdown_report(
            "r",
            &body,
            Some(json!({"status": "Read", "closed": true, "charts": charts})),
        ))
        .unwrap();
    home.store
        .publish(markdown_report("r", &body, None))
        .unwrap();
    let page = home.store.page(&id("r")).unwrap();
    assert_eq!(page.version, 2);
    assert_eq!(page.state, json!({"charts": charts}));
    assert!(!home.store.pages().unwrap()[0].closed);
}

#[test]
fn delete_removes_replies() {
    let home = Home::new();
    publish_versions(&home, "p", 1);
    let reply = |to: AnswerId, client_id: &str| {
        home.store
            .reply(ReplyInput {
                page: id("p"),
                session: SessionId(SESSION_A.into()),
                to: to.to_string(),
                client_id: client_id.into(),
                text: "Done.".into(),
            })
            .unwrap()
    };
    let first = home.submit("p", 1, AnswerKind::Message).unwrap();
    let old = reply(first, "c1");
    reply(first, "c2");
    home.store
        .submit_answer(SubmitInput {
            page: id("p"),
            version: 1,
            kind: AnswerKind::Message,
            client_id: "back".into(),
            data: json!({"text": "And?", "thread": first.to_string()}),
            anchor: None,
            made_by_person: true,
        })
        .unwrap();
    home.take_all(SESSION_A);
    // Another page's thread, which must be left alone.
    publish_versions(&home, "other", 1);
    let kept = home.submit("other", 1, AnswerKind::Message).unwrap();
    home.store
        .reply(ReplyInput {
            page: id("other"),
            session: SessionId(SESSION_A.into()),
            to: kept.to_string(),
            client_id: "c1".into(),
            text: "Kept.".into(),
        })
        .unwrap();
    assert_eq!(home.page_rows("replies", "p"), 2);

    home.store
        .delete_page(&id("p"), session_delete(SESSION_A))
        .unwrap();
    assert_eq!(home.page_rows("replies", "p"), 0);
    assert_eq!(home.page_rows("answers", "p"), 0);
    assert!(home.store.answers_for_page(&id("other")).is_ok());
    assert_eq!(home.page_rows("replies", "other"), 1);

    // Published again, the page starts with no replies, and an old reply's
    // client id is free.
    publish_versions(&home, "p", 1);
    assert!(home.store.replies_for_page(&id("p")).unwrap().is_empty());
    let fresh = home.submit("p", 2, AnswerKind::Message).unwrap();
    let new = reply(fresh, "c1");
    assert_ne!(new.id, old.id);
    assert_eq!(new.thread, fresh);
    assert_eq!(home.page_rows("replies", "p"), 1);
}

// ---------------------------------------------------------------------------
// Images

fn frame(asset: &str) -> Value {
    json!({"asset": asset, "alt": "The settings page"})
}

fn labelled(asset: &str, label: &str) -> Value {
    json!({"asset": asset, "alt": "The settings page", "label": label})
}

/// Two options, the second with `images`.
fn options_with(images: &Value) -> Value {
    json!([{"id": "a", "name": "A"}, {"id": "b", "name": "B", "images": images}])
}

fn covered(asset: &str, label: &str) -> Value {
    json!({"asset": asset, "alt": "The settings page", "label": label, "cover": true})
}

fn group(block: Value) -> Value {
    json!({"type": "group", "title": "G", "blocks": [block]})
}

/// Every place that takes `images`: a page with that list there, and the
/// path of what holds it.
fn image_places(images: &Value) -> Vec<(PageType, Value, &'static str)> {
    let mut places = card_places(images);
    places.extend(image_block_places(images));
    places
}

/// The places where a card stands for its images, showing one frame: an
/// option of each kind and an ask.
fn card_places(images: &Value) -> Vec<(PageType, Value, &'static str)> {
    let options = options_with(images);
    let questions = json!([{"id": "q1", "title": "Pick One", "options": options}]);
    let input = |kind: &str| json!({"type": kind, "id": "i", "label": "Pick", "options": options});
    vec![
        (
            PageType::Options,
            json!({"questions": questions}),
            "questions[0].options[1]",
        ),
        (
            PageType::Plan,
            json!({"sections": [{"heading": "H", "body": "B", "questions": ["q1"]}],
                   "questions": questions}),
            "questions[0].options[1]",
        ),
        (
            PageType::Draft,
            json!({"drafts": [{"id": "d", "target": "PR", "name": "N", "text": "T"}],
                   "questions": questions}),
            "questions[0].options[1]",
        ),
        (
            PageType::Decisions,
            json!({"asks": [
                {"id": "x", "name": "X", "change": "C", "reason": "R", "ifRejected": "N"},
                {"id": "y", "name": "Y", "change": "C", "reason": "R", "ifRejected": "N",
                 "images": images}]}),
            "asks[1]",
        ),
        (
            PageType::Blocks,
            blocks(json!([text_block(), input("choice")])),
            "blocks[1].options[1]",
        ),
        (
            PageType::Blocks,
            blocks(json!([input("multi")])),
            "blocks[0].options[1]",
        ),
        (
            PageType::Blocks,
            blocks(json!([text_block(), group(input("choice"))])),
            "blocks[1].blocks[0].options[1]",
        ),
        (
            PageType::Blocks,
            blocks(json!([group(group(input("multi")))])),
            "blocks[0].blocks[0].blocks[0].options[1]",
        ),
    ]
}

/// An `image` block with `images`, alone and in a group.
fn image_block_places(images: &Value) -> Vec<(PageType, Value, &'static str)> {
    let image = json!({"type": "image", "images": images});
    vec![
        (PageType::Blocks, blocks(json!([image])), "blocks[0]"),
        (
            PageType::Blocks,
            blocks(json!([group(image)])),
            "blocks[0].blocks[0]",
        ),
    ]
}

#[test]
fn publishes_images_on_options_asks_and_block_inputs() {
    let home = Home::new();
    let [x, y] = [1, 2].map(|side| home.add_image(side));
    let mut both = vec![(1, x.clone()), (1, y.clone())];
    both.sort();
    // One frame, whose label is optional; three, one image named twice; and
    // every limit met exactly, counted in code points.
    let one = json!([frame(&x)]);
    let three = json!([
        labelled(&x, "Before"),
        labelled(&y, "After"),
        labelled(&x, "Hover")
    ]);
    let full: Vec<Value> = ["é", "è", "ê", "ë"]
        .iter()
        .map(|c| json!({"asset": x, "alt": c.repeat(500), "label": c.repeat(40)}))
        .collect();
    for (images, uses) in [
        (one, vec![(1, x.clone())]),
        (json!([labelled(&x, "Now")]), vec![(1, x.clone())]),
        (three, both),
        (json!(full), vec![(1, x.clone())]),
    ] {
        for (n, (page_type, data, at)) in image_places(&images).into_iter().enumerate() {
            let page = format!("p-{n}");
            home.store
                .publish(input(&page, page_type, data.clone(), None))
                .unwrap_or_else(|e| panic!("{at}: {e:?}"));
            assert_eq!(home.store.page(&id(&page)).unwrap().data, data, "{at}");
            assert_eq!(home.image_uses(&page), uses, "{at}");
            home.store
                .delete_page(&id(&page), session_delete(SESSION_A))
                .unwrap();
            home.assert_foreign_keys_hold();
            // The delete took the images, and the id starts at 1 again.
            home.raw()
                .execute_batch("DELETE FROM deleted_pages")
                .unwrap();
            for side in [1, 2] {
                home.add_image(side);
            }
        }
    }
}

#[test]
fn publishes_a_cover_on_options_and_asks() {
    let home = Home::new();
    let [x, y] = [1, 2].map(|side| home.add_image(side));
    let uncovered = |asset: &str, label: &str| {
        let mut f = labelled(asset, label);
        f["cover"] = json!(false);
        f
    };
    for (case, images) in [
        json!([labelled(&x, "Before"), covered(&y, "After")]),
        json!([uncovered(&x, "Before"), uncovered(&y, "After")]),
        json!([covered(&x, "Now")]),
    ]
    .iter()
    .enumerate()
    {
        for (n, (page_type, data, at)) in card_places(images).into_iter().enumerate() {
            let page = format!("p-{case}-{n}");
            home.store
                .publish(input(&page, page_type, data.clone(), None))
                .unwrap_or_else(|e| panic!("{at}: {e:?}"));
            assert_eq!(home.store.page(&id(&page)).unwrap().data, data, "{at}");
        }
    }
}

#[test]
fn rejects_a_second_cover() {
    let home = Home::new();
    let x = home.add_image(1);
    let images = json!([
        covered(&x, "Before"),
        labelled(&x, "Hover"),
        covered(&x, "After")
    ]);
    for (page_type, data, at) in card_places(&images) {
        let path = format!("{at}.images[2].cover");
        home.assert_publish_writes_nothing(input("p", page_type, data, None), &path);
    }
    home.assert_empty();
}

#[test]
fn takeover_records_the_images_it_uses() {
    let home = Home::new();
    let [x, y] = [1, 2].map(|side| home.add_image(side));
    let publish = |session: &str, image: &str| {
        let (page_type, data, _) = image_places(&json!([frame(image)])).remove(0);
        let mut i = input("p", page_type, data, None);
        i.session = SessionId(session.into());
        home.store.publish(i).unwrap()
    };
    publish(SESSION_A, &x);
    let taken = publish(SESSION_B, &y);
    assert_eq!(taken.took_over_from, Some(SessionId(SESSION_A.into())));
    assert_eq!(home.image_uses("p"), [(1, x), (2, y)]);
    home.assert_foreign_keys_hold();
}

#[test]
fn rejects_bad_image_frames() {
    let home = Home::new();
    let x = home.add_image(1);
    let with = |key: &str, value: Value| {
        let mut f = labelled(&x, "Now");
        f[key] = value;
        json!([f])
    };
    let without_alt = json!([{"asset": x}]);
    let without_asset = json!([{"alt": "A"}]);
    let five: Vec<Value> = (0..5).map(|n| labelled(&x, &n.to_string())).collect();
    let cases = [
        (json!([]), "images"),
        (json!(five), "images"),
        (json!("x"), "images"),
        (json!([x]), "images[0]"),
        (without_alt, "images[0].alt"),
        (with("alt", json!("")), "images[0].alt"),
        (with("alt", json!(" \n\t")), "images[0].alt"),
        (with("alt", json!("é".repeat(501))), "images[0].alt"),
        (without_asset, "images[0].asset"),
        (with("asset", json!(&x[1..])), "images[0].asset"),
        (with("asset", json!(format!("{x}0"))), "images[0].asset"),
        (with("asset", json!(x.to_uppercase())), "images[0].asset"),
        (with("label", json!(" ")), "images[0].label"),
        (with("label", json!("é".repeat(41))), "images[0].label"),
        (json!([frame(&x), frame(&x)]), "images[0].label"),
        (json!([labelled(&x, "Now"), frame(&x)]), "images[1].label"),
        (
            json!([labelled(&x, "Now"), labelled(&x, "Now")]),
            "images[1].label",
        ),
        (
            json!([
                labelled(&x, "Before"),
                labelled(&x, "After"),
                labelled(&x, "Before")
            ]),
            "images[2].label",
        ),
        (with("cover", json!("yes")), "images[0].cover"),
        (with("cover", json!(1)), "images[0].cover"),
        (with("cover", json!(null)), "images[0].cover"),
        (with("src", json!("mock.png")), "images[0].src"),
    ];
    assert!(x.bytes().any(|b| b.is_ascii_lowercase()), "{x}");
    for (images, path) in cases {
        for (page_type, data, at) in image_places(&images) {
            let path = format!("{at}.{path}");
            // The shape alone is refused, before the store is asked.
            assert_invalid(shapes::parse_data(page_type, &data), &path);
            home.assert_publish_writes_nothing(input("p", page_type, data, None), &path);
        }
    }
    home.assert_empty();
}

#[test]
fn rejects_bad_image_blocks() {
    let home = Home::new();
    let x = home.add_image(1);
    let image = |more: Value| {
        let mut b = json!({"type": "image", "images": [frame(&x)]});
        shapes::merge_patch(&mut b, &more);
        b
    };
    for (block, path) in [
        (json!({"type": "image"}), "blocks[0].images"),
        (json!({"type": "image", "images": null}), "blocks[0].images"),
        (image(json!({"images": []})), "blocks[0].images"),
        (image(json!({"caption": " "})), "blocks[0].caption"),
        (
            image(json!({"caption": "é".repeat(201)})),
            "blocks[0].caption",
        ),
        // Content has no label and is never required.
        (image(json!({"label": "L"})), "blocks[0].label"),
        (image(json!({"optional": false})), "blocks[0].optional"),
        (image(json!({"id": "Bad Id"})), "blocks[0].id"),
        (
            image(json!({"showIf": {"input": "later", "answered": true}})),
            "blocks[0].showIf.input",
        ),
        // Its frame buttons are on the page, so a cover would do nothing.
        (
            image(json!({"images": [labelled(&x, "Before"), covered(&x, "After")]})),
            "blocks[0].images[1].cover",
        ),
        (
            image(json!({"images": [covered(&x, "Now")]})),
            "blocks[0].images[0].cover",
        ),
        (
            image(json!({"images": [covered(&x, "Before"), covered(&x, "After")]})),
            "blocks[0].images[1].cover",
        ),
    ] {
        let list = blocks(json!([block, toggle("later")]));
        home.assert_publish_writes_nothing(input("b", PageType::Blocks, list, None), path);
    }
    home.assert_empty();
    let mut uncovered = frame(&x);
    uncovered["cover"] = json!(false);
    publish_blocks(
        &home,
        json!([
            image(json!({"caption": "é".repeat(200), "id": "shot"})),
            image(json!({"images": [uncovered]}))
        ]),
    )
    .unwrap();
}

#[test]
fn image_block_is_content_not_an_input() {
    let home = Home::new();
    let x = home.add_image(1);
    let shot = |id: &str| json!({"type": "image", "id": id, "images": [frame(&x)]});
    let mut shown_if = shot("later");
    shown_if["showIf"] = json!({"input": "t0", "equals": true});
    // 100 inputs are the most a page may have; the images don't count.
    let mut list = vec![shot("shot")];
    list.extend((0..100).map(|n| toggle(&format!("t{n}"))));
    list.push(shown_if);
    list.push(json!({"type": "group", "title": "G", "blocks": [shot("inner")]}));
    publish_blocks(&home, json!(list)).unwrap();
    let PageData::Blocks(page) =
        shapes::parse_data(PageType::Blocks, &blocks(json!(list))).unwrap()
    else {
        panic!("not a blocks page");
    };
    let image = &page.blocks[101];
    assert_eq!(image.id(), Some("later"));
    assert!(image.show_if().is_some_and(|c| c.input == "t0"));
    assert!(!image.is_input() && image.is_optional());

    let submit = |values: Value| {
        home.store.submit_answer(SubmitInput {
            page: id("b"),
            version: 1,
            kind: AnswerKind::Answer,
            client_id: ulid::Ulid::generate().to_string(),
            data: json!({"values": values}),
            anchor: None,
            made_by_person: true,
        })
    };
    let mut values: serde_json::Map<String, Value> =
        (0..100).map(|n| (format!("t{n}"), json!(true))).collect();
    for image in ["shot", "later", "inner"] {
        values.insert(image.into(), json!(true));
        assert_invalid(submit(json!(values)), &format!("values[{:?}]", image));
        values.remove(image);
    }
    // No image is asked for, though none is marked optional.
    submit(json!(values)).unwrap();

    // Its id is taken like any block's, but no condition can name it.
    assert_invalid(
        publish_blocks(&home, json!([shot("a"), toggle("a")])),
        "blocks[1].id",
    );
    let mut hidden = toggle("t");
    hidden["showIf"] = json!({"input": "shot", "answered": true});
    assert_invalid(
        publish_blocks(&home, json!([shot("shot"), hidden])),
        "blocks[1].showIf.input",
    );
}

#[test]
fn rejects_publish_naming_an_unknown_image() {
    let home = Home::new();
    let options = |images: &[&str]| {
        let options: Vec<Value> = images
            .iter()
            .enumerate()
            .map(|(n, x)| json!({"id": format!("o{n}"), "name": "O", "images": [frame(x)]}))
            .collect();
        let data = json!({"questions": [{"id": "q1", "title": "Q", "options": options}]});
        input("p", PageType::Options, data, None)
    };
    let first = "questions[0].options[0].images[0].asset";
    let never = "0".repeat(64);
    home.assert_publish_writes_nothing(options(&[&never]), first);

    // One the hourly prune removed, and one a page delete removed.
    let pruned = home.add_image(1);
    assert_eq!(home.store.prune_assets(i64::MAX).unwrap(), 1);
    home.assert_publish_writes_nothing(options(&[&pruned]), first);
    let deleted = home.add_image(2);
    home.store.publish(options(&[&deleted])).unwrap();
    home.store
        .delete_page(&id("p"), session_delete(SESSION_A))
        .unwrap();
    home.assert_publish_writes_nothing(options(&[&deleted]), first);

    // The first unknown one is named, in every place an image can be.
    let known = home.add_image(3);
    home.assert_publish_writes_nothing(
        options(&[&known, &never, &pruned]),
        "questions[0].options[1].images[0].asset",
    );
    let mut second = options(&[&known]);
    let more = json!({"id": "q2", "title": "Q", "options": [
        {"id": "o0", "name": "O", "images": [frame(&never)]}]});
    second.data["questions"].as_array_mut().unwrap().push(more);
    home.assert_publish_writes_nothing(second, "questions[1].options[0].images[0].asset");
    let frames = json!([labelled(&known, "Before"), labelled(&never, "After")]);
    for (page_type, data, at) in image_places(&frames) {
        home.assert_publish_writes_nothing(
            input("p", page_type, data, None),
            &format!("{at}.images[1].asset"),
        );
    }
    // Reading order runs through a group before what follows it.
    let shot = |x: &str| json!({"type": "image", "images": [frame(x)]});
    home.assert_publish_writes_nothing(
        input(
            "p",
            PageType::Blocks,
            blocks(json!([
                shot(&known),
                {"type": "group", "title": "G", "blocks": [shot(&known), shot(&never)]},
                shot(&pruned),
            ])),
            None,
        ),
        "blocks[1].blocks[1].images[0].asset",
    );

    // A page with every version it can keep, closed, stays as it was.
    for _ in 0..10 {
        home.store.publish(options(&[&known])).unwrap();
    }
    home.store
        .patch_state(&id("p"), json!({"closed": true}), None)
        .unwrap();
    home.assert_publish_writes_nothing(options(&[&never]), first);
    // The images are checked before the page: a taken id comes second.
    let mut taken = options(&[&never]);
    taken.create_only = true;
    home.assert_publish_writes_nothing(taken, first);
    home.store.publish(options(&[&known])).unwrap();
    home.assert_foreign_keys_hold();
}

#[test]
fn delete_removes_page_images_in_the_same_transaction() {
    let home = Home::new();
    let [x, y, old] = [1, 2, 3].map(|side| home.add_image(side));
    let publish = |page: &str, images: &[&str]| {
        let asks: Vec<Value> = images
            .iter()
            .map(|a| {
                json!({"id": a, "name": "N", "change": "C", "reason": "R", "ifRejected": "N",
                       "images": [frame(a)]})
            })
            .collect();
        home.store
            .publish(input(
                page,
                PageType::Decisions,
                json!({"asks": asks}),
                None,
            ))
            .unwrap();
        home.assert_foreign_keys_hold();
    };
    publish("a", &[&old]);
    publish("a", &[&x, &y]);
    publish("b", &[&y]);
    let delete = || home.store.delete_page(&id("a"), session_delete(SESSION_A));

    // Refused while an answer waits.
    home.submit("a", 2, AnswerKind::Message).unwrap();
    let before = home.dump();
    let refused = delete();
    assert!(
        matches!(refused, Err(Error::AnswersPending { .. })),
        "{refused:?}"
    );
    assert_eq!(home.dump(), before);
    home.assert_foreign_keys_hold();
    home.take_all(SESSION_A);

    // A delete that fails at its last step puts the images back.
    home.raw()
        .execute_batch(
            "CREATE TRIGGER stop BEFORE DELETE ON pages
             BEGIN SELECT RAISE(ABORT, 'stopped'); END",
        )
        .unwrap();
    let before = home.dump();
    let failed = delete();
    assert!(matches!(failed, Err(Error::Db(_))), "{failed:?}");
    assert_eq!(home.dump(), before);
    home.assert_foreign_keys_hold();
    home.raw().execute_batch("DROP TRIGGER stop").unwrap();

    // Adding X again doesn't save it.
    assert_eq!(home.add_image(1), x);
    delete().unwrap();
    home.assert_foreign_keys_hold();
    assert_eq!(home.image_uses("a"), []);
    assert!(!home.holds_image(&x));
    assert!(!home.holds_image(&old), "only an older version used it");
    assert_eq!(home.image_uses("b"), [(1, y.clone())]);
    let (_, bytes) = home
        .store
        .page_asset(&id("b"), &AssetId::parse(&y).unwrap())
        .unwrap();
    assert_eq!(bytes, images::png(2, 2, None));
}

// ---------------------------------------------------------------------------
// Reasons for recommendations

/// A page of each kind that takes options, its second option `option`, with
/// the path of that option.
fn option_places(option: &Value) -> Vec<(PageType, Value, &'static str)> {
    let options = json!([{"id": "a", "name": "A"}, option]);
    let questions = json!([{"id": "q1", "title": "Pick One", "options": options}]);
    let input = |kind: &str| json!({"type": kind, "id": "i", "label": "Pick", "options": options});
    vec![
        (
            PageType::Options,
            json!({"questions": questions}),
            "questions[0].options[1].why",
        ),
        (
            PageType::Plan,
            json!({"sections": [{"heading": "H", "body": "B", "questions": ["q1"]}],
                   "questions": questions}),
            "questions[0].options[1].why",
        ),
        (
            PageType::Draft,
            json!({"drafts": [{"id": "d", "target": "PR", "name": "N", "text": "T"}],
                   "questions": questions}),
            "questions[0].options[1].why",
        ),
        (
            PageType::Blocks,
            blocks(json!([text_block(), input("choice")])),
            "blocks[1].options[1].why",
        ),
        (
            PageType::Blocks,
            blocks(json!([group(group(input("multi")))])),
            "blocks[0].blocks[0].blocks[0].options[1].why",
        ),
    ]
}

#[test]
fn publishes_recommended_options_with_a_why() {
    let home = Home::new();
    let option = json!({"id": "b", "name": "B", "recommended": true, "why": "It is **quicker**."});
    for (n, (page_type, data, at)) in option_places(&option).into_iter().enumerate() {
        let page = format!("p-{n}");
        home.store
            .publish(input(&page, page_type, data.clone(), None))
            .unwrap_or_else(|e| panic!("{at}: {e:?}"));
        assert_eq!(home.store.page(&id(&page)).unwrap().data, data, "{at}");
    }
}

#[test]
fn rejects_a_recommendation_without_a_why() {
    let home = Home::new();
    for option in [
        json!({"id": "b", "name": "B", "recommended": true}),
        json!({"id": "b", "name": "B", "recommended": true, "why": ""}),
        json!({"id": "b", "name": "B", "recommended": true, "why": " \n\t"}),
    ] {
        for (page_type, data, at) in option_places(&option) {
            match home.store.publish(input("p", page_type, data, None)) {
                Err(Error::MissingWhy { path }) => assert_eq!(path, at),
                other => panic!("expected MissingWhy at {at}, got {other:?}"),
            }
            assert!(matches!(home.store.page(&id("p")), Err(Error::NotFound)));
        }
    }
}

#[test]
fn rejects_a_why_on_an_option_not_recommended() {
    let home = Home::new();
    for option in [
        json!({"id": "b", "name": "B", "why": "It is quicker."}),
        json!({"id": "b", "name": "B", "recommended": false, "why": "It is quicker."}),
    ] {
        for (page_type, data, at) in option_places(&option) {
            match home.store.publish(input("p", page_type, data, None)) {
                Err(Error::StrayWhy { path }) => assert_eq!(path, at),
                other => panic!("expected StrayWhy at {at}, got {other:?}"),
            }
            assert!(matches!(home.store.page(&id("p")), Err(Error::NotFound)));
        }
    }
}

// ---------------------------------------------------------------------------
// Yes-or-no asks, named choices and draft picks

/// A choice of an ask, recommended when it has a `why`.
fn choice(name: &str, effect: &str, why: Option<&str>) -> Value {
    let mut choice = json!({"name": name, "effect": effect});
    if let Some(why) = why {
        choice["recommended"] = json!(true);
        choice["why"] = json!(why);
    }
    choice
}

/// An ask with `fields` beside its id, name and change.
fn ask(id: &str, fields: Value) -> Value {
    let mut ask = json!({"id": id, "name": "Move the Cache", "change": "Move it to **disk**."});
    for (key, value) in fields.as_object().unwrap() {
        ask[key] = value.clone();
    }
    ask
}

impl Home {
    fn assert_publishes(&self, page_type: PageType, data: Value) {
        self.store
            .publish(input("p", page_type, data.clone(), None))
            .unwrap_or_else(|e| panic!("{data}: {e:?}"));
        assert_eq!(self.store.page(&id("p")).unwrap().data, data);
    }
}

/// Publishing the asks fails with `UnclearChoice` at `at`, and writes
/// nothing.
#[track_caller]
fn assert_unclear(home: &Home, page_type: PageType, data: Value, at: &str) {
    let before = home.dump();
    match home.store.publish(input("p", page_type, data, None)) {
        Err(Error::UnclearChoice { path }) => assert_eq!(path, at),
        other => panic!("expected UnclearChoice at {at}, got {other:?}"),
    }
    assert_eq!(home.dump(), before);
}

#[test]
fn publishes_a_yes_or_no_ask() {
    let ask = ask(
        "a",
        json!({"reason": "It is **quicker**.", "ifRejected": "Nothing changes."}),
    );
    Home::new().assert_publishes(PageType::Decisions, json!({"asks": [ask]}));
}

#[test]
fn publishes_an_ask_with_named_choices() {
    let three = json!({"choices": [
        choice("Move It Today", "The cache is cold for an hour.", Some("It is **quicker**.")),
        choice("Move It Friday", "Nothing changes until then.", None),
        choice("Leave It", "It stays in memory.", None)]});
    let two = json!({"choices": [
        choice("One File", "One file holds it all.", None),
        choice("A File Per Page", "Each page has its own.", None)]});
    Home::new().assert_publishes(
        PageType::Decisions,
        json!({"asks": [ask("a", three), ask("b", two)]}),
    );
}

#[test]
fn publishes_plain_choices_on_a_confirm_only_page() {
    let plain = json!(["Looks Right", "Question", "Change Needed"]);
    Home::new().assert_publishes(
        PageType::Decisions,
        json!({"confirmOnly": true, "asks": [
            ask("a", json!({"choices": plain})),
            ask("b", json!({"choices": plain, "reason": "Read from the settings."}))]}),
    );
}

#[test]
fn rejects_a_yes_or_no_ask_without_its_reasons() {
    let home = Home::new();
    for (fields, at) in [
        (json!({"ifRejected": "It stays."}), "asks[0].reason"),
        (
            json!({"reason": " \n\t", "ifRejected": "It stays."}),
            "asks[0].reason",
        ),
        (json!({"reason": "It is quicker."}), "asks[0].ifRejected"),
        (
            json!({"reason": "It is quicker.", "ifRejected": ""}),
            "asks[0].ifRejected",
        ),
    ] {
        let data = json!({"asks": [ask("a", fields)]});
        assert_unclear(&home, PageType::Decisions, data, at);
    }
}

#[test]
fn rejects_a_named_choice_whose_why_is_missing_or_stray() {
    let home = Home::new();
    let publish = |first: Value, second: Value| {
        let good = choice("Leave It", "It stays in memory.", None);
        let data = json!({"asks": [
            ask("a", json!({"choices": [first, good]})),
            ask("b", json!({"choices": [good, second]}))]});
        home.store
            .publish(input("p", PageType::Decisions, data, None))
    };
    let mut bare = choice("Move It", "The cache is cold.", None);
    let plain = bare.clone();
    bare["recommended"] = json!(true);
    let mut blank = bare.clone();
    blank["why"] = json!(" ");
    for first in [bare, blank] {
        match publish(first, plain.clone()) {
            Err(Error::MissingWhy { path }) => assert_eq!(path, "asks[0].choices[0].why"),
            other => panic!("expected MissingWhy, got {other:?}"),
        }
    }
    let mut stray = plain.clone();
    stray["why"] = json!("It is quicker.");
    match publish(plain, stray) {
        Err(Error::StrayWhy { path }) => assert_eq!(path, "asks[1].choices[1].why"),
        other => panic!("expected StrayWhy, got {other:?}"),
    }
    home.assert_empty();
}

#[test]
fn rejects_unclear_named_choices() {
    let home = Home::new();
    let named = |n: usize| -> Vec<Value> {
        (0..n)
            .map(|i| choice(&format!("Choice {i}"), &format!("Effect {i}."), None))
            .collect()
    };
    let long = "n".repeat(81);
    for (choices, at) in [
        (json!([]), "asks[0].choices"),
        (json!(named(1)), "asks[0].choices"),
        (json!(named(5)), "asks[0].choices"),
        (
            json!([choice("A", "One.", None), choice("B", " ", None)]),
            "asks[0].choices[1].effect",
        ),
        (
            json!([choice("A", "One.", None), choice("B", " ONE. ", None)]),
            "asks[0].choices[1].effect",
        ),
        (
            json!([choice("", "One.", None), choice("B", "Two.", None)]),
            "asks[0].choices[0].name",
        ),
        (
            json!([
                choice("Move It", "One.", None),
                choice("move it ", "Two.", None)
            ]),
            "asks[0].choices[1].name",
        ),
        (
            json!([choice(&long, "One.", None), choice("B", "Two.", None)]),
            "asks[0].choices[0].name",
        ),
        (
            json!([
                choice("A", "One.", Some("W.")),
                choice("B", "Two.", Some("W."))
            ]),
            "asks[0].choices[1].recommended",
        ),
    ] {
        let data = json!({"asks": [ask("a", json!({"choices": choices}))]});
        assert_unclear(&home, PageType::Decisions, data, at);
    }
    for name in [
        "approve",
        "Reject",
        "DEFER",
        " Yes",
        "no",
        "Later (Recommended)",
        "Later (recommended) ",
    ] {
        let choices = [choice("A", "One.", None), choice(name, "Two.", None)];
        let data = json!({"asks": [ask("a", json!({"choices": choices}))]});
        assert_unclear(&home, PageType::Decisions, data, "asks[0].choices[1].name");
    }
    for field in ["reason", "ifRejected"] {
        let data = json!({"asks": [ask("a", json!({"choices": named(2), field: "Text."}))]});
        assert_unclear(
            &home,
            PageType::Decisions,
            data,
            &format!("asks[0].{field}"),
        );
    }
    // The longest name, and as many choices as fit.
    let mut four = named(4);
    four[3]["name"] = json!("n".repeat(80));
    home.assert_publishes(
        PageType::Decisions,
        json!({"asks": [ask("a", json!({"choices": four}))]}),
    );
}

#[test]
fn takes_a_choice_named_after_recommended_settings() {
    let choices = [
        choice("Use the Recommended Settings", "They replace yours.", None),
        choice("Keep Mine", "Nothing changes.", None),
    ];
    Home::new().assert_publishes(
        PageType::Decisions,
        json!({"asks": [ask("a", json!({"choices": choices}))]}),
    );
}

#[test]
fn malformed_choices_and_picks_are_unclear() {
    let home = Home::new();
    let good = choice("Move It", "The cache is cold.", None);
    let mut extra = choice("Leave It", "It stays.", None);
    extra["id"] = json!("leave");
    for (choices, at) in [
        (json!(["Leave It", good]), "asks[0].choices"),
        (json!([good, "Leave It"]), "asks[0].choices"),
        (
            json!([good, {"name": "Leave It"}]),
            "asks[0].choices[1].effect",
        ),
        (json!([good, extra]), "asks[0].choices[1].id"),
        (json!([good, 1]), "asks[0].choices[1]"),
        (json!("Move It"), "asks[0].choices"),
        (Value::Null, "asks[0].choices"),
    ] {
        let data = json!({"asks": [ask("a", json!({"choices": choices}))]});
        assert_unclear(&home, PageType::Decisions, data, at);
    }
    for pick in [json!("change"), json!(true), Value::Null] {
        let data = json!({"drafts": [draft("a", json!({"recommend": pick, "why": "W."}))]});
        assert_unclear(&home, PageType::Draft, data, "drafts[0].recommend");
    }
    // The likeliest wrong guesses at where a pick, or the flag, goes.
    for field in ["recommended", "confirmOnly"] {
        let mut fields = json!({"reason": "R.", "ifRejected": "N."});
        fields[field] = json!(true);
        let data = json!({"asks": [ask("a", fields)]});
        assert_unclear(
            &home,
            PageType::Decisions,
            data,
            &format!("asks[0].{field}"),
        );
    }
    let data = json!({"drafts": [draft("a", json!({"recommended": true, "why": "W."}))]});
    assert_unclear(&home, PageType::Draft, data, "drafts[0].recommended");
    // Any other field keeps its own error.
    let data = json!({"asks": [ask("a", json!({"choicesNote": "x"}))]});
    assert_invalid(
        home.store
            .publish(input("p", PageType::Decisions, data, None)),
        "asks[0].choicesNote",
    );
}

#[test]
fn rejects_plain_choices_without_confirm_only() {
    let home = Home::new();
    let plain = json!({"choices": ["Ship", "Hold"]});
    for data in [
        json!({"asks": [ask("a", plain.clone())]}),
        json!({"confirmOnly": false, "asks": [ask("a", plain.clone())]}),
    ] {
        assert_unclear(&home, PageType::Decisions, data, "asks[0].choices");
    }
    let named = [choice("A", "One.", None), choice("B", "Two.", None)];
    for (fields, at) in [
        (
            json!({"reason": "R.", "ifRejected": "N."}),
            "asks[1].choices",
        ),
        (json!({"choices": named}), "asks[1].choices"),
        (json!({"choices": ["Looks Right"]}), "asks[1].choices"),
        (
            json!({"choices": ["Looks Right", "Approve"]}),
            "asks[1].choices[1]",
        ),
        (json!({"choices": ["defer", "Hold"]}), "asks[1].choices[0]"),
        (json!({"choices": ["Hold", "Hold"]}), "asks[1].choices[1]"),
        (json!({"choices": ["Hold", " hold "]}), "asks[1].choices[1]"),
        (
            json!({"choices": ["Hold It", "Hold  It"]}),
            "asks[1].choices[1]",
        ),
        (json!({"choices": ["Hold", " "]}), "asks[1].choices[1]"),
        (
            json!({"choices": ["Hold", "Ship (Recommended)"]}),
            "asks[1].choices[1]",
        ),
        (
            json!({"choices": ["Ship", "Hold"], "ifRejected": "N."}),
            "asks[1].ifRejected",
        ),
    ] {
        let data =
            json!({"confirmOnly": true, "asks": [ask("a", plain.clone()), ask("b", fields)]});
        assert_unclear(&home, PageType::Decisions, data, at);
    }
}

/// A draft with `fields` beside its id, target, name and text.
fn draft(id: &str, fields: Value) -> Value {
    let mut draft = json!({"id": id, "target": "PR", "name": "N", "text": "T"});
    for (key, value) in fields.as_object().unwrap() {
        draft[key] = value.clone();
    }
    draft
}

#[test]
fn drafts_on_a_page_of_several_name_their_pick() {
    let home = Home::new();
    let approve = draft("a", json!({"recommend": "approve", "why": "It is ready."}));
    let page = |second: Value| json!({"drafts": [approve, draft("b", second)]});
    for (second, at) in [
        (
            json!({"why": "It says nothing new."}),
            "drafts[1].recommend",
        ),
        (json!({"recommend": "skip"}), "drafts[1].why"),
        (json!({"recommend": "skip", "why": " "}), "drafts[1].why"),
    ] {
        assert_unclear(&home, PageType::Draft, page(second), at);
    }
    home.assert_publishes(
        PageType::Draft,
        page(json!({"recommend": "skip", "why": "It says nothing new."})),
    );
}

#[test]
fn a_single_draft_may_leave_out_its_pick() {
    let home = Home::new();
    home.assert_publishes(PageType::Draft, json!({"drafts": [draft("a", json!({}))]}));
    // One that has it says why.
    let data = json!({"drafts": [draft("a", json!({"recommend": "approve"}))]});
    assert_unclear(&home, PageType::Draft, data, "drafts[0].why");
}
