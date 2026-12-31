use std::path::PathBuf;
use std::thread;

use ao_core::answers::SubmitInput;
use ao_core::events::{Envelope, Event};
use ao_core::model::{AnswerKind, HostId, PageId, PageType, SessionId};
use ao_core::updates::{
    CheckOutcome, Installing, LastError, LastInstall, LatestRelease, UpdateChannel, UpdateMode,
};
use ao_core::{PublishInput, Store};
use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::TryRecvError;

struct Home {
    dir: TempDir,
    store: Store,
}

impl Home {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let store = Store::open(&db_path(&dir)).unwrap();
        Self { dir, store }
    }

    /// A second connection: it sees only committed rows.
    fn raw(&self) -> Connection {
        ao_core::open(&db_path(&self.dir)).unwrap()
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.path().join("agent-office.sqlite")
}

/// Every event waiting on the receiver; panics on lag.
fn events(rx: &mut Receiver<Envelope>) -> Vec<Event> {
    let mut out = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(env) => out.push(env.event),
            Err(TryRecvError::Empty) => return out,
            Err(e) => panic!("unexpected receive error: {e:?}"),
        }
    }
}

/// Runs `action`, then waits for the first event it sends and reads `sql`
/// on a second connection as soon as that event arrives, so the value read
/// shows whether the write had committed before the event went out.
fn event_then_read<T: rusqlite::types::FromSql + Send + 'static>(
    home: &Home,
    sql: &'static str,
    action: impl FnOnce(),
) -> (Event, T) {
    let mut rx = home.store.subscribe();
    let raw = home.raw();
    let watcher = thread::spawn(move || {
        let env = rx.blocking_recv().unwrap();
        let value: T = raw.query_row(sql, [], |r| r.get(0)).unwrap();
        (env.event, value)
    });
    action();
    watcher.join().unwrap()
}

fn release(version: &str) -> LatestRelease {
    LatestRelease {
        version: version.into(),
        tag: format!("v{version}"),
        url: format!("https://github.com/owner/repo/releases/tag/v{version}"),
    }
}

#[test]
fn update_setting_defaults_follow_build() {
    let home = Home::new();

    let pre = home.store.update_setting(true).unwrap();
    assert_eq!(pre.mode, UpdateMode::Notify);
    assert_eq!(pre.channel, UpdateChannel::Prerelease);
    assert!(!pre.channel_picked);

    let stable = home.store.update_setting(false).unwrap();
    assert_eq!(stable.mode, UpdateMode::Notify);
    assert_eq!(stable.channel, UpdateChannel::Stable);
    assert!(!stable.channel_picked);

    // Once picked, the channel no longer follows the build.
    let picked = home
        .store
        .set_update_setting(None, Some(UpdateChannel::Stable), 5, true)
        .unwrap();
    assert_eq!(picked.channel, UpdateChannel::Stable);
    assert!(picked.channel_picked);
    assert_eq!(picked.changed_ms, 5);
    assert_eq!(
        home.store.update_setting(true).unwrap().channel,
        UpdateChannel::Stable
    );

    // The wire names are snake_case.
    assert_eq!(
        serde_json::to_value(UpdateMode::Auto).unwrap(),
        json!("auto")
    );
    assert_eq!(
        serde_json::to_value(UpdateChannel::Prerelease).unwrap(),
        json!("prerelease")
    );
}

#[test]
fn set_update_mode_sends_event_once() {
    let home = Home::new();
    let mut rx = home.store.subscribe();

    let (event, mode): (Event, String) = event_then_read(
        &home,
        "SELECT mode FROM update_setting WHERE id = 1",
        || {
            home.store
                .set_update_setting(Some(UpdateMode::Auto), None, 10, false)
                .unwrap();
        },
    );
    assert_eq!(event, Event::UpdateChanged);
    assert_eq!(mode, "auto");

    let again = home
        .store
        .set_update_setting(Some(UpdateMode::Auto), None, 20, false)
        .unwrap();
    assert_eq!(again.mode, UpdateMode::Auto);
    assert_eq!(again.changed_ms, 10, "a repeat set changes nothing");
    assert_eq!(events(&mut rx), [Event::UpdateChanged]);

    // Neither does setting nothing at all.
    home.store
        .set_update_setting(None, None, 30, false)
        .unwrap();
    assert_eq!(events(&mut rx), []);

    // On the wire the event has no fields.
    assert_eq!(
        serde_json::to_value(Event::UpdateChanged).unwrap(),
        json!({"type": "update_changed"})
    );
}

