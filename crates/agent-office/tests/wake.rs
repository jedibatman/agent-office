//! The wake loop against a real service, with the fake `codex` from
//! `tests/fixtures/fake-codex.sh` in place of the real one (through the
//! `AGENT_OFFICE_WAKE_FOLDER` test hook), in a home of its own.
//!
//! Every service here has test hooks on, so without that variable no wake
//! runs at all. Each test ends what the fake started, pass or fail.
//!
//! That no wake ran is told by another session: the loop wakes sessions in
//! the order their answers came, so once a session answered later has been
//! woken, an earlier one that was due would have been too (see
//! [`Rig::looks`]).
//!
//! Debug builds only: a release build ignores test hooks, and its loop would
//! look for the real `codex`.

#![cfg(debug_assertions)]

mod common;

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use common::hooks::{cmd_in, spawn_with, status_of};
use common::{Events, Service, db, short_tmp, user_home, wait_exit};
use fs4::fs_std::FileExt;
use serde_json::{Value, json};
use tempfile::TempDir;

const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-codex.sh");
const SESSION: &str = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";
const OTHER: &str = "01a2cdd4-eeee-7ee2-90a2-804879aea801";
const MESSAGE: &str = "agent-office: answers are waiting for this session. If none came with this \
                       message, run `agent-office take --host codex` and act on each.";
/// Longest a test waits for something that should happen at once.
const SOON: Duration = Duration::from_secs(20);
/// The timer never comes during a test, so only an event or the start leads
/// the loop to a session.
const NO_TIMER: (&str, &str) = ("AGENT_OFFICE_WAKE_RECHECK_MS", "3600000");

/// A service that wakes through the fake, with short times but for how long
/// a wake counts as out, and a records folder with no session open.
struct Rig {
    svc: Service,
    tmp: TempDir,
    /// The lock each open session holds.
    open: Vec<(String, File)>,
    controls: usize,
}

impl Rig {
    fn new(more: &[(&str, &str)]) -> Self {
        let rig = Self::without_codex(Some("bin"), more);
        put_codex(&rig.tmp.path().join("bin"));
        rig
    }

    /// Wakes look for `codex` in `folder` of the temporary folder, which is
    /// empty; with none given, nowhere.
    fn without_codex(folder: Option<&str>, more: &[(&str, &str)]) -> Self {
        let tmp = short_tmp();
        fs::create_dir(tmp.path().join("fake")).unwrap();
        let fake = tmp.path().join("fake");
        let mut envs = vec![
            ("AGENT_OFFICE_TEST_HOOKS", "1"),
            ("AGENT_OFFICE_WAKE_SETTLE_MS", "50"),
            ("AGENT_OFFICE_WAKE_RECHECK_MS", "200"),
            ("AO_FAKE_DIR", fake.to_str().unwrap()),
        ];
        let folder = folder.map(|folder| tmp.path().join(folder));
        envs.extend((folder.as_ref()).map(|f| ("AGENT_OFFICE_WAKE_FOLDER", f.to_str().unwrap())));
        envs.extend_from_slice(more);
        let mut svc = Service::new(&envs);
        // In the home, where a wake runs.
        fs::create_dir_all(user_home(&svc.home).join(".codex/thread-writer-locks")).unwrap();
        svc.launch();
        Self {
            svc,
            tmp,
            open: Vec::new(),
            controls: 0,
        }
    }

    fn records(&self) -> PathBuf {
        user_home(&self.svc.home).join(".codex")
    }

    fn fake(&self, name: &str) -> PathBuf {
        self.tmp.path().join("fake").join(name)
    }

    fn fake_text(&self, name: &str) -> String {
        fs::read_to_string(self.fake(name)).unwrap_or_default()
    }

    /// What the fake does, a line for each call; the last line goes on.
    fn mode(&self, mode: &str) {
        fs::write(self.fake("mode"), mode).unwrap();
    }

