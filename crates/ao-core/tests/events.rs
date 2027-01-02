use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use ao_core::answers::{LEASE_MS, SubmitInput};
use ao_core::events::{EVENT_BUFFER, Envelope, Event};
use ao_core::model::{
    AnswerId, AnswerKind, AnswerStatus, ClaimToken, DeleteBy, HostId, PageId, PageType, SessionId,
};
use ao_core::replies::ReplyInput;
use ao_core::{Error, PublishInput, Store};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::TryRecvError;

const SESSION_A: &str = "session-a";
const SESSION_B: &str = "session-b";
/// The clock the lease tests run on.
const NOW: i64 = 1_000_000_000;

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

    fn publish(&self, page: &str, session: &str) -> Result<u32, Error> {
        self.store
            .publish(input(page, PageType::Options, session))
            .map(|p| p.version)
    }

    fn submit(&self, page: &str, version: u32) -> AnswerId {
        self.store
            .submit_answer(SubmitInput {
                page: pid(page),
                version,
                kind: AnswerKind::Message,
                client_id: ulid::Ulid::generate().to_string(),
                data: json!({"text": "hello"}),
                anchor: None,
                made_by_person: true,
            })
            .unwrap()
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.path().join("agent-office.sqlite")
}

fn pid(s: &str) -> PageId {
    PageId(s.into())
}

fn sid(s: &str) -> SessionId {
    SessionId(s.into())
}

fn options_data() -> Value {
    json!({"questions": [{"id": "q", "title": "Q", "options": [{"id": "a", "name": "A"}]}]})
}

fn input(page: &str, page_type: PageType, session: &str) -> PublishInput {
    PublishInput {
        id: pid(page),
        page_type,
        title: "A Page".into(),
        data: options_data(),
        state: None,
        create_only: false,
        unattended_requested: false,
        session: sid(session),
        folder: PathBuf::from("/work/project"),
        records_dir: PathBuf::from("/work/config"),
        host: HostId::parse("host-a").unwrap(),
    }
}

/// Every envelope waiting on the receiver; panics on lag.
fn drain(rx: &mut Receiver<Envelope>) -> Vec<Envelope> {
    let mut out = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(env) => out.push(env),
            Err(TryRecvError::Empty) => return out,
            Err(e) => panic!("unexpected receive error: {e:?}"),
        }
    }
}

fn events(rx: &mut Receiver<Envelope>) -> Vec<Event> {
    drain(rx).into_iter().map(|e| e.event).collect()
}

fn answer_changed(answer: AnswerId, page: &str, session: &str, status: AnswerStatus) -> Event {
    Event::AnswerChanged {
        answer,
        page: pid(page),
        session: sid(session),
        status,
    }
}

fn page_changed(page: &str, version: u32, revision: u64, session: &str) -> Event {
    Event::PageChanged {
        page: pid(page),
        version,
        revision,
        session: sid(session),
    }
}

#[test]
fn publish_emits_page_changed_after_commit() {
    let home = Home::new();
    let mut rx = home.store.subscribe();
    let raw = home.raw();
    // The subscriber checks, on another connection, that the page is
    // already committed when its event arrives.
    let watcher = thread::spawn(move || {
        let env = rx.blocking_recv().unwrap();
        let version: Option<u32> = raw
            .query_row(
                "SELECT current_version FROM pages WHERE id = 'p'",
                [],
                |r| r.get(0),
            )
            .ok();
        (env, version)
    });
    home.publish("p", SESSION_A).unwrap();
    let (env, committed_version) = watcher.join().unwrap();
    assert_eq!(env.event, page_changed("p", 1, 1, SESSION_A));
    assert_eq!(env.seq, 1);
    assert_eq!(committed_version, Some(1));
}

#[test]
fn failed_publish_emits_nothing() {
    let home = Home::new();
    home.publish("p", SESSION_A).unwrap();
    let mut rx = home.store.subscribe();
    let before = home.store.position();

    let mut create_only = input("p", PageType::Options, SESSION_A);
    create_only.create_only = true;
    assert!(matches!(
        home.store.publish(create_only),
        Err(Error::Exists)
    ));

    let wrong_type = input("p", PageType::Checks, SESSION_A);
    assert!(matches!(
        home.store.publish(PublishInput {
            data: json!({}),
            ..wrong_type
        }),
        Err(Error::TypeChangeRefused { .. })
    ));

    // A take-over refused inside the transaction (open run) rolls back.
    home.raw()
        .execute(
            "INSERT INTO runs (id, session_id, started_ms, answer_ids_json)
             VALUES ('r1', ?1, 1, '[]')",
            params![SESSION_A],
        )
        .unwrap();
    assert!(matches!(home.publish("p", SESSION_B), Err(Error::RunOpen)));

    assert!(drain(&mut rx).is_empty());
    assert_eq!(home.store.position(), before);
}

