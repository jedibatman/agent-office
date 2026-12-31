use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::thread;

use ao_core::model::{
    AnswerKind, AnswerStatus, HostId, OwnerStatus, PageHost, PageId, PageType, QuietPage,
    QuietSession, SessionId,
};
use ao_core::sessions::{
    Inner, LabelRule, STALE_TURN_MS, SessionStatus, Signal, Turn, WakeCandidate, WakeMark,
    session_label,
};
use ao_core::{Error, Event, PublishInput, Store, SubmitInput};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use tempfile::TempDir;

const SESSION_A: &str = "session-a";
const SESSION_B: &str = "session-b";
const FOLDER: &str = "/work/project";
const CONFIG: &str = "/work/config";
/// The clock the tests run on.
const NOW: i64 = 1_000_000_000;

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

/// A session's row as stored: folder, config dir, first seen, last seen,
/// turn and last hook time.
type Row = (String, String, i64, i64, String, Option<i64>);

impl Home {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let store = Store::open(&dir.path().join("agent-office.sqlite")).unwrap();
        Self { dir, store }
    }

    /// A second connection, for rows the store API doesn't show.
    fn raw(&self) -> Connection {
        ao_core::open(&self.dir.path().join("agent-office.sqlite")).unwrap()
    }

    fn row(&self, session: &str) -> Option<Row> {
        self.raw()
            .query_row(
                "SELECT folder, records_dir, first_seen_ms, last_seen_ms, turn, last_hook_ms
                   FROM sessions WHERE id = ?1",
                [session],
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
            .optional()
            .unwrap()
    }

    /// The session's host as stored.
    fn host(&self, session: &str) -> String {
        self.raw()
            .query_row("SELECT host FROM sessions WHERE id = ?1", [session], |r| {
                r.get(0)
            })
            .unwrap()
    }

    fn session_count(&self) -> i64 {
        self.raw()
            .query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))
            .unwrap()
    }

    fn hook_in(
        &self,
        session: &str,
        folder: &str,
        signal: Signal,
        keep_turn: bool,
        now_ms: i64,
    ) -> Result<(), Error> {
        self.store.record_signal(
            &SessionId(session.into()),
            &host(HOST_A),
            Path::new(folder),
            Path::new(CONFIG),
            signal,
            keep_turn,
            None,
            None,
            None,
            now_ms,
        )
    }

    fn hook(&self, session: &str, signal: Signal, keep_turn: bool, now_ms: i64) {
        self.hook_in(session, FOLDER, signal, keep_turn, now_ms)
            .unwrap();
    }

    /// A signal from `host` with the host reference `host_ref`.
    fn hook_from(
        &self,
        host: &HostId,
        session: &str,
        signal: Signal,
        host_ref: Option<&str>,
        now_ms: i64,
    ) {
        self.store
            .record_signal(
                &SessionId(session.into()),
                host,
                Path::new(FOLDER),
                Path::new(CONFIG),
                signal,
                false,
                None,
                host_ref,
                None,
                now_ms,
            )
            .unwrap();
    }

    /// Publishes a report page owned by `session`, from `host`.
    fn publish_from(&self, host: &HostId, page: &str, session: &str) {
        let mut input = report(page, session);
        input.host = host.clone();
        self.store.publish(input).unwrap();
    }

    fn status(&self, session: &str, now_ms: i64) -> Result<SessionStatus, Error> {
        self.store
            .session_status(&SessionId(session.into()), now_ms)
    }

    fn turn(&self, session: &str, now_ms: i64) -> Turn {
        self.status(session, now_ms).unwrap().turn
    }

    /// Publishes a report page owned by `session` in `FOLDER`.
    fn publish(&self, page: &str, session: &str) {
        let data = json!({"summary": "S", "format": "markdown", "body": "B"});
        self.publish_as(page, session, PageType::Report, data, None);
    }

    fn publish_as(
        &self,
        page: &str,
        session: &str,
        page_type: PageType,
        data: Value,
        state: Option<Value>,
    ) {
        self.store
            .publish(PublishInput {
                id: PageId(page.into()),
                page_type,
                title: "A Page".into(),
                data,
                state,
                create_only: false,
                unattended_requested: false,
                session: SessionId(session.into()),
                folder: PathBuf::from(FOLDER),
                records_dir: PathBuf::from(CONFIG),
                host: host(HOST_A),
            })
            .unwrap();
    }

    fn message(&self, page: &str) -> ao_core::model::AnswerId {
        self.store
            .submit_answer(SubmitInput {
                page: PageId(page.into()),
                version: 1,
                kind: AnswerKind::Message,
                client_id: ulid::Ulid::generate().to_string(),
                data: json!({"text": "hello"}),
                anchor: None,
                made_by_person: true,
            })
            .unwrap()
    }
}

/// A report page owned by `session` in `FOLDER`, from `HOST_A`.
fn report(page: &str, session: &str) -> PublishInput {
    PublishInput {
        id: PageId(page.into()),
        page_type: PageType::Report,
        title: "A Page".into(),
        data: json!({"summary": "S", "format": "markdown", "body": "B"}),
        state: None,
        create_only: false,
        unattended_requested: false,
        session: SessionId(session.into()),
        host: host(HOST_A),
        folder: PathBuf::from(FOLDER),
        records_dir: PathBuf::from(CONFIG),
    }
}

fn invalid(result: Result<(), Error>) -> String {
    match result {
        Err(Error::InvalidData { path }) => path,
        other => panic!("expected InvalidData, got {other:?}"),
    }
}

#[test]
fn hook_event_registers_new_session() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Start, false, NOW);

    assert_eq!(
        home.row(SESSION_A),
        Some((
            FOLDER.into(),
            CONFIG.into(),
            NOW,
            NOW,
            "idle".into(),
            Some(NOW)
        ))
    );
    assert_eq!(
        home.status(SESSION_A, NOW).unwrap(),
        SessionStatus {
            id: SessionId(SESSION_A.into()),
            turn: Turn::Idle,
            last_hook_ms: Some(NOW),
            owns_pages: false,
            held: 0,
            run_open: false,
        }
    );

    // A later hook updates the folder and the times, but not first_seen_ms.
    home.hook_in(SESSION_A, "/work/other", Signal::StopIdle, false, NOW + 5)
        .unwrap();
    let (folder, _, first, last, _, last_hook) = home.row(SESSION_A).unwrap();
    assert_eq!(
        (folder.as_str(), first, last, last_hook),
        ("/work/other", NOW, NOW + 5, Some(NOW + 5))
    );

    // The config dir is updated too.
    home.store
        .record_signal(
            &SessionId(SESSION_A.into()),
            &host(HOST_A),
            Path::new("/work/other"),
            Path::new("/work/other-config"),
            Signal::StopIdle,
            false,
            None,
            None,
            None,
            NOW + 6,
        )
        .unwrap();
    assert_eq!(home.row(SESSION_A).unwrap().1, "/work/other-config");
    assert_eq!(home.session_count(), 1);
}

#[test]
fn user_prompt_submit_sets_busy() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Start, false, NOW);
    home.hook(SESSION_A, Signal::Prompt, false, NOW + 1);
    assert_eq!(home.turn(SESSION_A, NOW + 1), Turn::Busy);

    // The other busy signals, each from idle, and a first signal that is busy.
    for signal in [Signal::Step, Signal::StopDelivered] {
        home.hook(SESSION_A, Signal::StopIdle, false, NOW + 2);
        home.hook(SESSION_A, signal, false, NOW + 3);
        assert_eq!(home.turn(SESSION_A, NOW + 3), Turn::Busy, "{signal:?}");
    }
    home.hook(SESSION_B, Signal::Prompt, false, NOW);
    assert_eq!(home.turn(SESSION_B, NOW), Turn::Busy);
}

#[test]
fn stop_idle_sets_idle() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Step, false, NOW);
    assert_eq!(home.turn(SESSION_A, NOW), Turn::Busy);
    home.hook(SESSION_A, Signal::StopIdle, false, NOW + 1);
    assert_eq!(home.turn(SESSION_A, NOW + 1), Turn::Idle);
}

#[test]
fn session_start_from_compact_keeps_turn() {
    let home = Home::new();
    // A start that keeps the turn, while busy.
    home.hook(SESSION_A, Signal::Step, false, NOW);
    home.hook(SESSION_A, Signal::Start, true, NOW + 1);
    assert_eq!(home.turn(SESSION_A, NOW + 1), Turn::Busy);
    // The hook time still moves.
    assert_eq!(home.row(SESSION_A).unwrap().5, Some(NOW + 1));

    // A start that doesn't keep the turn ends it.
    home.hook(SESSION_A, Signal::Start, false, NOW + 2);
    assert_eq!(home.turn(SESSION_A, NOW + 2), Turn::Idle);

    // A step that keeps the turn, while idle: whatever the signal.
    home.hook(SESSION_A, Signal::Step, true, NOW + 3);
    assert_eq!(home.turn(SESSION_A, NOW + 3), Turn::Idle);
    assert_eq!(home.row(SESSION_A).unwrap().5, Some(NOW + 3));

    // A brand-new session whose first signal keeps the turn is inserted idle.
    home.hook(SESSION_B, Signal::Start, true, NOW);
    assert_eq!(home.row(SESSION_B).unwrap().4, "idle");
}

#[test]
fn unknown_hook_event_is_refused() {
    for name in [
        "pre_compact",
        "",
        "Start",
        "stop",
        "session_start",
        "user_prompt_submit",
        "post_tool_use",
    ] {
        assert!(
            matches!(Signal::parse(name), Err(Error::InvalidData { path }) if path == "signal"),
            "{name:?}"
        );
    }
    let known = [
        ("start", Signal::Start),
        ("prompt", Signal::Prompt),
        ("step", Signal::Step),
        ("stop_delivered", Signal::StopDelivered),
        ("stop_idle", Signal::StopIdle),
    ];
    for (name, signal) in known {
        assert_eq!(Signal::parse(name).unwrap(), signal);
    }
}