    /// The `PATH` every session here reports: one that names a folder of its
    /// own first.
    fn path(&self) -> String {
        format!(
            "{}:/usr/bin:/bin",
            self.tmp.path().join("reported").display()
        )
    }

    /// Records a lifecycle signal of a Codex session.
    fn signal(&self, session: &str, signal: &str) {
        self.signal_from(session, signal, &self.records());
    }

    /// As [`Self::signal`], naming these records.
    fn signal_from(&self, session: &str, signal: &str, records: &Path) {
        let reply = self.svc.post(
            "/signals",
            &json!({"session": session, "host": "codex", "folder": "/work/project",
                    "records_dir": records, "signal": signal, "path": self.path()}),
        );
        assert_eq!(reply.status, 204, "{}", reply.body);
    }

    /// Opens the session, as Codex does: takes the lock of its records.
    fn open(&mut self, session: &str) {
        self.open_in(session, &self.records());
    }

    /// Holds the lock of an open session in these records.
    fn open_in(&mut self, session: &str, records: &Path) {
        let locks = records.join("thread-writer-locks");
        fs::create_dir_all(&locks).unwrap();
        let lock = File::create(locks.join(format!("{session}.lock"))).unwrap();
        // The service may be looking at the lock right now, which takes it
        // for a moment on Linux.
        wait_for("the session's lock", || {
            FileExt::try_lock_exclusive(&lock).unwrap().then_some(())
        });
        self.open.push((session.to_owned(), lock));
    }

    /// Publishes a page named after the session, titled `title`.
    fn publish(&self, session: &str, title: &str) {
        self.publish_from(session, title, &self.records());
    }