#[test]
fn submit_claim_ack_emit_answer_changed_with_session() {
    let home = Home::new();
    let v = home.publish("p", SESSION_A).unwrap();
    let mut rx = home.store.subscribe();

    let id = home.submit("p", v);
    assert_eq!(
        events(&mut rx),
        [answer_changed(id, "p", SESSION_A, AnswerStatus::Held)]
    );

    let claimed = home.store.claim(&sid(SESSION_A), 8, NOW).unwrap();
    assert_eq!(
        events(&mut rx),
        [answer_changed(id, "p", SESSION_A, AnswerStatus::Claimed)]
    );

    let items = [(id, claimed[0].token.clone())];
    home.store.ack(&items).unwrap();
    assert_eq!(
        events(&mut rx),
        [answer_changed(id, "p", SESSION_A, AnswerStatus::Taken)]
    );

    // A repeat ack changes nothing, so it sends nothing.
    home.store.ack(&items).unwrap();
    assert!(drain(&mut rx).is_empty());
}

#[test]
fn release_and_set_aside_emit_while_renew_and_no_ops_do_not() {
    let home = Home::new();
    let v = home.publish("p", SESSION_A).unwrap();
    let client_id = "retry-me".to_string();
    let submit = || {
        home.store
            .submit_answer(SubmitInput {
                page: pid("p"),
                version: v,
                kind: AnswerKind::Message,
                client_id: client_id.clone(),
                data: json!({"text": "hi"}),
                anchor: None,
                made_by_person: true,
            })
            .unwrap()
    };
    let id = submit();
    let mut rx = home.store.subscribe();

    // An identical resubmit returns the same id and changes nothing.
    assert_eq!(submit(), id);
    assert!(drain(&mut rx).is_empty());

    let token = home.store.claim(&sid(SESSION_A), 1, NOW).unwrap()[0]
        .token
        .clone();
    drain(&mut rx);
    // Renew only extends the lease; the status stays Claimed.
    home.store.renew(&[(id, token.clone())], NOW + 1).unwrap();
    // A refused item changes nothing.
    let foreign = ClaimToken("00000000000000000000000000000000".into());
    home.store.release(&[(id, foreign)]).unwrap();
    assert!(drain(&mut rx).is_empty());

    home.store.release(&[(id, token)]).unwrap();
    assert_eq!(
        events(&mut rx),
        [answer_changed(id, "p", SESSION_A, AnswerStatus::Held)]
    );

    home.store.set_aside(&[id], "stale", NOW).unwrap();
    assert_eq!(
        events(&mut rx),
        [answer_changed(id, "p", SESSION_A, AnswerStatus::SetAside)]
    );
    home.store.set_aside(&[id], "stale", NOW).unwrap();
    assert!(drain(&mut rx).is_empty());
}

#[test]
fn lease_expiry_emits_answer_changed() {
    let home = Home::new();
    let v = home.publish("p", SESSION_A).unwrap();
    let first = home.submit("p", v);
    let second = home.submit("p", v);
    home.store.claim(&sid(SESSION_A), 8, NOW).unwrap();
    let mut rx = home.store.subscribe();

    assert_eq!(home.store.expire_leases(NOW + LEASE_MS - 1).unwrap(), 0);
    assert!(drain(&mut rx).is_empty());

    assert_eq!(home.store.expire_leases(NOW + LEASE_MS).unwrap(), 2);
    assert_eq!(
        events(&mut rx),
        [
            answer_changed(first, "p", SESSION_A, AnswerStatus::Held),
            answer_changed(second, "p", SESSION_A, AnswerStatus::Held),
        ]
    );
}