#[test]
fn record_hook_refuses_bad_session_or_relative_folder() {
    let home = Home::new();
    let e = Signal::Prompt;
    assert_eq!(
        invalid(home.hook_in("-bad", FOLDER, e, false, NOW)),
        "session"
    );
    assert_eq!(invalid(home.hook_in("", FOLDER, e, false, NOW)), "session");
    assert_eq!(
        invalid(home.hook_in("a b", FOLDER, e, false, NOW)),
        "session"
    );
    assert_eq!(
        invalid(home.hook_in(SESSION_A, "work/project", e, false, NOW)),
        "folder"
    );
    assert_eq!(
        invalid(home.hook_in(SESSION_A, "", e, false, NOW)),
        "folder"
    );
    assert_eq!(
        invalid(home.store.record_signal(
            &SessionId(SESSION_A.into()),
            &host(HOST_A),
            Path::new(FOLDER),
            Path::new("config"),
            e,
            false,
            None,
            None,
            None,
            NOW,
        )),
        "records_dir"
    );
    assert_eq!(home.session_count(), 0);

    // A refused event leaves an existing row as it was.
    home.hook(SESSION_A, Signal::Start, false, NOW);
    let before = home.row(SESSION_A);
    invalid(home.hook_in(SESSION_A, "relative", e, false, NOW + 1));
    assert_eq!(home.row(SESSION_A), before);
}

#[test]
fn busy_turn_without_hook_for_30_min_reads_idle() {
    assert_eq!(STALE_TURN_MS, 1_800_000);
    let home = Home::new();
    home.hook(SESSION_A, Signal::Step, false, NOW);
    assert_eq!(home.turn(SESSION_A, NOW + 1_800_000), Turn::Busy);
    assert_eq!(home.turn(SESSION_A, NOW + 1_800_001), Turn::Idle);
    // The rule applies when read; the stored turn is unchanged.
    assert_eq!(home.row(SESSION_A).unwrap().4, "busy");
}

#[test]
fn session_status_reports_pages_and_held() {
    let home = Home::new();
    home.publish("p1", SESSION_A);
    home.message("p1");

    assert_eq!(
        home.status(SESSION_A, NOW).unwrap(),
        SessionStatus {
            id: SessionId(SESSION_A.into()),
            turn: Turn::Idle,
            last_hook_ms: None,
            owns_pages: true,
            held: 1,
            run_open: false,
        }
    );
    // A page with nothing held still counts as owned.
    home.publish("p2", SESSION_B);
    let b = home.status(SESSION_B, NOW).unwrap();
    assert_eq!((b.owns_pages, b.held), (true, 0));

    let wire = serde_json::to_value(Turn::Idle).unwrap();
    assert_eq!(wire, json!("idle"));
    assert_eq!(serde_json::to_value(Turn::Busy).unwrap(), json!("busy"));
}

#[test]
fn session_status_unknown_is_not_found() {
    let home = Home::new();
    assert!(matches!(home.status(SESSION_A, NOW), Err(Error::NotFound)));
    assert!(matches!(
        home.status("-bad", NOW),
        Err(Error::InvalidData { path }) if path == "session"
    ));
}