    /// As [`Self::publish`], naming these records.
    fn publish_from(&self, session: &str, title: &str, records: &Path) {
        let reply = self.svc.post(
            "/pages",
            &json!({"id": session, "page_type": "checks", "title": title, "data": {},
                    "session": session, "host": "codex", "folder": "/work/project",
                    "records_dir": records}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    /// An open session with a page, whose turn has ended.
    fn idle(&mut self, session: &str) {
        self.open(session);
        self.signal(session, "stop_idle");
        self.publish(session, "A Page");
    }

    /// An answer on the session's page; returns its id.
    fn answer(&self, session: &str) -> String {
        let client_id = format!("c{}", self.answers());
        self.svc.message(session, &client_id)
    }

    fn answers(&self) -> i64 {
        db(&self.svc.home)
            .query_row("SELECT count(*) FROM answers", [], |r| r.get(0))
            .unwrap()
    }

    /// How often the session was woken.
    fn wakes(&self, session: &str) -> usize {
        let calls = self.fake_text("calls");
        calls.lines().filter(|line| *line == session).count()
    }

    fn wait_woken(&self, session: &str, times: usize) {
        wait_for(&format!("wake {times} of {session}"), || {
            (self.wakes(session) >= times).then_some(())
        });
        assert_eq!(self.wakes(session), times);
    }

    /// Returns once the loop has looked at every session whose answer is
    /// held by now: it answers a session of its own and waits for its wake.
    fn looks(&mut self) {
        self.controls += 1;
        let session = format!("01a2cdd4-0000-7000-8000-{:012}", self.controls);
        self.idle(&session);
        self.answer(&session);
        self.wait_woken(&session, 1);
    }

    /// Waits until the service logs `code` for the session.
    fn wait_logged(&self, session: &str, code: &str) {
        wait_for(&format!("{code} for {session}"), || {
            let log = self.svc.log();
            log.lines()
                .any(|line| line.contains(session) && line.contains(code))
                .then_some(())
        });
    }

    /// Stops the service as launchd does for an update, and expects a clean
    /// exit.
    fn terminate(&mut self) {
        let status = self.svc.terminate(SOON);
        assert_eq!(status.code(), Some(0), "{}", self.svc.log());
    }

    /// Whether any process the fake started still runs.
    fn fake_runs(&self) -> bool {
        self.fake_text("pids").lines().any(|pid| {
            // SAFETY: signal 0 only checks that the pid exists.
            unsafe { libc::kill(pid.parse().unwrap(), 0) == 0 }
        })
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        // The service first, so it starts nothing more.
        self.svc.stop();
        for pid in self.fake_text("pids").lines() {
            if let Some(pid) = pid.parse().ok().filter(|pid| *pid > 1) {
                // SAFETY: kill has no memory preconditions; the pid is the
                // fake's or its child's.
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
        }
    }
}

fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + SOON;
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// A `codex` that a wake would find and run, in `dir`.
fn put_codex(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    fs::copy(FAKE, dir.join("codex")).unwrap();
    fs::set_permissions(dir.join("codex"), fs::Permissions::from_mode(0o755)).unwrap();
}

/// A program an agent planted: run, it leaves a `<name>.ran` beside itself.
fn plant(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "#!/bin/sh\n: > \"$0.ran\"\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn planted_ran(path: &Path) -> bool {
    PathBuf::from(format!("{}.ran", path.display())).exists()
}

/// A command in an agent's sandbox can reach the socket and send a signal
/// for any session. Were the `PATH` in it used, the service would run that
/// agent's program outside the sandbox.
#[test]
fn wake_never_runs_a_program_from_a_reported_path() {
    let mut rig = Rig::new(&[]);
    let planted = rig.tmp.path().join("reported/codex");
    plant(&planted);
    rig.idle(SESSION);
    rig.answer(SESSION);
    wait_for("a wake", || {
        (planted_ran(&planted) || rig.wakes(SESSION) == 1).then_some(())
    });
    assert!(
        !planted_ran(&planted),
        "the service ran the planted program"
    );
    rig.looks();
    assert!(!planted_ran(&planted));
    assert_eq!(rig.wakes(SESSION), 1);
}

/// The other way in: Codex's own settings can name a program, and it takes
/// them from the folder that `CODEX_HOME` names.
#[test]
fn wake_never_uses_a_reported_codex_home() {
    let mut rig = Rig::new(&[]);
    let planted = rig.tmp.path().join("planted");
    plant(&planted.join("sign-in"));
    rig.idle(SESSION);
    // An agent signals for that session, naming a folder of its own, in
    // which the session looks open. A page it publishes carries the folder
    // as well.
    rig.open_in(SESSION, &planted);
    rig.publish_from(SESSION, "A Page", &planted);
    rig.signal_from(SESSION, "stop_idle", &planted);
    rig.answer(SESSION);
    wait_for("a look at the session", || {
        let held_back = rig.svc.log().contains("other_codex_home");
        (held_back || planted_ran(&planted.join("sign-in"))).then_some(())
    });
    rig.looks();
    assert!(
        !planted_ran(&planted.join("sign-in")),
        "the service ran the planted program"
    );
    assert_eq!(rig.wakes(SESSION), 0);
    // The session's own next signal puts it right.
    rig.signal(SESSION, "stop_idle");
    rig.wait_woken(SESSION, 1);
}

/// What keeps every test in this repository away from the real `codex`: a
/// service with test hooks on looks only in the folder it was given.
#[test]
fn no_wake_folder_runs_no_codex() {
    let mut rig = Rig::without_codex(None, &[]);
    // Where a wake would look first.
    put_codex(&user_home(&rig.svc.home).join(".local/bin"));
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_logged(SESSION, "no_program");
    // Nor at the next looks: another session is held back the same way.
    rig.idle(OTHER);
    rig.answer(OTHER);
    rig.wait_logged(OTHER, "no_program");
    assert_eq!(rig.fake_text("calls"), "");
    assert_eq!(rig.fake_text("pids"), "", "the fake was started");
    assert_eq!(status_of(&rig.svc, &id), "held");
}

#[test]
fn held_answer_wakes_an_idle_open_session() {
    let mut rig = Rig::new(&[NO_TIMER]);
    rig.idle(SESSION);
    let answered = Instant::now();
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    assert!(answered.elapsed() < Duration::from_secs(5));
    let argv = ["queue", "--thread", SESSION, "--message", MESSAGE];
    assert_eq!(rig.fake_text("1.argv").lines().collect::<Vec<_>>(), argv);
    // A wake claims nothing.
    assert_eq!(status_of(&rig.svc, &id), "held");
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
}

#[test]
fn answer_after_stops_claim_is_woken() {
    let mut rig = Rig::new(&[NO_TIMER]);
    rig.idle(SESSION);
    rig.signal(SESSION, "prompt");
    // The Stop hook finds nothing, and the answer comes before it says so.
    let claimed = rig
        .svc
        .post("/answers/claim", &json!({"session": SESSION, "max": 8}));
    assert_eq!(claimed.body["answers"], json!([]));
    rig.answer(SESSION);
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 0);
    rig.signal(SESSION, "stop_idle");
    rig.wait_woken(SESSION, 1);
}

#[test]
fn busy_session_is_never_woken() {
    let mut rig = Rig::new(&[]);
    for (session, minutes) in [(SESSION, 1), (OTHER, 40)] {
        rig.idle(session);
        rig.signal(session, "step");
        let changed = db(&rig.svc.home).execute(
            "UPDATE sessions SET last_hook_ms = last_hook_ms - ?2 WHERE id = ?1",
            (session, minutes * 60_000),
        );
        assert_eq!(changed.unwrap(), 1);
        rig.answer(session);
    }
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 0);
    assert_eq!(rig.wakes(OTHER), 0);
}

#[test]
fn interrupted_session_is_not_woken() {
    let mut rig = Rig::new(&[]);
    rig.idle(SESSION);
    rig.signal(SESSION, "prompt");
    rig.signal(SESSION, "interrupt");
    rig.answer(SESSION);
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 0);
    // Its next turn takes the answer, and ends with a new one held.
    rig.signal(SESSION, "prompt");
    let claimed = rig
        .svc
        .post("/answers/claim", &json!({"session": SESSION, "max": 8}));
    assert_eq!(claimed.body["answers"].as_array().unwrap().len(), 1);
    rig.answer(SESSION);
    rig.signal(SESSION, "stop_idle");
    rig.wait_woken(SESSION, 1);
}

#[test]
fn closed_session_is_woken_once_opened() {
    let mut rig = Rig::new(&[]);
    rig.signal(SESSION, "stop_idle");
    rig.publish(SESSION, "A Page");
    rig.answer(SESSION);
    rig.wait_logged(SESSION, "closed");
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 0);
    // Nothing tells the service that it opens.
    rig.open(SESSION);
    rig.wait_woken(SESSION, 1);
}