#[test]
fn channel_change_clears_latest() {
    let home = Home::new();
    let s = &home.store;
    s.record_check(CheckOutcome::Found(release("0.2.0-pre.4")), 1)
        .unwrap();
    s.set_notified_version("0.2.0-pre.4").unwrap();
    // Picking the channel the build already follows changes nothing found.
    s.set_update_setting(None, Some(UpdateChannel::Prerelease), 2, true)
        .unwrap();
    assert_eq!(
        s.update_state().unwrap().latest.unwrap().version,
        "0.2.0-pre.4"
    );
    // A real change drops what the old channel found, in the same write.
    let mut rx = s.subscribe();
    s.set_update_setting(None, Some(UpdateChannel::Stable), 3, true)
        .unwrap();
    assert_eq!(events(&mut rx), vec![Event::UpdateChanged]);
    let state = s.update_state().unwrap();
    assert_eq!(state.latest, None);
    assert_eq!(state.last_check_ms, Some(1));
    assert_eq!(state.notified_version.as_deref(), Some("0.2.0-pre.4"));
    // A mode change alone keeps what was found.
    s.record_check(CheckOutcome::Found(release("0.2.0")), 4)
        .unwrap();
    s.set_update_setting(Some(UpdateMode::Off), None, 5, true)
        .unwrap();
    assert_eq!(s.update_state().unwrap().latest.unwrap().version, "0.2.0");
}

#[test]
fn skipped_versions_round_trip() {
    let home = Home::new();
    assert!(home.store.update_state().unwrap().skipped.is_empty());

    home.store.add_skipped_version("0.2.0-pre.4").unwrap();
    let state = home.store.add_skipped_version("0.2.0").unwrap();
    assert_eq!(state.skipped, ["0.2.0-pre.4", "0.2.0"]);
    assert_eq!(
        home.store.update_state().unwrap().skipped,
        ["0.2.0-pre.4", "0.2.0"]
    );

    // Adding one already listed changes nothing and sends nothing.
    let mut rx = home.store.subscribe();
    let state = home.store.add_skipped_version("0.2.0").unwrap();
    assert_eq!(state.skipped, ["0.2.0-pre.4", "0.2.0"]);
    assert_eq!(events(&mut rx), []);
}

#[test]
fn update_changes_emit_events_after_commit() {
    let home = Home::new();
    let mut rx = home.store.subscribe();

    // The mode changes: one event, after its commit.
    let (event, mode): (Event, String) = event_then_read(
        &home,
        "SELECT mode FROM update_setting WHERE id = 1",
        || {
            home.store
                .set_update_setting(Some(UpdateMode::Off), None, 10, true)
                .unwrap();
        },
    );
    assert_eq!((event, mode.as_str()), (Event::UpdateChanged, "off"));

    // A check records a new release: one event, after its commit.
    let (event, latest): (Event, Option<String>) = event_then_read(
        &home,
        "SELECT latest_version FROM update_state WHERE id = 1",
        || {
            home.store
                .record_check(CheckOutcome::Found(release("0.2.0-pre.4")), 100)
                .unwrap();
        },
    );
    assert_eq!(event, Event::UpdateChanged);
    assert_eq!(latest.as_deref(), Some("0.2.0-pre.4"));
    assert_eq!(
        events(&mut rx),
        [Event::UpdateChanged, Event::UpdateChanged]
    );

    let state = home.store.update_state().unwrap();
    assert_eq!(state.last_check_ms, Some(100));
    assert_eq!(state.latest, Some(release("0.2.0-pre.4")));
    assert_eq!(state.last_error, None);

    // A failed check keeps what was last found.
    let failed = LastError {
        code: "fetch_failed".into(),
        detail: "HTTP 503".into(),
    };
    let state = home
        .store
        .record_check(CheckOutcome::Failed(failed.clone()), 200)
        .unwrap();
    assert_eq!(state.last_error, Some(failed));
    assert_eq!(state.latest, Some(release("0.2.0-pre.4")));
    assert_eq!(state.last_check_ms, Some(200));
    // Nothing on the channel clears both.
    let state = home
        .store
        .record_check(CheckOutcome::NoRelease, 300)
        .unwrap();
    assert_eq!((state.latest, state.last_error), (None, None));
    assert_eq!(
        events(&mut rx),
        [Event::UpdateChanged, Event::UpdateChanged]
    );

    // Setting `installing` is one event; ending the install clears it and
    // records `last_install` in one write, so one event.
    let installing = Installing {
        to: "0.2.0-pre.4".into(),
        started_ms: 400,
    };
    let state = home.store.start_install(installing.clone()).unwrap();
    assert_eq!(state.installing, Some(installing));
    let outcome = LastInstall {
        from: "0.1.0".into(),
        to: Some("0.2.0-pre.4".into()),
        outcome: "signature_mismatch".into(),
        ms: 500,
    };
    let (event, installing_json): (Event, Option<String>) = event_then_read(
        &home,
        "SELECT installing_json FROM update_state WHERE id = 1",
        || {
            home.store.finish_install(outcome.clone()).unwrap();
        },
    );
    assert_eq!((event, installing_json), (Event::UpdateChanged, None));
    let state = home.store.update_state().unwrap();
    assert_eq!(state.installing, None);
    assert_eq!(state.last_install, Some(outcome));
    assert_eq!(
        events(&mut rx),
        [Event::UpdateChanged, Event::UpdateChanged]
    );

    // An automatic install whose swap didn't take ends and sets its
    // version aside in one write: one event.
    home.store
        .start_install(Installing {
            to: "0.2.0-pre.5".into(),
            started_ms: 600,
        })
        .unwrap();
    let failed = LastInstall {
        from: "0.1.0".into(),
        to: Some("0.2.0-pre.5".into()),
        outcome: "swap_failed".into(),
        ms: 700,
    };
    let state = home
        .store
        .finish_install_setting_aside(failed.clone(), "0.2.0-pre.5")
        .unwrap();
    assert_eq!(state.installing, None);
    assert_eq!(state.last_install, Some(failed));
    assert!(state.skipped.contains(&"0.2.0-pre.5".to_owned()));
    assert_eq!(
        events(&mut rx),
        [Event::UpdateChanged, Event::UpdateChanged]
    );

    // Clearing `installing` when it isn't set, or noting a version already
    // noted, changes nothing and sends nothing.
    home.store.clear_installing().unwrap();
    home.store.set_notified_version("0.2.0-pre.4").unwrap();
    home.store.set_notified_version("0.2.0-pre.4").unwrap();
    assert_eq!(
        home.store
            .update_state()
            .unwrap()
            .notified_version
            .as_deref(),
        Some("0.2.0-pre.4")
    );
    assert_eq!(events(&mut rx), [Event::UpdateChanged]);

    // A write of the update state that rolls back sends nothing. The
    // trigger fails before emit; the commit-then-send ordering itself is
    // covered by `committed_transaction_sends_after_commit` in store.rs.
    let raw = home.raw();
    raw.execute_batch(
        "CREATE TRIGGER refuse BEFORE UPDATE ON update_state \
         BEGIN SELECT RAISE(ABORT, 'refused'); END;",
    )
    .unwrap();
    assert!(
        home.store
            .record_check(CheckOutcome::Found(release("0.2.0-pre.5")), 600)
            .is_err()
    );
    assert_eq!(events(&mut rx), []);
    raw.execute_batch("DROP TRIGGER refuse").unwrap();
    assert_eq!(home.store.update_state().unwrap().latest, None);
}

