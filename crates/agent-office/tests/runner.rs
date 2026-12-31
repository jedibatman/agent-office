//! The reopen runner against a real service, with the fake `claude` from
//! `tests/fixtures/fake-claude.sh` in place of the real one (through the
//! `AGENT_OFFICE_RESUME_PROGRAM` test hook) and a temporary config dir.
//!
//! Every test ends the fake's process groups when it finishes, pass or
//! fail, so none outlives it.

mod common;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use agent_office::cli::take::answer_line;
use agent_office::service::runner::{CUT_OFF_NOTE, NOTE};
use ao_core::Claimed;
use ao_core::model::{AnswerId, AnswerKind, ClaimToken, PageId};
use common::{
    FAKE_CODESIGN, FAKE_LAUNCHCTL, Service, db, fake_release, feed_server, short_tmp, test_key_pub,
    try_request,
};
use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_agent-office");
const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-claude.sh");
const SID: &str = "run-session-1";
const PAGE: &str = "run-page";
const ARGV: [&str; 7] = [
    "--resume",
    SID,
    "--print",
    "--permission-mode",
    "dontAsk",
    "--allowedTools",
    "Bash(agent-office:*)",
];

/// A service with the runner's short test timings, a hooked session with
/// a quiet transcript and an empty `sessions` folder, the setting on and a
/// requested page.
struct Rig {
    svc: Service,
    tmp: TempDir,
    fake: PathBuf,
    project: PathBuf,
    config: PathBuf,
    path_env: String,
    cookie: String,
}

impl Rig {
    fn new(overrides: &[(&str, &str)]) -> Self {
        Self::with_title(overrides, "A Page")
    }

    fn with_title(overrides: &[(&str, &str)], title: &str) -> Self {
        Self::build(overrides, title, false)
    }

    /// With `default_config`, the service's `HOME` is a temporary folder,
    /// the session's config dir is `<HOME>/.claude` and its hooks report no
    /// `PATH`; `path_env` is then the `PATH` a run should get instead.
    fn build(overrides: &[(&str, &str)], title: &str, default_config: bool) -> Self {
        let tmp = short_tmp();
        let fake = tmp.path().join("fake");
        let project = tmp.path().join("proj");
        let home = tmp.path().join("home");
        let config = if default_config {
            home.join(".claude")
        } else {
            tmp.path().join("config")
        };
        fs::create_dir_all(&fake).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(config.join("projects/p")).unwrap();
        fs::create_dir_all(config.join("sessions")).unwrap();
        let transcript = config.join(format!("projects/p/{SID}.jsonl"));
        fs::write(&transcript, "{}\n").unwrap();
        set_mtime(&transcript, SystemTime::now() - Duration::from_secs(60));

        let fake_dir = fake.to_str().unwrap().to_owned();
        let home_dir = home.to_str().unwrap().to_owned();
        let mut envs: Vec<(&str, &str)> = vec![
            ("AGENT_OFFICE_TEST_HOOKS", "1"),
            ("AGENT_OFFICE_RESUME_PROGRAM", FAKE),
            ("AGENT_OFFICE_RUN_QUIET_MS", "300"),
            ("AGENT_OFFICE_RUN_SETTLE_MS", "100"),
            ("AGENT_OFFICE_RUN_GAP_MS", "2000"),
            ("AGENT_OFFICE_RUN_CAP_MS", "3000"),
            ("AGENT_OFFICE_RUN_GRACE_MS", "500"),
            ("AGENT_OFFICE_RUN_RENEW_MS", "1000"),
            ("AO_FAKE_DIR", &fake_dir),
            // So a hook inside a run reads only what the run gives it.
            ("CLAUDE_PROJECT_DIR", ""),
            ("CLAUDE_CODE_SESSION_ID", ""),
            ("CLAUDE_CONFIG_DIR", ""),
        ];
        if default_config {
            envs.push(("HOME", &home_dir));
        }
        envs.extend_from_slice(overrides);
        let svc = Service::start_with(&envs);

        let bin_dir = Path::new(BIN).parent().unwrap().to_str().unwrap();
        let (path_env, posted) = if default_config {
            (
                format!(
                    "{home_dir}/.local/bin:/opt/homebrew/bin:/usr/local/bin:\
                     /usr/bin:/bin:/usr/sbin:/sbin"
                ),
                Value::Null,
            )
        } else {
            let path = format!("{bin_dir}:/usr/bin:/bin");
            (path.clone(), Value::from(path))
        };
        let reply = svc.post(
            "/signals",
            &json!({"session": SID, "folder": project, "records_dir": config,
                    "signal": "stop_idle", "path": posted}),
        );
        assert_eq!(reply.status, 204, "{}", reply.body);
        let reply = svc.post("/test-hooks/set-unattended", &json!({"on": true}));
        assert_eq!(reply.status, 200, "{}", reply.body);
        // Answers count only when made after the setting's on time.
        thread::sleep(Duration::from_millis(5));
        let cookie = svc.pair_browser();
        let rig = Self {
            svc,
            tmp,
            fake,
            project,
            config,
            path_env,
            cookie,
        };
        rig.publish(PAGE, title, true);
        rig
    }