#[test]
fn new_session_in_same_folder_gets_no_old_answers() {
    let home = Home::new();
    home.publish("p1", SESSION_A);
    let answer = home.message("p1");

    home.hook(SESSION_B, Signal::Start, false, NOW);
    assert_eq!(home.row(SESSION_B).unwrap().0, FOLDER);
    let claimed = home
        .store
        .claim(&SessionId(SESSION_B.into()), 8, NOW)
        .unwrap();
    assert!(claimed.is_empty());

    let status: String = home
        .raw()
        .query_row(
            "SELECT status FROM answers WHERE id = ?1",
            [answer.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, AnswerStatus::Held.as_str());
    assert_eq!(home.status(SESSION_A, NOW).unwrap().held, 1);
    let b = home.status(SESSION_B, NOW).unwrap();
    assert_eq!((b.owns_pages, b.held), (false, 0));
}

fn path_env(home: &Home, session: &str) -> Option<String> {
    home.raw()
        .query_row(
            "SELECT path_env FROM sessions WHERE id = ?1",
            [session],
            |r| r.get(0),
        )
        .unwrap()
}

fn hook_with_path(home: &Home, session: &str, path: Option<&str>, now_ms: i64) {
    home.store
        .record_signal(
            &SessionId(session.into()),
            &host(HOST_A),
            Path::new(FOLDER),
            Path::new(CONFIG),
            Signal::Step,
            false,
            path,
            None,
            None,
            now_ms,
        )
        .unwrap();
}

#[test]
fn hook_records_path_up_to_16_kib() {
    let home = Home::new();
    let first = "/usr/local/bin:/usr/bin:/bin";
    hook_with_path(&home, SESSION_A, Some(first), NOW);
    assert_eq!(path_env(&home, SESSION_A).as_deref(), Some(first));

    let long = format!("/{}", "x".repeat(17 * 1024));
    hook_with_path(&home, SESSION_A, Some(&long), NOW + 1);
    assert_eq!(path_env(&home, SESSION_A).as_deref(), Some(first));
    hook_with_path(&home, SESSION_A, None, NOW + 2);
    assert_eq!(path_env(&home, SESSION_A).as_deref(), Some(first));
    // The event itself is still recorded.
    assert_eq!(home.row(SESSION_A).unwrap().5, Some(NOW + 2));

    // Exactly 16 KiB is kept; one byte more is not.
    let edge = format!("/{}", "y".repeat(16 * 1024 - 1));
    hook_with_path(&home, SESSION_A, Some(&edge), NOW + 3);
    assert_eq!(path_env(&home, SESSION_A), Some(edge.clone()));
    let over = format!("/{}", "z".repeat(16 * 1024));
    hook_with_path(&home, SESSION_A, Some(&over), NOW + 4);
    assert_eq!(path_env(&home, SESSION_A), Some(edge.clone()));

    // An empty PATH is not recorded either.
    hook_with_path(&home, SESSION_A, Some(""), NOW + 5);
    assert_eq!(path_env(&home, SESSION_A).as_deref(), Some(edge.as_str()));
    hook_with_path(&home, "session-c", Some(""), NOW);
    assert_eq!(path_env(&home, "session-c"), None);

    // A first hook with a PATH too long records the session without one.
    hook_with_path(&home, SESSION_B, Some(&long), NOW);
    assert_eq!(path_env(&home, SESSION_B), None);
    assert!(home.row(SESSION_B).is_some());

    // Publishing never sets or clears it.
    home.publish("p1", SESSION_A);
    assert!(path_env(&home, SESSION_A).is_some());
}

/// Whether the session's last turn was interrupted, as stored.
fn interrupted(home: &Home, session: &str) -> bool {
    home.raw()
        .query_row(
            "SELECT interrupted FROM sessions WHERE id = ?1",
            [session],
            |r| r.get(0),
        )
        .unwrap()
}

/// An interruption ends the turn and marks it, until a signal sets the turn
/// again. A helper agent's step, which keeps the turn, leaves both.
#[test]
fn interrupt_ends_the_turn_until_the_next_signal() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Prompt, false, NOW);
    assert!(!interrupted(&home, SESSION_A));
    let mut events = home.store.subscribe();
    let mut turns = || {
        std::iter::from_fn(|| events.try_recv().ok())
            .map(|envelope| match envelope.event {
                Event::SessionChanged { session, turn } => {
                    assert_eq!(session.as_str(), SESSION_A);
                    turn
                }
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    for (signal, keep_turn, turn, marked, sent) in [
        (Signal::Interrupt, false, Turn::Idle, true, vec![Turn::Idle]),
        (Signal::Step, true, Turn::Idle, true, vec![]),
        (Signal::Prompt, false, Turn::Busy, false, vec![Turn::Busy]),
    ] {
        home.hook(SESSION_A, signal, keep_turn, NOW + 1);
        assert_eq!(home.status(SESSION_A, NOW + 1).unwrap().turn, turn);
        assert_eq!(interrupted(&home, SESSION_A), marked, "{signal:?}");
        assert_eq!(turns(), sent, "{signal:?}");
    }

    // Every signal that sets the turn clears the mark, one that leaves the
    // turn idle too, and a helper's interruption sets none.
    for signal in [Signal::Start, Signal::StopIdle, Signal::StopDelivered] {
        home.hook(SESSION_A, Signal::Interrupt, false, NOW + 2);
        home.hook(SESSION_A, signal, false, NOW + 2);
        assert!(!interrupted(&home, SESSION_A), "{signal:?}");
    }
    home.hook(SESSION_A, Signal::Interrupt, true, NOW + 3);
    assert!(!interrupted(&home, SESSION_A));
    assert_eq!(home.status(SESSION_A, NOW + 3).unwrap().turn, Turn::Busy);

    // A session first heard of when it is interrupted.
    home.hook(SESSION_B, Signal::Interrupt, false, NOW);
    assert!(interrupted(&home, SESSION_B));
}

/// A `step` of `session`, whose hook found `outer` in its environment.
fn step_inside(home: &Home, session: &str, outer: Option<&str>, keep_turn: bool) {
    let outer = outer.map(|id| SessionId(id.into()));
    home.store
        .record_signal(
            &SessionId(session.into()),
            &host(HOST_A),
            Path::new(FOLDER),
            Path::new(CONFIG),
            Signal::Step,
            keep_turn,
            None,
            None,
            outer.as_ref(),
            NOW,
        )
        .unwrap();
}

#[test]
fn outer_session_follows_every_signal() {
    let home = Home::new();
    let stored = || -> Option<String> {
        home.raw()
            .query_row(
                "SELECT outer_session FROM sessions WHERE id = ?1",
                [SESSION_A],
                |r| r.get(0),
            )
            .unwrap()
    };
    step_inside(&home, SESSION_A, None, false);
    assert_eq!(stored(), None);
    let mut events = home.store.subscribe();
    for (outer, keep_turn) in [
        (Some(SESSION_B), false),
        (Some(SESSION_B), true),
        (None, false),
        (Some("session-c"), true),
        (None, true),
    ] {
        step_inside(&home, SESSION_A, outer, keep_turn);
        assert_eq!(stored().as_deref(), outer);
    }
    assert!(events.try_recv().is_err(), "nothing is told about it");

    // A malformed one is refused, and nothing is written.
    let bad = SessionId("a b".into());
    let refused = home.store.record_signal(
        &SessionId("session-new".into()),
        &host(HOST_A),
        Path::new(FOLDER),
        Path::new(CONFIG),
        Signal::Step,
        false,
        None,
        None,
        Some(&bad),
        NOW,
    );
    assert_eq!(invalid(refused), "outer_session");
    assert!(home.row("session-new").is_none());
}

#[test]
fn inner_session_covers_every_record() {
    let home = Home::new();
    let is = |id: &str| Inner::Is(SessionId(id.into()));
    // Whichever order the ids are given in.
    let inner = |a: &str, b: &str| {
        let ask = |a: &str, b: &str| {
            let (a, b) = (SessionId(a.into()), SessionId(b.into()));
            home.store.inner_session(&a, &b).unwrap()
        };
        assert_eq!(ask(a, b), ask(b, a), "{a} and {b}");
        ask(a, b)
    };
    // One names the other.
    step_inside(&home, "out", None, false);
    step_inside(&home, "in", Some("out"), false);
    assert_eq!(inner("in", "out"), is("in"));
    // Neither does.
    step_inside(&home, "apart", None, false);
    assert_eq!(inner("out", "apart"), Inner::Unknown);
    assert_eq!(inner("in", "apart"), Inner::Unknown);
    // The one outside has no row, or only published.
    step_inside(&home, "lone", Some("gone"), false);
    assert_eq!(inner("lone", "gone"), Inner::Unknown);
    step_inside(&home, "early", Some(SESSION_A), false);
    home.publish("p1", SESSION_A);
    assert_eq!(home.status(SESSION_A, NOW).unwrap().last_hook_ms, None);
    assert_eq!(inner("early", SESSION_A), Inner::Unknown);
    step_inside(&home, SESSION_A, None, false);
    assert_eq!(inner("early", SESSION_A), is("early"));
    assert_eq!(inner("gone", "gone-too"), Inner::Unknown);
    // The middle and the last of a chain of three.
    step_inside(&home, "last", Some("in"), false);
    assert_eq!(inner("in", "last"), is("last"));
    assert_eq!(inner("out", "last"), Inner::Unknown);
    // Each names the other, until one's hook no longer does.
    step_inside(&home, "out", Some("in"), false);
    assert_eq!(inner("in", "out"), Inner::Contradiction);
    step_inside(&home, "in", None, false);
    assert_eq!(inner("in", "out"), is("out"));
    // A session is not inside itself, whatever its record says.
    step_inside(&home, "self", Some("self"), false);
    let own = SessionId("self".into());
    assert!(!matches!(
        home.store.inner_session(&own, &own).unwrap(),
        Inner::Is(_)
    ));
}

fn host_ref(home: &Home, session: &str) -> Option<String> {
    home.raw()
        .query_row(
            "SELECT host_ref FROM sessions WHERE id = ?1",
            [session],
            |r| r.get(0),
        )
        .unwrap()
}

fn hook_with_ref(
    home: &Home,
    session: &str,
    signal: Signal,
    host_ref: Option<&str>,
    now_ms: i64,
) -> Result<(), Error> {
    home.store.record_signal(
        &SessionId(session.into()),
        &host(HOST_A),
        Path::new(FOLDER),
        Path::new(CONFIG),
        signal,
        false,
        None,
        host_ref,
        None,
        now_ms,
    )
}

#[test]
fn signal_records_and_keeps_host_ref() {
    let home = Home::new();
    let signal = |host_ref, now_ms| {
        hook_with_ref(&home, SESSION_A, Signal::Step, host_ref, now_ms).unwrap();
    };
    signal(Some("local_1"), NOW);
    assert_eq!(host_ref(&home, SESSION_A).as_deref(), Some("local_1"));
    signal(None, NOW + 1);
    assert_eq!(host_ref(&home, SESSION_A).as_deref(), Some("local_1"));
    // The signal without one is still recorded.
    assert_eq!(home.row(SESSION_A).unwrap().5, Some(NOW + 1));
    signal(Some("local_2"), NOW + 2);
    assert_eq!(host_ref(&home, SESSION_A).as_deref(), Some("local_2"));

    // Publishing never sets or clears it.
    home.publish("p1", SESSION_A);
    assert_eq!(host_ref(&home, SESSION_A).as_deref(), Some("local_2"));

    // The shortest and the longest, and every kind of character.
    let longest = "x".repeat(128);
    for (n, edge) in ["a", &longest, "AZaz09_-"].into_iter().enumerate() {
        signal(Some(edge), NOW + 3 + n as i64);
        assert_eq!(host_ref(&home, SESSION_A).as_deref(), Some(edge));
    }

    // A session whose signals carry none has none.
    hook_with_ref(&home, SESSION_B, Signal::Start, None, NOW).unwrap();
    assert_eq!(host_ref(&home, SESSION_B), None);
}

#[test]
fn signal_refuses_bad_host_ref() {
    let home = Home::new();
    let too_long = "x".repeat(129);
    let bad = [
        "",
        &too_long,
        "a/b",
        "a b",
        "a\"b",
        "a'b",
        "a\nb",
        "local_1\n",
        "é",
    ];
    for value in bad {
        let refused = hook_with_ref(&home, SESSION_A, Signal::Prompt, Some(value), NOW);
        assert_eq!(invalid(refused), "host_ref", "{value:?}");
    }
    assert_eq!(home.session_count(), 0);

    // An existing row stays as it was.
    hook_with_ref(&home, SESSION_A, Signal::Start, Some("local_1"), NOW).unwrap();
    let before = home.row(SESSION_A);
    for value in bad {
        let refused = hook_with_ref(&home, SESSION_A, Signal::Prompt, Some(value), NOW + 1);
        assert_eq!(invalid(refused), "host_ref", "{value:?}");
    }
    assert_eq!(home.row(SESSION_A), before);
    assert_eq!(host_ref(&home, SESSION_A).as_deref(), Some("local_1"));
}

#[test]
fn host_ref_change_sends_session_changed() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Start, false, NOW);
    let mut rx = home.store.subscribe();
    let mut sent = |signal, host_ref, now_ms| -> Vec<Event> {
        hook_with_ref(&home, SESSION_A, signal, host_ref, now_ms).unwrap();
        std::iter::from_fn(|| rx.try_recv().ok())
            .map(|envelope| envelope.event)
            .collect()
    };
    let changed = |turn| Event::SessionChanged {
        session: SessionId(SESSION_A.into()),
        turn,
    };
    let idle = Signal::StopIdle;
    assert_eq!(
        sent(idle, Some("local_1"), NOW + 1),
        [changed(Turn::Idle)],
        "the first reference"
    );
    assert_eq!(sent(idle, Some("local_1"), NOW + 2), [], "the same one");
    assert_eq!(sent(idle, None, NOW + 3), [], "none, so it is kept");
    assert_eq!(
        sent(Signal::Prompt, Some("local_2"), NOW + 4),
        [changed(Turn::Busy)],
        "a new one and a new turn: one event"
    );
    assert_eq!(
        sent(Signal::Step, Some("local_3"), NOW + 5),
        [changed(Turn::Busy)],
        "a new one mid-turn"
    );
}

// ---------------------------------------------------------------------------
// The session's host

#[test]
fn signal_sets_the_sessions_host() {
    let home = Home::new();
    home.publish_from(&host(HOST_A), "p1", SESSION_A);
    assert_eq!(home.host(SESSION_A), HOST_A);
    let mut rx = home.store.subscribe();
    let mut sent = |from: &str, folder: &str, signal, now_ms| -> Vec<Event> {
        home.store
            .record_signal(
                &SessionId(SESSION_A.into()),
                &host(from),
                Path::new(folder),
                Path::new(CONFIG),
                signal,
                false,
                None,
                None,
                None,
                now_ms,
            )
            .unwrap();
        std::iter::from_fn(|| rx.try_recv().ok())
            .map(|envelope| envelope.event)
            .collect()
    };
    let changed = |turn| Event::SessionChanged {
        session: SessionId(SESSION_A.into()),
        turn,
    };
    let idle = Signal::StopIdle;
    assert_eq!(sent(HOST_B, "/b", idle, NOW), [changed(Turn::Idle)]);
    assert_eq!(home.host(SESSION_A), HOST_B);
    // The folder moves with it.
    assert_eq!(home.row(SESSION_A).unwrap().0, "/b");
    assert_eq!(sent(HOST_B, "/b", idle, NOW + 1), [], "the same host");
    assert_eq!(
        sent(HOST_A, "/a", Signal::Prompt, NOW + 2),
        [changed(Turn::Busy)],
        "a new host and a new turn: one event"
    );
    assert_eq!(home.host(SESSION_A), HOST_A);
    assert_eq!(
        sent(HOST_B, "/b", Signal::Step, NOW + 3),
        [changed(Turn::Busy)],
        "a new host mid-turn"
    );
    assert_eq!(home.host(SESSION_A), HOST_B);

    // A session's first signal records its host, which is no change.
    home.hook_from(&host(HOST_B), SESSION_B, Signal::Start, None, NOW);
    assert_eq!(home.host(SESSION_B), HOST_B);
    assert!(rx.try_recv().is_err());
}