#[test]
fn last_person_answer_ms_ignores_agent_answers() {
    let home = Home::new();
    assert_eq!(home.store.last_person_answer_ms().unwrap(), None);

    home.store
        .publish(PublishInput {
            id: PageId("p".into()),
            page_type: PageType::Options,
            title: "A Page".into(),
            data: json!({"questions": [{"id": "q", "title": "Q",
                                        "options": [{"id": "a", "name": "A"}]}]}),
            state: None,
            create_only: false,
            unattended_requested: false,
            session: SessionId("session-a".into()),
            folder: PathBuf::from("/work/project"),
            records_dir: PathBuf::from("/work/config"),
            host: HostId::parse("host-a").unwrap(),
        })
        .unwrap();
    let submit = |client: &str, person: bool| {
        home.store
            .submit_answer(SubmitInput {
                page: PageId("p".into()),
                version: 1,
                kind: AnswerKind::Message,
                client_id: client.into(),
                data: json!({"text": "hello"}),
                anchor: None,
                made_by_person: person,
            })
            .unwrap()
    };
    let person = submit("c-person", true);
    let earlier = submit("c-earlier", true);
    let agent = submit("c-agent", false);
    let raw = home.raw();
    let set_made = |id: String, ms: i64| {
        raw.execute(
            "UPDATE answers SET made_ms = ?1 WHERE id = ?2",
            rusqlite::params![ms, id],
        )
        .unwrap();
    };
    set_made(person.to_string(), 1000);
    set_made(earlier.to_string(), 500);
    set_made(agent.to_string(), 2000);

    assert_eq!(home.store.last_person_answer_ms().unwrap(), Some(1000));
}

#[test]
fn vacuum_into_writes_a_consistent_copy() {
    let home = Home::new();
    home.store
        .publish(PublishInput {
            id: PageId("p".into()),
            page_type: PageType::Options,
            title: "Kept".into(),
            data: json!({"questions": [{"id": "q", "title": "Q",
                                        "options": [{"id": "a", "name": "A"}]}]}),
            state: None,
            create_only: false,
            unattended_requested: false,
            session: SessionId("session-a".into()),
            folder: PathBuf::from("/work/project"),
            records_dir: PathBuf::from("/work/config"),
            host: HostId::parse("host-a").unwrap(),
        })
        .unwrap();

    let copies = TempDir::new().unwrap();
    let copy = copies.path().join("check").join("agent-office.sqlite");
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    home.store.vacuum_into(&copy).unwrap();

    let conn = Connection::open(&copy).unwrap();
    let version: u32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, ao_core::db::SCHEMA_VERSION);
    let title: String = conn
        .query_row("SELECT title FROM pages WHERE id = 'p'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(title, "Kept");
    drop(conn);
    // The copy opens through the store's own opener too, with nothing to
    // migrate.
    drop(Store::open(&copy).unwrap());

    // The store goes on working after the copy.
    assert_eq!(home.store.pages().unwrap().len(), 1);
}