    fn publish(&self, id: &str, title: &str, requested: bool) {
        let reply = self.svc.post(
            "/pages",
            &json!({"id": id, "page_type": "checks", "title": title, "data": {},
                    "unattended_requested": requested, "session": SID,
                    "folder": self.project, "records_dir": self.config}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    fn transcript(&self) -> PathBuf {
        self.config.join(format!("projects/p/{SID}.jsonl"))
    }

    /// Makes the transcript look busy (modified in the future), so no run
    /// starts until `unblock`.
    fn block(&self) {
        set_mtime(
            &self.transcript(),
            SystemTime::now() + Duration::from_secs(3600),
        );
    }

    fn unblock(&self) {
        set_mtime(
            &self.transcript(),
            SystemTime::now() - Duration::from_secs(60),
        );
    }

    fn mode(&self, mode: &str) {
        fs::write(self.fake.join("mode"), mode).unwrap();
    }

    /// A person-made message on `page`; returns its id.
    fn answer_on(&self, page: &str, client_id: &str) -> String {
        self.svc.person_message(&self.cookie, page, 1, client_id)
    }

    fn answer(&self, client_id: &str) -> String {
        self.answer_on(PAGE, client_id)
    }

    fn fake_file(&self, ext: &str) -> String {
        fs::read_to_string(self.fake.join(format!("{SID}.{ext}"))).unwrap_or_default()
    }

    /// The pids of the runs that finished recording, in start order.
    fn started(&self) -> Vec<u32> {
        self.fake_file("started")
            .lines()
            .map(|l| l.trim().parse().unwrap())
            .collect()
    }

    fn wait_started(&self, n: usize, limit: Duration) -> u32 {
        wait_for(limit, &format!("run {n} to start"), || {
            let started = self.started();
            (started.len() >= n).then(|| started[n - 1])
        })
    }

    fn runs(&self) -> Vec<RunRow> {
        let db = db(&self.svc.home);
        let mut stmt = db
            .prepare(
                "SELECT id, ended_ms, outcome, exit_code, pid, answer_ids_json
                   FROM runs ORDER BY started_ms, id",
            )
            .unwrap();
        stmt.query_map([], |r| {
            Ok(RunRow {
                id: r.get(0)?,
                ended_ms: r.get(1)?,
                outcome: r.get(2)?,
                exit_code: r.get(3)?,
                pid: r.get(4)?,
                answers: serde_json::from_str::<Vec<String>>(&r.get::<_, String>(5)?).unwrap(),
            })
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    /// Waits until run `n` (from 1) is closed and returns it.
    fn wait_closed(&self, n: usize, limit: Duration) -> RunRow {
        wait_for(limit, &format!("run {n} to close"), || {
            self.runs()
                .into_iter()
                .nth(n - 1)
                .filter(|r| r.ended_ms.is_some())
        })
    }

    /// The answer's status and set-aside reason.
    fn status(&self, id: &str) -> (String, Option<String>) {
        db(&self.svc.home)
            .query_row(
                "SELECT status, set_aside_reason FROM answers WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    /// Waits until the service logs that it held the session back for
    /// `reason`.
    fn wait_held_back(&self, reason: &str, limit: Duration) {
        wait_for(limit, &format!("held back for {reason}"), || {
            self.svc
                .log()
                .lines()
                .any(|l| l.contains("run held back") && l.contains(SID) && l.contains(reason))
                .then_some(())
        });
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        // The service first, so it starts no more runs; then every group
        // the fake recorded.
        self.svc.stop();
        let pgids = fs::read_to_string(self.fake.join(format!("{SID}.pgids"))).unwrap_or_default();
        for pid in pgids.lines().filter_map(|l| l.trim().parse::<i32>().ok()) {
            if pid > 1 {
                // SAFETY: kill has no memory preconditions; a negative pid
                // names the fake's own process group.
                unsafe {
                    libc::kill(-pid, libc::SIGKILL);
                }
            }
        }
        let _ = &self.tmp;
    }
}

/// Runs `agent-office hook user-prompt-submit` for the session, as a
/// hook inside a run would; returns its stdout.
fn prompt_hook(rig: &Rig) -> String {
    use std::io::Write;
    let mut child = Command::new(BIN)
        .args(["hook", "user-prompt-submit"])
        .current_dir(&rig.project)
        .env("AGENT_OFFICE_HOME", &rig.svc.home)
        .env("CLAUDE_CONFIG_DIR", &rig.config)
        .env_remove("CLAUDE_PROJECT_DIR")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CLAUDE_CODE_HOST_SESSION_ID")
        .env_remove("CODEX_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(json!({"session_id": SID}).to_string().as_bytes())
        .unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "the hook failed: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[derive(Debug)]
struct RunRow {
    id: String,
    ended_ms: Option<i64>,
    outcome: Option<String>,
    exit_code: Option<i32>,
    pid: Option<u32>,
    answers: Vec<String>,
}

fn set_mtime(path: &Path, time: SystemTime) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

fn wait_for<T>(limit: Duration, what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// Whether a process with this pid exists.
fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the pid exists.
    let r = unsafe { libc::kill(pid as i32, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

const START: Duration = Duration::from_secs(30);
const CLOSE: Duration = Duration::from_secs(30);

#[test]
fn run_uses_exact_argv_folder_and_env() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    rig.answer("c1");
    rig.wait_started(1, START);
    let argv: Vec<String> = rig.fake_file("argv").lines().map(str::to_owned).collect();
    assert_eq!(argv, ARGV);
    assert_eq!(
        rig.fake_file("cwd").trim(),
        rig.project.canonicalize().unwrap().to_str().unwrap()
    );
    assert_eq!(rig.fake_file("path"), rig.path_env);
    assert_eq!(rig.fake_file("config"), rig.config.to_str().unwrap());
}

/// A service started by hand inside another host's session has that session's
/// id. A run that inherited it would look like a session inside that one.
#[test]
fn run_gets_no_other_hosts_session_id() {
    let id = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";
    let rig = Rig::new(&[("CODEX_SESSION_ID", id), ("CODEX_THREAD_ID", id)]);
    rig.mode("exit0");
    rig.answer("c1");
    rig.wait_started(1, START);
    assert_eq!(rig.fake_file("other-ids"), "");
}

#[test]
fn run_input_has_note_then_answers() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    rig.block();
    let a = rig.answer("c1");
    let b = rig.answer("c2");
    rig.unblock();
    rig.wait_started(1, START);
    let stdin = rig.fake_file("stdin");
    assert!(stdin.starts_with(&format!("{NOTE}\n\n")), "stdin: {stdin}");
    assert!(!stdin.contains(CUT_OFF_NOTE));
    assert!(stdin.contains(&a) && stdin.contains(&b), "stdin: {stdin}");
    let run = rig.wait_closed(1, CLOSE);
    let mut listed = run.answers.clone();
    listed.sort();
    let mut want = vec![a, b];
    want.sort();
    assert_eq!(listed, want);
}

#[test]
fn run_takes_eight_and_leaves_the_rest_held() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    rig.block();
    let ids: Vec<String> = (0..9).map(|i| rig.answer(&format!("c{i}"))).collect();
    rig.unblock();
    rig.wait_started(1, START);
    // No second run while this one is checked.
    rig.block();
    let stdin = rig.fake_file("stdin");
    let given: Vec<&String> = ids
        .iter()
        .filter(|id| stdin.contains(id.as_str()))
        .collect();
    assert_eq!(given.len(), 8, "stdin: {stdin}");
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.answers.len(), 8);
    assert_eq!(run.outcome.as_deref(), Some("done"));
    let held: Vec<&String> = ids.iter().filter(|id| rig.status(id).0 == "held").collect();
    assert_eq!(held.len(), 1);
    assert!(!stdin.contains(held[0].as_str()));
}

/// The last line of a run's text when answers are left behind.
const MORE_HELD: &str = "\nMore answers are held: run agent-office take.";

#[test]
fn run_says_when_more_answers_are_held() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    // A full batch, with one more behind it.
    rig.block();
    for i in 0..9 {
        rig.answer(&format!("c{i}"));
    }
    rig.unblock();
    rig.wait_started(1, START);
    let stdin = rig.fake_file("stdin");
    assert!(stdin.ends_with(MORE_HELD), "stdin: {stdin}");
    // The one left is all there is: its run says nothing of others.
    rig.wait_closed(2, START + CLOSE);
    let stdin = rig.fake_file("stdin");
    assert!(!stdin.contains(MORE_HELD), "stdin: {stdin}");
}

/// Runs with one answer too long to show and one of `units` UTF-16 units, and gives what the run read.
fn stdin_beside_one_too_long(units: usize) -> String {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    let send = |client_id: &str, text: String| {
        let reply = rig.svc.browser(
            "POST",
            &format!("/api/pages/{PAGE}/answers"),
            Some(&rig.cookie),
            &json!({"version": 1, "kind": "message", "client_id": client_id,
                    "data": {"text": text}}),
        );
        assert_eq!(reply.status, 200, "{}", reply.text());
        reply.json()["id"].as_str().unwrap().to_owned()
    };
    rig.block();
    let too_long = send("c1", "\u{1}".repeat(4_000));
    let alone = send("c2", text_for_line_units(units));
    rig.unblock();
    rig.wait_started(1, START);
    let stdin = rig.fake_file("stdin");
    assert!(stdin.contains(&alone), "stdin: {stdin}");
    assert!(!stdin.contains(&too_long), "stdin: {stdin}");
    stdin
}

#[test]
fn run_given_one_answer_alone_says_the_others_are_held() {
    // Fits beside the line saying more are held, but not once that line
    // also names the answer too long to show.
    let stdin = stdin_beside_one_too_long(8_860);
    assert!(stdin.ends_with(MORE_HELD), "stdin: {stdin}");
}

#[test]
fn run_drops_the_held_line_when_one_answer_fits_only_without_it() {
    let stdin = stdin_beside_one_too_long(8_900);
    assert!(!stdin.contains(MORE_HELD), "stdin: {stdin}");
}

#[test]
fn run_republish_keeps_the_rest_eligible() {
    let rig = Rig::new(&[]);
    rig.mode("sleep 1");
    rig.block();
    let ids: Vec<String> = (0..10).map(|i| rig.answer(&format!("c{i}"))).collect();
    rig.unblock();
    rig.wait_started(1, START);
    // The run shows its result on the page, asking again.
    rig.publish(PAGE, "A Page", true);
    rig.mode("exit0");
    let first = rig.wait_closed(1, CLOSE);
    assert_eq!(first.answers.len(), 8);
    // The two left over were made on a version that asked: a second run
    // takes them once the gap has passed.
    let second = rig.wait_closed(2, CLOSE);
    let rest: Vec<&String> = ids
        .iter()
        .filter(|id| !first.answers.contains(id))
        .collect();
    assert_eq!(second.answers.iter().collect::<Vec<_>>(), rest);
    assert!(ids.iter().all(|id| rig.status(id).0 == "taken"));
}

#[test]
fn run_after_failure_carries_cut_off_note() {
    let rig = Rig::new(&[]);
    rig.mode("exit1");
    rig.answer("c1");
    rig.wait_started(1, START);
    assert!(!rig.fake_file("stdin").contains(CUT_OFF_NOTE));
    let first = rig.wait_closed(1, CLOSE);
    assert_eq!(first.outcome.as_deref(), Some("failed"));
    rig.mode("exit0");
    rig.wait_started(2, START);
    let stdin = rig.fake_file("stdin");
    assert!(
        stdin.starts_with(&format!("{NOTE}\n{CUT_OFF_NOTE}\n\n")),
        "stdin: {stdin}"
    );
}

#[test]
fn reopen_run_does_not_redeliver_its_own_answers() {
    let rig = Rig::new(&[
        ("AGENT_OFFICE_RUN_RENEW_MS", "10000"),
        ("AGENT_OFFICE_RUN_CAP_MS", "60000"),
    ]);
    rig.mode("hooks 45");
    let a = rig.answer("c1");
    rig.wait_started(1, START);
    let run = rig.wait_closed(1, Duration::from_secs(120));
    assert_eq!(run.outcome.as_deref(), Some("done"), "{run:?}");
    let rounds = rig.fake_file("hook-rounds");
    assert_eq!(rounds.lines().count(), 5, "rounds: {rounds}");
    let hooks = rig.fake_file("hooks");
    assert!(!hooks.contains(&a), "hook output: {hooks}");
    assert_eq!(rig.status(&a).0, "taken");
    assert_eq!(rig.runs().len(), 1);
}

#[test]
fn unattended_run_hooks_cannot_take_unrequested_page_answers() {
    let rig = Rig::new(&[]);
    rig.publish("plain", "Plain", false);
    rig.mode("sleep 30");
    rig.answer("c1");
    rig.wait_started(1, START);
    // No second run once this one ends, for the check after it.
    rig.block();
    let other = rig.answer_on("plain", "p1");
    let stdout = prompt_hook(&rig);
    let hook_done = now_ms();
    let run = &rig.runs()[0];
    assert!(
        run.ended_ms.is_none_or(|ended| ended > hook_done),
        "the run ended before the hook claimed; the machine is too slow for this check"
    );
    assert!(!stdout.contains(&other), "hook output: {stdout}");
    assert_eq!(rig.status(&other).0, "held");
    // Control: with the run closed, the same hook takes it.
    rig.wait_closed(1, CLOSE);
    let stdout = prompt_hook(&rig);
    assert!(stdout.contains(&other), "hook output: {stdout}");
}

#[test]
fn run_exit_0_acks_answers() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    let a = rig.answer("c1");
    let run = rig.wait_closed(1, START + CLOSE);
    assert_eq!(run.outcome.as_deref(), Some("done"));
    assert_eq!(run.exit_code, Some(0));
    assert_eq!(rig.status(&a).0, "taken");
}

#[test]
fn run_failure_releases_answers() {
    let rig = Rig::new(&[]);
    rig.mode("exit1");
    let a = rig.answer("c1");
    rig.wait_started(1, START);
    rig.block();
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.outcome.as_deref(), Some("failed"));
    assert_eq!(run.exit_code, Some(1));
    assert_eq!(rig.status(&a).0, "held");
}

#[test]
fn three_failed_runs_set_answers_aside() {
    let rig = Rig::new(&[]);
    rig.mode("exit1");
    let a = rig.answer("c1");
    wait_for(
        Duration::from_secs(90),
        "the answer to be set aside",
        || (rig.status(&a).0 == "set_aside").then_some(()),
    );
    assert_eq!(
        rig.status(&a).1.as_deref(),
        Some("unattended runs failed 3 times")
    );
    let runs = rig.runs();
    assert_eq!(runs.len(), 3, "{runs:?}");
    assert!(runs.iter().all(|r| r.outcome.as_deref() == Some("failed")));
}

#[test]
fn run_over_cap_is_killed_and_timed_out() {
    let rig = Rig::new(&[]);
    rig.mode("sleep 30");
    let a = rig.answer("c1");
    let pid = rig.wait_started(1, START);
    rig.block();
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.outcome.as_deref(), Some("timed-out"));
    wait_for(Duration::from_secs(5), "the fake to be gone", || {
        (!alive(pid)).then_some(())
    });
    assert_eq!(rig.status(&a).0, "held");
}

#[test]
fn delete_during_run_is_refused_and_run_unaffected() {
    let rig = Rig::new(&[]);
    rig.mode("sleep 2");
    let a = rig.answer("c1");
    rig.wait_started(1, START);
    let reply = rig.svc.browser(
        "DELETE",
        &format!("/api/pages/{PAGE}"),
        Some(&rig.cookie),
        &json!({"held_shown": 0}),
    );
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(reply.json()["code"], "answers_pending");
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.outcome.as_deref(), Some("done"), "{run:?}");
    assert_eq!(rig.status(&a).0, "taken");
}

#[test]
fn live_session_is_not_reopened() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    let pid = std::process::id();
    let out = Command::new("/bin/ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let start = String::from_utf8(out.stdout).unwrap().trim().to_owned();
    fs::create_dir_all(rig.config.join("sessions")).unwrap();
    fs::write(
        rig.config.join(format!("sessions/{pid}.json")),
        json!({"pid": pid, "sessionId": SID, "procStart": start}).to_string(),
    )
    .unwrap();
    rig.answer("c1");
    rig.wait_held_back("live", START);
    assert!(rig.runs().is_empty());
    assert!(rig.started().is_empty());
}

#[test]
fn recent_transcript_change_defers_the_run() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    let touching = Arc::new(AtomicBool::new(true));
    let toucher = {
        let touching = touching.clone();
        let transcript = rig.transcript();
        thread::spawn(move || {
            while touching.load(Ordering::SeqCst) {
                set_mtime(&transcript, SystemTime::now());
                thread::sleep(Duration::from_millis(50));
            }
        })
    };
    rig.answer("c1");
    rig.wait_held_back("quiet", START);
    assert!(rig.runs().is_empty());
    touching.store(false, Ordering::SeqCst);
    toucher.join().unwrap();
    let quiet_from = now_ms();
    rig.wait_started(1, START);
    let started: i64 = db(&rig.svc.home)
        .query_row("SELECT started_ms FROM runs", [], |r| r.get(0))
        .unwrap();
    assert!(
        started >= quiet_from,
        "the run started while the transcript was busy"
    );
}

#[test]
fn missing_transcript_means_no_run() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    fs::remove_file(rig.transcript()).unwrap();
    rig.answer("c1");
    rig.wait_held_back("no_transcript", START);
    assert!(rig.runs().is_empty());
    assert!(rig.started().is_empty());
}

/// Everything else about the session would let the run start.
#[test]
fn unknown_host_means_no_run() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    db(&rig.svc.home)
        .execute("UPDATE sessions SET host = 'gone' WHERE id = ?1", [SID])
        .unwrap();
    rig.answer("c1");
    rig.wait_held_back("no_host", START);
    assert!(rig.runs().is_empty());
    assert!(rig.started().is_empty());
    let status: String = db(&rig.svc.home)
        .query_row("SELECT status FROM answers", [], |r| r.get(0))
        .unwrap();
    assert_eq!(status, "held");
}

#[test]
fn run_waits_while_session_records_are_missing() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    fs::remove_dir(rig.config.join("sessions")).unwrap();
    rig.answer("c1");
    rig.wait_held_back("no_session_records", START);
    assert!(rig.runs().is_empty());
    assert!(rig.started().is_empty());
    fs::create_dir(rig.config.join("sessions")).unwrap();
    // The answer names the session, so the runner checks it now; it
    // starts after the settle and the 5 s timing recheck, well before the
    // 30 s blocked recheck.
    rig.answer("c2");
    rig.wait_started(1, Duration::from_secs(20));
}

