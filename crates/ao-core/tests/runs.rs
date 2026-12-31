//! The unattended setting, page eligibility and the store side of runs.

use std::path::{Path, PathBuf};

use ao_core::answers::SubmitInput;
use ao_core::events::Event;
use ao_core::model::{AnswerId, AnswerKind, AnswerStatus, HostId, PageId, PageType, SessionId};
use ao_core::runs::{OpenedRun, RunId, RunLimits, RunOutcome, StopResult};
use ao_core::sessions::Signal;
use ao_core::settings::UnattendedSetting;
use ao_core::{PublishInput, ReplyInput, Store};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::error::TryRecvError;

const SESSION_A: &str = "session-a";
const SESSION_B: &str = "session-b";
const SESSION_C: &str = "session-c";
const FOLDER: &str = "/work/project";
const CONFIG: &str = "/work/config";
/// When most tests turn the setting on. Answers get chosen `made_ms` values
/// after it.
const ON: i64 = 1_000;
/// The clock runs are opened on.
const NOW: i64 = 10_000_000;
const GAP: i64 = 300_000;
const LIMITS: RunLimits = RunLimits {
    max_answers: 8,
    max_open: 2,
    gap_ms: GAP,
};
const SEVEN_DAYS: i64 = 7 * 24 * 60 * 60 * 1_000;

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

    /// A second connection, for rows the store API doesn't show or set.
    fn raw(&self) -> Connection {
        ao_core::open(&self.dir.path().join("agent-office.sqlite")).unwrap()
    }

    /// Records one hook event for the session, as the plugin would.
    fn hook(&self, session: &str) {
        self.store
            .record_signal(
                &sid(session),
                &host(HOST_A),
                Path::new(FOLDER),
                Path::new(CONFIG),
                Signal::Start,
                false,
                Some("/usr/bin:/bin"),
                None,
                None,
                1,
            )
            .unwrap();
    }

    fn publish(&self, page: &str, session: &str, requested: bool) -> u32 {
        let data = json!({"questions": [{"id": "q", "title": "Q",
                                         "options": [{"id": "a", "name": "A"}]}]});
        self.publish_as(page, session, requested, PageType::Options, data)
    }

    fn publish_as(
        &self,
        page: &str,
        session: &str,
        requested: bool,
        page_type: PageType,
        data: Value,
    ) -> u32 {
        self.store
            .publish(PublishInput {
                id: pid(page),
                page_type,
                title: "A Page".into(),
                data,
                state: None,
                create_only: false,
                unattended_requested: requested,
                session: sid(session),
                folder: PathBuf::from(FOLDER),
                records_dir: PathBuf::from(CONFIG),
                host: host(HOST_A),
            })
            .unwrap()
            .version
    }

    /// A message on `page` at `version`, with `made_ms` set to `ms`.
    fn answer(&self, page: &str, version: u32, ms: i64, person: bool) -> AnswerId {
        let data = json!({"text": "hello"});
        self.send(page, version, AnswerKind::Message, data, ms, person)
    }

    /// A person's Submit of the page `publish` makes.
    fn submit(&self, page: &str, ms: i64) -> AnswerId {
        let data = json!({"answers": {"q": "a"}});
        self.send(page, 1, AnswerKind::Answer, data, ms, true)
    }

    /// A person's plain comment on `page`.
    fn comment(&self, page: &str, ms: i64) -> AnswerId {
        let data = json!({"text": "hm"});
        self.send(page, 1, AnswerKind::Comment, data, ms, true)
    }

    /// A person's Ask on `page`.
    fn ask(&self, page: &str, ms: i64) -> AnswerId {
        let data = json!({"text": "why?", "ask": true});
        self.send(page, 1, AnswerKind::Comment, data, ms, true)
    }

    /// A person's message in the thread `entry` starts.
    fn reply_back(&self, page: &str, entry: AnswerId, ms: i64) -> AnswerId {
        let data = json!({"text": "and?", "thread": entry.to_string()});
        self.send(page, 1, AnswerKind::Message, data, ms, true)
    }

    fn send(
        &self,
        page: &str,
        version: u32,
        kind: AnswerKind,
        data: Value,
        ms: i64,
        person: bool,
    ) -> AnswerId {
        // A comment is on the page's question, or on a report's first word.
        let anchor = (kind == AnswerKind::Comment).then(|| {
            if self.store.page(&pid(page)).unwrap().page_type == PageType::Report {
                json!({"start": 0, "end": 5, "quote": "Hello"})
            } else {
                json!({"item": {"kind": "question", "id": "q"}, "quote": "Q"})
            }
        });
        let id = self
            .store
            .submit_answer(SubmitInput {
                page: pid(page),
                version,
                kind,
                client_id: ulid::Ulid::generate().to_string(),
                data,
                anchor,
                made_by_person: person,
            })
            .unwrap();
        self.raw()
            .execute(
                "UPDATE answers SET made_ms = ?2 WHERE id = ?1",
                params![id.to_string(), ms],
            )
            .unwrap();
        id
    }

    /// A session that has sent a hook and owns `page`, a requested options
    /// page that is Waiting on You, with the setting on at `ON`.
    fn waiting(&self, session: &str, page: &str) {
        self.hook(session);
        self.publish(page, session, true);
        if !self.store.unattended_setting().unwrap().on {
            self.store.set_unattended(true, ON).unwrap();
        }
    }

    /// A session that has sent a hook and owns a requested page, the
    /// setting on at `ON`, and one eligible answer on that page.
    fn ready(&self, session: &str, page: &str) -> AnswerId {
        self.hook(session);
        self.publish(page, session, true);
        if !self.store.unattended_setting().unwrap().on {
            self.store.set_unattended(true, ON).unwrap();
        }
        self.answer(page, 1, ON + 1_000, true)
    }

    fn status(&self, id: AnswerId) -> AnswerStatus {
        self.answer_row(id).0
    }

    fn reason(&self, id: AnswerId) -> Option<String> {
        self.answer_row(id).1
    }

    fn answer_row(&self, id: AnswerId) -> (AnswerStatus, Option<String>) {
        let (status, reason): (String, Option<String>) = self
            .raw()
            .query_row(
                "SELECT status, set_aside_reason FROM answers WHERE id = ?1",
                [id.to_string()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        (status.parse().unwrap(), reason)
    }

    fn candidates(&self) -> Vec<String> {
        self.store
            .run_candidates()
            .unwrap()
            .into_iter()
            .map(|c| c.session.0)
            .collect()
    }

    fn open(&self, session: &str, now: i64) -> Option<OpenedRun> {
        self.store.open_run(&sid(session), LIMITS, now).unwrap()
    }

    /// `ended_ms`, `exit_code`, `outcome` and the answer ids of a run.
    fn run_row(&self, run: &RunId) -> (Option<i64>, Option<i32>, Option<String>, Vec<String>) {
        let (ended, code, outcome, ids): (Option<i64>, Option<i32>, Option<String>, String) = self
            .raw()
            .query_row(
                "SELECT ended_ms, exit_code, outcome, answer_ids_json FROM runs WHERE id = ?1",
                [&run.0],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        (ended, code, outcome, serde_json::from_str(&ids).unwrap())
    }

    fn last_stop_ms(&self, page: &str) -> Option<i64> {
        self.raw()
            .query_row(
                "SELECT last_stop_ms FROM pages WHERE id = ?1",
                [page],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn run_count(&self) -> i64 {
        self.raw()
            .query_row("SELECT count(*) FROM runs", [], |r| r.get(0))
            .unwrap()
    }

    /// Asserts the session is no candidate and that opening a run for it
    /// gives nothing and writes nothing.
    fn assert_no_run(&self, session: &str) {
        assert!(!self.candidates().contains(&session.to_string()));
        let runs = self.run_count();
        assert!(self.open(session, NOW).is_none());
        assert_eq!(self.run_count(), runs, "a refused open writes no run");
    }
}

fn pid(s: &str) -> PageId {
    PageId::parse(s).unwrap()
}

fn sid(s: &str) -> SessionId {
    SessionId(s.into())
}

fn ids(opened: &OpenedRun) -> Vec<AnswerId> {
    opened.claimed.iter().map(|c| c.id).collect()
}

// ---------------------------------------------------------------------------
// The setting

#[test]
fn unattended_setting_is_off_by_default() {
    let h = Home::new();
    assert_eq!(
        h.store.unattended_setting().unwrap(),
        UnattendedSetting {
            on: false,
            on_ms: None,
            changed_ms: 0,
        }
    );
}

#[test]
fn set_unattended_records_on_time_once() {
    let h = Home::new();
    let mut rx = h.store.subscribe();
    let on = UnattendedSetting {
        on: true,
        on_ms: Some(10),
        changed_ms: 10,
    };
    assert_eq!(h.store.set_unattended(true, 10).unwrap(), on);
    // Already on: nothing changes, not even the change time.
    assert_eq!(h.store.set_unattended(true, 20).unwrap(), on);
    let off = UnattendedSetting {
        on: false,
        on_ms: Some(10),
        changed_ms: 30,
    };
    assert_eq!(h.store.set_unattended(false, 30).unwrap(), off);
    assert_eq!(h.store.unattended_setting().unwrap(), off);
    // Already off: nothing changes.
    assert_eq!(h.store.set_unattended(false, 40).unwrap(), off);

    let mut events = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(env) => events.push(env.event),
            Err(TryRecvError::Empty) => break,
            Err(e) => panic!("{e:?}"),
        }
    }
    assert_eq!(
        events,
        [
            Event::SettingChanged { unattended: true },
            Event::SettingChanged { unattended: false },
        ]
    );

    // The next turn-on replaces the on time.
    assert_eq!(h.store.set_unattended(true, 50).unwrap().on_ms, Some(50));
}

// ---------------------------------------------------------------------------
// Eligibility

#[test]
fn page_is_eligible_while_requested_version_is_current() {
    let h = Home::new();
    let answer = h.ready(SESSION_A, "p");
    let page = h.store.page(&pid("p")).unwrap();
    assert!(page.unattended_requested);
    assert_eq!(page.unattended_requested_version, Some(1));

    let candidates = h.store.run_candidates().unwrap();
    assert_eq!(candidates.len(), 1);
    let c = &candidates[0];
    assert_eq!(c.session, sid(SESSION_A));
    assert_eq!(c.folder, PathBuf::from(FOLDER));
    assert_eq!(c.records_dir, PathBuf::from(CONFIG));
    assert_eq!(c.path_env.as_deref(), Some("/usr/bin:/bin"));
    assert_eq!(c.newest_made_ms, ON + 1_000);
    assert_eq!(c.last_start_ms, None);

    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [answer]);
    assert!(!opened.cut_off);
    assert_eq!(h.status(answer), AnswerStatus::Claimed);
}

#[test]
fn run_candidates_and_open_runs_carry_the_host() {
    let h = Home::new();
    h.ready(SESSION_A, "p");
    h.ready(SESSION_B, "q");
    h.store
        .record_signal(
            &sid(SESSION_B),
            &host(HOST_B),
            Path::new(FOLDER),
            Path::new(CONFIG),
            Signal::StopIdle,
            false,
            None,
            None,
            None,
            2,
        )
        .unwrap();
    let hosts: Vec<_> = h
        .store
        .run_candidates()
        .unwrap()
        .into_iter()
        .map(|c| (c.session.0, c.host))
        .collect();
    assert_eq!(
        hosts,
        [
            (SESSION_A.to_owned(), host(HOST_A)),
            (SESSION_B.to_owned(), host(HOST_B)),
        ]
    );

    h.open(SESSION_A, NOW).unwrap();
    h.open(SESSION_B, NOW + 1).unwrap();
    // A run whose session has no row, so no host.
    h.store.open_bare_run(&sid(SESSION_C), NOW + 2).unwrap();
    let open = h.store.open_runs().unwrap();
    let hosts: Vec<_> = open.iter().map(|r| r.host.clone()).collect();
    assert_eq!(hosts, [Some(host(HOST_A)), Some(host(HOST_B)), None]);
    for run in open {
        assert_eq!(h.store.open_run_for(&run.session).unwrap(), Some(run));
    }
}

#[test]
fn republish_without_request_makes_page_ineligible() {
    let h = Home::new();
    let on_v1 = h.ready(SESSION_A, "p");
    assert_eq!(h.publish("p", SESSION_A, false), 2);
    let page = h.store.page(&pid("p")).unwrap();
    assert!(!page.unattended_requested);
    assert_eq!(page.unattended_requested_version, None);

    let on_v2 = h.answer("p", 2, ON + 2_000, true);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(on_v1), AnswerStatus::Held);
    assert_eq!(h.status(on_v2), AnswerStatus::Held);
}