#[test]
fn publish_keeps_a_signalled_host() {
    let home = Home::new();
    let (a, b) = (host(HOST_A), host(HOST_B));
    home.hook_from(&a, SESSION_A, Signal::Start, None, NOW);
    home.publish_from(&b, "p1", SESSION_A);
    assert_eq!(home.host(SESSION_A), HOST_A);

    // A session that never sent a signal has the host of its latest publish.
    home.publish_from(&a, "p2", SESSION_B);
    assert_eq!(home.host(SESSION_B), HOST_A);
    home.publish_from(&b, "p2", SESSION_B);
    assert_eq!(home.host(SESSION_B), HOST_B);
}

/// A [`HostId`] only comes from a check, so a bad one never reaches a signal
/// or a publish.
#[test]
fn malformed_host_is_refused() {
    let home = Home::new();
    let too_long = "x".repeat(33);
    let bad = ["", &too_long, "Host", "a b", "a/b", "1host"];
    let refused = |value: &str| {
        let signal = HostId::parse(value).and_then(|host| {
            home.store.record_signal(
                &SessionId(SESSION_A.into()),
                &host,
                Path::new("/work/other"),
                Path::new(CONFIG),
                Signal::Prompt,
                false,
                None,
                None,
                None,
                NOW + 1,
            )
        });
        assert_eq!(invalid(signal), "host", "{value:?}");
        let publish = HostId::parse(value).and_then(|host| {
            let mut input = report("p1", SESSION_A);
            input.host = host;
            home.store.publish(input).map(|_| ())
        });
        assert_eq!(invalid(publish), "host", "{value:?}");
    };
    bad.iter().for_each(|value| refused(value));
    assert_eq!(home.session_count(), 0);

    // An existing row stays as it was.
    home.hook(SESSION_A, Signal::Start, false, NOW);
    let before = home.row(SESSION_A);
    bad.iter().for_each(|value| refused(value));
    assert_eq!(home.row(SESSION_A), before);
    assert_eq!(home.host(SESSION_A), HOST_A);
    assert!(matches!(
        home.store.page(&PageId("p1".into())),
        Err(Error::NotFound)
    ));
}

#[test]
fn two_hosts_keep_their_own_pages_and_answers() {
    let home = Home::new();
    // Both in the same folder.
    let sessions = [(HOST_A, SESSION_A, "p1"), (HOST_B, SESSION_B, "p2")];
    let held = sessions.map(|(from, session, page)| {
        home.hook_from(&host(from), session, Signal::Start, None, NOW);
        home.publish_from(&host(from), page, session);
        home.message(page)
    });
    for ((_, session, page), answer) in sessions.into_iter().zip(held) {
        let claimed = home
            .store
            .claim(&SessionId(session.into()), 8, NOW)
            .unwrap();
        assert_eq!(claimed.len(), 1, "{session}");
        assert_eq!(claimed[0].id, answer, "{session}");
        assert_eq!(claimed[0].page.as_str(), page, "{session}");
    }
}

#[test]
fn host_change_clears_the_host_ref() {
    let home = Home::new();
    home.hook_from(
        &host(HOST_A),
        SESSION_A,
        Signal::Start,
        Some("local_1"),
        NOW,
    );
    let mut rx = home.store.subscribe();
    // The stored reference after an idle signal, and how many events it sent.
    let mut after = |from: &str, reference: Option<&str>, now_ms| -> (Option<String>, usize) {
        home.hook_from(&host(from), SESSION_A, Signal::StopIdle, reference, now_ms);
        let sent = std::iter::from_fn(|| rx.try_recv().ok()).count();
        (host_ref(&home, SESSION_A), sent)
    };
    // The same host keeps it.
    assert_eq!(after(HOST_A, None, NOW + 1), (Some("local_1".into()), 0));
    assert_eq!(after(HOST_B, None, NOW + 2), (None, 1));
    assert_eq!(after(HOST_B, Some("b_1"), NOW + 3), (Some("b_1".into()), 1));
    // A new host's own reference takes the old one's place at once.
    assert_eq!(
        after(HOST_A, Some("local_2"), NOW + 4),
        (Some("local_2".into()), 1)
    );
}

#[test]
fn session_status_reports_open_run() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Start, false, NOW);
    assert!(!home.status(SESSION_A, NOW).unwrap().run_open);

    let run = home
        .store
        .open_bare_run(&SessionId(SESSION_A.into()), NOW)
        .unwrap();
    assert!(home.status(SESSION_A, NOW).unwrap().run_open);
    // Only the session's own run counts.
    home.hook(SESSION_B, Signal::Start, false, NOW);
    assert!(!home.status(SESSION_B, NOW).unwrap().run_open);

    home.store
        .close_run(&run, Some(0), ao_core::runs::RunOutcome::Done, NOW + 1)
        .unwrap();
    assert!(!home.status(SESSION_A, NOW).unwrap().run_open);
    let wire = serde_json::to_value(home.status(SESSION_A, NOW).unwrap()).unwrap();
    assert_eq!(wire["run_open"], json!(false));
}

// ---------------------------------------------------------------------------
// Labels and owner status

/// A rule that labels `/u/one` as `x`, `/u/long` with 100 characters and
/// `/u/empty` with an empty label, and gives nothing for any other folder.
fn test_rule() -> LabelRule {
    Box::new(|_, folder| match folder {
        "/u/one" => Some("x".into()),
        "/u/long" => Some("é".repeat(100)),
        "/u/empty" => Some(String::new()),
        _ => None,
    })
}

#[test]
fn session_label_uses_rule_then_last_component() {
    let (id, a) = (SessionId("abcdefgh-1".into()), host(HOST_A));
    // With no rule, any folder is labelled by its last component.
    for (folder, label) in [
        ("/u/repo/.claude/worktrees/wt", "wt"),
        ("/u/repos/agent-office", "agent-office"),
        ("//u//repo//", "repo"),
    ] {
        assert_eq!(session_label(folder, &id, &a, None), label, "{folder}");
    }

    // With a rule, its label wins; where it gives none, the last component.
    let rule = test_rule();
    assert_eq!(session_label("/u/one", &id, &a, Some(&rule)), "x");
    assert_eq!(session_label("/u/two", &id, &a, Some(&rule)), "two");
    // An empty label from the rule counts as none.
    assert_eq!(session_label("/u/empty", &id, &a, Some(&rule)), "empty");
    assert_eq!(session_label("/", &id, &a, Some(&rule)), "abcdefgh");
    // A label from the rule is cut like any other.
    assert_eq!(
        session_label("/u/long", &id, &a, Some(&rule)),
        "é".repeat(64)
    );

    // The store labels sessions with the rule it was given.
    let mut home = Home::new();
    home.store.set_label_rule(test_rule());
    let cases = [
        ("session-one", "/u/one", "x".to_owned()),
        ("session-two", "/u/two", "two".to_owned()),
        ("session-long", "/u/long", "é".repeat(64)),
    ];
    for (session, folder, _) in &cases {
        home.hook_in(session, folder, Signal::Start, false, NOW)
            .unwrap();
    }
    let ids: Vec<SessionId> = cases.iter().map(|c| SessionId(c.0.into())).collect();
    let statuses = home.store.owner_statuses(&ids, NOW).unwrap();
    for (session, folder, label) in &cases {
        assert_eq!(
            &statuses[&SessionId((*session).into())].label,
            label,
            "{folder}"
        );
    }
}

#[test]
fn session_label_falls_back_and_is_cut() {
    let home = Home::new();
    let a = host(HOST_A);
    let unknown = SessionId("unknown-session-id".into());
    let statuses = home
        .store
        .owner_statuses(std::slice::from_ref(&unknown), NOW)
        .unwrap();
    assert_eq!(
        statuses[&unknown],
        OwnerStatus {
            label: "unknown-".into(),
            turn: Turn::Idle,
            last_hook_ms: None,
            run_open: false,
            open_label: None,
            not_listening_since_ms: None,
            host: None,
            records_dir: None,
            interrupted: false,
            waiting_since_ms: None,
        }
    );
    assert_eq!(session_label("", &unknown, &a, None), "unknown-");

    // Multi-byte characters, so a byte cut would split one.
    let long = "é".repeat(100);
    let folder = format!("/u/{long}");
    let cut = "é".repeat(64);
    let id = SessionId("session-long".into());
    assert_eq!(session_label(&folder, &id, &a, None), cut);
    home.hook_in("session-long", &folder, Signal::Start, false, NOW)
        .unwrap();
    let statuses = home
        .store
        .owner_statuses(std::slice::from_ref(&id), NOW)
        .unwrap();
    assert_eq!(statuses[&id].label, cut);
}