#[test]
fn startup_ends_orphan_run_process() {
    let mut rig = Rig::new(&[("AGENT_OFFICE_RUN_CAP_MS", "60000")]);
    rig.mode("sleep 60");
    rig.answer("c1");
    let pid = rig.wait_started(1, START);
    wait_for(CLOSE, "the run's pid to be recorded", || {
        rig.runs()[0].pid.filter(|p| *p == pid)
    });
    // SIGKILL: the service gets no chance to end the run itself.
    rig.svc.stop();
    assert!(alive(pid), "the fake ended with the service");
    rig.mode("exit0");
    rig.svc.launch();
    wait_for(Duration::from_secs(10), "the orphan to be ended", || {
        (!alive(pid)).then_some(())
    });
    assert_eq!(rig.runs()[0].outcome.as_deref(), Some("service-restarted"));
}

#[test]
fn service_sigterm_ends_run_processes() {
    let mut rig = Rig::new(&[("AGENT_OFFICE_RUN_CAP_MS", "60000")]);
    // Ignores SIGTERM: only the SIGKILL after the grace ends it.
    rig.mode("stubborn 60");
    rig.answer("c1");
    let pid = rig.wait_started(1, START);
    wait_for(CLOSE, "the run's pid to be recorded", || {
        rig.runs()[0].pid.filter(|p| *p == pid)
    });
    let status = rig.svc.terminate(Duration::from_secs(10));
    assert!(status.success(), "{status}");
    // The service waits out the grace (500 ms here) before it exits, so
    // the group is gone by then, or very soon after.
    wait_for(Duration::from_secs(2), "the run's group to end", || {
        (!alive(pid)).then_some(())
    });
    // Left open for the next start to close.
    assert_eq!(rig.runs()[0].ended_ms, None);
}