/// With no lock folder nothing says whether the session is open.
#[test]
fn session_without_records_is_not_woken() {
    let rig = Rig::new(&[]);
    fs::remove_dir(rig.records().join("thread-writer-locks")).unwrap();
    rig.signal(SESSION, "stop_idle");
    rig.publish(SESSION, "A Page");
    rig.answer(SESSION);
    rig.wait_logged(SESSION, "no_session_records");
    assert_eq!(rig.wakes(SESSION), 0);
}

#[test]
fn answers_in_a_row_share_one_wake() {
    let mut rig = Rig::new(&[]);
    rig.idle(SESSION);
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    rig.answer(SESSION);
    rig.wait_logged(SESSION, "wake_out");
    rig.answer(SESSION);
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
}

#[test]
fn answers_left_after_a_wake_are_not_woken_again() {
    let mut rig = Rig::new(&[]);
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    rig.signal(SESSION, "prompt");
    rig.signal(SESSION, "stop_idle");
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
    assert_eq!(status_of(&rig.svc, &id), "held");
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 2);
}

#[test]
fn restart_does_not_repeat_a_wake() {
    let mut rig = Rig::new(&[]);
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    rig.svc.restart();
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
    assert_eq!(status_of(&rig.svc, &id), "held");
}

/// The time each of the session's answers was covered by a wake.
fn marks(rig: &Rig, session: &str) -> Vec<Option<i64>> {
    let db = db(&rig.svc.home);
    let mut stmt = db
        .prepare("SELECT woken_ms FROM answers WHERE page_id = ?1 ORDER BY seq")
        .unwrap();
    let rows = stmt.query_map([session], |r| r.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

#[test]
fn a_new_answer_after_two_minutes_wakes_again() {
    const OUT: i64 = 1_500;
    let mut rig = Rig::new(&[("AGENT_OFFICE_WAKE_OUT_MS", "1500")]);
    rig.idle(SESSION);
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    rig.answer(SESSION);
    rig.wait_logged(SESSION, "wake_out");
    rig.wait_woken(SESSION, 2);
    let marks = marks(&rig, SESSION);
    let [Some(first), Some(second)] = marks[..] else {
        panic!("not both woken: {marks:?}");
    };
    assert!(second - first >= OUT, "{} ms apart", second - first);
}

#[test]
fn wake_carries_no_answer_text() {
    let mut rig = Rig::new(&[]);
    rig.open(SESSION);
    rig.signal(SESSION, "stop_idle");
    let reply = rig.svc.post(
        "/pages",
        &json!({"id": "marmalade-page", "page_type": "checks", "title": "Quince Title",
                "data": {}, "session": SESSION, "host": "codex",
                "folder": "/work/damson-folder", "records_dir": rig.records()}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = rig.svc.post(
        "/answers",
        &json!({"page": "marmalade-page", "version": 1, "kind": "message", "client_id": "c1",
                "data": {"text": "medlar words"}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let answer = reply.body["id"].as_str().unwrap();
    rig.wait_woken(SESSION, 1);
    rig.wait_logged(SESSION, "woken");
    let argv = rig.fake_text("1.argv");
    assert_eq!(argv.lines().last(), Some(MESSAGE));
    for given in [argv, rig.fake_text("1.vars"), rig.svc.log()] {
        for word in ["marmalade", "Quince", "damson", "medlar", answer] {
            assert!(!given.contains(word), "{word} in: {given}");
        }
    }
}

#[test]
fn wake_runs_in_the_home_folder_with_a_fixed_path() {
    // As in a service started by hand inside a session of both hosts.
    let mut rig = Rig::new(&[
        ("CODEX_SESSION_ID", OTHER),
        ("CODEX_THREAD_ID", OTHER),
        ("CLAUDE_CODE_SESSION_ID", "session-a"),
        ("CODEX_HOME", "/elsewhere"),
    ]);
    rig.idle(SESSION);
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    let home = user_home(&rig.svc.home).canonicalize().unwrap();
    assert_eq!(Path::new(rig.fake_text("1.cwd").trim()), home);
    let vars = rig.fake_text("1.vars");
    let value = |name: &str| {
        let start = format!("{name}=");
        vars.lines().find_map(|line| line.strip_prefix(&start))
    };
    let fixed = format!(
        "{}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
        user_home(&rig.svc.home).display()
    );
    assert_eq!(value("PATH"), Some(fixed.as_str()));
    for name in [
        "CODEX_HOME",
        "CODEX_SESSION_ID",
        "CODEX_THREAD_ID",
        "CLAUDE_CODE_SESSION_ID",
    ] {
        assert_eq!(value(name), None, "{name}");
    }
    assert_eq!(rig.fake_text("1.stdin"), "");
}

/// What the command prints could hold anything, so the log never gets it.
#[test]
fn wake_output_is_thrown_away() {
    let mut rig = Rig::new(&[]);
    rig.idle(SESSION);
    rig.answer(SESSION);
    // The fake prints before it notes the call, and the log line comes after
    // the command's end.
    rig.wait_woken(SESSION, 1);
    rig.wait_logged(SESSION, "session woken");
    let log = rig.svc.log();
    for word in ["fake-says-out", "fake-says-err"] {
        assert!(!log.contains(word), "{word} in: {log}");
    }
}

#[test]
fn hanging_wake_is_killed_and_not_retried() {
    let mut rig = Rig::new(&[("AGENT_OFFICE_WAKE_LIMIT_MS", "500")]);
    rig.mode("hang\nok");
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    assert_eq!(rig.fake_text("pids").lines().count(), 2);
    rig.wait_logged(SESSION, "wake_timeout");
    wait_for("the command and its child to go", || {
        (!rig.fake_runs()).then_some(())
    });
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
    assert_eq!(status_of(&rig.svc, &id), "held");
}

#[test]
fn failed_wake_is_retried_up_to_three_times() {
    let mut rig = Rig::new(&[]);
    rig.mode("exit1\nok");
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 2);
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 2);
    assert_eq!(status_of(&rig.svc, &id), "held");

    let mut rig = Rig::new(&[]);
    rig.mode("exit1\nexit1\nexit1\nok");
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 3);
    // Longer than a retry waits.
    thread::sleep(Duration::from_millis(400));
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 3);
    assert_eq!(status_of(&rig.svc, &id), "held");
}

#[test]
fn missing_program_holds_the_wake_back() {
    let mut rig = Rig::without_codex(Some("empty"), &[]);
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_logged(SESSION, "no_program");
    // Pages and answers go on, and nothing was recorded.
    assert_eq!(rig.svc.get("/pages").status, 200);
    let claimed = rig
        .svc
        .post("/answers/claim", &json!({"session": SESSION, "max": 8}));
    assert_eq!(claimed.body["answers"][0]["id"], id.as_str());
    assert_eq!(marks(&rig, SESSION), [None]);
}

// ---- What the owner reads ----

/// A paired browser that looks at [`SESSION`]'s page.
struct Browser {
    cookie: String,
    events: Events,
}

impl Browser {
    fn new(rig: &Rig) -> Self {
        let cookie = rig.svc.pair_browser();
        let port = rig.svc.info()["port"].as_u64().unwrap() as u16;
        let events = Events::open_tcp(port, &cookie);
        Self { cookie, events }
    }

    /// `not_listening_since_ms` of the page's owner.
    fn since(&self, rig: &Rig) -> Option<i64> {
        let path = format!("/api/pages/{SESSION}");
        let page = rig
            .svc
            .browser("GET", &path, Some(&self.cookie), &json!({}));
        assert_eq!(page.status, 200, "{}", page.text());
        let owner = &page.json()["owner"];
        assert!(owner.get("not_listening_since_ms").is_some(), "{owner}");
        owner["not_listening_since_ms"].as_i64()
    }

    /// Waits until the service says that a page of [`SESSION`] may read
    /// otherwise, for no change of its turn or its answers.
    fn told(&mut self) {
        while self.events.next().data["event"]
            != json!({"type": "listening_changed", "session": SESSION})
        {}
    }

    /// How often the service says so from now on, over a few looks of the
    /// loop.
    fn told_again(&mut self, rig: &Rig) -> usize {
        thread::sleep(Duration::from_millis(700));
        // Another session's wait ends the count.
        let _wait = rig.svc.events_for(OTHER);
        let mut times = 0;
        loop {
            let event = self.events.next().data["event"].clone();
            if event["type"] == "listening_changed" {
                match event["session"].as_str() {
                    Some(SESSION) => times += 1,
                    _ => return times,
                }
            }
        }
    }
}

fn now_ms() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_millis() as i64
}

/// A time of [`SESSION`]'s row.
fn time(rig: &Rig, column: &str) -> i64 {
    let sql = format!("SELECT {column} FROM sessions WHERE id = ?1");
    db(&rig.svc.home)
        .query_row(&sql, [SESSION], |r| r.get(0))
        .unwrap()
}

/// How long an answer waits in the tests below before it counts as stuck.
const STUCK_MS: i64 = 2_500;
const STUCK: (&str, &str) = ("AGENT_OFFICE_WAKE_OUT_MS", "2500");

/// Expects [`SESSION`] to read as reachable until its answer has waited
/// [`STUCK_MS`] since `from`, and then, once the service has said so one
/// time, as out of reach since then.
fn gets_stuck(rig: &Rig, browser: &mut Browser, from: i64) {
    let since = browser.since(rig);
    assert!(
        since.is_none() || now_ms() >= from + STUCK_MS,
        "stuck {} ms early",
        from + STUCK_MS - now_ms()
    );
    browser.told();
    assert!(now_ms() >= from + STUCK_MS);
    assert_eq!(browser.since(rig), Some(from));
    assert_eq!(browser.told_again(rig), 0);
}

#[test]
fn lost_stop_reads_not_listening() {
    let mut rig = Rig::new(&[]);
    rig.idle(SESSION);
    rig.signal(SESSION, "step");
    rig.answer(SESSION);
    rig.svc.stop();
    let long_ago = now_ms() - 31 * 60_000;
    let db = db(&rig.svc.home);
    db.execute("UPDATE sessions SET last_hook_ms = ?1", [long_ago])
        .unwrap();
    db.execute("UPDATE answers SET made_ms = ?1", [long_ago + 1])
        .unwrap();
    rig.svc.launch();
    assert_eq!(Browser::new(&rig).since(&rig), Some(long_ago + 1));
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 0);
}

#[test]
fn timed_out_wake_reads_not_listening() {
    let mut rig = Rig::new(&[STUCK, ("AGENT_OFFICE_WAKE_LIMIT_MS", "200")]);
    rig.mode("hang\nok");
    rig.idle(SESSION);
    rig.answer(SESSION);
    rig.wait_logged(SESSION, "wake_timeout");
    rig.svc.restart();
    let mut browser = Browser::new(&rig);
    let woken = time(&rig, "woken_ms");
    gets_stuck(&rig, &mut browser, woken);
    assert_eq!(rig.wakes(SESSION), 1);
}

#[test]
fn answer_left_by_a_woken_turn_reads_not_listening() {
    let mut rig = Rig::new(&[STUCK]);
    rig.idle(SESSION);
    let mut browser = Browser::new(&rig);
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    rig.signal(SESSION, "prompt");
    rig.signal(SESSION, "stop_idle");
    let ended = time(&rig, "last_hook_ms");
    gets_stuck(&rig, &mut browser, ended);
    assert_eq!(rig.wakes(SESSION), 1);

    let claim = json!({"session": SESSION, "max": 8});
    let claimed = rig.svc.post("/answers/claim", &claim).body["answers"][0].clone();
    let items = json!({"items": [{"id": claimed["id"], "token": claimed["token"]}]});
    assert_eq!(rig.svc.post("/answers/ack", &items).status, 200);
    assert_eq!(browser.since(&rig), None);
}

/// Every try fails, so nothing will bring the answer.
#[test]
fn answer_left_after_the_last_try_reads_not_listening() {
    let mut rig = Rig::new(&[STUCK]);
    rig.mode("exit1");
    rig.idle(SESSION);
    let mut browser = Browser::new(&rig);
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 3);
    let last_try = time(&rig, "woken_ms");
    gets_stuck(&rig, &mut browser, last_try);
    assert_eq!(rig.wakes(SESSION), 3);
}