#[test]
fn owner_status_applies_stale_rule_and_reports_open_run() {
    let home = Home::new();
    let a = SessionId(SESSION_A.into());
    let b = SessionId(SESSION_B.into());
    let a_hook = NOW - STALE_TURN_MS - 1;
    let b_hook = NOW - 60_000;
    home.hook(SESSION_A, Signal::Step, false, a_hook);
    home.store.open_bare_run(&a, NOW).unwrap();
    home.hook(SESSION_B, Signal::Prompt, false, b_hook);
    // B's run has ended, so it doesn't count.
    let b_run = home.store.open_bare_run(&b, NOW - 2).unwrap();
    home.store
        .close_run(&b_run, Some(0), ao_core::runs::RunOutcome::Done, NOW - 1)
        .unwrap();

    let statuses = home
        .store
        .owner_statuses(&[a.clone(), b.clone()], NOW)
        .unwrap();
    assert_eq!(
        statuses,
        BTreeMap::from([
            (
                a.clone(),
                OwnerStatus {
                    label: "project".into(),
                    turn: Turn::Idle,
                    last_hook_ms: Some(a_hook),
                    run_open: true,
                    open_label: None,
                    not_listening_since_ms: None,
                    host: Some(host(HOST_A)),
                    records_dir: Some(CONFIG.into()),
                    interrupted: false,
                    waiting_since_ms: None,
                }
            ),
            (
                b.clone(),
                OwnerStatus {
                    label: "project".into(),
                    turn: Turn::Busy,
                    last_hook_ms: Some(b_hook),
                    run_open: false,
                    open_label: None,
                    not_listening_since_ms: None,
                    host: Some(host(HOST_A)),
                    records_dir: Some(CONFIG.into()),
                    interrupted: false,
                    waiting_since_ms: None,
                }
            ),
        ])
    );
    // A's turn is still busy just inside the stale limit.
    let fresh = home
        .store
        .owner_statuses(std::slice::from_ref(&a), a_hook + STALE_TURN_MS)
        .unwrap();
    assert_eq!(fresh[&a].turn, Turn::Busy);

    // Only the label leaves: no folder, config dir or PATH.
    let wire = serde_json::to_value(&statuses[&a]).unwrap();
    assert_eq!(
        wire,
        json!({"label": "project", "turn": "idle", "last_hook_ms": a_hook, "run_open": true,
               "open_label": null, "not_listening_since_ms": null})
    );
}

