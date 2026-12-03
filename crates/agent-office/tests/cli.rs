//! The `agent-office` commands against a real service on a temporary home.

mod common;

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command as StdCommand, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use common::{SESSION, Service, wait_exit};
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_agent-office");

/// The environment every CLI run gets: the service's home, a session id,
/// and a config dir inside the temporary folder.
fn envs(svc: &Service) -> Vec<(String, String)> {
    vec![
        (
            "AGENT_OFFICE_HOME".into(),
            svc.home.to_string_lossy().into(),
        ),
        ("CLAUDE_CODE_SESSION_ID".into(), SESSION.into()),
        (
            "CLAUDE_CONFIG_DIR".into(),
            svc.tmp().join("config").to_string_lossy().into(),
        ),
    ]
}

/// A CLI command for `svc`, run from its temporary folder.
fn cli(svc: &Service) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(svc.tmp())
        .env_remove("AGENT_OFFICE_RECONNECT_MS")
        .envs(envs(svc));
    cmd
}

/// The same command as a plain process, for runs the test watches.
fn spawn(svc: &Service, args: &[&str], extra: &[(&str, &str)]) -> Child {
    let mut cmd = StdCommand::new(BIN);
    cmd.current_dir(svc.tmp())
        .env_remove("AGENT_OFFICE_RECONNECT_MS")
        .envs(envs(svc))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in extra {
        cmd.env(k, v);
    }
    cmd.spawn().unwrap()
}

/// Waits for `child` and returns its exit code, stdout and stderr.
fn finish(mut child: Child, limit: Duration) -> (i32, String, String) {
    let status = wait_exit(&mut child, limit);
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    (status.code().unwrap_or(-1), out, err)
}

/// Every stdout line parsed as JSON.
fn lines(out: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(out)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|_| panic!("not JSON: {l}")))
        .collect()
}

fn one_line(out: &[u8]) -> Value {
    let mut all = lines(out);
    assert_eq!(all.len(), 1, "expected one line: {all:?}");
    all.remove(0)
}

fn options_data() -> Value {
    json!({"questions": [{"id": "q1", "title": "Pick one", "options": [
        {"id": "a", "name": "A"}, {"id": "b", "name": "B"}
    ]}]})
}

fn write_json(dir: &Path, name: &str, value: &Value) -> String {
    let path = dir.join(name);
    std::fs::write(&path, value.to_string()).unwrap();
    path.to_string_lossy().into()
}

fn status_of(svc: &Service, id: &str) -> String {
    common::db(&svc.home)
        .query_row("SELECT status FROM answers WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
}

fn held(svc: &Service) -> Value {
    svc.get(&format!("/answers/held?session={SESSION}")).body
}

#[test]
fn publish_prints_version() {
    let svc = Service::start();
    let out = cli(&svc)
        .args([
            "publish", "--id", "p1", "--type", "options", "--title", "Pick", "--data", "-",
        ])
        .write_stdin(options_data().to_string())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        one_line(&out),
        json!({"id": "p1", "version": 1, "took_over_from": null})
    );
    let page = svc.get("/pages/p1").body;
    assert_eq!(page["session"], SESSION);
    assert_eq!(page["title"], "Pick");
}

#[test]
fn publish_create_only_conflict_exits_3_with_exists() {
    let svc = Service::start();
    let data = write_json(svc.tmp(), "data.json", &json!({}));
    let args = [
        "publish",
        "--id",
        "p1",
        "--type",
        "checks",
        "--title",
        "Checks",
        "--data",
        &data,
        "--create-only",
    ];
    cli(&svc).args(args).assert().success();
    let output = cli(&svc).args(args).assert().code(3).get_output().clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "exists");
}

#[test]
fn publish_request_unattended_records_requested_version() {
    let svc = Service::start();
    let data = write_json(svc.tmp(), "data.json", &options_data());
    cli(&svc)
        .args([
            "publish",
            "--id",
            "p1",
            "--type",
            "options",
            "--title",
            "Pick",
            "--data",
            &data,
            "--request-unattended",
        ])
        .assert()
        .success();
    let page = svc.get("/pages/p1").body;
    assert_eq!(page["unattended_requested_version"], 1);
    assert_eq!(page["confirmed_version"], Value::Null);
}