#[test]
fn agent_made_answer_never_starts_a_run() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.publish("p", SESSION_A, true);
    h.store.set_unattended(true, ON).unwrap();
    let agent = h.answer("p", 1, ON + 1_000, false);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(agent), AnswerStatus::Held);
}

#[test]
fn answer_made_before_turn_on_never_starts_a_run() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.publish("p", SESSION_A, true);
    h.store.set_unattended(true, ON).unwrap();
    let before = h.answer("p", 1, ON - 1, true);
    let at = h.answer("p", 1, ON, true);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(before), AnswerStatus::Held);
    assert_eq!(h.status(at), AnswerStatus::Held);

    // One made after turn-on goes alone.
    let after = h.answer("p", 1, ON + 1, true);
    assert_eq!(ids(&h.open(SESSION_A, NOW).unwrap()), [after]);
}

#[test]
fn answer_made_before_stop_never_starts_a_run() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.publish("p", SESSION_A, true);
    h.store.set_unattended(true, ON).unwrap();
    // A Stop at STOP, during a run that started well before the gap.
    const STOP: i64 = 5_000;
    let run = h.store.open_bare_run(&sid(SESSION_A), STOP - GAP).unwrap();
    h.store.stop_session(&sid(SESSION_A), STOP).unwrap();
    h.store
        .close_run(&run, None, RunOutcome::Stopped, STOP)
        .unwrap();
    assert_eq!(h.last_stop_ms("p"), Some(STOP));

    let before = h.answer("p", 1, STOP - 1, true);
    let at = h.answer("p", 1, STOP, true);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(before), AnswerStatus::Held);
    assert_eq!(h.status(at), AnswerStatus::Held);

    let after = h.answer("p", 1, STOP + 1, true);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [after]);
    // The run before it was stopped, so this one carries the cut-off note.
    assert!(opened.cut_off);
}