#[test]
fn run_logs_hold_no_content() {
    const MARKER: &str = "MARKER-5c1e9a";
    let rig = Rig::with_title(&[], &format!("Title {MARKER}"));
    rig.mode("exit0");
    let reply = rig.svc.browser(
        "POST",
        &format!("/api/pages/{PAGE}/answers"),
        Some(&rig.cookie),
        &json!({"version": 1, "kind": "message", "client_id": "c1",
                "data": {"text": format!("text {MARKER}")}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    let run = rig.wait_closed(1, START + CLOSE);
    // The end line is written after the close commits.
    let log = wait_for(Duration::from_secs(5), "the run's end line", || {
        let log = rig.svc.log();
        log.contains("run ended").then_some(log)
    });
    assert!(log.contains("run started"), "{log}");
    assert!(log.contains(&run.id), "{log}");
    assert!(log.contains(SID), "{log}");
    assert!(!log.contains(MARKER), "{log}");
    assert!(!log.contains(rig.project.to_str().unwrap()), "{log}");
    assert!(!log.contains(&rig.path_env), "{log}");
    assert!(!log.contains(NOTE), "{log}");
}

#[test]
fn default_config_dir_run_gets_no_config_var_and_fallback_path() {
    let rig = Rig::build(&[], "A Page", true);
    rig.mode("exit0");
    rig.answer("c1");
    rig.wait_started(1, START);
    assert_eq!(rig.fake_file("config"), "<unset>");
    assert_eq!(rig.fake_file("path"), rig.path_env);
}

#[test]
fn republish_with_request_counts_only_answers_on_it() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    rig.publish("late", "Late", false);
    let early = rig.answer_on("late", "c1");
    // Long enough for the answer to settle and be passed over.
    thread::sleep(Duration::from_millis(500));
    assert!(rig.runs().is_empty());
    // Version 2 asks; the answer on version 1 was made without the mark,
    // so it still starts nothing (branch review, 12/4/2026).
    rig.publish("late", "Late", true);
    thread::sleep(Duration::from_millis(500));
    assert!(rig.runs().is_empty());
    let seen = rig.svc.person_message(&rig.cookie, "late", 2, "c2");
    rig.wait_started(1, START);
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.answers, [seen]);
    assert_eq!(rig.status(&early).0, "held");
}

#[test]
fn answer_too_long_to_show_never_spawns() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    // 4,000 control characters: each is six units once JSON-escaped, so
    // the answer's line can't fit the 9,000-unit text.
    let text = "\u{1}".repeat(4_000);
    let reply = rig.svc.browser(
        "POST",
        &format!("/api/pages/{PAGE}/answers"),
        Some(&rig.cookie),
        &json!({"version": 1, "kind": "message", "client_id": "c1",
                "data": {"text": text}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    let a = reply.json()["id"].as_str().unwrap().to_owned();
    wait_for(
        Duration::from_secs(90),
        "the answer to be set aside",
        || (rig.status(&a).0 == "set_aside").then_some(()),
    );
    assert_eq!(
        rig.status(&a).1.as_deref(),
        Some("unattended runs failed 3 times")
    );
    let runs = rig.runs();
    assert_eq!(runs.len(), 3, "{runs:?}");
    assert!(
        runs.iter()
            .all(|r| r.outcome.as_deref() == Some("failed") && r.pid.is_none())
    );
    assert!(rig.fake_file("pgids").is_empty(), "the fake claude ran");
    // Runs that never spawned cut nothing off: the next run's note says so.
    rig.answer("c2");
    rig.wait_started(1, START);
    let stdin = rig.fake_file("stdin");
    assert!(!stdin.contains(CUT_OFF_NOTE), "stdin: {stdin}");
}

/// Message text whose answer line, as a run's input shows it, is `units`
/// UTF-16 units long: control characters (six units each once escaped)
/// and a few letters.
fn text_for_line_units(units: usize) -> String {
    let line = |text: &str| {
        let claimed = Claimed {
            id: AnswerId(ulid::Ulid::generate()),
            token: ClaimToken("t".into()),
            page: PageId(PAGE.into()),
            version: 1,
            kind: AnswerKind::Message,
            data: json!({"text": text}),
            anchor: None,
            made_ms: now_ms(),
            made_by_person: true,
        };
        answer_line(&claimed).unwrap().encode_utf16().count()
    };
    let rest = units - line("");
    let text = format!("{}{}", "\u{1}".repeat(rest / 6), "a".repeat(rest % 6));
    assert_eq!(line(&text), units);
    text
}

#[test]
fn oversized_batch_narrows_to_an_answer_that_fits_alone() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    // Each fits the 9,000-unit text alone, but not with the line saying
    // more are held.
    let text = text_for_line_units(8_900);
    rig.block();
    let ids: Vec<String> = ["c1", "c2"]
        .iter()
        .map(|client_id| {
            let reply = rig.svc.browser(
                "POST",
                &format!("/api/pages/{PAGE}/answers"),
                Some(&rig.cookie),
                &json!({"version": 1, "kind": "message", "client_id": client_id,
                        "data": {"text": text}}),
            );
            assert_eq!(reply.status, 200, "{}", reply.text());
            reply.json()["id"].as_str().unwrap().to_owned()
        })
        .collect();
    rig.unblock();
    rig.wait_started(1, START);
    // No second run while this one is checked.
    rig.block();
    let stdin = rig.fake_file("stdin");
    let given: Vec<&String> = ids
        .iter()
        .filter(|id| stdin.contains(id.as_str()))
        .collect();
    assert_eq!(given.len(), 1, "both or neither given");
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.answers, [given[0].clone()]);
    assert_eq!(run.outcome.as_deref(), Some("done"));
    let other = ids.iter().find(|id| *id != given[0]).unwrap();
    assert_eq!(rig.status(other).0, "held");
}

#[test]
fn riders_take_no_failure_for_a_starter_too_long_to_show() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    let reply = rig.svc.post(
        "/pages",
        &json!({"id": "choice", "page_type": "options", "title": "Choice",
                "data": {"questions": [{"id": "q", "title": "Q",
                                        "options": [{"id": "a", "name": "A"}]}]},
                "unattended_requested": true, "session": SID,
                "folder": rig.project, "records_dir": rig.config}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let send = |body: Value| {
        let path = "/api/pages/choice/answers";
        let reply = rig.svc.browser("POST", path, Some(&rig.cookie), &body);
        assert_eq!(reply.status, 200, "{}", reply.text());
        reply.json()["id"].as_str().unwrap().to_owned()
    };
    let comment = send(json!({
        "version": 1, "kind": "comment", "client_id": "c1", "data": {"text": "hm"},
        "anchor": {"item": {"kind": "question", "id": "q"}, "quote": "Q"},
    }));
    // Each control character is six units once JSON-escaped, so the
    // Submit's line can't fit the 9,000-unit text. The comment's can.
    let submit = send(json!({
        "version": 1, "kind": "answer", "client_id": "s1",
        "data": {"answers": {"q": "a"}, "note": "\u{1}".repeat(4_000)},
    }));
    wait_for(
        Duration::from_secs(90),
        "the Submit to be set aside",
        || (rig.status(&submit).0 == "set_aside").then_some(()),
    );
    assert_eq!(
        rig.status(&submit).1.as_deref(),
        Some("unattended runs failed 3 times")
    );
    assert_eq!(rig.status(&comment), ("held".to_owned(), None));
    let runs = rig.runs();
    assert_eq!(runs.len(), 3, "{runs:?}");
    for run in &runs {
        assert_eq!(run.outcome.as_deref(), Some("failed"), "{run:?}");
        assert_eq!(run.pid, None, "{run:?}");
        assert_eq!(run.answers, std::slice::from_ref(&submit), "{run:?}");
    }
    assert!(rig.fake_file("pgids").is_empty(), "the fake claude ran");
}

#[test]
fn run_note_says_an_ask_changes_nothing() {
    let rig = Rig::new(&[]);
    rig.mode("exit0");
    let reply = rig.svc.browser(
        "POST",
        &format!("/api/pages/{PAGE}/answers"),
        Some(&rig.cookie),
        &json!({"version": 1, "kind": "comment", "client_id": "c1",
                "data": {"text": "Why this step?", "ask": true},
                "anchor": {"item": {"kind": "step", "id": "build"}, "quote": "Build"}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    let ask = reply.json()["id"].as_str().unwrap().to_owned();
    rig.wait_started(1, START);
    let stdin = rig.fake_file("stdin");
    let (note, answers) = stdin.split_once("\n\n").unwrap();
    for words in ["\"ask\": true", "agent-office reply", "change nothing"] {
        assert!(note.contains(words), "{words:?} is not in the note: {note}");
    }
    assert!(answers.contains(&ask), "stdin: {stdin}");
}

#[test]
fn run_note_covers_a_question_without_ask() {
    for words in [
        "Do the same for a comment without `ask` that asks a question",
        "answer it and ask before changing anything",
    ] {
        assert!(NOTE.contains(words), "{words:?} is not in the note: {NOTE}");
    }
}

#[test]
fn run_note_says_only_a_submit_is_a_yes() {
    for words in [
        "Only a Submit (kind `answer`) is a yes to anything consequential, such as deleting files \
         or data, merging, or a paid or live change",
        "a message or comment never is",
        "never closes a page that still waits for its Submit",
        "Even after a Submit, leave outside writes (pushes, pull requests and merging them, \
         work-item or chat writes, paid, cloud or live changes)",
    ] {
        assert!(NOTE.contains(words), "{words:?} is not in the note: {NOTE}");
    }
    assert_eq!(NOTE.matches("outside writes").count(), 1, "{NOTE}");
}

#[test]
fn run_note_says_to_finish_a_rewrite() {
    for words in [
        "still has `rewriting` set to true (`agent-office answers` lists them)",
        "finish the rewrite and publish it",
        "if you are sure no Submit has come on that version, or you had closed the page before, set `rewriting` to null (and `closed` to true again on such a page) and say why",
        "before ending your turn",
        "a Submit on such a page is input to the rewrite, not a yes",
    ] {
        assert!(NOTE.contains(words), "{words:?} is not in the note: {NOTE}");
    }
}

// ---- The update hold ----

#[test]
fn no_run_opens_after_gate() {
    // A release to install, and a stand-in `launchctl` that takes 3 s, so
    // the install sits between its gate and the restart for a while.
    let feed = short_tmp();
    let release = fake_release(feed.path(), "0.1.1-pre.2", 0);
    let server = feed_server(feed.path());
    let log = feed.path().join("launchctl.log");
    let (url, key, log_path) = (
        server.url(),
        test_key_pub().to_str().unwrap().to_owned(),
        log.to_str().unwrap().to_owned(),
    );
    let mut rig = Rig::new(&[
        ("AGENT_OFFICE_TEST_FEED_URL", &url),
        ("AGENT_OFFICE_TEST_UPDATE_PUBKEY", &key),
        ("AGENT_OFFICE_TEST_CODESIGN", FAKE_CODESIGN),
        ("AGENT_OFFICE_TEST_LAUNCHCTL", FAKE_LAUNCHCTL),
        ("AO_FAKE_LAUNCHCTL_LOG", &log_path),
        ("AO_FAKE_LAUNCHCTL_SLEEP", "3"),
    ]);
    rig.mode("exit0");
    // The install route answers once the swap is done, so ask from a thread.
    let (socket, token) = (rig.svc.socket(), rig.svc.token());
    let install = thread::spawn(move || {
        try_request(
            &socket,
            "POST",
            "/updates/install",
            Some(&token),
            Some(&json!({})),
        )
    });
    // Past the gate: the swap is registering the new notifier.
    wait_for(Duration::from_secs(30), "the swap to start", || {
        fs::read_to_string(&log)
            .ok()
            .filter(|l| l.contains("lsregister -f"))
    });
    let a = rig.answer("after-gate");
    rig.wait_held_back("update_hold", Duration::from_secs(10));

    let reply = install.join().unwrap().unwrap();
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, json!({"restarting": release.version}));
    let status = rig.svc.wait_exit(Duration::from_secs(15));
    assert_eq!(status.code(), Some(75));
    // No run started before the restart; the answer waits for the next start.
    assert!(rig.runs().is_empty(), "{:?}", rig.runs());
    assert_eq!(rig.status(&a).0, "held");
    assert!(rig.started().is_empty());
}

#[test]
fn cleared_hold_lets_runs_start_again() {
    let rig = Rig::new(&[]);
    rig.mode("sleep 2");
    let first = rig.answer("first");
    rig.wait_started(1, START);
    let hold = |on: bool| {
        let reply = rig.svc.post("/test-hooks/hold-runs", &json!({ "on": on }));
        assert_eq!(reply.status, 200, "{}", reply.body);
    };
    hold(true);
    let second = rig.answer("second");

    // The run already going finishes and is closed normally under the hold.
    let run = rig.wait_closed(1, CLOSE);
    assert_eq!(run.outcome.as_deref(), Some("done"), "{run:?}");
    assert_eq!(rig.status(&first).0, "taken");
    // The waiting answer is held back by the hold, not started.
    rig.wait_held_back("update_hold", Duration::from_secs(10));
    assert_eq!(rig.runs().len(), 1);
    assert_eq!(rig.status(&second).0, "held");

    // Clearing the hold wakes the runner at once, well before its 5 s
    // recheck.
    rig.mode("exit0");
    let cleared = Instant::now();
    hold(false);
    rig.wait_started(2, START);
    assert!(
        cleared.elapsed() < Duration::from_millis(2500),
        "the run waited {:?} after the hold cleared",
        cleared.elapsed()
    );
    let run = rig.wait_closed(2, CLOSE);
    assert_eq!(run.answers, std::slice::from_ref(&second));
    assert_eq!(rig.status(&second).0, "taken");
}