#[test]
fn invalid_type_exits_2_with_choices() {
    let svc = Service::start();
    let output = cli(&svc)
        .args([
            "publish", "--id", "p1", "--type", "poll", "--title", "T", "--data", "-",
        ])
        .write_stdin("{}")
        .assert()
        .code(2)
        .get_output()
        .clone();
    let err = String::from_utf8_lossy(&output.stderr);
    for t in [
        "options",
        "decisions",
        "plan",
        "draft",
        "checks",
        "work",
        "report",
    ] {
        assert!(err.contains(t), "{t} missing from: {err}");
    }
}

#[test]
fn missing_session_exits_2() {
    let svc = Service::start();
    for args in [&["take"][..], &["wait", "--timeout", "1"], &["answers"]] {
        let output = cli(&svc)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .args(args)
            .assert()
            .code(2)
            .get_output()
            .clone();
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("no session id"),
            "{args:?}"
        );
    }
    // `--session` stands in for the variable.
    cli(&svc)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args(["answers", "--session", SESSION])
        .assert()
        .success();
}

#[test]
fn state_prints_revision() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let out = cli(&svc)
        .args(["state", "p1", "--patch", "-", "--if-revision", "1"])
        .write_stdin(json!({"status": "running"}).to_string())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out), json!({"revision": 2}));
    assert_eq!(svc.get("/pages/p1").body["state"]["status"], "running");
}

#[test]
fn answer_prints_id_and_is_not_person_made() {
    let svc = Service::start();
    assert_eq!(
        svc.publish_page("p1", "options", options_data(), SESSION)
            .status,
        200
    );
    let out = cli(&svc)
        .args(["answer", "p1", "--version", "1", "--data", "-"])
        .write_stdin(json!({"answers": {"q1": "a"}}).to_string())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let line = one_line(&out);
    let id = line["id"].as_str().unwrap();
    let (kind, by_person, client_id): (String, bool, String) = common::db(&svc.home)
        .query_row(
            "SELECT kind, made_by_person, client_id FROM answers WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(kind, "answer");
    assert!(!by_person);
    // The default client id is a fresh ULID.
    assert!(ulid::Ulid::from_string(&client_id).is_ok(), "{client_id}");

    // An explicit client id makes the submit repeatable.
    let again = |svc: &Service| {
        one_line(
            &cli(svc)
                .args([
                    "answer",
                    "p1",
                    "--version",
                    "1",
                    "--kind",
                    "message",
                    "--client-id",
                    "c1",
                    "--data",
                    "-",
                ])
                .write_stdin(json!({"text": "hi"}).to_string())
                .assert()
                .success()
                .get_output()
                .stdout,
        )
    };
    assert_eq!(again(&svc), again(&svc));
}

#[test]
fn answer_then_take_prints_and_acks() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let submitted = one_line(
        &cli(&svc)
            .args(["answer", "p1", "--version", "1", "--kind", "message"])
            .args(["--data", "-"])
            .write_stdin(json!({"text": "hello"}).to_string())
            .assert()
            .success()
            .get_output()
            .stdout,
    );
    let id = submitted["id"].as_str().unwrap();

    let out = cli(&svc)
        .arg("take")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let line = one_line(&out);
    let made_ms = line["made_ms"].as_i64().unwrap();
    assert!(made_ms > 0);
    assert_eq!(
        line,
        json!({
            "id": id, "page": "p1", "version": 1, "kind": "message",
            "data": {"text": "hello"}, "anchor": null, "made_ms": made_ms,
            "by_person": false,
        })
    );
    assert_eq!(status_of(&svc, id), "taken");

    // Taken once: a second take prints nothing.
    cli(&svc).arg("take").assert().success().stdout("");
}