#[test]
fn setting_off_never_starts_a_run() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.publish("p", SESSION_A, true);
    // Never turned on.
    let early = h.answer("p", 1, 2_000, true);
    h.assert_no_run(SESSION_A);

    // Turned on later: the earlier answer still doesn't count.
    h.store.set_unattended(true, 3_000).unwrap();
    h.assert_no_run(SESSION_A);

    // A new one would, but the setting is turned off again first.
    let second = h.answer("p", 1, 4_000, true);
    h.store.set_unattended(false, 5_000).unwrap();
    h.assert_no_run(SESSION_A);

    // Turning it on again moves the on time past `second`.
    h.store.set_unattended(true, 6_000).unwrap();
    h.assert_no_run(SESSION_A);

    let third = h.answer("p", 1, 7_000, true);
    assert_eq!(h.candidates(), [SESSION_A]);
    assert_eq!(ids(&h.open(SESSION_A, NOW).unwrap()), [third]);
    assert_eq!(h.status(early), AnswerStatus::Held);
    assert_eq!(h.status(second), AnswerStatus::Held);
}

#[test]
fn unrequested_page_never_starts_a_run() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.publish("p", SESSION_A, false);
    h.store.set_unattended(true, ON).unwrap();
    let answer = h.answer("p", 1, ON + 1_000, true);
    assert!(!h.store.page(&pid("p")).unwrap().unattended_requested);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(answer), AnswerStatus::Held);
}

#[test]
fn session_without_hooks_is_never_reopened() {
    let h = Home::new();
    h.publish("p", SESSION_A, true);
    h.store.set_unattended(true, ON).unwrap();
    let answer = h.answer("p", 1, ON + 1_000, true);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(answer), AnswerStatus::Held);

    // The same session once its plugin has reported.
    h.hook(SESSION_A);
    assert_eq!(h.candidates(), [SESSION_A]);
}

// ---------------------------------------------------------------------------
// Comments that ride along

#[test]
fn plain_comment_rides_until_the_page_stops_waiting() {
    let h = Home::new();
    h.waiting(SESSION_A, "p");
    let comment = h.comment("p", ON + 1);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(comment), AnswerStatus::Held);

    // The Submit takes the page off Waiting on You as it is stored.
    let submit = h.submit("p", ON + 2);
    assert_eq!(h.candidates(), [SESSION_A]);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [submit, comment]);
    assert_eq!(opened.lead, 1);
    let listed = h.run_row(&opened.run).3;
    assert_eq!(listed, [submit.to_string(), comment.to_string()]);
}