/// The wake did its part, and the hook that took the answer never delivered
/// it.
#[test]
fn answer_of_a_hook_that_died_reads_not_listening() {
    let mut rig = Rig::new(&[STUCK, ("AGENT_OFFICE_SWEEP_MS", "50")]);
    rig.idle(SESSION);
    let mut browser = Browser::new(&rig);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    rig.signal(SESSION, "prompt");
    let claim = json!({"session": SESSION, "max": 8});
    let claimed = rig.svc.post("/answers/claim", &claim);
    assert_eq!(claimed.body["answers"][0]["id"], id.as_str());
    rig.signal(SESSION, "stop_idle");
    let ended = time(&rig, "last_hook_ms");
    db(&rig.svc.home)
        .execute("UPDATE answers SET lease_until_ms = 1", [])
        .unwrap();
    wait_for("the claim to end", || {
        (status_of(&rig.svc, &id) == "held").then_some(())
    });
    gets_stuck(&rig, &mut browser, ended);
    assert_eq!(rig.wakes(SESSION), 1);
}

#[test]
fn only_hosts_the_service_wakes_are_woken() {
    const CLAUDE: &str = "claude-session";
    let mut rig = Rig::new(&[]);
    // A lock would make the session look open, were it asked for.
    rig.open(CLAUDE);
    let reply = rig.svc.post(
        "/signals",
        &json!({"session": CLAUDE, "folder": "/work/project", "records_dir": rig.records(),
                "signal": "stop_idle", "path": rig.path()}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
    rig.svc.publish(CLAUDE, CLAUDE);
    let mut cmd = cmd_in(rig.tmp.path(), &rig.svc.home);
    cmd.arg("wait").env("CLAUDE_CODE_SESSION_ID", CLAUDE);
    let mut wait = spawn_with(cmd, "");
    wait_for("the wait to connect", || {
        let session = rig.svc.get(&format!("/sessions/{CLAUDE}"));
        (session.body["waiting"] == Value::Bool(true)).then_some(())
    });

    rig.answer(CLAUDE);
    assert_eq!(wait_exit(&mut wait, SOON).code(), Some(0));
    rig.looks();
    assert_eq!(rig.wakes(CLAUDE), 0);
    assert_eq!(rig.fake_text("calls").lines().count(), 1);
}

#[test]
fn a_stop_counts_a_running_wake_as_sent() {
    let mut rig = Rig::new(&[]);
    rig.mode("slow 0\nok");
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    let go = rig.fake("go");
    let ends = thread::spawn(move || {
        // Well inside the 2 s that a stop gives it.
        thread::sleep(Duration::from_millis(500));
        fs::write(go, "").unwrap();
    });
    rig.terminate();
    assert!(rig.fake("ended").exists(), "the service didn't wait for it");
    ends.join().unwrap();
    rig.svc.launch();
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
    assert_eq!(status_of(&rig.svc, &id), "held");
}

#[test]
fn a_stop_takes_back_a_running_wake_that_fails() {
    let mut rig = Rig::new(&[NO_TIMER]);
    rig.mode("slow 1\nok");
    rig.idle(SESSION);
    rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    let go = rig.fake("go");
    let ends = thread::spawn(move || {
        thread::sleep(Duration::from_millis(500));
        fs::write(go, "").unwrap();
    });
    rig.terminate();
    ends.join().unwrap();
    assert_eq!(marks(&rig, SESSION), [None]);
    rig.svc.launch();
    rig.wait_woken(SESSION, 2);
}

#[test]
fn a_stop_ends_a_hanging_wake() {
    let mut rig = Rig::new(&[]);
    rig.mode("hang\nok");
    rig.idle(SESSION);
    let id = rig.answer(SESSION);
    rig.wait_woken(SESSION, 1);
    let stopping = Instant::now();
    rig.terminate();
    // 2 s, and not the 20 s a wake may take otherwise.
    assert!(stopping.elapsed() < Duration::from_secs(10));
    // A killed process is listed until its new parent has collected it.
    wait_for("the wake to be gone", || (!rig.fake_runs()).then_some(()));
    rig.svc.launch();
    rig.looks();
    assert_eq!(rig.wakes(SESSION), 1);
    assert_eq!(status_of(&rig.svc, &id), "held");
}