#[test]
fn takeover_emits_answer_changed_with_new_session() {
    let home = Home::new();
    let v = home.publish("p", SESSION_A).unwrap();
    let to_ack = home.submit("p", v);
    let to_expire = home.submit("p", v);
    let held = [home.submit("p", v), home.submit("p", v)];
    let claimed = home.store.claim(&sid(SESSION_A), 2, NOW).unwrap();
    assert_eq!(
        claimed.iter().map(|c| c.id).collect::<Vec<_>>(),
        [to_ack, to_expire]
    );
    let mut rx = home.store.subscribe();

    // Only the answers held at take-over are repointed now.
    assert_eq!(home.publish("p", SESSION_B).unwrap(), 2);
    assert_eq!(
        events(&mut rx),
        [
            page_changed("p", 2, 1, SESSION_B),
            answer_changed(held[0], "p", SESSION_B, AnswerStatus::Held),
            answer_changed(held[1], "p", SESSION_B, AnswerStatus::Held),
        ]
    );

    // The old session's claims send their events later, under the page's
    // new owner.
    home.store
        .ack(&[(to_ack, claimed[0].token.clone())])
        .unwrap();
    assert_eq!(
        events(&mut rx),
        [answer_changed(to_ack, "p", SESSION_B, AnswerStatus::Taken)]
    );
    home.store.expire_leases(NOW + LEASE_MS).unwrap();
    assert_eq!(
        events(&mut rx),
        [answer_changed(
            to_expire,
            "p",
            SESSION_B,
            AnswerStatus::Held
        )]
    );

    // A republish by the owner repoints nothing.
    home.publish("p", SESSION_B).unwrap();
    assert_eq!(events(&mut rx), [page_changed("p", 3, 1, SESSION_B)]);
}

#[test]
fn patch_state_emits_page_changed_with_new_revision() {
    let home = Home::new();
    home.publish("p", SESSION_A).unwrap();
    let mut rx = home.store.subscribe();
    let revision = home
        .store
        .patch_state(&pid("p"), json!({"status": "working"}), None)
        .unwrap();
    assert_eq!(revision, 2);
    assert_eq!(events(&mut rx), [page_changed("p", 1, 2, SESSION_A)]);

    // A refused patch sends nothing.
    assert!(
        home.store
            .patch_state(&pid("p"), json!({"status": "x"}), Some(1))
            .is_err()
    );
    assert!(drain(&mut rx).is_empty());

    // A republish that reopens the round carries the bumped revision.
    home.store
        .patch_state(&pid("p"), json!({"closed": true}), None)
        .unwrap();
    drain(&mut rx);
    home.publish("p", SESSION_A).unwrap();
    assert_eq!(events(&mut rx), [page_changed("p", 2, 4, SESSION_A)]);
}

#[test]
fn seq_strictly_increases() {
    let home = Home::new();
    let mut rx = home.store.subscribe();
    let (boot, start) = home.store.position();
    assert_eq!(start, 0);

    for i in 0..20 {
        let page = format!("p{}", i % 4);
        let v = home.publish(&page, SESSION_A).unwrap();
        home.submit(&page, v);
        home.store
            .patch_state(&pid(&page), json!({"status": format!("s{i}")}), None)
            .unwrap();
    }
    home.store.claim(&sid(SESSION_A), 100, NOW).unwrap();

    let got = drain(&mut rx);
    assert_eq!(got.len(), 20 * 3 + 20);
    for (i, env) in got.iter().enumerate() {
        assert_eq!(env.boot, boot);
        assert_eq!(env.seq, i as u64 + 1);
    }
    assert_eq!(home.store.position(), (boot, got.len() as u64));
}

#[test]
fn listening_changed_takes_the_next_seq() {
    let home = Home::new();
    let mut rx = home.store.subscribe();
    let (boot, _) = home.store.position();
    // Sent by a clone of the bus, from outside any store call.
    let bus = home.store.bus().clone();

    home.publish("p", SESSION_A).unwrap();
    bus.listening_changed(sid(SESSION_B));
    assert_eq!(home.store.position(), (boot, 2));
    home.publish("p", SESSION_A).unwrap();

    let got: Vec<_> = drain(&mut rx)
        .into_iter()
        .map(|env| (env.boot, env.seq, env.event))
        .collect();
    assert_eq!(
        got,
        [
            (boot, 1, page_changed("p", 1, 1, SESSION_A)),
            (
                boot,
                2,
                Event::ListeningChanged {
                    session: sid(SESSION_B),
                }
            ),
            (boot, 3, page_changed("p", 2, 1, SESSION_A)),
        ]
    );
}