#[test]
fn ask_starts_a_run_while_the_page_waits() {
    let h = Home::new();
    h.waiting(SESSION_A, "a");
    let rider = h.comment("a", ON + 1);
    h.assert_no_run(SESSION_A);
    let ask = h.ask("a", ON + 2);
    // Newer than the Ask, but it starts nothing, so nothing waits for it.
    let late = h.comment("a", ON + 3);
    let candidates = h.store.run_candidates().unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].session, sid(SESSION_A));
    assert_eq!(candidates[0].newest_made_ms, ON + 2);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [ask, rider, late]);
    assert_eq!(opened.lead, 1);

    // Another session, whose comments the agent has already taken.
    h.waiting(SESSION_B, "b");
    let plain = h.comment("b", ON + 1);
    let ask = h.ask("b", ON + 2);
    let taken: Vec<_> = h
        .store
        .claim(&sid(SESSION_B), 8, NOW)
        .unwrap()
        .into_iter()
        .map(|c| (c.id, c.token))
        .collect();
    assert_eq!(taken.len(), 2);
    h.store.ack(&taken).unwrap();
    let in_plain = h.reply_back("b", plain, ON + 3);
    h.assert_no_run(SESSION_B);
    let in_ask = h.reply_back("b", ask, ON + 4);
    assert_eq!(h.candidates(), [SESSION_B]);
    let opened = h.open(SESSION_B, NOW).unwrap();
    assert_eq!(ids(&opened), [in_ask, in_plain]);
    assert_eq!(opened.lead, 1);
}

#[test]
fn message_in_a_messages_thread_starts_a_run_while_the_page_waits() {
    let h = Home::new();
    h.waiting(SESSION_A, "p");
    let first = h.answer("p", 1, ON + 1, true);
    let taken: Vec<_> = h
        .store
        .claim(&sid(SESSION_A), 8, NOW)
        .unwrap()
        .into_iter()
        .map(|c| (c.id, c.token))
        .collect();
    h.store.ack(&taken).unwrap();
    h.store
        .reply(ReplyInput {
            page: pid("p"),
            session: sid(SESSION_A),
            to: first.to_string(),
            client_id: "r1".into(),
            text: "done".into(),
        })
        .unwrap();
    assert!(h.candidates().is_empty());
    h.reply_back("p", first, ON + 2);
    assert_eq!(h.candidates(), [SESSION_A]);
}

#[test]
fn plain_comment_starts_a_run_on_a_report_or_closed_page() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.hook(SESSION_B);
    h.store.set_unattended(true, ON).unwrap();
    let report = json!({"format": "markdown", "body": "Hello"});
    h.publish_as("report", SESSION_A, true, PageType::Report, report);
    let plan = json!({"sections": [{"heading": "Do It", "body": "Now."}],
                      "questions": [{"id": "q", "title": "Q",
                                     "options": [{"id": "a", "name": "A"}]}]});
    h.publish_as("plan", SESSION_B, true, PageType::Plan, plan);

    let on_report = h.comment("report", ON + 1);
    let on_plan = h.comment("plan", ON + 2);
    assert_eq!(h.candidates(), [SESSION_A]);
    assert!(h.open(SESSION_B, NOW).is_none());

    h.store
        .patch_state(&pid("plan"), json!({"closed": true}), None)
        .unwrap();
    assert_eq!(h.candidates(), [SESSION_A, SESSION_B]);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!((ids(&opened), opened.lead), (vec![on_report], 1));
    let opened = h.open(SESSION_B, NOW).unwrap();
    assert_eq!((ids(&opened), opened.lead), (vec![on_plan], 1));
}

#[test]
fn plain_comment_starts_a_run_while_the_page_is_rewritten() {
    let h = Home::new();
    h.waiting(SESSION_A, "p");
    let rewriting = |value: Value| {
        h.store
            .patch_state(&pid("p"), json!({"rewriting": value}), None)
            .unwrap();
    };
    let comment = h.comment("p", ON + 1);
    h.assert_no_run(SESSION_A);

    rewriting(json!(true));
    assert_eq!(h.candidates(), [SESSION_A]);
    // The rewrite dropped, a Submit can come again, so the comment rides.
    rewriting(Value::Null);
    h.assert_no_run(SESSION_A);

    rewriting(json!(true));
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!((ids(&opened), opened.lead), (vec![comment], 1));
}

#[test]
fn open_run_claims_starters_before_riders() {
    let h = Home::new();
    h.waiting(SESSION_A, "p");
    let comments: Vec<AnswerId> = (0..9).map(|i| h.comment("p", ON + 1 + i)).collect();
    h.assert_no_run(SESSION_A);
    let submit = h.submit("p", ON + 100);

    let opened = h.open(SESSION_A, NOW).unwrap();
    let mut want = vec![submit];
    want.extend(&comments[..7]);
    assert_eq!(ids(&opened), want);
    assert_eq!(opened.lead, 1);
    for left in &comments[7..] {
        assert_eq!(h.status(*left), AnswerStatus::Held);
    }

    // With nothing but plain comments, those that may start a run go before
    // the ones riding along, however old those are.
    h.waiting(SESSION_B, "b");
    let rider = h.comment("b", ON + 1);
    let report = json!({"format": "markdown", "body": "Hello"});
    h.publish_as("report", SESSION_B, true, PageType::Report, report);
    let starters = [h.comment("report", ON + 2), h.comment("report", ON + 3)];
    let opened = h.open(SESSION_B, NOW).unwrap();
    assert_eq!(ids(&opened), [starters[0], starters[1], rider]);
    assert_eq!(opened.lead, 2);
}

#[test]
fn riders_pass_the_eligibility_predicate() {
    let h = Home::new();
    h.waiting(SESSION_A, "p");
    h.publish("plain", SESSION_A, false);
    let before = h.comment("p", ON);
    let by_agent = h.send(
        "p",
        1,
        AnswerKind::Comment,
        json!({"text": "hm"}),
        ON + 1,
        false,
    );
    let unrequested = h.comment("plain", ON + 2);
    let rider = h.comment("p", ON + 3);
    let ask = h.ask("p", ON + 4);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [ask, rider]);
    for id in [before, by_agent, unrequested] {
        assert_eq!(h.status(id), AnswerStatus::Held);
    }

    // The run's hooks take a rider too, in delivery order, and nothing that
    // fails the predicate.
    let late = h.comment("p", ON + 5);
    let late_ask = h.ask("p", ON + 6);
    let hooked = h.store.claim(&sid(SESSION_A), 8, NOW).unwrap();
    let hooked: Vec<AnswerId> = hooked.iter().map(|c| c.id).collect();
    assert_eq!(hooked, [late, late_ask]);
}