#[test]
fn take_defaults_to_max_8() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    for i in 0..10 {
        svc.message("p1", &format!("c{i}"));
    }
    let out = cli(&svc)
        .arg("take")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let taken = lines(&out);
    assert_eq!(taken.len(), 8);
    for line in &taken {
        assert_eq!(status_of(&svc, line["id"].as_str().unwrap()), "taken");
    }
    assert_eq!(held(&svc)["count"], 2);

    let out = cli(&svc)
        .args(["take", "--max", "1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(lines(&out).len(), 1);
    assert_eq!(held(&svc)["count"], 1);
}

#[test]
fn take_when_stdout_closed_releases() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let ids: Vec<String> = (0..3)
        .map(|i| svc.message("p1", &format!("c{i}")))
        .collect();

    // A pipe whose read end is already closed: every write fails.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut child = StdCommand::new(BIN)
        .current_dir(svc.tmp())
        .envs(envs(&svc))
        .arg("take")
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let status = wait_exit(&mut child, Duration::from_secs(20));
    assert!(!status.success());
    for id in &ids {
        assert_eq!(status_of(&svc, id), "held", "{id} was not released");
    }
    assert_eq!(held(&svc)["count"], 3);
}

#[test]
fn answers_lists_held_pages() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    svc.publish("p2", SESSION);
    svc.message("p1", "c1");
    svc.message("p2", "c2");
    svc.message("p1", "c3");
    let out = cli(&svc)
        .arg("answers")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out), json!({"count": 3, "pages": ["p1", "p2"]}));
}

#[test]
fn wait_returns_immediately_when_already_held() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    svc.message("p1", "c1");
    svc.message("p1", "c2");
    let started = Instant::now();
    let out = cli(&svc)
        .arg("wait")
        .timeout(Duration::from_secs(20))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out), json!({"held": 2}));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn wait_returns_on_new_answer() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    svc.publish("other", "session-b");
    let child = spawn(&svc, &["wait", "--timeout", "30"], &[]);
    thread::sleep(Duration::from_millis(500));
    // Another session's answer doesn't end the wait.
    svc.message("other", "c0");
    thread::sleep(Duration::from_millis(200));
    svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

#[test]
fn wait_times_out_quietly() {
    let svc = Service::start();
    let started = Instant::now();
    let output = cli(&svc)
        .args(["wait", "--timeout", "1"])
        .timeout(Duration::from_secs(20))
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(
        one_line(&output.stdout),
        json!({"held": 0, "timed_out": true})
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn wait_does_not_claim() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let child = spawn(&svc, &["wait", "--timeout", "30"], &[]);
    thread::sleep(Duration::from_millis(300));
    let id = svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
    assert_eq!(status_of(&svc, &id), "held");
    // A second wait sees the same answer still held.
    cli(&svc).arg("wait").assert().success();
    assert_eq!(status_of(&svc, &id), "held");
}

#[test]
fn wait_survives_service_restart() {
    let mut svc = Service::start();
    svc.publish("p1", SESSION);
    let old_token = svc.token();
    let child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    thread::sleep(Duration::from_millis(300));
    svc.restart();
    assert_ne!(svc.token(), old_token);
    thread::sleep(Duration::from_millis(1500));
    svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(30));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

#[test]
fn wait_exits_4_when_service_stays_down() {
    let mut svc = Service::start();
    // The reconnect window is shortened for the test; it is 30 s otherwise.
    let child = spawn(&svc, &["wait"], &[("AGENT_OFFICE_RECONNECT_MS", "1000")]);
    thread::sleep(Duration::from_millis(300));
    svc.stop();
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 4, "{err}");
    assert!(out.is_empty());
    let err: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(err["code"], "unreachable");
}

#[test]
fn unreachable_service_exits_4() {
    let mut svc = Service::start();
    svc.stop();
    let output = cli(&svc)
        .arg("answers")
        .assert()
        .code(4)
        .get_output()
        .clone();
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unreachable");
}

/// The fail-next-store-call hook exists only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn service_error_exits_1() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let reply = svc.post("/test-hooks/fail-next-store-call", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let output = cli(&svc)
        .args([
            "publish", "--id", "p1", "--type", "checks", "--title", "T", "--data", "-",
        ])
        .write_stdin("{}")
        .assert()
        .code(1)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "io");
}