#[test]
fn snapshot_position_plus_events_has_no_gap() {
    let home = Home::new();
    let dir = home.dir;
    let store = Arc::new(Mutex::new(home.store));
    let (started_tx, started_rx) = mpsc::channel();

    let writer = {
        let store = Arc::clone(&store);
        thread::spawn(move || {
            for i in 0..400 {
                let page = format!("p{}", i % 7);
                let store = store.lock().unwrap();
                if i >= 7 && i % 3 == 2 {
                    store
                        .patch_state(&pid(&page), json!({"status": format!("s{i}")}), None)
                        .unwrap();
                } else {
                    let session = if i % 5 == 0 { SESSION_B } else { SESSION_A };
                    store
                        .publish(input(&page, PageType::Options, session))
                        .unwrap();
                }
                drop(store);
                if i == 50 {
                    started_tx.send(()).unwrap();
                }
                thread::yield_now();
            }
        })
    };

    // Subscribe first, then read the snapshot, while the writer keeps going.
    started_rx.recv().unwrap();
    let mut rx = store.lock().unwrap().subscribe();
    let snapshot = store.lock().unwrap().snapshot().unwrap();
    writer.join().unwrap();

    let mut view: BTreeMap<PageId, (u32, u64, SessionId)> = snapshot
        .pages
        .iter()
        .map(|p| (p.id.clone(), (p.version, p.revision, p.session.clone())))
        .collect();
    let mut next = snapshot.seq + 1;
    for env in drain(&mut rx) {
        assert_eq!(env.boot, snapshot.boot);
        if env.seq <= snapshot.seq {
            continue;
        }
        assert_eq!(env.seq, next, "gap in the event stream");
        next += 1;
        if let Event::PageChanged {
            page,
            version,
            revision,
            session,
        } = env.event
        {
            view.insert(page, (version, revision, session));
        }
    }

    let store = store.lock().unwrap();
    assert_eq!(store.position(), (snapshot.boot, next - 1));
    let truth: BTreeMap<PageId, (u32, u64, SessionId)> = store
        .pages()
        .unwrap()
        .into_iter()
        .map(|p| (p.id, (p.version, p.revision, p.session)))
        .collect();
    assert_eq!(view, truth);
    drop(dir);
}

#[test]
fn page_carries_boot_and_seq() {
    let home = Home::new();
    home.publish("p", SESSION_A).unwrap();
    let (boot, seq) = home.store.position();
    let page = home.store.page(&pid("p")).unwrap();
    assert_eq!((page.boot, page.seq), (boot, 1));
    assert_eq!(seq, 1);

    home.store
        .patch_state(&pid("p"), json!({"status": "x"}), None)
        .unwrap();
    let page = home.store.page(&pid("p")).unwrap();
    assert_eq!((page.boot, page.seq), (boot, 2));
    assert_eq!(page.revision, 2);

    let snapshot = home.store.snapshot().unwrap();
    assert_eq!((snapshot.boot, snapshot.seq), (boot, 2));
    assert_eq!(snapshot.pages, home.store.pages().unwrap());
}

#[test]
fn reopened_store_has_new_boot_and_seq_from_1() {
    let dir = TempDir::new().unwrap();
    let first_boot = {
        let store = Store::open(&db_path(&dir)).unwrap();
        store
            .publish(input("p", PageType::Options, SESSION_A))
            .unwrap();
        store
            .publish(input("q", PageType::Options, SESSION_A))
            .unwrap();
        assert_eq!(store.position().1, 2);
        store.position().0
    };

    let store = Store::open(&db_path(&dir)).unwrap();
    let (boot, seq) = store.position();
    assert_ne!(boot, first_boot);
    assert_eq!(seq, 0);
    let mut rx = store.subscribe();
    store
        .publish(input("p", PageType::Options, SESSION_A))
        .unwrap();
    let got = drain(&mut rx);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].boot, got[0].seq), (boot, 1));
}

#[test]
fn lagging_receiver_sees_lag_and_resync_carries_position() {
    let home = Home::new();
    home.publish("p", SESSION_A).unwrap();
    let mut rx = home.store.subscribe();
    for i in 0..=EVENT_BUFFER {
        home.store
            .patch_state(&pid("p"), json!({"status": format!("s{i}")}), None)
            .unwrap();
    }
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Lagged(_))));

    let resync = home.store.bus().resync();
    assert_eq!(resync.event, Event::Resync);
    assert_eq!((resync.boot, resync.seq), home.store.position());
}