#[test]
fn comments_ride_again_once_the_submit_is_set_aside() {
    let h = Home::new();
    h.waiting(SESSION_A, "p");
    let comment = h.comment("p", ON + 1);
    let submit = h.submit("p", ON + 2);
    assert_eq!(h.candidates(), [SESSION_A]);
    h.store.set_aside(&[submit], "stopped", NOW).unwrap();
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(comment), AnswerStatus::Held);
}

// ---------------------------------------------------------------------------
// Limits

#[test]
fn third_run_waits_for_a_free_slot() {
    let h = Home::new();
    h.ready(SESSION_A, "a");
    h.ready(SESSION_B, "b");
    let c = h.ready(SESSION_C, "c");
    assert_eq!(h.candidates(), [SESSION_A, SESSION_B, SESSION_C]);

    let a = h.open(SESSION_A, NOW).unwrap();
    h.open(SESSION_B, NOW).unwrap();
    // Sessions with an open run are no longer candidates.
    assert_eq!(h.candidates(), [SESSION_C]);
    assert!(h.open(SESSION_C, NOW).is_none());
    assert_eq!(h.status(c), AnswerStatus::Held);
    assert_eq!(h.run_count(), 2);

    h.store
        .close_run(&a.run, Some(0), RunOutcome::Done, NOW + 1)
        .unwrap();
    assert_eq!(ids(&h.open(SESSION_C, NOW + 2).unwrap()), [c]);
    assert_eq!(h.store.open_runs().unwrap().len(), 2);
}

#[test]
fn run_that_never_spawned_is_not_a_cut_off() {
    let h = Home::new();
    h.ready(SESSION_A, "p");
    // Failed with no pid and no exit code: its process never started.
    let first = h.open(SESSION_A, NOW).unwrap();
    h.store
        .close_run(&first.run, None, RunOutcome::Failed, NOW + 1)
        .unwrap();
    h.answer("p", 1, ON + 2_000, true);
    let second = h.open(SESSION_A, NOW + GAP).unwrap();
    assert!(!second.cut_off);
    // A process ended by a signal has a pid and no exit code: cut off.
    h.store.set_run_pid(&second.run, 4_242).unwrap();
    h.store
        .close_run(&second.run, None, RunOutcome::Failed, NOW + GAP + 1)
        .unwrap();
    h.answer("p", 1, ON + 3_000, true);
    assert!(h.open(SESSION_A, NOW + 2 * GAP).unwrap().cut_off);
}

#[test]
fn run_closed_by_a_restart_before_it_spawned_is_not_a_cut_off() {
    let h = Home::new();
    h.ready(SESSION_A, "p");
    let first = h.open(SESSION_A, NOW).unwrap();
    h.store.set_run_pid(&first.run, 4_242).unwrap();
    h.store
        .close_run(&first.run, Some(0), RunOutcome::Done, NOW + 1)
        .unwrap();
    // Opened as the service shut down, then closed at the next start
    // without a process: it cut nothing off.
    h.answer("p", 1, ON + 2_000, true);
    let second = h.open(SESSION_A, NOW + GAP).unwrap();
    h.store
        .close_run(
            &second.run,
            None,
            RunOutcome::ServiceRestarted,
            NOW + GAP + 1,
        )
        .unwrap();
    h.answer("p", 1, ON + 3_000, true);
    assert!(!h.open(SESSION_A, NOW + 2 * GAP).unwrap().cut_off);
}

#[test]
fn second_run_waits_for_the_gap() {
    let h = Home::new();
    h.ready(SESSION_A, "p");
    let first = h.open(SESSION_A, NOW).unwrap();
    h.store
        .close_run(&first.run, Some(1), RunOutcome::Failed, NOW + 1_000)
        .unwrap();

    let next = h.answer("p", 1, ON + 2_000, true);
    let c = &h.store.run_candidates().unwrap()[0];
    assert_eq!(c.last_start_ms, Some(NOW));
    // Closing a run releases nothing (the runner does), so only the new
    // answer is Held.
    assert_eq!(c.newest_made_ms, ON + 2_000);

    assert!(h.open(SESSION_A, NOW + GAP - 1).is_none());
    assert_eq!(h.status(next), AnswerStatus::Held);
    let second = h.open(SESSION_A, NOW + GAP).unwrap();
    assert!(ids(&second).contains(&next));
    // The previous run failed, so this one is told it was cut off.
    assert!(second.cut_off);

    h.store
        .close_run(&second.run, Some(0), RunOutcome::Done, NOW + GAP + 1)
        .unwrap();
    h.answer("p", 1, ON + 3_000, true);
    assert!(!h.open(SESSION_A, NOW + 2 * GAP).unwrap().cut_off);
}

#[test]
fn open_run_claims_at_most_eight() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.publish("p", SESSION_A, true);
    h.store.set_unattended(true, ON).unwrap();
    let all: Vec<AnswerId> = (0..9).map(|i| h.answer("p", 1, ON + 1 + i, true)).collect();

    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), all[..8]);
    let (ended, _, outcome, listed) = h.run_row(&opened.run);
    assert_eq!((ended, outcome), (None, None));
    let want: Vec<String> = all[..8].iter().map(ToString::to_string).collect();
    assert_eq!(listed, want);
    assert_eq!(h.status(all[8]), AnswerStatus::Held);

    let open = h.store.open_run_for(&sid(SESSION_A)).unwrap().unwrap();
    assert_eq!(open.run, opened.run);
    assert_eq!(open.session, sid(SESSION_A));
    assert_eq!((open.pid, open.started_ms), (None, NOW));

    // Narrowing keeps only listed ids, and never adds one.
    h.store
        .set_run_answers(&opened.run, &[all[0], all[1], all[8]])
        .unwrap();
    assert_eq!(h.run_row(&opened.run).3, want[..2]);
    h.store.set_run_pid(&opened.run, 4242).unwrap();
    assert_eq!(h.store.open_runs().unwrap()[0].pid, Some(4242));
}