#[test]
fn owner_status_reports_open_label_from_rule() {
    let mut home = Home::new();
    let sessions = [
        ("session-a", Some("local_1")),
        ("session-b", Some("other_1")),
        ("session-c", None),
    ];
    for (session, reference) in sessions {
        hook_with_ref(&home, session, Signal::Start, reference, NOW).unwrap();
    }
    let ids = ["session-a", "session-b", "session-c", "unknown"].map(|id| SessionId(id.into()));
    let open_labels = |home: &Home| -> Vec<Option<String>> {
        let statuses = home.store.owner_statuses(&ids, NOW).unwrap();
        ids.iter()
            .map(|id| statuses[id].open_label.clone())
            .collect()
    };
    // With no rule, no reference gives a label.
    assert_eq!(open_labels(&home), [None, None, None, None]);

    home.store.set_open_label_rule(Box::new(|_, host_ref| {
        host_ref.starts_with("local_").then(|| "Open".into())
    }));
    assert_eq!(open_labels(&home), [Some("Open".into()), None, None, None]);

    // Only the label leaves, never the reference.
    let statuses = home.store.owner_statuses(&ids, NOW).unwrap();
    let wire = serde_json::to_string(&statuses).unwrap();
    assert!(wire.contains(r#""open_label":"Open""#), "{wire}");
    assert!(
        !wire.contains("local_1") && !wire.contains("other_1"),
        "{wire}"
    );
}

#[test]
fn page_host_ref_reads_the_owning_session() {
    let home = Home::new();
    let page = PageId("p1".into());
    hook_with_ref(&home, SESSION_A, Signal::Start, Some("local_1"), NOW).unwrap();
    home.publish("p1", SESSION_A);
    assert_eq!(
        home.store.page_host(&page).unwrap(),
        PageHost {
            host: Some(host(HOST_A)),
            host_ref: Some("local_1".into()),
        }
    );
    home.publish_from(&host(HOST_B), "p1", SESSION_B);
    assert_eq!(
        home.store.page_host(&page).unwrap(),
        PageHost {
            host: Some(host(HOST_B)),
            host_ref: None,
        }
    );
    assert!(matches!(
        home.store.page_host(&PageId("missing".into())),
        Err(Error::NotFound)
    ));
    // A page whose session row is gone has neither, but still exists.
    home.raw()
        .execute("DELETE FROM sessions WHERE id = ?1", [SESSION_B])
        .unwrap();
    assert_eq!(
        home.store.page_host(&page).unwrap(),
        PageHost {
            host: None,
            host_ref: None,
        }
    );
}

/// Rules for `HOST_A` alone, as a build that knows only that host has: every
/// folder is labelled `x`, and every reference `Open`.
fn set_rules_of_host_a(store: &mut Store) {
    store.set_label_rule(Box::new(|host, _| {
        (host.as_str() == HOST_A).then(|| "x".into())
    }));
    store.set_open_label_rule(Box::new(|host, _| {
        (host.as_str() == HOST_A).then(|| "Open".into())
    }));
}

/// The owner status of each session.
fn owners<const N: usize>(home: &Home, sessions: [&str; N]) -> [OwnerStatus; N] {
    let ids = sessions.map(|s| SessionId(s.into()));
    let mut statuses = home.store.owner_statuses(&ids, NOW).unwrap();
    ids.map(|id| statuses.remove(&id).unwrap())
}

#[test]
fn label_rule_is_the_sessions_host() {
    let mut home = Home::new();
    set_rules_of_host_a(&mut home.store);
    // Both in the same folder.
    home.hook_from(&host(HOST_A), SESSION_A, Signal::Start, None, NOW);
    home.hook_from(&host(HOST_B), SESSION_B, Signal::Start, None, NOW);
    let labels = owners(&home, [SESSION_A, SESSION_B]).map(|o| o.label);
    assert_eq!(labels, ["x", "project"]);
}

#[test]
fn open_label_uses_the_sessions_host() {
    let mut home = Home::new();
    set_rules_of_host_a(&mut home.store);
    let hook = |from, session| {
        home.hook_from(&host(from), session, Signal::Start, Some("local_1"), NOW);
    };
    hook(HOST_A, SESSION_A);
    hook(HOST_B, SESSION_B);
    let labels = owners(&home, [SESSION_A, SESSION_B]).map(|o| o.open_label);
    assert_eq!(labels, [Some("Open".into()), None]);
}

#[test]
fn unknown_host_session_keeps_its_pages_and_default_label() {
    let mut home = Home::new();
    set_rules_of_host_a(&mut home.store);
    home.store
        .record_signal(
            &SessionId(SESSION_A.into()),
            &host("gone"),
            Path::new("/u/repos/alpha"),
            Path::new(CONFIG),
            Signal::StopIdle,
            false,
            None,
            Some("local_1"),
            None,
            NOW,
        )
        .unwrap();
    home.publish_from(&host("gone"), "p1", SESSION_A);
    let answer = home.message("p1");

    let [owner] = owners(&home, [SESSION_A]);
    assert_eq!((owner.label.as_str(), owner.open_label), ("alpha", None));
    let claimed = home
        .store
        .claim(&SessionId(SESSION_A.into()), 8, NOW)
        .unwrap();
    assert_eq!(claimed.iter().map(|c| c.id).collect::<Vec<_>>(), [answer]);
}

#[test]
fn owner_statuses_refuses_bad_session_id() {
    let home = Home::new();
    home.hook(SESSION_A, Signal::Start, false, NOW);
    let ids = [SessionId(SESSION_A.into()), SessionId("-bad".into())];
    match home.store.owner_statuses(&ids, NOW) {
        Err(Error::InvalidData { path }) => assert_eq!(path, "session"),
        other => panic!("expected InvalidData, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Quiet session candidates

fn quiet(home: &Home, now_ms: i64) -> Vec<QuietSession> {
    home.store.quiet_candidates(now_ms).unwrap()
}

/// Each candidate's id with its page ids and held count, sorted by id.
fn quiet_pages(home: &Home) -> Vec<(String, Vec<String>, usize)> {
    let mut found: Vec<_> = quiet(home, NOW)
        .into_iter()
        .map(|s| {
            let pages = s.pages.into_iter().map(|p| p.id.0).collect();
            (s.id.0, pages, s.held)
        })
        .collect();
    found.sort();
    found
}

fn entry(session: &str, pages: &[&str], held: usize) -> (String, Vec<String>, usize) {
    let pages = pages.iter().map(|p| (*p).to_owned()).collect();
    (session.to_owned(), pages, held)
}

fn close(home: &Home, page: &str) {
    home.store
        .patch_state(&PageId(page.into()), json!({"closed": true}), None)
        .unwrap();
}

#[test]
fn quiet_candidates_need_an_open_page_or_a_held_answer() {
    let home = Home::new();
    assert_eq!(quiet(&home, NOW), []);
    let work = |page, session| home.publish_as(page, session, PageType::Work, json!({}), None);
    home.publish("p1", "s1-open");
    home.publish("p2", "s2-closed");
    close(&home, "p2");
    home.publish("p3", "s3-closed-held");
    home.message("p3");
    close(&home, "p3");
    work("p4", "s4-work");
    work("p5", "s5-work-held");
    home.message("p5");
    // A session that owns no page.
    home.hook("s6-no-page", Signal::Start, false, NOW);

    assert_eq!(
        quiet_pages(&home),
        [
            entry("s1-open", &["p1"], 0),
            entry("s3-closed-held", &["p3"], 1),
            entry("s5-work-held", &["p5"], 1),
        ]
    );

    // Pages that don't qualify are left out of a listed session's pages, and
    // `held` counts across the ones that do.
    home.publish("p7", "s3-closed-held");
    home.message("p7");
    home.message("p7");
    home.publish("p8", "s3-closed-held");
    close(&home, "p8");
    work("p9", "s1-open");
    assert_eq!(
        quiet_pages(&home)[..2],
        [
            entry("s1-open", &["p1"], 0),
            entry("s3-closed-held", &["p3", "p7"], 3),
        ]
    );
    assert_eq!(home.status("s3-closed-held", NOW).unwrap().held, 3);

    // Neither a claimed answer nor a taken one lists its session.
    let work_listed = || quiet_pages(&home).iter().any(|s| s.0 == "s5-work-held");
    assert!(work_listed());
    let claimed = home
        .store
        .claim(&SessionId("s5-work-held".into()), 8, NOW)
        .unwrap();
    assert_eq!(claimed.len(), 1);
    assert!(!work_listed(), "claimed");
    let acks: Vec<_> = claimed.iter().map(|c| (c.id, c.token.clone())).collect();
    home.store.ack(&acks).unwrap();
    assert!(!work_listed(), "taken");

    // Every question type counts while it's open, and not once it's closed.
    let questions = json!([{"id": "q1", "title": "Q", "options": [{"id": "a", "name": "A"}]}]);
    let types = [
        (PageType::Options, json!({"questions": questions})),
        (
            PageType::Decisions,
            json!({"asks": [{"id": "x", "name": "X", "change": "c", "reason": "r",
                             "ifRejected": "n"}]}),
        ),
        (
            PageType::Plan,
            json!({"sections": [], "questions": questions}),
        ),
        (
            PageType::Draft,
            json!({"drafts": [{"id": "d", "target": "t", "name": "D", "text": "x"}]}),
        ),
        (
            PageType::Blocks,
            json!({"blocks": [{"type": "text", "body": "B"}]}),
        ),
    ];
    for (page_type, data) in types {
        let (page, session) = (format!("q-{page_type}"), format!("asks-{page_type}"));
        let listed = || quiet_pages(&home).contains(&entry(&session, &[&page], 0));
        home.publish_as(&page, &session, page_type, data, None);
        assert!(listed(), "open {page_type}");
        close(&home, &page);
        assert!(!listed(), "closed {page_type}");
    }
}

#[test]
fn quiet_candidates_leave_out_finished_checks() {
    let home = Home::new();
    let checks = |page: &str, session: &str, states: &[&str]| {
        let steps: serde_json::Map<String, Value> = states
            .iter()
            .enumerate()
            .map(|(n, state)| (format!("step.{n}"), json!({"name": "S", "state": state})))
            .collect();
        let state = Some(json!({"steps": steps}));
        home.publish_as(page, session, PageType::Checks, json!({}), state);
    };
    let done = ["pass", "fail", "skipped"];
    checks("c1", "s1-running", &["pass", "running"]);
    checks("c2", "s2-pending", &["pending", "pass"]);
    checks("c3", "s3-finished", &done);
    checks("c4", "s4-no-steps", &[]);
    checks("c5", "s5-finished-held", &done);
    home.message("c5");
    // No state at all, and steps left null.
    home.publish_as("c6", "s6-no-state", PageType::Checks, json!({}), None);
    let null = Some(json!({"steps": null}));
    home.publish_as("c7", "s7-null-steps", PageType::Checks, json!({}), null);

    assert_eq!(
        quiet_pages(&home),
        [
            entry("s1-running", &["c1"], 0),
            entry("s2-pending", &["c2"], 0),
            entry("s5-finished-held", &["c5"], 1),
        ]
    );

    // Settling the last unsettled step takes the session off the list.
    let settled = json!({"steps": {"step.1": {"state": "fail"}}});
    home.store
        .patch_state(&PageId("c1".into()), settled, None)
        .unwrap();
    assert!(quiet_pages(&home).iter().all(|s| s.0 != "s1-running"));
}

#[test]
fn quiet_candidates_leave_out_an_open_run() {
    let home = Home::new();
    home.publish("p1", SESSION_A);
    home.publish("p2", SESSION_B);
    home.message("p1");
    let run = home
        .store
        .open_bare_run(&SessionId(SESSION_A.into()), NOW)
        .unwrap();
    // Only the session with the run is left out, its Held answer included.
    assert_eq!(quiet_pages(&home), [entry(SESSION_B, &["p2"], 0)]);

    home.store
        .close_run(&run, Some(0), ao_core::runs::RunOutcome::Done, NOW + 1)
        .unwrap();
    assert_eq!(
        quiet_pages(&home),
        [entry(SESSION_A, &["p1"], 1), entry(SESSION_B, &["p2"], 0)]
    );
}

#[test]
fn quiet_candidates_mark_a_reference_that_moved_on() {
    let home = Home::new();
    let hook = |session, host_ref, now_ms| {
        hook_with_ref(&home, session, Signal::StopIdle, host_ref, now_ms).unwrap();
    };
    // Whether A, the only page owner, is marked.
    let moved_on = || -> bool {
        let found = quiet(&home, NOW);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id.as_str(), SESSION_A);
        found[0].ref_moved_on
    };
    home.publish("p1", SESSION_A);
    hook(SESSION_A, Some("local_1"), NOW);
    assert!(!moved_on(), "alone");
    hook("session-other", Some("local_2"), NOW + 9);
    assert!(!moved_on(), "a later session with another reference");
    hook(SESSION_B, Some("local_1"), NOW - 1);
    assert!(!moved_on(), "an earlier one with the same reference");
    hook(SESSION_B, None, NOW);
    assert!(!moved_on(), "heard from at the same time");
    hook(SESSION_B, None, NOW + 1);
    assert!(moved_on(), "a later one");
    assert_eq!(
        quiet(&home, NOW)[0].host_ref.as_deref(),
        Some("local_1"),
        "the reference is still given"
    );

    // A session with no hook time was heard from before any that has one,
    // and two without are level.
    let forget = |session: &str| {
        home.raw()
            .execute(
                "UPDATE sessions SET last_hook_ms = NULL WHERE id = ?1",
                [session],
            )
            .unwrap();
    };
    forget(SESSION_A);
    assert!(moved_on(), "only the other has a hook time");
    forget(SESSION_B);
    assert!(!moved_on(), "neither has one");
    hook(SESSION_A, None, NOW + 2);
    assert!(!moved_on(), "only this one has one");
    hook(SESSION_B, None, NOW + 1);
    assert!(!moved_on(), "this one is the later again");

    // No reference never matches no reference.
    home.publish("p2", "session-c");
    hook("session-c", None, NOW);
    hook("session-d", None, NOW + 5);
    let found = quiet(&home, NOW);
    let c = found.iter().find(|s| s.id.as_str() == "session-c").unwrap();
    assert_eq!((c.host_ref.as_deref(), c.ref_moved_on), (None, false));
}

#[test]
fn reference_moves_on_only_within_its_host() {
    let home = Home::new();
    let hook = |from, session, now_ms| {
        let signal = Signal::StopIdle;
        home.hook_from(&host(from), session, signal, Some("local_1"), now_ms);
    };
    home.publish("p1", SESSION_A);
    home.publish("p2", SESSION_B);
    hook(HOST_A, SESSION_A, NOW);
    hook(HOST_B, SESSION_B, NOW + 1);
    let listed = || -> Vec<(String, Option<HostId>, bool)> {
        quiet(&home, NOW + 9)
            .into_iter()
            .map(|s| (s.id.0, s.host, s.ref_moved_on))
            .collect()
    };
    let row = |session: &str, from, moved_on| (session.to_owned(), Some(host(from)), moved_on);
    assert_eq!(
        listed(),
        [row(SESSION_B, HOST_B, false), row(SESSION_A, HOST_A, false)]
    );

    // A later session of the same host takes the reference over, for that
    // host's session alone.
    hook(HOST_A, "session-later", NOW + 2);
    assert_eq!(
        listed(),
        [row(SESSION_B, HOST_B, false), row(SESSION_A, HOST_A, true)]
    );
}

#[test]
fn quiet_candidates_are_newest_first() {
    let mut home = Home::new();
    // Ids and publish order both disagree with the hook times.
    let sessions = [
        ("session-mid", Signal::StopIdle, NOW - 10),
        ("session-new", Signal::Prompt, NOW - 5),
        ("session-old", Signal::Prompt, NOW - STALE_TURN_MS - 1),
    ];
    home.publish("p-hookless", "hookless-session");
    for (session, signal, at) in sessions {
        home.hook(session, signal, false, at);
        home.publish(&format!("p-{session}"), session);
    }
    // A page owner whose row is gone.
    home.publish("p-no-row", "no-row-session");
    home.raw()
        .execute("DELETE FROM sessions WHERE id = 'no-row-session'", [])
        .unwrap();

    let seen = |home: &Home| -> Vec<(String, String, Turn, Option<i64>)> {
        quiet(home, NOW)
            .into_iter()
            .map(|s| (s.id.0, s.label, s.turn, s.last_hook_ms))
            .collect()
    };
    let row = |id: &str, label: &str, turn, at| (id.to_owned(), label.to_owned(), turn, at);
    let old = NOW - STALE_TURN_MS - 1;
    assert_eq!(
        seen(&home),
        [
            row("session-new", "project", Turn::Busy, Some(NOW - 5)),
            row("session-mid", "project", Turn::Idle, Some(NOW - 10)),
            // Its turn was left busy too long ago.
            row("session-old", "project", Turn::Idle, Some(old)),
            row("hookless-session", "project", Turn::Idle, None),
            row("no-row-session", "no-row-s", Turn::Idle, None),
        ]
    );
    // An owner with no row has no host.
    let hosts: Vec<Option<HostId>> = quiet(&home, NOW).into_iter().map(|s| s.host).collect();
    let a = Some(host(HOST_A));
    assert_eq!(hosts, [a.clone(), a.clone(), a.clone(), a, None]);
    // The agent host's label rule applies.
    home.store
        .set_label_rule(Box::new(|_, _| Some("ruled".into())));
    assert_eq!(seen(&home)[0].1, "ruled");

    // A session's pages run oldest first, whatever their ids.
    home.publish("a-later", "session-new");
    home.raw()
        .execute(
            "UPDATE pages SET created_ms = created_ms + 1000 WHERE id = 'a-later'",
            [],
        )
        .unwrap();
    let page = |id: &str| QuietPage {
        id: PageId(id.into()),
        title: "A Page".into(),
    };
    let found = quiet(&home, NOW);
    assert_eq!(found[0].pages, [page("p-session-new"), page("a-later")]);

    // What the socket route sends.
    assert_eq!(
        serde_json::to_value(&found[1]).unwrap(),
        json!({
            "id": "session-mid", "label": "ruled", "turn": "idle", "last_hook_ms": NOW - 10,
            "held": 0, "host": HOST_A, "host_ref": null,
            "pages": [{"id": "p-session-mid", "title": "A Page"}],
            "ref_moved_on": false,
        })
    );
}

/// How long a wake counts as out in these tests.
const OUT_MS: i64 = 120_000;

impl Home {
    fn id(session: &str) -> SessionId {
        SessionId(session.into())
    }

    /// A session of `HOST_A` that owns the page `page`, idle since `now_ms`.
    fn idle_with_page(&self, session: &str, page: &str, now_ms: i64) {
        self.publish(page, session);
        self.hook(session, Signal::StopIdle, false, now_ms);
    }

    /// An answer to `page`, held since `made_ms`.
    fn held_at(&self, page: &str, made_ms: i64) -> String {
        let id = self.message(page).to_string();
        self.raw()
            .execute(
                "UPDATE answers SET made_ms = ?2 WHERE id = ?1",
                (&id, made_ms),
            )
            .unwrap();
        id
    }

    fn set(&self, session: &str, column: &str, value: Option<i64>) {
        let sql = format!("UPDATE sessions SET {column} = ?2 WHERE id = ?1");
        self.raw().execute(&sql, (session, value)).unwrap();
    }

    /// The wake that covered each answer, in the order they arrived.
    fn marks(&self) -> Vec<Option<i64>> {
        let conn = self.raw();
        let mut stmt = conn
            .prepare("SELECT woken_ms FROM answers ORDER BY seq")
            .unwrap();
        let marks = stmt.query_map([], |r| r.get(0)).unwrap();
        marks.collect::<Result<_, _>>().unwrap()
    }

    fn woken_ms(&self, session: &str) -> Option<i64> {
        self.raw()
            .query_row(
                "SELECT woken_ms FROM sessions WHERE id = ?1",
                [session],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn begin(&self, session: &str, now_ms: i64) -> Option<WakeMark> {
        self.store
            .begin_wake(&Self::id(session), OUT_MS, now_ms)
            .unwrap()
    }

    /// The sessions of `HOST_A` that are due a wake.
    fn due(&self) -> Vec<String> {
        let found = self.store.wake_candidates(&[host(HOST_A)]).unwrap();
        found.into_iter().map(|c| c.session.0).collect()
    }
}

#[test]
fn wake_candidates_follow_the_rules() {
    type Change = fn(&Home);
    let cases: [(&str, bool, Change); 11] = [
        ("idle, never woken", true, |_| {}),
        ("busy", false, |h| h.hook("s", Signal::Step, false, NOW)),
        // It reads idle, but one long command may still be running.
        ("busy for 40 minutes", false, |h| {
            h.hook("s", Signal::Step, false, NOW - 2_400_000);
        }),
        ("interrupted", false, |h| {
            h.hook("s", Signal::Interrupt, false, NOW)
        }),
        ("no signal", false, |h| h.set("s", "last_hook_ms", None)),
        ("an open run", false, |h| {
            h.store.open_bare_run(&Home::id("s"), NOW).unwrap();
        }),
        ("nothing held", false, |h| {
            h.raw().execute("DELETE FROM answers", []).unwrap();
        }),
        ("only a Claimed answer", false, |h| {
            assert_eq!(h.store.claim(&Home::id("s"), 8, NOW).unwrap().len(), 1);
        }),
        ("another host", false, |h| {
            h.hook_from(&host(HOST_B), "s", Signal::StopIdle, None, NOW);
        }),
        ("already woken for it", false, |h| {
            assert!(h.begin("s", NOW - 2 * OUT_MS).is_some());
        }),
        ("a newer one", true, |h| {
            assert!(h.begin("s", NOW - 2 * OUT_MS).is_some());
            h.held_at("p", NOW - 4_000);
        }),
    ];
    for (name, due, change) in cases {
        let home = Home::new();
        home.idle_with_page("s", "p", NOW - 10_000);
        home.held_at("p", NOW - 5_000);
        change(&home);
        assert_eq!(!home.due().is_empty(), due, "{name}");
        // The same rules hold when it is recorded, but for the host, which
        // the caller has read from the candidate.
        if name != "another host" {
            assert_eq!(home.begin("s", NOW + OUT_MS).is_some(), due, "{name}");
        }
    }
}

#[test]
fn wake_candidates_say_what_a_wake_needs() {
    let home = Home::new();
    for (session, page, made) in [("late", "p1", NOW - 1_000), ("early", "p2", NOW - 2_000)] {
        home.idle_with_page(session, page, NOW - 10_000);
        home.held_at(page, made);
    }
    hook_with_path(&home, "early", Some("/bin"), NOW - 9_000);
    home.hook("early", Signal::StopIdle, false, NOW - 9_000);
    home.set("early", "woken_ms", Some(NOW - 60_000));
    let of = |hosts: &[&str]| {
        let hosts: Vec<HostId> = hosts.iter().map(|id| host(id)).collect();
        home.store.wake_candidates(&hosts).unwrap()
    };
    let found = of(&[HOST_B, HOST_A]);
    let ids: Vec<&str> = found.iter().map(|c| c.session.as_str()).collect();
    assert_eq!(ids, ["late", "early"], "as their answers arrived");
    assert_eq!(
        found[1],
        WakeCandidate {
            session: Home::id("early"),
            host: host(HOST_A),
            records_dir: CONFIG.into(),
            path_env: Some("/bin".into()),
            last_hook_ms: NOW - 9_000,
            woken_ms: Some(NOW - 60_000),
        }
    );
    assert!(of(&[HOST_B]).is_empty());
    assert!(of(&[]).is_empty());
}

#[test]
fn begin_wake_records_only_when_due() {
    let home = Home::new();
    home.idle_with_page("none", "p1", NOW - 10_000);
    assert_eq!(home.begin("none", NOW), None);
    assert_eq!(home.begin("never-seen", NOW), None);
    assert_eq!(home.woken_ms("none"), None);
    assert!(
        home.store
            .begin_wake(&Home::id("no/id"), OUT_MS, NOW)
            .is_err()
    );

    home.idle_with_page("s", "p2", NOW - 10_000);
    home.held_at("p2", NOW - 5_000);
    let mark = WakeMark {
        at_ms: NOW,
        before: None,
    };
    assert_eq!(home.begin("s", NOW), Some(mark));
    assert_eq!(home.woken_ms("s"), Some(NOW));
    // Never again for that answer, however long it lies there, and also
    // when a hook claimed it and never acked.
    assert_eq!(home.begin("s", NOW + 10 * OUT_MS), None);
    home.store.claim(&Home::id("s"), 8, NOW + 1).unwrap();
    home.store.expire_leases(NOW + 10 * OUT_MS).unwrap();
    assert_eq!(home.store.held_count(&Home::id("s")).unwrap(), 1);
    assert_eq!(home.begin("s", NOW + 10 * OUT_MS), None);

    // A new answer waits until the wake is no longer out.
    home.held_at("p2", NOW + 1);
    assert_eq!(home.begin("s", NOW + OUT_MS - 1), None);
    assert_eq!(home.woken_ms("s"), Some(NOW));
    let later = home.begin("s", NOW + OUT_MS).unwrap();
    assert_eq!((later.at_ms, later.before), (NOW + OUT_MS, Some(NOW)));

    // A signal since ends it sooner; the session's turn has come and gone.
    let at = later.at_ms;
    home.held_at("p2", at + 1);
    home.hook("s", Signal::Prompt, false, at + 2);
    assert_eq!(home.begin("s", at + 3), None, "in its turn");
    home.hook("s", Signal::StopIdle, false, at + 4);
    assert_eq!(home.woken_ms("s"), Some(at), "a signal leaves it alone");
    assert!(home.begin("s", at + 5).is_some());
}

/// The clock steps while answers, signals and wakes are on record, by less
/// than a wake counts as out and by an hour. Each batch still gets one wake,
/// whenever the answers seem to have been made.
#[test]
fn a_clock_that_steps_neither_repeats_nor_loses_a_wake() {
    for step in [-3_600_000, -60_000, 60_000, 3_600_000] {
        // It steps after the answer was made and before the wake.
        let home = Home::new();
        home.idle_with_page("s", "p", NOW - 10_000_000);
        home.held_at("p", NOW);
        let woken = NOW + step;
        let mark = home.begin("s", woken).unwrap();
        assert_eq!(mark.at_ms, woken, "{step}");
        for later in [1, OUT_MS, 3_600_000, 10_000_000] {
            assert_eq!(home.begin("s", woken + later), None, "{step}, {later}");
        }

        // It steps after the wake. The next answer is due, whatever its
        // time, and gets its wake in under twice the time one counts as out.
        let now = woken + step;
        home.held_at("p", now);
        assert_eq!(home.due(), ["s"], "{step}");
        let wait = (0..2 * OUT_MS)
            .step_by(1_000)
            .find(|wait| home.begin("s", now + wait).is_some());
        let expected = match step {
            -60_000 => OUT_MS + 60_000,
            60_000 => OUT_MS - 60_000,
            _ => 0,
        };
        assert_eq!(wait, Some(expected), "{step}");
        assert_eq!(home.begin("s", now + 10_000_000), None, "{step}");
    }
}

/// A hook claims the only answer after the candidates were read.
#[test]
fn begin_wake_sees_a_claim_made_since() {
    let home = Home::new();
    home.idle_with_page("s", "p", NOW - 10_000);
    home.held_at("p", NOW - 5_000);
    assert_eq!(home.due(), ["s"]);
    home.store.claim(&Home::id("s"), 8, NOW).unwrap();
    assert_eq!(home.begin("s", NOW), None);
    assert_eq!(home.woken_ms("s"), None);
}

/// Two connections, as from two services on one home. One transaction holds
/// both the check and the record, so one of the two always loses.
#[test]
fn begin_wake_from_two_threads_records_one() {
    const ROUNDS: usize = 40;
    let home = Home::new();
    for n in 0..ROUNDS {
        home.idle_with_page(&format!("s{n}"), &format!("p{n}"), NOW - 10_000);
        home.held_at(&format!("p{n}"), NOW - 5_000);
    }
    let path = home.dir.path().join("agent-office.sqlite");
    let start = Barrier::new(2);
    let run = |now_ms: i64| {
        let store = Store::open(&path).unwrap();
        let begin = |n: usize| {
            start.wait();
            store.begin_wake(&Home::id(&format!("s{n}")), OUT_MS, now_ms)
        };
        // Unwrapped after the last round, or the other thread would wait
        // for this one for good.
        let marks: Vec<_> = (0..ROUNDS).map(begin).collect();
        marks.into_iter().map(Result::unwrap).collect::<Vec<_>>()
    };
    // Also when the second thinks the first one's wake is long over.
    let (a, b) = thread::scope(|scope| {
        let a = scope.spawn(|| run(NOW));
        let b = scope.spawn(|| run(NOW + 2 * OUT_MS));
        (a.join().unwrap(), b.join().unwrap())
    });
    for n in 0..ROUNDS {
        let marks: Vec<&WakeMark> = [&a[n], &b[n]].into_iter().flatten().collect();
        assert_eq!(marks.len(), 1, "round {n}: {marks:?}");
        assert_eq!(home.woken_ms(&format!("s{n}")), Some(marks[0].at_ms));
    }
}

/// A hook claims an answer and dies. Before its lease ends, a wake goes out
/// for a newer one.
#[test]
fn an_answer_whose_claim_ends_after_a_wake_gets_its_own() {
    let home = Home::new();
    home.idle_with_page("s", "p", NOW - 10_000);
    let older = home.held_at("p", NOW - 5_000);
    assert_eq!(home.store.claim(&Home::id("s"), 8, NOW).unwrap().len(), 1);
    home.held_at("p", NOW + 1);
    assert!(home.begin("s", NOW + 2).is_some(), "for the newer one");
    // The woken turn takes the newer one, and then the older one's lease ends.
    let taken = home.store.claim(&Home::id("s"), 8, NOW + 3).unwrap();
    let taken: Vec<_> = taken.into_iter().map(|c| (c.id, c.token)).collect();
    home.store.ack(&taken).unwrap();
    assert!(home.due().is_empty(), "still claimed");
    home.store.expire_leases(NOW + OUT_MS).unwrap();
    assert_eq!(home.due(), ["s"], "{older}");
    assert!(home.begin("s", NOW + 2 + OUT_MS).is_some());
    // That was its one: when a hook claims it and dies again, no other comes.
    home.store
        .claim(&Home::id("s"), 8, NOW + 3 + OUT_MS)
        .unwrap();
    home.store.expire_leases(NOW + 10 * OUT_MS).unwrap();
    assert_eq!(home.store.held_count(&Home::id("s")).unwrap(), 1);
    assert_eq!(home.begin("s", NOW + 20 * OUT_MS), None);
}

/// The page's answers, one held and one claimed, are older than the new
/// owner's last wake, and the old owner was woken for them.
#[test]
fn a_takeover_makes_the_answers_due_for_the_new_owner() {
    let home = Home::new();
    home.idle_with_page("old", "p", NOW - 10_000);
    home.held_at("p", NOW - 6_000);
    home.held_at("p", NOW - 5_000);
    assert!(home.begin("old", NOW - 4_000).is_some());
    assert_eq!(
        home.store
            .claim(&Home::id("old"), 1, NOW - 3_000)
            .unwrap()
            .len(),
        1
    );
    home.idle_with_page("new", "q", NOW - 10_000);
    home.held_at("q", NOW - 2_000);
    let woken = home.begin("new", NOW).unwrap();
    assert!(home.due().is_empty());

    // The old owner publishing again changes nothing.
    home.publish("p", "old");
    assert!(home.due().is_empty());
    home.publish("p", "new");
    assert_eq!(home.due(), ["new"]);
    // The old owner's wake is no longer this page's.
    let second = home.begin("new", NOW + OUT_MS).unwrap();
    assert_eq!(second.before, Some(woken.at_ms));
    assert!(home.due().is_empty());
    home.store.expire_leases(NOW + 10 * OUT_MS).unwrap();
    assert_eq!(home.due(), ["new"], "the one that was claimed");
}

#[test]
fn cancel_wake_restores_the_earlier_time() {
    let home = Home::new();
    home.idle_with_page("s", "p", NOW - 10_000);
    home.held_at("p", NOW - 5_000);
    let cancel = |mark: &WakeMark| home.store.cancel_wake(&Home::id("s"), mark).unwrap();

    let first = home.begin("s", NOW).unwrap();
    cancel(&first);
    assert_eq!(home.woken_ms("s"), None);
    let first = home.begin("s", NOW + 1).expect("due again");

    // A second wake covers only the newer answer. Taking it back leaves the
    // first one's mark and time.
    let newer = home.held_at("p", NOW + 2);
    let second = home.begin("s", NOW + 1 + OUT_MS).unwrap();
    cancel(&second);
    assert_eq!(home.woken_ms("s"), Some(first.at_ms));
    assert_eq!(home.marks(), [Some(first.at_ms), None], "{newer}");
    assert_eq!(home.due(), ["s"]);

    // Taking the first back after a second has begun: the second's stands.
    let second = home.begin("s", NOW + 1 + OUT_MS).unwrap();
    cancel(&first);
    assert_eq!(home.woken_ms("s"), Some(second.at_ms));
    assert_eq!(home.marks(), [None, Some(second.at_ms)]);

    // Another session's wake at the same moment isn't touched.
    home.idle_with_page("other", "q", NOW - 10_000);
    home.held_at("q", NOW);
    home.begin("other", second.at_ms).unwrap();
    cancel(&second);
    assert_eq!(home.marks(), [None, None, Some(second.at_ms)]);
}

#[test]
fn sessions_holding_lists_held_answers_whatever_the_turn() {
    let home = Home::new();
    for (n, session) in ["busy", "claimed", "woken", "empty", "unheard"]
        .into_iter()
        .enumerate()
    {
        let page = format!("p{n}");
        home.publish(&page, session);
        if session != "empty" {
            home.held_at(&page, NOW);
            home.held_at(&page, NOW);
        }
    }
    home.hook("busy", Signal::Step, false, NOW);
    home.set("woken", "woken_ms", Some(NOW));
    home.store.claim(&Home::id("claimed"), 8, NOW).unwrap();
    home.publish_from(&host(HOST_B), "other", "other");
    home.message("other");
    let of = |hosts: &[HostId]| {
        let found = home.store.sessions_holding(hosts).unwrap();
        found.into_iter().map(|id| id.0).collect::<Vec<_>>()
    };
    assert_eq!(of(&[host(HOST_A)]), ["busy", "unheard", "woken"]);
    assert_eq!(of(&[host(HOST_B)]), ["other"]);
    assert!(of(&[]).is_empty());
}

#[test]
fn waiting_since_is_the_latest_of_three_times() {
    let (old, mid, new) = (NOW - 3_000, NOW - 2_000, NOW - 1_000);
    for (name, held, woken, hook, since) in [
        ("nothing held", None, Some(new), Some(mid), None),
        (
            "the oldest answer",
            Some(new),
            Some(old),
            Some(mid),
            Some(new),
        ),
        ("the last wake", Some(old), Some(new), Some(mid), Some(new)),
        (
            "the last signal",
            Some(old),
            Some(mid),
            Some(new),
            Some(new),
        ),
        ("no wake yet", Some(old), None, Some(mid), Some(mid)),
        ("no signal either", Some(old), None, None, Some(old)),
    ] {
        let home = Home::new();
        home.idle_with_page("s", "p", NOW);
        if let Some(made_ms) = held {
            home.held_at("p", made_ms);
            // A newer answer changes nothing.
            home.held_at("p", NOW + 1);
        }
        home.set("s", "woken_ms", woken);
        home.set("s", "last_hook_ms", hook);
        let [owner] = owners(&home, ["s"]);
        assert_eq!(owner.waiting_since_ms, since, "{name}");
        let wire = serde_json::to_value(&owner).unwrap();
        for field in ["host", "records_dir", "interrupted", "waiting_since_ms"] {
            assert!(wire.get(field).is_none(), "{name}: {field}");
        }
    }

    // A Claimed answer isn't waiting; the mark and the host are the row's.
    let home = Home::new();
    home.publish("p", "s");
    home.message("p");
    home.store.claim(&Home::id("s"), 8, NOW).unwrap();
    home.hook_from(&host(HOST_B), "s", Signal::Interrupt, None, NOW);
    let [owner] = owners(&home, ["s"]);
    assert_eq!(owner.waiting_since_ms, None);
    assert!(owner.interrupted);
    assert_eq!(owner.host, Some(host(HOST_B)));
    assert_eq!(owner.records_dir.as_deref(), Some(Path::new(CONFIG)));
}