#[test]
fn envelope_wire_format_is_snake_case() {
    let home = Home::new();
    let mut rx = home.store.subscribe();
    home.publish("p", SESSION_A).unwrap();
    let env = drain(&mut rx).remove(0);
    let wire = serde_json::to_value(&env).unwrap();
    assert_eq!(
        wire["event"],
        json!({"type": "page_changed", "page": "p", "version": 1, "revision": 1,
               "session": SESSION_A})
    );
    assert_eq!(wire["seq"], 1);
    let back: Envelope = serde_json::from_value(wire).unwrap();
    assert_eq!(back, env);
    assert_eq!(
        serde_json::to_value(Event::Resync).unwrap(),
        json!({"type": "resync"})
    );
    let listening = Event::ListeningChanged {
        session: sid(SESSION_A),
    };
    let wire = json!({"type": "listening_changed", "session": SESSION_A});
    assert_eq!(serde_json::to_value(&listening).unwrap(), wire);
    assert_eq!(serde_json::from_value::<Event>(wire).unwrap(), listening);
}

#[test]
fn delete_emits_page_deleted_after_commit() {
    let home = Home::new();
    for _ in 0..3 {
        home.publish("p", SESSION_A).unwrap();
    }
    let answer = home.submit("p", 3);
    let claims: Vec<(AnswerId, ClaimToken)> = home
        .store
        .claim(&sid(SESSION_A), 10, NOW)
        .unwrap()
        .into_iter()
        .map(|c| (c.id, c.token))
        .collect();
    assert_eq!(claims[0].0, answer);
    home.store.ack(&claims).unwrap();

    let mut rx = home.store.subscribe();
    let raw = home.raw();
    // The subscriber checks, on another connection, that the delete is
    // already committed when its event arrives.
    let watcher = thread::spawn(move || {
        let env = rx.blocking_recv().unwrap();
        let rows: i64 = raw
            .query_row(
                "SELECT (SELECT count(*) FROM pages WHERE id = 'p')
                      + (SELECT count(*) FROM answers WHERE page_id = 'p')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        (env, rows, rx)
    });
    home.store
        .delete_page(
            &pid("p"),
            DeleteBy::Session {
                session: sid(SESSION_A),
                force: false,
            },
        )
        .unwrap();
    let (env, rows, mut rx) = watcher.join().unwrap();
    let want = Event::PageDeleted {
        page: pid("p"),
        version: 3,
        session: sid(SESSION_A),
    };
    assert_eq!(env.event, want);
    assert_eq!(rows, 0);
    // Exactly one event: none for the answer that went with the page.
    assert!(drain(&mut rx).is_empty());
    assert_eq!(home.store.position().1, env.seq);

    assert_eq!(
        serde_json::to_value(&want).unwrap(),
        json!({"type": "page_deleted", "page": "p", "version": 3, "session": SESSION_A})
    );
}

/// Runs `action` while a watcher waits for the next envelope; once it
/// arrives, the watcher reads `sql` (one integer) on another connection, so
/// the value shows what was committed when the event was sent.
fn event_then_read(home: &Home, sql: &'static str, action: impl FnOnce()) -> (Event, i64) {
    let mut rx = home.store.subscribe();
    let raw = home.raw();
    let watcher = thread::spawn(move || {
        let env = rx.blocking_recv().unwrap();
        let value: i64 = raw.query_row(sql, [], |r| r.get(0)).unwrap();
        (env.event, value)
    });
    action();
    watcher.join().unwrap()
}

#[test]
fn run_and_setting_changes_emit_events() {
    use ao_core::runs::{RunLimits, RunOutcome};

    let home = Home::new();
    home.store
        .record_signal(
            &sid(SESSION_A),
            &HostId::parse("host-a").unwrap(),
            std::path::Path::new("/work/project"),
            std::path::Path::new("/work/config"),
            ao_core::Signal::Start,
            false,
            None,
            None,
            None,
            1,
        )
        .unwrap();
    let mut requested = input("p", PageType::Options, SESSION_A);
    requested.unattended_requested = true;
    home.store.publish(requested).unwrap();

    // The setting: one event per real change, after its commit.
    let (event, on) = event_then_read(
        &home,
        "SELECT is_on FROM unattended_setting WHERE id = 1",
        || {
            home.store.set_unattended(true, 10).unwrap();
        },
    );
    assert_eq!(event, Event::SettingChanged { unattended: true });
    assert_eq!(on, 1);
    let answer = home.submit("p", 1);

    // Opening a run: RunChanged first, then each claimed answer.
    let mut rx = home.store.subscribe();
    let limits = RunLimits {
        max_answers: 8,
        max_open: 2,
        gap_ms: 300_000,
    };
    let (event, open) = event_then_read(
        &home,
        "SELECT count(*) FROM runs WHERE ended_ms IS NULL",
        || {
            home.store.open_run(&sid(SESSION_A), limits, NOW).unwrap();
        },
    );
    let run = home
        .store
        .open_run_for(&sid(SESSION_A))
        .unwrap()
        .unwrap()
        .run;
    assert_eq!(
        event,
        Event::RunChanged {
            session: sid(SESSION_A),
            run: run.0.clone(),
            open: true,
        }
    );
    assert_eq!(open, 1);
    assert_eq!(
        events(&mut rx),
        [
            Event::RunChanged {
                session: sid(SESSION_A),
                run: run.0.clone(),
                open: true,
            },
            answer_changed(answer, "p", SESSION_A, AnswerStatus::Claimed),
        ]
    );

    // Closing it.
    let (event, open) = event_then_read(
        &home,
        "SELECT count(*) FROM runs WHERE ended_ms IS NULL",
        || {
            home.store
                .close_run(&run, Some(0), RunOutcome::Done, NOW + 1)
                .unwrap();
        },
    );
    let closed = Event::RunChanged {
        session: sid(SESSION_A),
        run: run.0.clone(),
        open: false,
    };
    assert_eq!(event, closed);
    assert_eq!(open, 0);

    // Closing runs at startup sends one event per run it closed.
    let bare = home.store.open_bare_run(&sid(SESSION_B), NOW).unwrap();
    let mut rx = home.store.subscribe();
    assert_eq!(home.store.close_open_runs(NOW + 2).unwrap(), 1);
    assert_eq!(
        events(&mut rx),
        [Event::RunChanged {
            session: sid(SESSION_B),
            run: bare.0.clone(),
            open: false,
        }]
    );

    assert_eq!(
        serde_json::to_value(&closed).unwrap(),
        json!({"type": "run_changed", "session": SESSION_A, "run": run.0, "open": false})
    );
    assert_eq!(
        serde_json::to_value(Event::SettingChanged { unattended: true }).unwrap(),
        json!({"type": "setting_changed", "unattended": true})
    );
}

#[test]
fn ask_on_pages_setting_starts_off_and_changes_once() {
    let home = Home::new();
    let stored = || -> (i64, i64) {
        home.raw()
            .query_row(
                "SELECT is_on, changed_ms FROM settings WHERE name = 'ask_on_pages'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    let mut rx = home.store.subscribe();
    assert!(!home.store.ask_on_pages().unwrap());
    // Already off: nothing changes.
    assert!(!home.store.set_ask_on_pages(false, 5).unwrap());
    assert_eq!(stored(), (0, 0));

    assert!(home.store.set_ask_on_pages(true, 10).unwrap());
    // Already on: nothing changes, not even the change time.
    assert!(home.store.set_ask_on_pages(true, 20).unwrap());
    assert!(home.store.ask_on_pages().unwrap());
    assert_eq!(stored(), (1, 10));
    assert_eq!(events(&mut rx), [Event::AskOnPagesChanged { on: true }]);
    // The other setting is its own.
    assert!(!home.store.unattended_setting().unwrap().on);
}

#[test]
fn ask_on_pages_change_emits_after_commit() {
    let home = Home::new();
    for (on, now_ms) in [(true, 10), (false, 20)] {
        let (event, stored) = event_then_read(
            &home,
            "SELECT is_on * 100 + changed_ms FROM settings WHERE name = 'ask_on_pages'",
            || {
                home.store.set_ask_on_pages(on, now_ms).unwrap();
            },
        );
        assert_eq!(event, Event::AskOnPagesChanged { on });
        assert_eq!(stored, i64::from(on) * 100 + now_ms);
    }
    assert_eq!(
        serde_json::to_value(Event::AskOnPagesChanged { on: true }).unwrap(),
        json!({"type": "ask_on_pages_changed", "on": true})
    );
}

// ---------------------------------------------------------------------------
// Session and pin events

fn hook(home: &Home, signal: ao_core::Signal, keep_turn: bool, now_ms: i64) {
    home.store
        .record_signal(
            &sid(SESSION_A),
            &HostId::parse("host-a").unwrap(),
            std::path::Path::new("/work/project"),
            std::path::Path::new("/work/config"),
            signal,
            keep_turn,
            None,
            None,
            None,
            now_ms,
        )
        .unwrap();
}

/// The start of a 5-minute refresh window (a multiple of 300 000 ms).
const WINDOW_START: i64 = 1_000_200_000;

fn session_changed(turn: ao_core::Turn) -> Event {
    Event::SessionChanged {
        session: sid(SESSION_A),
        turn,
    }
}

#[test]
fn turn_change_emits_session_changed_once() {
    use ao_core::{Signal, Turn};

    let home = Home::new();
    let mut rx = home.store.subscribe();
    // Each watcher reads, on another connection, whether the turn its event
    // reports is already committed.
    let (event, committed) = event_then_read(
        &home,
        "SELECT count(*) FROM sessions WHERE id = 'session-a' AND turn = 'busy'",
        || hook(&home, Signal::Prompt, false, NOW),
    );
    assert_eq!((event, committed), (session_changed(Turn::Busy), 1));
    for n in 1..=3 {
        hook(&home, Signal::Step, false, NOW + n);
    }
    let (event, committed) = event_then_read(
        &home,
        "SELECT count(*) FROM sessions
          WHERE id = 'session-a' AND turn = 'idle' AND last_hook_ms = 1000000004",
        || hook(&home, Signal::StopIdle, false, NOW + 4),
    );
    assert_eq!((event, committed), (session_changed(Turn::Idle), 1));

    assert_eq!(
        events(&mut rx),
        [session_changed(Turn::Busy), session_changed(Turn::Idle)]
    );
    assert_eq!(
        serde_json::to_value(session_changed(Turn::Busy)).unwrap(),
        json!({"type": "session_changed", "session": SESSION_A, "turn": "busy"})
    );
}

#[test]
fn busy_hook_refreshes_after_five_minutes() {
    use ao_core::{Signal, Turn};

    const MIN: i64 = 60_000;
    let home = Home::new();
    // The turn starts at the start of a 5-minute window.
    let t0 = WINDOW_START;
    hook(&home, Signal::Prompt, false, t0);
    let mut rx = home.store.subscribe();

    hook(&home, Signal::Step, false, t0 + 4 * MIN);
    assert_eq!(events(&mut rx), []);
    hook(&home, Signal::Step, false, t0 + 10 * MIN);
    assert_eq!(events(&mut rx), [session_changed(Turn::Busy)]);

    // Still in the window of the refresh just sent.
    hook(&home, Signal::Step, false, t0 + 11 * MIN);
    assert_eq!(events(&mut rx), []);
    // A start that keeps the turn only refreshes.
    hook(&home, Signal::Start, true, t0 + 12 * MIN);
    assert_eq!(events(&mut rx), []);
    hook(&home, Signal::Start, true, t0 + 16 * MIN);
    assert_eq!(events(&mut rx), [session_changed(Turn::Busy)]);
    // An idle session refreshes nothing.
    hook(&home, Signal::StopIdle, false, t0 + 17 * MIN);
    assert_eq!(events(&mut rx), [session_changed(Turn::Idle)]);
    hook(&home, Signal::StopIdle, false, t0 + 40 * MIN);
    assert_eq!(events(&mut rx), []);
}

#[test]
fn busy_hooks_seconds_apart_refresh_each_window() {
    use ao_core::sessions::TURN_REFRESH_MS;
    use ao_core::{Signal, Turn};

    let home = Home::new();
    let t0 = WINDOW_START;
    let mut rx = home.store.subscribe();
    hook(&home, Signal::Prompt, false, t0);
    assert_eq!(events(&mut rx), [session_changed(Turn::Busy)]);

    // A tool call every 30 s for 12 minutes: a refresh at the first hook of
    // each window crossed (5 and 10 minutes in), and nothing else.
    let mut refreshed_at = Vec::new();
    for n in 1..=24 {
        let at = t0 + n * 30_000;
        hook(&home, Signal::Step, false, at);
        let sent = events(&mut rx);
        match sent.as_slice() {
            [] => {}
            [event] if *event == session_changed(Turn::Busy) => refreshed_at.push(at - t0),
            other => panic!("{other:?} at {at}"),
        }
    }
    assert_eq!(refreshed_at, [TURN_REFRESH_MS, 2 * TURN_REFRESH_MS]);
}

#[test]
fn busy_hook_after_stale_turn_emits_session_changed() {
    use ao_core::sessions::STALE_TURN_MS;
    use ao_core::{Signal, Turn};

    let home = Home::new();
    hook(&home, Signal::Step, false, NOW);
    let mut rx = home.store.subscribe();
    hook(&home, Signal::Step, false, NOW + STALE_TURN_MS + 1);
    assert_eq!(events(&mut rx), [session_changed(Turn::Busy)]);
}

/// The stale turn already read idle, but was stored as busy, so only this
/// stop makes the session one the service may wake.
#[test]
fn idle_hook_after_stale_turn_emits_session_changed() {
    use ao_core::sessions::STALE_TURN_MS;
    use ao_core::{Signal, Turn};

    let home = Home::new();
    hook(&home, Signal::Step, false, NOW);
    let mut rx = home.store.subscribe();
    let late = NOW + STALE_TURN_MS + 1;
    hook(&home, Signal::StopIdle, false, late);
    assert_eq!(events(&mut rx), [session_changed(Turn::Idle)]);
    hook(&home, Signal::StopIdle, false, late + 1);
    assert_eq!(events(&mut rx), [], "nothing changed");
}

#[test]
fn interrupt_of_an_idle_turn_emits_session_changed() {
    use ao_core::{Signal, Turn};

    let home = Home::new();
    hook(&home, Signal::StopIdle, false, NOW);
    let mut rx = home.store.subscribe();
    hook(&home, Signal::Interrupt, true, NOW + 1);
    assert_eq!(events(&mut rx), [], "a helper agent's leaves the mark");
    hook(&home, Signal::Interrupt, false, NOW + 2);
    assert_eq!(events(&mut rx), [session_changed(Turn::Idle)]);
    hook(&home, Signal::Interrupt, false, NOW + 3);
    assert_eq!(events(&mut rx), [], "marked already");
}

#[test]
fn start_after_an_interrupt_emits_session_changed() {
    use ao_core::{Signal, Turn};

    let home = Home::new();
    hook(&home, Signal::Prompt, false, NOW);
    hook(&home, Signal::Interrupt, false, NOW + 1);
    let mut rx = home.store.subscribe();
    hook(&home, Signal::Start, false, NOW + 2);
    assert_eq!(events(&mut rx), [session_changed(Turn::Idle)]);
    hook(&home, Signal::Start, false, NOW + 3);
    assert_eq!(events(&mut rx), [], "nothing changed");
}

#[test]
fn pin_change_emits_page_pinned() {
    let home = Home::new();
    home.publish("p", SESSION_A).unwrap();
    let mut rx = home.store.subscribe();
    let sql = "SELECT pinned_ms IS NOT NULL FROM pages WHERE id = 'p'";
    let pinned = |on: bool| Event::PagePinned {
        page: pid("p"),
        pinned: on,
    };

    let (event, committed) = event_then_read(&home, sql, || {
        home.store.set_pinned(&pid("p"), true).unwrap();
    });
    assert_eq!((event, committed), (pinned(true), 1));
    let (event, committed) = event_then_read(&home, sql, || {
        home.store.set_pinned(&pid("p"), false).unwrap();
    });
    assert_eq!((event, committed), (pinned(false), 0));

    assert_eq!(events(&mut rx), [pinned(true), pinned(false)]);
    assert_eq!(
        serde_json::to_value(pinned(true)).unwrap(),
        json!({"type": "page_pinned", "page": "p", "pinned": true})
    );
}

#[test]
fn reply_emits_reply_added_after_commit() {
    let home = Home::new();
    home.publish("p", SESSION_A).unwrap();
    let message = home.submit("p", 1);
    let reply = |client_id: &str, text: &str| {
        home.store.reply(ReplyInput {
            page: pid("p"),
            session: sid(SESSION_A),
            to: message.to_string(),
            client_id: client_id.into(),
            text: text.into(),
        })
    };

    let mut rx = home.store.subscribe();
    let raw = home.raw();
    // The subscriber checks, on another connection, that the reply is
    // already committed when its event arrives.
    let watcher = thread::spawn(move || {
        let env = rx.blocking_recv().unwrap();
        let rows: i64 = raw
            .query_row("SELECT count(*) FROM replies", [], |r| r.get(0))
            .unwrap();
        (env, rows, rx)
    });
    let replied = reply("c1", "Done.").unwrap();
    let (env, rows, mut rx) = watcher.join().unwrap();
    let want = Event::ReplyAdded {
        reply: replied.id,
        page: pid("p"),
        thread: message,
        session: sid(SESSION_A),
    };
    assert_eq!(env.event, want);
    assert_eq!(rows, 1);

    // A resend and a refusal send nothing.
    assert_eq!(reply("c1", "Done.").unwrap(), replied);
    assert!(reply("c2", " ").is_err());
    assert!(drain(&mut rx).is_empty());
    assert_eq!(home.store.position().1, env.seq);

    assert_eq!(
        serde_json::to_value(&want).unwrap(),
        json!({"type": "reply_added", "reply": replied.id.to_string(), "page": "p",
               "thread": message.to_string(), "session": SESSION_A})
    );
    let back: Event = serde_json::from_value(serde_json::to_value(&want).unwrap()).unwrap();
    assert_eq!(back, want);
}