#[test]
fn finish_failed_run_releases_then_sets_aside_at_cap() {
    let h = Home::new();
    let answer = h.ready(SESSION_A, "p");
    let reason = "unattended runs failed 3 times";
    for round in 0..3_i64 {
        let now = NOW + round * GAP;
        let opened = h.open(SESSION_A, now).unwrap();
        let tokens: Vec<_> = opened
            .claimed
            .iter()
            .map(|c| (c.id, c.token.clone()))
            .collect();
        let finished = h
            .store
            .finish_failed_run(
                &opened.run,
                &tokens,
                Some(1),
                RunOutcome::Failed,
                3,
                now + 1,
            )
            .unwrap();
        assert_eq!(h.store.failed_run_count(&answer).unwrap(), round as u32 + 1);
        let (ended, code, outcome, _) = h.run_row(&opened.run);
        assert_eq!(
            (ended, code, outcome.as_deref()),
            (Some(now + 1), Some(1), Some("failed"))
        );
        if round < 2 {
            assert_eq!((finished.released, finished.set_aside), (1, 0));
            assert_eq!(h.status(answer), AnswerStatus::Held);
        } else {
            assert_eq!((finished.released, finished.set_aside), (0, 1));
            assert_eq!(h.status(answer), AnswerStatus::SetAside);
            assert_eq!(h.reason(answer).as_deref(), Some(reason));
        }
    }
    // Stopped and restarted runs that held it don't count.
    for outcome in [RunOutcome::Stopped, RunOutcome::ServiceRestarted] {
        let run = h.store.open_bare_run(&sid(SESSION_B), NOW).unwrap();
        h.raw()
            .execute(
                "UPDATE runs SET answer_ids_json = json_array(?2) WHERE id = ?1",
                params![run.0, answer.to_string()],
            )
            .unwrap();
        h.store.close_run(&run, None, outcome, NOW + 1).unwrap();
        assert_eq!(h.store.failed_run_count(&answer).unwrap(), 3, "{outcome:?}");
    }
    assert_eq!(RunOutcome::TimedOut.as_str(), "timed-out");
    assert_eq!(RunOutcome::AckLost.as_str(), "ack-lost");

    // At the cap, an answer the run no longer holds is left alone: here a
    // Stop set it aside before the third failed run finished.
    let stopped = h.ready(SESSION_C, "c");
    for round in 0..3_i64 {
        let now = NOW + round * GAP;
        let opened = h.open(SESSION_C, now).unwrap();
        let tokens: Vec<_> = opened
            .claimed
            .iter()
            .map(|c| (c.id, c.token.clone()))
            .collect();
        assert_eq!(tokens.len(), 1);
        if round == 2 {
            let stop = h.store.stop_session(&sid(SESSION_C), now).unwrap();
            assert_eq!(stop.set_aside, 1);
        }
        let finished = h
            .store
            .finish_failed_run(
                &opened.run,
                &tokens,
                Some(1),
                RunOutcome::Failed,
                3,
                now + 1,
            )
            .unwrap();
        if round == 2 {
            assert_eq!(h.store.failed_run_count(&stopped).unwrap(), 3);
            assert_eq!((finished.released, finished.set_aside), (0, 0));
            assert_eq!(h.status(stopped), AnswerStatus::SetAside);
            assert_eq!(h.reason(stopped).as_deref(), Some("stopped"));
        }
    }
}

// ---------------------------------------------------------------------------
// Stop and prune

#[test]
fn stop_sets_aside_held_answers_made_before() {
    const STOP: i64 = 5_000;
    let h = Home::new();
    let claimed = h.ready(SESSION_A, "p");
    h.publish("other", SESSION_A, false);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [claimed]);
    // Held on the session's pages: eligible or not, all made before Stop.
    let unrequested = h.answer("other", 1, STOP - 1, true);
    let agent = h.answer("p", 1, STOP, false);
    let late = h.answer("other", 1, STOP + 1, true);
    // Another session's answers are not touched.
    h.ready(SESSION_B, "theirs");
    let theirs = h.answer("theirs", 1, STOP - 1, true);

    let result = h.store.stop_session(&sid(SESSION_A), STOP).unwrap();
    assert_eq!(
        result,
        StopResult {
            run: Some(opened.run.clone()),
            set_aside: 3,
        }
    );
    for id in [claimed, unrequested, agent] {
        assert_eq!(h.status(id), AnswerStatus::SetAside, "{id}");
        assert_eq!(h.reason(id).as_deref(), Some("stopped"));
    }
    assert_eq!(h.status(late), AnswerStatus::Held);
    assert_eq!(h.status(theirs), AnswerStatus::Held);
    assert_eq!(h.last_stop_ms("p"), Some(STOP));
    assert_eq!(h.last_stop_ms("other"), Some(STOP));
    assert_eq!(h.last_stop_ms("theirs"), None);
    // Stop leaves closing the run to the runner.
    assert_eq!(h.run_row(&opened.run).0, None);

    // Without an open run, Stop changes nothing.
    let none = h.store.stop_session(&sid(SESSION_B), STOP).unwrap();
    assert_eq!(
        none,
        StopResult {
            run: None,
            set_aside: 0,
        }
    );
    assert_eq!(h.status(theirs), AnswerStatus::Held);
    assert_eq!(h.last_stop_ms("theirs"), None);
}

#[test]
fn prune_removes_old_closed_runs_only() {
    let h = Home::new();
    let old = h.store.open_bare_run(&sid(SESSION_A), 1).unwrap();
    h.store
        .close_run(&old, Some(0), RunOutcome::Done, NOW - SEVEN_DAYS - 1)
        .unwrap();
    let edge = h.store.open_bare_run(&sid(SESSION_A), 2).unwrap();
    h.store
        .close_run(&edge, Some(0), RunOutcome::Done, NOW - SEVEN_DAYS)
        .unwrap();
    let recent = h.store.open_bare_run(&sid(SESSION_B), 3).unwrap();
    h.store
        .close_run(&recent, Some(1), RunOutcome::Failed, NOW - 1)
        .unwrap();
    let open = h.store.open_bare_run(&sid(SESSION_C), 4).unwrap();

    assert_eq!(h.store.prune_runs(NOW).unwrap(), 1);
    let left: Vec<String> = {
        let conn = h.raw();
        let mut stmt = conn
            .prepare("SELECT id FROM runs ORDER BY started_ms")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(left, [edge.0.clone(), recent.0.clone(), open.0.clone()]);
    let gone: Option<i64> = h
        .raw()
        .query_row("SELECT 1 FROM runs WHERE id = ?1", [&old.0], |r| r.get(0))
        .optional()
        .unwrap();
    assert_eq!(gone, None);
    assert_eq!(h.store.prune_runs(NOW).unwrap(), 0);
}

// ---------------------------------------------------------------------------
// Leases

#[test]
fn lease_sweep_skips_answers_of_open_runs() {
    let h = Home::new();
    let listed = h.ready(SESSION_A, "p");
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [listed]);
    // An ordinary claim of another session, with no run, still expires.
    h.ready(SESSION_B, "theirs");
    let plain = h.store.claim(&sid(SESSION_B), 8, NOW).unwrap();
    assert_eq!(plain.len(), 1);

    // Long after both leases ran out (a laptop asleep, say).
    let late = NOW + ao_core::answers::LEASE_MS * 10;
    assert_eq!(h.store.expire_leases(late).unwrap(), 1);
    assert_eq!(h.status(listed), AnswerStatus::Claimed);
    assert_eq!(h.status(plain[0].id), AnswerStatus::Held);
    // The run's own hooks can't take it a second time.
    assert!(h.store.claim(&sid(SESSION_A), 8, late).unwrap().is_empty());

    // Once the run is closed, the sweep frees it.
    h.store
        .close_run(&opened.run, None, RunOutcome::ServiceRestarted, late)
        .unwrap();
    assert_eq!(h.store.expire_leases(late).unwrap(), 1);
    assert_eq!(h.status(listed), AnswerStatus::Held);
}

// ---------------------------------------------------------------------------
// What Stop sets aside, and what a stopped run may still claim

#[test]
fn stop_sets_aside_answers_claimed_by_the_runs_hooks() {
    const STOP: i64 = NOW + 60_000;
    let h = Home::new();
    let first = h.ready(SESSION_A, "p");
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [first]);
    // Mid-run, the run's own hook claims a new eligible answer and hasn't
    // acked it yet; another it took and acked stays Taken.
    let acked = h.answer("p", 1, NOW + 1_000, true);
    let taken = h.store.claim(&sid(SESSION_A), 8, NOW + 1_000).unwrap();
    assert_eq!(taken.len(), 1);
    h.store
        .ack(&[(taken[0].id, taken[0].token.clone())])
        .unwrap();
    let pending = h.answer("p", 1, NOW + 2_000, true);
    let hooked = h.store.claim(&sid(SESSION_A), 8, NOW + 2_000).unwrap();
    assert_eq!(hooked.iter().map(|c| c.id).collect::<Vec<_>>(), [pending]);

    let result = h.store.stop_session(&sid(SESSION_A), STOP).unwrap();
    assert_eq!(result.set_aside, 2);
    for id in [first, pending] {
        assert_eq!(h.status(id), AnswerStatus::SetAside, "{id}");
        assert_eq!(h.reason(id).as_deref(), Some("stopped"));
    }
    assert_eq!(h.status(acked), AnswerStatus::Taken);
}

#[test]
fn stop_sets_aside_answers_left_out_before_release() {
    const STOP: i64 = NOW + 60_000;
    let h = Home::new();
    let given = h.ready(SESSION_A, "p");
    let left_out = h.answer("p", 1, ON + 2_000, true);
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), [given, left_out]);
    // The runner narrows the list; Stop lands before it releases the rest.
    h.store.set_run_answers(&opened.run, &[given]).unwrap();
    let result = h.store.stop_session(&sid(SESSION_A), STOP).unwrap();
    assert_eq!(result.set_aside, 2);
    assert_eq!(h.status(left_out), AnswerStatus::SetAside);
    assert_eq!(h.reason(left_out).as_deref(), Some("stopped"));
    // The runner's late release finds the claim gone.
    let token = opened.claimed[1].token.clone();
    let released = h.store.release(&[(left_out, token)]).unwrap();
    assert!(released[0].1.is_err());
    assert_eq!(h.status(left_out), AnswerStatus::SetAside);
}

#[test]
fn stopped_run_claims_nothing_more() {
    const STOP: i64 = NOW + 60_000;
    let h = Home::new();
    h.ready(SESSION_A, "p");
    let opened = h.open(SESSION_A, NOW).unwrap();
    let open = h.store.open_run_for(&sid(SESSION_A)).unwrap().unwrap();
    assert!(!open.stopped);
    h.store.stop_session(&sid(SESSION_A), STOP).unwrap();
    let open = h.store.open_run_for(&sid(SESSION_A)).unwrap().unwrap();
    assert_eq!(open.run, opened.run);
    assert!(open.stopped);
    assert!(h.store.open_runs().unwrap()[0].stopped);

    // Made after the Stop, so eligible; the stopped run's process, still
    // alive in the kill grace, must not take it.
    let after = h.answer("p", 1, STOP + 1, true);
    assert!(
        h.store
            .claim(&sid(SESSION_A), 8, STOP + 2)
            .unwrap()
            .is_empty()
    );
    assert_eq!(h.status(after), AnswerStatus::Held);

    // Once the run closes, the answer may start the next one.
    h.store
        .close_run(&opened.run, None, RunOutcome::Stopped, STOP + 3)
        .unwrap();
    assert_eq!(h.candidates(), [SESSION_A]);
}

#[test]
fn answer_on_unrequested_version_stays_out_after_republish() {
    let h = Home::new();
    h.hook(SESSION_A);
    h.store.set_unattended(true, ON).unwrap();
    // Version 1 never asked: the person saw no mark when answering it.
    h.publish("p", SESSION_A, false);
    let early = h.answer("p", 1, ON + 1_000, true);
    // The agent republishes with the request.
    assert_eq!(h.publish("p", SESSION_A, true), 2);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(early), AnswerStatus::Held);
    // An open run's hooks can't take it either.
    let run = h.store.open_bare_run(&sid(SESSION_A), NOW).unwrap();
    assert!(h.store.claim(&sid(SESSION_A), 8, NOW).unwrap().is_empty());
    h.store
        .close_run(&run, None, RunOutcome::Done, NOW + 1)
        .unwrap();
    // An answer on the requested version counts.
    let seen = h.answer("p", 2, ON + 2_000, true);
    let opened = h.open(SESSION_A, NOW + GAP).unwrap();
    assert_eq!(ids(&opened), [seen]);
    assert_eq!(h.status(early), AnswerStatus::Held);
}

#[test]
fn answers_made_on_a_requested_version_stay_eligible_after_republish() {
    let h = Home::new();
    let first = h.ready(SESSION_A, "p");
    // Ten in all on version 1, which asked when each was made.
    let mut all = vec![first];
    all.extend((1..10).map(|i| h.answer("p", 1, ON + 1_000 + i, true)));
    let opened = h.open(SESSION_A, NOW).unwrap();
    assert_eq!(ids(&opened), all[..8]);
    // The run shows its result on the page: a republish with the request.
    assert_eq!(h.publish("p", SESSION_A, true), 2);
    // One the person makes mid-run, on the new version, counts too.
    let mid_run = h.answer("p", 2, ON + 5_000, true);
    h.store
        .close_run(&opened.run, Some(0), RunOutcome::Done, NOW + 1)
        .unwrap();
    assert_eq!(h.candidates(), [SESSION_A]);
    let next = h.open(SESSION_A, NOW + GAP).unwrap();
    assert_eq!(ids(&next), [all[8], all[9], mid_run]);
}

#[test]
fn republish_without_request_withdraws_answers_made_on_a_requested_version() {
    let h = Home::new();
    let early = h.ready(SESSION_A, "p");
    assert_eq!(h.candidates(), [SESSION_A]);
    assert_eq!(h.publish("p", SESSION_A, false), 2);
    h.assert_no_run(SESSION_A);
    assert_eq!(h.status(early), AnswerStatus::Held);
    // Asking again on a later version brings them back.
    assert_eq!(h.publish("p", SESSION_A, true), 3);
    assert_eq!(h.candidates(), [SESSION_A]);
}

#[test]
fn takeover_does_not_mark_another_sessions_run_stopped() {
    const STOP: i64 = NOW + 1_000;
    let h = Home::new();
    h.ready(SESSION_A, "pa");
    h.ready(SESSION_B, "pb");
    let a = h.open(SESSION_A, NOW).unwrap();
    let b = h.open(SESSION_B, NOW).unwrap();
    h.store.stop_session(&sid(SESSION_A), STOP).unwrap();
    h.store
        .close_run(&a.run, None, RunOutcome::Stopped, STOP + 1)
        .unwrap();
    // B takes over A's page, which carries A's Stop time.
    h.publish("pa", SESSION_B, true);
    assert_eq!(h.last_stop_ms("pa"), Some(STOP));
    let open = h.store.open_run_for(&sid(SESSION_B)).unwrap().unwrap();
    assert_eq!(open.run, b.run);
    assert!(!open.stopped, "nobody stopped B's run");
    // B's run still takes eligible answers, on that page too.
    let later = h.answer("pa", 2, STOP + 10, true);
    let claimed = h.store.claim(&sid(SESSION_B), 8, STOP + 20).unwrap();
    assert_eq!(claimed.iter().map(|c| c.id).collect::<Vec<_>>(), [later]);
    // A repeated Stop keeps the first time.
    h.store.stop_session(&sid(SESSION_B), STOP + 30).unwrap();
    h.store.stop_session(&sid(SESSION_B), STOP + 40).unwrap();
    let stopped_ms: Option<i64> = h
        .raw()
        .query_row(
            "SELECT stopped_ms FROM runs WHERE id = ?1",
            [&b.run.0],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stopped_ms, Some(STOP + 30));
}

#[test]
fn stop_leaves_a_claim_made_before_the_run_alone() {
    const STOP: i64 = NOW + 1_000;
    let h = Home::new();
    // Session A's own wait claimed an answer before B's run began.
    h.hook(SESSION_A);
    h.publish("pa", SESSION_A, false);
    let theirs = h.answer("pa", 1, ON + 1_000, true);
    let claim = h.store.claim(&sid(SESSION_A), 8, NOW - 10_000).unwrap();
    assert_eq!(claim.len(), 1);
    // B takes the page over and has a run open when it is stopped.
    h.hook(SESSION_B);
    h.publish("pa", SESSION_B, false);
    h.store.open_bare_run(&sid(SESSION_B), NOW).unwrap();
    h.store.stop_session(&sid(SESSION_B), STOP).unwrap();
    assert_eq!(h.status(theirs), AnswerStatus::Claimed);
}
