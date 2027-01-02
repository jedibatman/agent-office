//! The `agent-office` commands against a real service on a temporary home.

mod common;

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command as StdCommand, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use ao_core::assets::MAX_ASSET_BYTES;
use assert_cmd::Command;
use common::{SESSION, Service, images, wait_exit};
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
        // Attended, whatever session runs the tests (`claude -p` sets `0`).
        ("CLAUDE_CODE_SESSION_ATTENDED".into(), "1".into()),
        (
            "CLAUDE_CONFIG_DIR".into(),
            svc.tmp().join("config").to_string_lossy().into(),
        ),
        (
            "CODEX_HOME".into(),
            svc.tmp().join("codex").to_string_lossy().into(),
        ),
    ]
}

/// The variables with Codex's session id. Tests run from Codex inherit them,
/// so every command drops them, and a test sets the ones it means.
const CODEX_IDS: [&str; 2] = ["CODEX_SESSION_ID", "CODEX_THREAD_ID"];

/// A CLI command for `svc`, run from its temporary folder.
fn cli(svc: &Service) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(svc.tmp())
        .env_remove("AGENT_OFFICE_RECONNECT_MS")
        .env_remove("AGENT_OFFICE_RECHECK_MS")
        .env_remove(CODEX_IDS[0])
        .env_remove(CODEX_IDS[1])
        .envs(envs(svc));
    cmd
}

/// The same command as a plain process, for runs the test watches.
fn spawn(svc: &Service, args: &[&str], extra: &[(&str, &str)]) -> Child {
    let mut cmd = StdCommand::new(BIN);
    cmd.current_dir(svc.tmp())
        .env_remove("AGENT_OFFICE_RECONNECT_MS")
        .env_remove("AGENT_OFFICE_RECHECK_MS")
        .env_remove(CODEX_IDS[0])
        .env_remove(CODEX_IDS[1])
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
    let port = port(&svc);
    assert_eq!(
        one_line(&out),
        json!({
            "id": "p1",
            "version": 1,
            "took_over_from": null,
            "changed_type_from": null,
            "url": format!("http://127.0.0.1:{port}/pages/p1"),
        })
    );
    let page = svc.get("/pages/p1").body;
    assert_eq!(page["session"], SESSION);
    assert_eq!(page["title"], "Pick");
    // The folder is the current directory; the config dir comes from
    // CLAUDE_CONFIG_DIR.
    let (folder, config_dir): (String, String) = common::db(&svc.home)
        .query_row(
            "SELECT folder, records_dir FROM sessions WHERE id = ?1",
            [SESSION],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        Path::new(&folder).canonicalize().unwrap(),
        svc.tmp().canonicalize().unwrap()
    );
    assert_eq!(Path::new(&config_dir), svc.tmp().join("config"));
}

#[test]
fn publish_prints_the_type_a_page_changed_from() {
    let svc = Service::start();
    let first = publish_data(&svc, "options", &options_data());
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    let mut plan = options_data();
    plan["sections"] = json!([{"heading": "One", "body": "Do it."}]);
    let second = publish_data(&svc, "plan", &plan);
    assert_eq!(second.status.code(), Some(0), "{second:?}");
    assert_eq!(
        one_line(&second.stdout),
        json!({
            "id": "p1",
            "version": 2,
            "took_over_from": null,
            "changed_type_from": "options",
            "url": one_line(&first.stdout)["url"],
        })
    );
    assert_eq!(svc.get("/pages/p1").body["page_type"], "plan");
}

#[test]
fn publish_prints_page_url() {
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
    let url = one_line(&out)["url"].as_str().unwrap().to_owned();
    assert_eq!(url, format!("http://127.0.0.1:{}/pages/p1", port(&svc)));
    assert!(!url.contains("#pair="), "{url}");
}

#[test]
fn publish_url_is_null_without_service_json() {
    let svc = Service::start();
    std::fs::remove_file(agent_office::paths::service_json_path(&svc.home)).unwrap();
    let out = cli(&svc)
        .args([
            "publish", "--id", "p1", "--type", "options", "--title", "Pick", "--data", "-",
        ])
        .write_stdin(options_data().to_string())
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        one_line(&out),
        json!({"id": "p1", "version": 1, "took_over_from": null,
               "changed_type_from": null, "url": null})
    );
    let page = svc.get("/pages/p1");
    assert_eq!(page.status, 200);
    assert_eq!(page.body["title"], "Pick");
    // A malformed file is the same.
    std::fs::write(agent_office::paths::service_json_path(&svc.home), "{").unwrap();
    let out = cli(&svc)
        .args([
            "publish", "--id", "p2", "--type", "options", "--title", "Pick", "--data", "-",
        ])
        .write_stdin(options_data().to_string())
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out)["url"], Value::Null);
    assert_eq!(svc.get("/pages/p2").status, 200);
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
    assert_eq!(page["unattended_requested"], true);
}

#[test]
fn publish_without_flag_clears_unattended_request() {
    let svc = Service::start();
    let data = write_json(svc.tmp(), "data.json", &options_data());
    let publish = |extra: &[&str]| {
        cli(&svc)
            .args([
                "publish", "--id", "p1", "--type", "options", "--title", "Pick", "--data", &data,
            ])
            .args(extra)
            .assert()
            .success();
    };
    publish(&["--request-unattended"]);
    assert_eq!(svc.get("/pages/p1").body["unattended_requested"], true);
    publish(&[]);
    let page = svc.get("/pages/p1").body;
    assert_eq!(page["version"], 2, "{page}");
    assert_eq!(page["unattended_requested_version"], Value::Null);
    assert_eq!(page["unattended_requested"], false);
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
        "blocks",
    ] {
        assert!(err.contains(t), "{t} missing from: {err}");
    }
}

/// The help of the commands whose text names the agent host, exactly as
/// the binary printed it before that text moved behind `host`.
#[test]
fn help_text_is_unchanged() {
    let cases: [(&[&str], &[&str]); 4] = [
        (
            &["publish", "--help"],
            &[
                "Publish a page, or a new version of one",
                "",
                "Usage: agent-office publish [OPTIONS] --id <ID> --type <PAGE_TYPE> --title <TITLE> --data <FILE|->",
                "",
                "Options:",
                "      --id <ID>             The page id: 1 to 64 of a-z, 0-9 and '-'",
                "      --type <PAGE_TYPE>    The page type [possible values: options, decisions, plan, draft, checks, work, report, blocks]",
                "      --title <TITLE>       ",
                "      --data <FILE|->       The version data as JSON: a file, or '-' for stdin",
                "      --state <FILE|->      The initial state as JSON, used only when the page is created",
                "      --create-only         Refuse with `exists` if the page already exists",
                "      --request-unattended  Ask for this version to be reopened unattended once it's answered; a publish without it withdraws the request",
                "      --session <SESSION>   The session id; defaults to `CLAUDE_CODE_SESSION_ID` or `CODEX_SESSION_ID`",
                "      --host <HOST>         The agent host the session runs in: claude-code or codex. Needed only when agent-office can't tell",
                "  -h, --help                Print help",
            ],
        ),
        (
            &["wait", "--help"],
            &[
                "Wait until the session has held answers, without taking them",
                "",
                "Usage: agent-office wait [OPTIONS]",
                "",
                "Options:",
                "      --timeout <SECS>     Give up after this many seconds; without it, wait forever (refused without it in Codex, and when CLAUDE_CODE_SESSION_ATTENDED is 0, as in `claude -p`)",
                "      --session <SESSION>  The session id; defaults to `CLAUDE_CODE_SESSION_ID` or `CODEX_SESSION_ID`",
                "      --host <HOST>        The agent host the session runs in: claude-code or codex. Needed only when agent-office can't tell",
                "  -h, --help               Print help",
            ],
        ),
        (
            &["hook", "--help"],
            &[
                "Run a Claude Code hook: record it and deliver held answers, or refuse a question kept on pages. Always exits 0",
                "",
                "Usage: agent-office hook [EVENT]...",
                "",
                "Arguments:",
                "  [EVENT]...  The Claude Code hook this runs for: session-start, user-prompt-submit, pre-tool-use, post-tool-use or stop. Checked by the hook itself, so a wrong or missing name still exits 0 (Claude Code reads exit 2 as \"block\")",
                "",
                "Options:",
                "  -h, --help  Print help",
            ],
        ),
        (
            &["--help"],
            &[
                "Agent Office: pages and answers for agents",
                "",
                "Usage: agent-office <COMMAND>",
                "",
                "Commands:",
                "  publish         Publish a page, or a new version of one",
                "  state           Apply a JSON merge patch to a page's live state",
                "  delete          Delete one of the session's pages; refused while it has answers not yet taken",
                "  asset           Store an image and print its id, for page data to name",
                "  answer          Submit an answer, message or comment to a page (never person-made)",
                "  reply           Reply to a person's message or comment, in its thread",
                "  thread          Print a thread: its first message or comment, then the replies and reply-backs",
                "  take            Take the session's held answers: print them, then mark them taken",
                "  wait            Wait until the session has held answers, without taking them",
                "  answers         Show how many answers the session has held, and on which pages",
                "  quiet-sessions  List the sessions with open pages or undelivered answers and no wait running",
                "  hook            Run a Claude Code hook: record it and deliver held answers, or refuse a question kept on pages. Always exits 0",
                "  open            Open the browser UI, paired, at the page list or one page",
                "  update          Install the newest release on the update channel, or only check for one",
                "  service         Manage the service",
                "  menu            Start the menu bar app, leaving a running one alone",
                "  help            Print this message or the help of the given subcommand(s)",
                "",
                "Options:",
                "  -h, --help     Print help",
                "  -V, --version  Print version",
            ],
        ),
    ];
    for (args, lines) in cases {
        let output = Command::new(BIN).args(args).assert().success();
        let expected = lines.iter().map(|l| format!("{l}\n")).collect::<String>();
        assert_eq!(
            String::from_utf8_lossy(&output.get_output().stdout),
            expected,
            "{args:?}"
        );
    }
}

#[test]
fn missing_session_exits_2() {
    let svc = Service::start();
    let publish = [
        "publish", "--id", "p1", "--type", "checks", "--title", "T", "--data", "-",
    ];
    for args in [
        &publish[..],
        &["take"],
        &["wait", "--timeout", "1"],
        &["answers"],
    ] {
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
fn bad_session_id_exits_2() {
    let svc = Service::start();
    for args in [
        &["answers", "--session=--exec=evil"][..],
        &["answers", "--session", "a\nb"],
        &["take", "--session", "a b"],
        &["wait", "--timeout", "1", "--session=-x"],
    ] {
        let output = cli(&svc).args(args).assert().code(2).get_output().clone();
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("invalid session id"),
            "{args:?}"
        );
        assert!(output.stdout.is_empty());
    }
    // The environment variable is held to the same rule.
    cli(&svc)
        .env("CLAUDE_CODE_SESSION_ID", "../x")
        .args([
            "publish", "--id", "p1", "--type", "checks", "--title", "T", "--data", "-",
        ])
        .write_stdin("{}")
        .assert()
        .code(2);
    assert_eq!(svc.get("/pages").body["pages"], json!([]));
    // A UUID passes.
    cli(&svc)
        .args([
            "answers",
            "--session",
            "3f2a9c1e-7b4d-4e8a-9f60-1c2d3e4f5a6b",
        ])
        .assert()
        .success();
}

#[test]
fn relative_config_dir_is_made_absolute() {
    let svc = Service::start();
    cli(&svc)
        .env("CLAUDE_CONFIG_DIR", "rel/config")
        .args([
            "publish", "--id", "p1", "--type", "checks", "--title", "T", "--data", "-",
        ])
        .write_stdin("{}")
        .assert()
        .success();
    let config_dir: String = common::db(&svc.home)
        .query_row(
            "SELECT records_dir FROM sessions WHERE id = ?1",
            [SESSION],
            |r| r.get(0),
        )
        .unwrap();
    let config_dir = Path::new(&config_dir);
    assert!(config_dir.is_absolute(), "{config_dir:?}");
    assert!(config_dir.ends_with("rel/config"), "{config_dir:?}");
    assert_eq!(
        config_dir
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .canonicalize()
            .unwrap(),
        svc.tmp().canonicalize().unwrap()
    );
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
    assert_eq!(
        one_line(&out),
        json!({"count": 3, "pages": ["p1", "p2"], "rewriting": []})
    );
}

#[test]
fn answers_lists_pages_being_rewritten() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    cli(&svc)
        .args([
            "publish", "--id", "p2", "--type", "options", "--title", "Pick", "--data", "-",
        ])
        .write_stdin(options_data().to_string())
        .assert()
        .success();
    cli(&svc)
        .args(["state", "p2", "--patch", "-"])
        .write_stdin(r#"{"rewriting": true}"#)
        .assert()
        .success();
    let out = cli(&svc)
        .arg("answers")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        one_line(&out),
        json!({"count": 0, "pages": [], "rewriting": ["p2"]})
    );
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
fn wait_refuses_without_timeout_when_unattended() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let output = cli(&svc)
        .env("CLAUDE_CODE_SESSION_ATTENDED", "0")
        .arg("wait")
        .timeout(Duration::from_secs(20))
        .assert()
        .code(3)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unattended");
    assert_eq!(
        err["detail"],
        "nobody attends this session (claude -p), so a background wait would keep it \
         running for good. Don't start one, with or without --timeout: run agent-office \
         take for held answers, act on them, then end your turn."
    );
    // The service never saw a wait.
    assert_eq!(
        svc.get(&format!("/sessions/{SESSION}")).body["waiting"],
        false
    );

    // The refusal comes before connecting: with no service it is still a
    // refusal (3), not unreachable (4).
    let mut svc = svc;
    svc.stop();
    let output = cli(&svc)
        .env("CLAUDE_CODE_SESSION_ATTENDED", "0")
        .arg("wait")
        .timeout(Duration::from_secs(20))
        .assert()
        .code(3)
        .get_output()
        .clone();
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unattended");
}

#[test]
fn wait_with_timeout_still_waits_when_unattended() {
    let svc = Service::start();
    let output = cli(&svc)
        .env("CLAUDE_CODE_SESSION_ATTENDED", "0")
        .args(["wait", "--timeout", "1"])
        .timeout(Duration::from_secs(20))
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(
        one_line(&output.stdout),
        json!({"held": 0, "timed_out": true})
    );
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
fn wait_retries_401_once_then_exits_4() {
    let svc = Service::start();
    // A token file the service never wrote: every request gets 401.
    std::fs::write(svc.token_path(), "0".repeat(64)).unwrap();
    let output = cli(&svc)
        .args(["wait", "--timeout", "10"])
        .timeout(Duration::from_secs(20))
        .assert()
        .code(4)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unreachable");
    // Opening `/events` was tried twice: once, then once more after the 401.
    assert_eq!(svc.log().matches("socket request refused").count(), 2);
}

#[test]
fn wait_timeout_during_reconnect_omits_held() {
    let mut svc = Service::start();
    let child = spawn(&svc, &["wait", "--timeout", "2"], &[]);
    thread::sleep(Duration::from_millis(500));
    svc.stop();
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    // The service is down, so no count is current: `held` is left out.
    assert_eq!(one_line(out.as_bytes()), json!({"timed_out": true}));
}

/// The hold-store hook exists only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn wait_timeout_before_any_held_read_omits_held() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let reply = svc.post("/test-hooks/hold-store", &json!({"ms": 4000}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let output = cli(&svc)
        .args(["wait", "--timeout", "1"])
        .timeout(Duration::from_secs(20))
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(one_line(&output.stdout), json!({"timed_out": true}));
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
fn relative_home_exits_2() {
    let svc = Service::start();
    let output = cli(&svc)
        .env("AGENT_OFFICE_HOME", "rel/home")
        .arg("answers")
        .assert()
        .code(2)
        .get_output()
        .clone();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("AGENT_OFFICE_HOME"), "{err}");
    assert!(err.contains("rel/home"), "{err}");
}

fn nested(levels: usize) -> Value {
    let mut v = json!(1);
    for _ in 0..levels {
        v = Value::Array(vec![v]);
    }
    v
}

#[test]
fn deep_input_is_too_large() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let deep = json!({"x": nested(200)}).to_string();
    let deep_file = write_json(svc.tmp(), "deep.json", &json!({"x": nested(200)}));
    let runs: [&[&str]; 4] = [
        &[
            "publish", "--id", "p2", "--type", "checks", "--title", "T", "--data", "-",
        ],
        &[
            "publish", "--id", "p2", "--type", "checks", "--title", "T", "--data", &deep_file,
            "--state", "-",
        ],
        &[
            "answer",
            "p1",
            "--version",
            "1",
            "--kind",
            "message",
            "--data",
            "-",
        ],
        &["state", "p1", "--patch", "-"],
    ];
    for args in runs {
        let output = cli(&svc)
            .args(args)
            .write_stdin(deep.clone())
            .assert()
            .code(3)
            .get_output()
            .clone();
        let err: Value = serde_json::from_slice(&output.stderr)
            .unwrap_or_else(|_| panic!("{args:?}: {}", String::from_utf8_lossy(&output.stderr)));
        assert_eq!(
            err,
            json!({"code": "too_large", "detail": "too_large: depth"}),
            "{args:?}"
        );
    }
    let anchor_file = write_json(svc.tmp(), "anchor.json", &json!({"x": nested(200)}));
    cli(&svc)
        .args([
            "answer",
            "p1",
            "--version",
            "1",
            "--kind",
            "comment",
            "--data",
            "-",
            "--anchor",
            &anchor_file,
        ])
        .write_stdin(json!({"text": "t"}).to_string())
        .assert()
        .code(3);
    assert_eq!(svc.get("/pages").body["pages"].as_array().unwrap().len(), 1);
}

/// The hold-store hook exists only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn timeout_says_the_request_may_have_been_applied() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let reply = svc.post("/test-hooks/hold-store", &json!({"ms": 12_000}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let output = cli(&svc)
        .args([
            "publish", "--id", "p1", "--type", "checks", "--title", "T", "--data", "-",
        ])
        .write_stdin("{}")
        .timeout(Duration::from_secs(30))
        .assert()
        .code(4)
        .get_output()
        .clone();
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unreachable");
    let detail = err["detail"].as_str().unwrap();
    assert!(detail.contains("10 s"), "{detail}");
    assert!(detail.contains("may still have been applied"), "{detail}");
    // And it was: the queued publish commits once the store is free.
    assert_eq!(svc.get("/pages/p1").body["version"], 1);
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

#[test]
fn answer_comment_with_anchor() {
    let svc = Service::start();
    let reply = svc.publish_page(
        "r1",
        "report",
        json!({"format": "markdown", "body": "Hello world"}),
        SESSION,
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let anchor = json!({"start": 0, "end": 5, "quote": "Hello"});
    let anchor_file = write_json(svc.tmp(), "anchor.json", &anchor);
    let line = one_line(
        &cli(&svc)
            .args(["answer", "r1", "--version", "1", "--kind", "comment"])
            .args(["--anchor", &anchor_file, "--data", "-"])
            .write_stdin(json!({"text": "nice"}).to_string())
            .assert()
            .success()
            .get_output()
            .stdout,
    );
    let id = line["id"].as_str().unwrap();
    let (kind, stored): (String, String) = common::db(&svc.home)
        .query_row(
            "SELECT kind, anchor_json FROM answers WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(kind, "comment");
    assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), anchor);

    let taken = one_line(&cli(&svc).arg("take").assert().success().get_output().stdout);
    assert_eq!(taken["id"], id);
    assert_eq!(taken["kind"], "comment");
    assert_eq!(taken["anchor"], anchor);

    // On an item of another page type, the anchor names the item.
    let reply = svc.publish_page(
        "o1",
        "options",
        json!({"questions": [{"id": "cache", "title": "Cache", "options": [
            {"id": "disk", "name": "On Disk", "cons": ["Needs clean-up"]}
        ]}]}),
        SESSION,
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let anchor = json!({
        "item": {"kind": "option", "of": "cache", "id": "disk"},
        "part": "cons",
        "start": 0,
        "end": 14,
        "quote": "Needs clean-up",
    });
    let anchor_file = write_json(svc.tmp(), "option-anchor.json", &anchor);
    let line = one_line(
        &cli(&svc)
            .args(["answer", "o1", "--version", "1", "--kind", "comment"])
            .args(["--anchor", &anchor_file, "--data", "-"])
            .write_stdin(json!({"text": "How often?"}).to_string())
            .assert()
            .success()
            .get_output()
            .stdout,
    );
    let (kind, stored): (String, String) = common::db(&svc.home)
        .query_row(
            "SELECT kind, anchor_json FROM answers WHERE id = ?1",
            [line["id"].as_str().unwrap()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(kind, "comment");
    assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), anchor);
    let taken = one_line(&cli(&svc).arg("take").assert().success().get_output().stdout);
    assert_eq!(taken["id"], line["id"]);
    assert_eq!(taken["kind"], "comment");
    assert_eq!(taken["anchor"], anchor);

    // Only one of --data and --anchor can read stdin.
    let output = cli(&svc)
        .args(["answer", "r1", "--version", "1", "--kind", "comment"])
        .args(["--anchor", "-", "--data", "-"])
        .write_stdin("{}")
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(String::from_utf8_lossy(&output.stderr).contains("stdin"));
}

#[test]
fn take_exits_0_when_ack_fails() {
    let mut svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");

    // Fill the pipe first, so `take` blocks writing until the test reads.
    let (mut reader, writer) = std::io::pipe().unwrap();
    let mut filler = writer.try_clone().unwrap();
    let fill = thread::spawn(move || {
        use std::io::Write;
        let _ = filler.write_all(&vec![b'\n'; 1 << 20]);
    });
    thread::sleep(Duration::from_millis(300));
    let mut cmd = StdCommand::new(BIN);
    cmd.current_dir(svc.tmp())
        .envs(envs(&svc))
        .arg("take")
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    drop(cmd);

    // Once the answer is claimed, `take` is blocked on the write; stop the
    // service so its ack can't reach it.
    let deadline = Instant::now() + Duration::from_secs(20);
    while status_of(&svc, &id) != "claimed" {
        assert!(Instant::now() < deadline, "take never claimed");
        thread::sleep(Duration::from_millis(20));
    }
    // The claim is stored before its reply is sent, so give the reply time to
    // arrive.
    thread::sleep(Duration::from_millis(200));
    svc.stop();
    let drain = thread::spawn(move || {
        let mut all = Vec::new();
        reader.read_to_end(&mut all).unwrap();
        all
    });
    let status = wait_exit(&mut child, Duration::from_secs(30));
    fill.join().unwrap();
    let printed = String::from_utf8(drain.join().unwrap()).unwrap();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert_eq!(status.code(), Some(0), "{err}");
    assert!(printed.contains(&id), "the answer was not printed");
    let err: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(err["code"], "ack_failed");
    // Never lost: the answer is still claimed, and Held again once its
    // lease ends.
    assert_eq!(status_of(&svc, &id), "claimed");
}

#[test]
fn closed_stderr_does_not_panic() {
    let mut svc = Service::start();
    svc.stop();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut child = StdCommand::new(BIN)
        .current_dir(svc.tmp())
        .envs(envs(&svc))
        .arg("answers")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(writer)
        .spawn()
        .unwrap();
    let status = wait_exit(&mut child, Duration::from_secs(20));
    assert_eq!(status.code(), Some(4));
}

#[test]
fn wait_sees_answer_held_while_disconnected() {
    let mut svc = Service::start();
    svc.publish("p1", SESSION);
    let child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    thread::sleep(Duration::from_millis(300));
    svc.stop();
    // The answer arrives while no service is running, so no event for it
    // ever reaches `wait`; only the held read after reconnecting sees it.
    let store = ao_core::Store::open(&agent_office::paths::db_path(&svc.home)).unwrap();
    store
        .submit_answer(ao_core::SubmitInput {
            page: ao_core::model::PageId::parse("p1").unwrap(),
            version: 1,
            kind: ao_core::model::AnswerKind::Message,
            client_id: "offline".into(),
            data: json!({"text": "hi"}),
            anchor: None,
            made_by_person: true,
        })
        .unwrap();
    drop(store);
    svc.launch();
    let (code, out, err) = finish(child, Duration::from_secs(30));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

/// The session's `waiting` flag.
fn waiting(svc: &Service) -> bool {
    let reply = svc.get(&format!("/sessions/{SESSION}"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["waiting"].as_bool().unwrap()
}

/// Polls until the session's `waiting` flag reads `want`, or fails after
/// `limit`.
fn wait_for_waiting(svc: &Service, want: bool, limit: Duration) {
    let deadline = Instant::now() + limit;
    while waiting(svc) != want {
        assert!(
            Instant::now() < deadline,
            "waiting never became {want} within {limit:?}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn wait_subscribes_with_its_session() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    assert!(!waiting(&svc));
    let mut child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    wait_for_waiting(&svc, true, Duration::from_secs(20));
    // An answer ends the wait, and the session no longer counts it.
    svc.message("p1", "c1");
    let status = wait_exit(&mut child, Duration::from_secs(20));
    assert_eq!(status.code(), Some(0));
    wait_for_waiting(&svc, false, Duration::from_secs(20));
}

#[test]
fn waiting_counts_again_after_wait_reconnects() {
    let mut svc = Service::start();
    svc.publish("p1", SESSION);
    let child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    wait_for_waiting(&svc, true, Duration::from_secs(20));
    svc.restart();
    // The new service starts at zero; the reconnected wait counts again.
    wait_for_waiting(&svc, true, Duration::from_secs(20));
    svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

/// A session with a desktop id and a report page of its own, last heard
/// from now.
fn quiet_session(svc: &Service, session: &str, host_ref: Option<&str>) {
    signal_with_ref(svc, session, host_ref);
    open_report(svc, &format!("page-of-{session}"), session);
}

fn signal_with_ref(svc: &Service, session: &str, host_ref: Option<&str>) {
    let reply = svc.post(
        "/signals",
        &json!({"session": session, "folder": "/work/project", "records_dir": "/work/config",
                "signal": "stop_idle", "host_ref": host_ref}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
}

fn open_report(svc: &Service, page: &str, session: &str) {
    let data = json!({"format": "markdown", "body": "B"});
    let reply = svc.publish_page(page, "report", data, session);
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// `quiet-sessions` with a short pause between its reads.
fn quiet_cli(svc: &Service) -> Command {
    let mut cmd = cli(svc);
    cmd.arg("quiet-sessions")
        .env("AGENT_OFFICE_RECHECK_MS", "50");
    cmd
}

/// How many times the service's quiet list was read.
fn quiet_reads(svc: &Service) -> usize {
    svc.log().matches("route=\"quiet_sessions\"").count()
}

fn wait_for_first_read(svc: &Service) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while quiet_reads(svc) == 0 {
        assert!(Instant::now() < deadline, "no first read: {}", svc.log());
        thread::sleep(Duration::from_millis(20));
    }
}

fn last_hook_ms(svc: &Service, session: &str) -> Value {
    svc.get(&format!("/sessions/{session}")).body["last_hook_ms"].clone()
}

#[test]
fn quiet_sessions_prints_one_line_each() {
    let svc = Service::start();
    quiet_session(&svc, "session-b", Some("local_b-1"));
    svc.message("page-of-session-b", "c1");
    // Quiet too, but it's the caller.
    quiet_session(&svc, SESSION, Some("local_a-1"));
    let output = quiet_cli(&svc).assert().code(0).get_output().clone();
    assert!(output.stderr.is_empty(), "{output:?}");
    let mut line = one_line(&output.stdout);
    let message = line.as_object_mut().unwrap().remove("message").unwrap();
    assert!(
        message
            .as_str()
            .unwrap()
            .starts_with("agent-office reconnect for session session-b."),
        "{message}"
    );
    assert_eq!(
        line,
        json!({
            "id": "session-b",
            "label": "project",
            "turn": "idle",
            "last_hook_ms": last_hook_ms(&svc, "session-b"),
            "held": 1,
            "pages": [{"id": "page-of-session-b", "title": "A Page"}],
            "send_to": "local_b-1",
            "reason": null,
        })
    );
    assert_eq!(quiet_reads(&svc), 2);
    // It took nothing.
    assert_eq!(
        svc.get("/answers/held?session=session-b").body["count"],
        json!(1)
    );

    // One line each, in the service's order: the latest first.
    thread::sleep(Duration::from_millis(5));
    quiet_session(&svc, "session-c", Some("local_c-1"));
    let output = quiet_cli(&svc).assert().code(0).get_output().clone();
    let ids: Vec<Value> = lines(&output.stdout)
        .iter()
        .map(|l| l["id"].clone())
        .collect();
    assert_eq!(ids, ["session-c", "session-b"]);
}

#[test]
fn quiet_sessions_drops_one_that_starts_listening() {
    let svc = Service::start();
    quiet_session(&svc, "session-b", Some("local_b-1"));
    quiet_session(&svc, "session-c", Some("local_c-1"));
    let child = spawn(
        &svc,
        &["quiet-sessions"],
        &[("AGENT_OFFICE_RECHECK_MS", "8000")],
    );
    wait_for_first_read(&svc);
    let _wait = svc.events_for("session-b");
    // Another becomes quiet between the reads: it is in one read only.
    quiet_session(&svc, "session-d", Some("local_d-1"));
    // What is printed is what the second read gave.
    open_report(&svc, "second-page", "session-c");
    assert_eq!(quiet_reads(&svc), 1, "the pause was over too soon");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    let line = one_line(out.as_bytes());
    assert_eq!(line["id"], "session-c");
    assert_eq!(line["pages"].as_array().unwrap().len(), 2, "{line}");
    assert_eq!(quiet_reads(&svc), 2);
}

#[test]
fn quiet_sessions_prints_nothing_when_the_second_read_fails() {
    let mut svc = Service::start();
    quiet_session(&svc, "session-b", Some("local_b-1"));
    let child = spawn(
        &svc,
        &["quiet-sessions"],
        &[("AGENT_OFFICE_RECHECK_MS", "8000")],
    );
    wait_for_first_read(&svc);
    svc.stop();
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 4, "{err}");
    assert!(out.is_empty(), "{out}");
    let err: Value = serde_json::from_str(err.trim()).unwrap();
    assert_eq!(err["code"], "unreachable");
}

#[test]
fn quiet_sessions_prints_nothing_when_all_listen() {
    let svc = Service::start();
    quiet_session(&svc, "session-b", Some("local_b-1"));
    let _wait = svc.events_for("session-b");
    let output = quiet_cli(&svc).assert().code(0).get_output().clone();
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(quiet_reads(&svc), 1);
}

#[test]
fn quiet_sessions_leaves_out_the_caller() {
    let svc = Service::start();
    quiet_session(&svc, SESSION, Some("local_a-1"));
    let output = quiet_cli(&svc).assert().code(0).get_output().clone();
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(quiet_reads(&svc), 1);
}

#[test]
fn quiet_sessions_runs_without_a_session_id() {
    let svc = Service::start();
    quiet_session(&svc, SESSION, Some("local_a-1"));
    let output = quiet_cli(&svc)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .assert()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(one_line(&output.stdout)["id"], SESSION);
}

#[test]
fn quiet_sessions_give_a_reason_without_an_address() {
    let svc = Service::start();
    quiet_session(&svc, "session-none", None);
    quiet_session(&svc, "session-other-form", Some("other_1"));
    quiet_session(&svc, "session-moved", Some("local_1"));
    // Later sessions with the same references, owning no page. A reference
    // not in the host's form has no address, moved on or not.
    thread::sleep(Duration::from_millis(5));
    signal_with_ref(&svc, "later-1", Some("local_1"));
    signal_with_ref(&svc, "later-2", Some("other_1"));
    let output = quiet_cli(&svc).assert().code(0).get_output().clone();
    let mut found = lines(&output.stdout);
    found.sort_by_key(|l| l["id"].to_string());
    let reasons: Vec<(&str, &str)> = found
        .iter()
        .map(|l| {
            assert_eq!(l["send_to"], Value::Null, "{l}");
            assert_eq!(l["message"], Value::Null, "{l}");
            (l["id"].as_str().unwrap(), l["reason"].as_str().unwrap())
        })
        .collect();
    assert_eq!(
        reasons,
        [
            ("session-moved", "moved_on"),
            ("session-none", "no_address"),
            ("session-other-form", "no_address"),
        ]
    );
}

/// The next event on `events` that isn't a `listening_changed`: a `wait`
/// that connects sends one, wherever it falls among the others.
fn next_but_listening(events: &mut common::Events) -> Value {
    loop {
        let event = events.next().data["event"].clone();
        if event["type"] != "listening_changed" {
            return event;
        }
    }
}

#[test]
fn wait_ignores_session_and_pin_events() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let cookie = svc.pair_browser();
    let mut events = svc.events();
    let mut child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    wait_for_waiting(&svc, true, Duration::from_secs(20));
    // The session's turn changes and one of its pages is pinned.
    let hooked = svc.post(
        "/signals",
        &json!({"session": SESSION, "folder": svc.tmp().join("repo"),
                "records_dir": svc.tmp().join("config"), "signal": "prompt"}),
    );
    assert_eq!(hooked.status, 204, "{}", hooked.body);
    let pinned = svc.browser(
        "PUT",
        "/api/pages/p1/pin",
        Some(&cookie),
        &json!({"pinned": true}),
    );
    assert_eq!(pinned.status, 200, "{}", pinned.text());
    // Both events went out to every subscriber, `wait` included.
    assert_eq!(
        next_but_listening(&mut events),
        json!({"type": "session_changed", "session": SESSION, "turn": "busy"})
    );
    assert_eq!(
        next_but_listening(&mut events),
        json!({"type": "page_pinned", "page": "p1", "pinned": true})
    );
    thread::sleep(Duration::from_millis(500));
    assert!(child.try_wait().unwrap().is_none(), "wait returned early");
    assert!(waiting(&svc));
    // Only a held answer ends it.
    svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

#[test]
fn wait_ignores_listening_events() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let mut events = svc.events();
    let mut child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    let listening = |session: &str| json!({"type": "listening_changed", "session": session});
    assert_eq!(events.next().data["event"], listening(SESSION));
    // A second wait for the session, and one for another session, connect
    // and disconnect. Only the other session's send events.
    let second = svc.events_for(SESSION);
    let other = svc.events_for("session-b");
    assert_eq!(events.next().data["event"], listening("session-b"));
    drop(second);
    drop(other);
    assert_eq!(events.next().data["event"], listening("session-b"));
    thread::sleep(Duration::from_millis(500));
    assert!(child.try_wait().unwrap().is_none(), "wait returned early");
    assert!(waiting(&svc));
    // Only a held answer ends it.
    svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

#[test]
fn killed_wait_leaves_answer_held() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let mut child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    wait_for_waiting(&svc, true, Duration::from_secs(20));
    // The session closes: its background wait is killed before any answer.
    child.kill().unwrap();
    child.wait().unwrap();
    wait_for_waiting(&svc, false, Duration::from_secs(20));
    let id = svc.message("p1", "c1");
    assert_eq!(status_of(&svc, &id), "held");
    assert_eq!(held(&svc)["count"], 1);
}

// ---- open ----

fn port(svc: &Service) -> u16 {
    svc.info()["port"].as_u64().unwrap() as u16
}

fn pair_code_hashes(svc: &Service) -> Vec<String> {
    common::db(&svc.home)
        .prepare("SELECT code_hash FROM pair_codes")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The pairing code at the end of `url`, after checking everything before
/// it is `prefix`.
#[cfg(debug_assertions)]
fn code_after<'a>(url: &'a str, prefix: &str) -> &'a str {
    let code = url
        .strip_prefix(prefix)
        .unwrap_or_else(|| panic!("{url} does not start with {prefix}"));
    assert!(
        code.len() == 43
            && code
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
        "{code}"
    );
    code
}

#[cfg(debug_assertions)]
fn sha256_hex(s: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A stand-in for `osascript`: writes its arguments, one per line, to
/// `<tmp>/opener-args` and its stdin to `<tmp>/opener-stdin`, echoes that
/// stdin to its stdout and stderr (so a leak would show if the launcher's
/// output were ever passed through), then exits with `exit_code`.
#[cfg(debug_assertions)]
fn opener(svc: &Service, exit_code: i32) -> String {
    use std::os::unix::fs::PermissionsExt;
    let dir = svc.tmp();
    let path = dir.join("opener.sh");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{args}'\ncat > '{stdin}'\ncat '{stdin}'\ncat '{stdin}' >&2\nexit {exit_code}\n",
        args = dir.join("opener-args").display(),
        stdin = dir.join("opener-stdin").display(),
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().into()
}

#[cfg(debug_assertions)]
#[test]
fn open_print_prints_pairing_url() {
    let svc = Service::start();
    let opener = opener(&svc, 0);
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &opener)
        .args(["open", "plan-1", "--print"])
        .assert()
        .success()
        .get_output()
        .clone();
    let line = one_line(&output.stdout);
    let url = line["url"].as_str().unwrap();
    assert_eq!(line.as_object().unwrap().len(), 1, "{line}");
    let prefix = format!("http://127.0.0.1:{}/pages/plan-1#pair=", port(&svc));
    let code = code_after(url, &prefix);
    // The code is a live one: its hash is stored, never the code itself.
    assert_eq!(pair_code_hashes(&svc), vec![sha256_hex(code)]);
    // Nothing was launched.
    assert!(!svc.tmp().join("opener-args").exists());
}

#[cfg(debug_assertions)]
#[test]
fn open_print_without_page_uses_root() {
    let svc = Service::start();
    let opener = opener(&svc, 0);
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &opener)
        .args(["open", "--print"])
        .assert()
        .success()
        .get_output()
        .clone();
    let line = one_line(&output.stdout);
    let prefix = format!("http://127.0.0.1:{}/#pair=", port(&svc));
    code_after(line["url"].as_str().unwrap(), &prefix);
    assert!(!svc.tmp().join("opener-args").exists());
}

/// A page id is agent-written and may start with "-": after `--` it is the
/// page id, never a flag (design D3, "Page ids after --").
#[cfg(debug_assertions)]
#[test]
fn open_takes_a_page_id_after_double_dash() {
    let svc = Service::start();
    let opener = opener(&svc, 0);
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &opener)
        .args(["open", "--print", "--", "-abc"])
        .assert()
        .success()
        .get_output()
        .clone();
    let line = one_line(&output.stdout);
    let prefix = format!("http://127.0.0.1:{}/pages/-abc#pair=", port(&svc));
    code_after(line["url"].as_str().unwrap(), &prefix);
    assert!(!svc.tmp().join("opener-args").exists());

    // A flag's name after `--` is a page id too, not the flag.
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &opener)
        .args(["open", "--print", "--", "--waiting"])
        .assert()
        .success()
        .get_output()
        .clone();
    let line = one_line(&output.stdout);
    let prefix = format!("http://127.0.0.1:{}/pages/--waiting#pair=", port(&svc));
    code_after(line["url"].as_str().unwrap(), &prefix);
}

/// A release build has no `--print`: clap refuses it as an unknown argument
/// (exit 2), so nothing is asked of the service and nothing is launched.
#[cfg(not(debug_assertions))]
#[test]
fn open_print_is_absent_in_release() {
    let svc = Service::start();
    let output = cli(&svc)
        .args(["open", "--print"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--print"));
    assert!(pair_code_hashes(&svc).is_empty());
}

#[cfg(debug_assertions)]
#[test]
fn open_passes_url_on_stdin_not_argv() {
    let svc = Service::start();
    let opener = opener(&svc, 0);
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &opener)
        .args(["open", "plan-1"])
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(one_line(&output.stdout), json!({"opened": true}));
    let args = std::fs::read_to_string(svc.tmp().join("opener-args")).unwrap();
    assert_eq!(args, "-\n");
    let stdin = std::fs::read_to_string(svc.tmp().join("opener-stdin")).unwrap();
    let url = stdin
        .strip_prefix("open location \"")
        .and_then(|s| s.strip_suffix("\"\n"))
        .unwrap_or_else(|| panic!("unexpected script: {stdin:?}"));
    let prefix = format!("http://127.0.0.1:{}/pages/plan-1#pair=", port(&svc));
    let code = code_after(url, &prefix);
    assert_eq!(pair_code_hashes(&svc), vec![sha256_hex(code)]);
    // The code is on no output either.
    assert!(!String::from_utf8_lossy(&output.stderr).contains(code));
}

#[cfg(debug_assertions)]
#[test]
fn open_launcher_failure_exits_1() {
    let svc = Service::start();
    let failing = opener(&svc, 3);
    let missing = svc.tmp().join("no-such-opener");
    for launcher in [failing.as_str(), &missing.to_string_lossy()] {
        let output = cli(&svc)
            .env("AGENT_OFFICE_TEST_OPENER", launcher)
            .args(["open", "plan-1"])
            .assert()
            .code(1)
            .get_output()
            .clone();
        assert!(output.stdout.is_empty(), "{launcher}");
        let err: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(err["code"], "launch_failed", "{launcher}");
        assert!(!err.to_string().contains("pair="), "{err}");
    }
}

/// With test hooks on, `open` never falls back to the real launcher.
#[cfg(debug_assertions)]
#[test]
fn open_with_test_hooks_and_no_opener_starts_nothing() {
    let svc = Service::start();
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_HOOKS", "1")
        .env_remove("AGENT_OFFICE_TEST_OPENER")
        .args(["open", "plan-1"])
        .assert()
        .code(1)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(
        err,
        json!({"code": "launch_failed", "detail": "test hooks are on and no test opener is set"})
    );
}

/// A launcher that never finishes is killed at the deadline, shortened here
/// by a debug-only override.
#[cfg(debug_assertions)]
#[test]
fn open_launcher_timeout_exits_1() {
    use std::os::unix::fs::PermissionsExt;
    let svc = Service::start();
    let path = svc.tmp().join("slow-opener.sh");
    std::fs::write(&path, "#!/bin/sh\ncat > /dev/null\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let started = Instant::now();
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &path)
        .env("AGENT_OFFICE_TEST_LAUNCH_TIMEOUT_MS", "500")
        .args(["open", "plan-1"])
        .timeout(Duration::from_secs(20))
        .assert()
        .code(1)
        .get_output()
        .clone();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(
        err,
        json!({"code": "launch_failed", "detail": "the launcher timed out"})
    );
}

#[cfg(debug_assertions)]
#[test]
fn open_print_waiting_targets_waiting_view() {
    let svc = Service::start();
    let opener = opener(&svc, 0);
    let output = cli(&svc)
        .env("AGENT_OFFICE_TEST_OPENER", &opener)
        .args(["open", "--waiting", "--print"])
        .assert()
        .success()
        .get_output()
        .clone();
    let line = one_line(&output.stdout);
    let prefix = format!("http://127.0.0.1:{}/waiting#pair=", port(&svc));
    let code = code_after(line["url"].as_str().unwrap(), &prefix);
    assert_eq!(pair_code_hashes(&svc), vec![sha256_hex(code)]);
    assert!(!svc.tmp().join("opener-args").exists());
}

#[test]
fn open_waiting_with_page_id_exits_2() {
    let svc = Service::start();
    for args in [
        ["open", "some-page", "--waiting"],
        ["open", "--waiting", "some-page"],
    ] {
        let output = cli(&svc).args(args).assert().code(2).get_output().clone();
        assert!(output.stdout.is_empty(), "{args:?}");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains("--waiting"), "{args:?}: {err}");
    }
    // The service was asked for nothing.
    assert!(pair_code_hashes(&svc).is_empty());
}

#[test]
fn open_bad_page_id_exits_2() {
    let svc = Service::start();
    let too_long = "a".repeat(65);
    for id in ["Bad Id", "UPPER", "a_b", "a/b", "", too_long.as_str()] {
        let output = cli(&svc)
            .args(["open", id])
            .assert()
            .code(2)
            .get_output()
            .clone();
        assert!(output.stdout.is_empty(), "{id}");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains("page id"), "{id}: {err}");
    }
    // The service was asked for nothing.
    assert!(pair_code_hashes(&svc).is_empty());
}

#[test]
fn open_exits_4_when_service_unreachable() {
    let mut svc = Service::start();
    // No `service.json`: the port is unknown, so nothing is asked.
    let info = agent_office::paths::service_json_path(&svc.home);
    let saved = std::fs::read(&info).unwrap();
    std::fs::remove_file(&info).unwrap();
    let output = cli(&svc)
        .args(["open", "plan-1"])
        .assert()
        .code(4)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unreachable");
    assert!(pair_code_hashes(&svc).is_empty());
    // A stopped service.
    std::fs::write(&info, saved).unwrap();
    svc.stop();
    let output = cli(&svc)
        .args(["open", "plan-1"])
        .assert()
        .code(4)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "unreachable");
}

/// `open` runs without a session id. In every build, with no session and
/// no service it gets as far as the socket (exit 4, where a command that
/// needs a session exits 2); in debug builds it also prints a URL. It never
/// launches a browser in a release build.
#[test]
fn open_needs_no_session() {
    let mut svc = Service::start();
    #[cfg(debug_assertions)]
    {
        let opener = opener(&svc, 0);
        let output = cli(&svc)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env("AGENT_OFFICE_TEST_OPENER", &opener)
            .args(["open", "--print"])
            .assert()
            .success()
            .get_output()
            .clone();
        assert!(one_line(&output.stdout)["url"].is_string());
        cli(&svc)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env("AGENT_OFFICE_TEST_OPENER", &opener)
            .arg("open")
            .assert()
            .success();
        assert!(svc.tmp().join("opener-args").exists());
    }
    svc.stop();
    cli(&svc)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .arg("open")
        .assert()
        .code(4);
    // For contrast, a command that needs a session refuses first.
    cli(&svc)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .arg("answers")
        .assert()
        .code(2);
}

// ---- delete ----

#[test]
fn delete_prints_id_and_last_version() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    svc.publish("p1", SESSION);
    let out = cli(&svc)
        .args(["delete", "p1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out), json!({"id": "p1", "last_version": 2}));
    let read = svc.get("/pages/p1");
    assert_eq!(read.status, 404);
    assert_eq!(read.body["code"], "not_found");
}

#[test]
fn delete_with_held_answer_exits_3() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let output = cli(&svc)
        .args(["delete", "p1"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "answers_pending");
    assert_eq!(err["detail"], "answers_pending: held=1 claimed=0");
    assert_eq!(status_of(&svc, &id), "held");
    // Once the answer is taken, the same delete goes through.
    cli(&svc).arg("take").assert().success();
    let out = cli(&svc)
        .args(["delete", "p1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out), json!({"id": "p1", "last_version": 1}));
    assert_eq!(svc.get("/pages/p1").status, 404);
}

#[test]
fn delete_work_page_without_force_exits_3() {
    let svc = Service::start();
    let reply = svc.publish_page("work", "work", json!({"summary": "s"}), SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let output = cli(&svc)
        .args(["delete", "work"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    let err: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(err["code"], "protected");
    assert_eq!(svc.get("/pages/work").status, 200);
    let out = cli(&svc)
        .args(["delete", "work", "--force"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out), json!({"id": "work", "last_version": 1}));
    assert_eq!(svc.get("/pages/work").status, 404);
}

#[test]
fn delete_bad_page_id_exits_2() {
    let mut svc = Service::start();
    // With the service stopped, any request would exit 4; a bad id exits 2
    // before one is made.
    svc.stop();
    let too_long = "a".repeat(65);
    for id in ["Bad Id", "UPPER", "a_b", "a/b", "", too_long.as_str()] {
        let output = cli(&svc)
            .args(["delete", id])
            .assert()
            .code(2)
            .get_output()
            .clone();
        assert!(output.stdout.is_empty(), "{id}");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains("page id"), "{id}: {err}");
    }
    // For contrast, a good id gets as far as the socket.
    cli(&svc).args(["delete", "p1"]).assert().code(4);
}

#[test]
fn asset_add_prints_the_id() {
    let svc = Service::start();
    let png = images::png(300, 200, None);
    std::fs::write(svc.tmp().join("mock.png"), &png).unwrap();
    for (file, stdin, existing) in [("mock.png", vec![], false), ("-", png.clone(), true)] {
        // It needs no session.
        let out = cli(&svc)
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .args(["asset", "add", file])
            .write_stdin(stdin)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        assert_eq!(
            one_line(&out),
            json!({"asset": common::sha256_hex(&png), "media_type": "image/png",
                   "width": 300, "height": 200, "bytes": png.len(), "existing": existing}),
            "{file}"
        );
    }
}

#[test]
fn asset_add_refusals_exit_codes() {
    let mut svc = Service::start();
    std::fs::write(svc.tmp().join("notes.txt"), images::TEXT).unwrap();
    std::fs::write(svc.tmp().join("big.png"), vec![0; 3 * 1024 * 1024]).unwrap();
    let limit = images::png(4, 4, Some(MAX_ASSET_BYTES));
    std::fs::write(svc.tmp().join("limit.png"), limit).unwrap();
    let add = |svc: &Service, file: &str| cli(svc).args(["asset", "add", file]).output().unwrap();

    let out = add(&svc, "notes.txt");
    assert_eq!(
        refusal(&out),
        json!({"code": "invalid_data", "detail": "invalid_data: body"})
    );
    // The service never hears the file's name.
    assert!(!svc.log().contains("notes.txt"), "{}", svc.log());

    // With the service stopped, any request would exit 4.
    svc.stop();
    // A missing file, and a folder.
    for file in ["missing.png", "."] {
        let out = add(&svc, file);
        assert_eq!(out.status.code(), Some(2), "{file}: {out:?}");
        assert!(out.stdout.is_empty(), "{file}");
        let err = String::from_utf8_lossy(&out.stderr);
        let expected = format!("error: FILE: can't read {file}: ");
        assert!(err.starts_with(&expected), "{err}");
    }
    let too_large = json!({"code": "too_large", "detail": "too_large: asset"});
    assert_eq!(refusal(&add(&svc, "big.png")), too_large);
    // Stdin that never ends is given up on, not read into memory.
    let mut endless = StdCommand::new(BIN);
    endless
        .envs(envs(&svc))
        .args(["asset", "add", "-"])
        .stdin(std::fs::File::open("/dev/zero").unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (code, out, err) = finish(endless.spawn().unwrap(), Duration::from_secs(20));
    assert_eq!((code, out.as_str()), (3, ""), "{err}");
    assert_eq!(serde_json::from_str::<Value>(&err).unwrap(), too_large);
    // For contrast, exactly 2 MiB gets as far as the socket.
    assert_eq!(add(&svc, "limit.png").status.code(), Some(4));
}

#[test]
fn asset_add_then_publish_options_with_mockups() {
    let svc = Service::start();
    let add = |file: &str, side: u32| {
        std::fs::write(svc.tmp().join(file), images::png(side, side, None)).unwrap();
        let out = cli(&svc).args(["asset", "add", file]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        one_line(&out.stdout)["asset"].as_str().unwrap().to_owned()
    };
    let publish = |first: &str, second: &str| {
        let option = |id: &str, asset: &str| json!({"id": id, "name": id, "images": [{"asset": asset, "alt": "The page"}]});
        let data = json!({"questions": [{"id": "q1", "title": "Pick a Layout",
                                         "options": [option("a", first), option("b", second)]}]});
        let out = cli(&svc)
            .args([
                "publish", "--id", "p1", "--type", "options", "--title", "Pick", "--data", "-",
            ])
            .write_stdin(data.to_string())
            .output()
            .unwrap();
        (data, out)
    };
    let one = add("one.png", 1);
    let two = add("two.png", 2);
    let (data, out) = publish(&one, &two);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(one_line(&out.stdout)["version"], 1);

    let (_, out) = publish(&common::sha256_hex(b"never added"), &two);
    assert_eq!(
        refusal(&out),
        json!({"code": "invalid_data",
               "detail": "invalid_data: questions[0].options[0].images[0].asset"})
    );
    let page = svc.get("/pages/p1").body;
    assert_eq!((&page["version"], &page["data"]), (&json!(1), &data));
}

/// The refusals alone tell an agent whose skill never named `why` what to
/// write, and hold none of the page's text.
#[test]
fn publish_refusals_about_a_why_say_what_to_do() {
    let svc = Service::start();
    let refused = |option: Value| {
        let data = json!({"questions": [
            {"id": "q1", "title": "Zebra Question", "options": [option]}]});
        let out = cli(&svc)
            .args([
                "publish", "--id", "p1", "--type", "options", "--title", "Zebra", "--data", "-",
            ])
            .write_stdin(data.to_string())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3));
        refusal(&out)
    };
    for (option, code, parts) in [
        (
            json!({"id": "a", "name": "Zebra Option", "recommended": true, "pros": ["Zebra"]}),
            "missing_why",
            &[
                "`why` (Markdown)",
                "full sentences",
                "beats the other options",
                "what it costs",
                "would change your pick",
                "fragment isn't enough",
                "don't drop `recommended`",
            ][..],
        ),
        (
            json!({"id": "a", "name": "Zebra Option", "why": "Zebra reason."}),
            "stray_why",
            &["If this is your pick, set its `recommended` to true"][..],
        ),
    ] {
        let refused = refused(option);
        assert_eq!(refused["code"], code);
        let detail = refused["detail"].as_str().unwrap();
        let start = format!("{code}: questions[0].options[0].why: ");
        assert!(detail.starts_with(&start), "{detail}");
        for part in parts {
            assert!(detail.contains(part), "{part}: {detail}");
        }
        assert!(!detail.contains("Zebra"), "{detail}");
    }
}

/// A choice of an ask has no `summary` to move a stray `why` to.
#[test]
fn stray_why_on_a_named_choice_names_its_effect() {
    let svc = Service::start();
    let ask = json!({"id": "a", "name": "Move the Cache", "change": "Move it to disk.", "choices": [
        {"name": "Move It", "effect": "The cache is cold for an hour.", "why": "It is quicker."},
        {"name": "Leave It", "effect": "It stays in memory."}]});
    let out = publish_data(&svc, "decisions", &json!({"asks": [ask]}));
    assert_eq!(out.status.code(), Some(3));
    let refused = refusal(&out);
    assert_eq!(refused["code"], "stray_why");
    let detail = refused["detail"].as_str().unwrap();
    assert!(
        detail.starts_with("stray_why: asks[0].choices[0].why: "),
        "{detail}"
    );
    assert!(
        detail.ends_with("move the text to its `summary`, or to `effect` on an ask's choice"),
        "{detail}"
    );
}

/// Publishes `data` as page `p1`, as an agent does.
fn publish_data(svc: &Service, page_type: &str, data: &Value) -> std::process::Output {
    cli(svc)
        .args(["publish", "--id", "p1", "--type", page_type])
        .args(["--title", "Zebra", "--data", "-"])
        .write_stdin(data.to_string())
        .output()
        .unwrap()
}

/// The refusals alone tell an agent whose skill knows neither kind of ask,
/// nor `recommend`, what to write, and hold none of the page's text.
#[test]
fn publish_refusals_about_unclear_buttons_say_what_to_do() {
    let svc = Service::start();
    let asks = json!({"asks": [{"id": "a", "name": "Zebra Ask", "change": "Zebra change.",
                                "reason": "Zebra reason.", "choices": ["Zebra", "Defer"]}]});
    let mut older = asks.clone();
    older["asks"][0].as_object_mut().unwrap().remove("choices");
    let draft = |id: &str| json!({"id": id, "target": "PR", "name": "Zebra", "text": "Zebra"});
    let drafts = json!({"drafts": [draft("a"), draft("b")]});
    let ask_parts = &[
        "`ifRejected`",
        "`effect`",
        "`why`",
        "`confirmOnly`",
        "never to skip writing effects",
        "a different `name` and `effect` for each",
        "two or more different ones",
        "true on the page, beside `asks`",
        "Defer, nor ending in \"(Recommended)\", no `ifRejected`",
        "only for a change you recommend",
        "never Approve, Reject, Defer, Yes or No, nor ending in \"(Recommended)\"",
        "put background and what the choice turns on in `change`",
    ][..];
    let draft_parts = &["`recommend`", "\"approve\"", "\"skip\"", "`why`"][..];
    for (page_type, data, path, parts) in [
        ("decisions", &asks, "asks[0].choices", ask_parts),
        ("decisions", &older, "asks[0].ifRejected", ask_parts),
        ("draft", &drafts, "drafts[0].recommend", draft_parts),
    ] {
        let out = publish_data(&svc, page_type, data);
        assert_eq!(out.status.code(), Some(3));
        let refused = refusal(&out);
        assert_eq!(refused["code"], "unclear_choice");
        let detail = refused["detail"].as_str().unwrap();
        let start = format!("unclear_choice: {path}: ");
        assert!(detail.starts_with(&start), "{detail}");
        for part in parts {
            assert!(detail.contains(part), "{part}: {detail}");
        }
        assert!(!detail.contains("Zebra"), "{detail}");
    }
}

/// The refusals alone tell an agent what to do instead, and hold none of
/// the page's text.
#[test]
fn type_change_refusals_say_what_to_do() {
    let svc = Service::start();
    let options = json!({"questions": [{"id": "q1", "title": "Zebra Question", "options": [
        {"id": "a", "name": "Zebra A"}, {"id": "b", "name": "Zebra B"}]}]});
    let mut plan = options.clone();
    plan["sections"] = json!([{"heading": "Zebra Section", "body": "Zebra body."}]);
    let publish = |id: &str, page_type: &str, data: &Value, session: &str| {
        cli(&svc)
            .args(["publish", "--id", id, "--type", page_type])
            .args(["--title", "Zebra", "--data", "-", "--session", session])
            .write_stdin(data.to_string())
            .output()
            .unwrap()
    };
    for (id, page_type, data, next, next_data, session, parts) in [
        (
            "board",
            "work",
            &json!({"summary": "Zebra summary"}),
            "options",
            &options,
            SESSION,
            &["`work`", "new id"][..],
        ),
        (
            "picks",
            "options",
            &options,
            "plan",
            &plan,
            "session-b",
            &["`options`", "publish it as", "another id"][..],
        ),
    ] {
        let first = publish(id, page_type, data, SESSION);
        assert_eq!(first.status.code(), Some(0), "{first:?}");
        let refused = refusal(&publish(id, next, next_data, session));
        assert_eq!(refused["code"], "type_change_refused");
        let detail = refused["detail"].as_str().unwrap();
        assert!(detail.starts_with("type_change_refused: "), "{detail}");
        for part in parts {
            assert!(detail.contains(part), "{part}: {detail}");
        }
        assert!(!detail.contains("Zebra"), "{detail}");
        // The page is as it was.
        let page = svc.get(&format!("/pages/{id}")).body;
        assert_eq!(page["version"], 1);
        assert_eq!(page["page_type"], page_type);
        assert_eq!(page["session"], SESSION);
    }
}

/// The refused ask, written again with only the fields the refusal names.
#[test]
fn cards_written_from_the_refusal_publish() {
    let svc = Service::start();
    let ask = |fields: Value| {
        let mut ask = json!({"id": "a", "name": "Move the Cache", "change": "Move it to disk."});
        for (key, value) in fields.as_object().unwrap() {
            ask[key] = value.clone();
        }
        json!({"asks": [ask]})
    };
    let refused = publish_data(&svc, "decisions", &ask(json!({"reason": "It is quicker."})));
    assert_eq!(refusal(&refused)["code"], "unclear_choice");
    for (version, fields) in [
        json!({"reason": "It is quicker.", "ifRejected": "It stays in memory."}),
        json!({"choices": [
            {"name": "Move It", "effect": "The cache is cold for an hour.",
             "recommended": true, "why": "It is quicker."},
            {"name": "Leave It", "effect": "It stays in memory."}]}),
    ]
    .into_iter()
    .enumerate()
    {
        let out = publish_data(&svc, "decisions", &ask(fields));
        assert!(out.status.success(), "{out:?}");
        assert_eq!(one_line(&out.stdout)["version"], version + 1);
    }
    let mut facts = ask(json!({"choices": ["Looks Right", "Question"]}));
    facts["confirmOnly"] = json!(true);
    let out = publish_data(&svc, "decisions", &facts);
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn publish_help_says_a_plain_publish_withdraws_the_request() {
    let out = Command::new(BIN)
        .args(["publish", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    // Help wraps long lines; compare with the white space folded.
    let help = String::from_utf8(out.stdout).unwrap();
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        // Clap drops the doc comment's final period.
        help.contains("; a publish without it withdraws the request"),
        "{help}"
    );
}

// ---- the plugin skill's examples ----

/// The skill's block page example publishes as a `blocks` page.
#[test]
fn plugin_skill_block_example_publishes() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugin/skills/agent-office/examples/blocks.data.json");
    let svc = Service::start();
    let out = cli(&svc)
        .args(["publish", "--id", "ex-blocks", "--type", "blocks"])
        .args(["--title", "Example", "--data"])
        .arg(&data)
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out)["version"], 1);
}

/// Runs one of the skill's shell examples as written, from the service's
/// temporary folder; returns what it printed.
fn run_example(svc: &Service, script: &str) -> Vec<u8> {
    let bin = Path::new(BIN).parent().unwrap().display();
    let out = StdCommand::new("/bin/sh")
        .args(["-ec", script])
        .current_dir(svc.tmp())
        .env_remove("AGENT_OFFICE_RECONNECT_MS")
        .env_remove("AGENT_OFFICE_RECHECK_MS")
        .env_remove(CODEX_IDS[0])
        .env_remove(CODEX_IDS[1])
        .envs(envs(svc))
        .env("PATH", format!("{bin}:/usr/bin:/bin"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{script}\n{out:?}");
    out.stdout
}

/// The skill's two mock-up commands run as written: the first adds each
/// file, and the second publishes once the ids it printed are filled in.
#[test]
fn plugin_skill_mockup_example_publishes() {
    let skill =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/skills/agent-office/SKILL.md");
    let skill = std::fs::read_to_string(skill).unwrap();
    let (_, section) = skill.split_once("\n## Mock-Ups\n").unwrap();
    let section = section.split("\n## ").next().unwrap();
    let scripts: Vec<&str> = section
        .split("```bash\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect();
    let [add, publish] = scripts[..] else {
        panic!("two commands, got {scripts:?}");
    };

    let svc = Service::start();
    let files: Vec<&str> = add
        .lines()
        .map(|l| l.strip_prefix("agent-office asset add ").unwrap())
        .collect();
    for (file, side) in files.iter().zip(1..) {
        std::fs::write(svc.tmp().join(file), images::png(side, side, None)).unwrap();
    }
    let printed = String::from_utf8(run_example(&svc, add)).unwrap();
    let mut publish = publish.to_owned();
    for (file, line) in files.iter().zip(printed.lines()) {
        let added: Value = serde_json::from_str(line).unwrap();
        let place = format!("<id of {file}>");
        assert!(publish.contains(&place), "the page names {file}");
        publish = publish.replace(&place, added["asset"].as_str().unwrap());
    }
    assert_eq!(one_line(&run_example(&svc, &publish))["version"], 1);
}

/// The skill's first publish command, the one agents copy most, runs as
/// written.
#[test]
fn plugin_skill_first_example_publishes() {
    let skill =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/skills/agent-office/SKILL.md");
    let skill = std::fs::read_to_string(skill).unwrap();
    let script = skill
        .split("```bash\n")
        .filter_map(|rest| rest.split("```").next())
        .find(|script| script.starts_with("agent-office publish --id cache-choice "))
        .unwrap();
    assert_eq!(
        one_line(&run_example(&Service::start(), script))["version"],
        1
    );
}

/// Every page example in the plugin's skill publishes as written, and the
/// checks, work and report pages keep the example state.
#[test]
fn plugin_skill_examples_publish() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/skills/agent-office/examples");
    let svc = Service::start();
    for page_type in [
        "options",
        "decisions",
        "plan",
        "draft",
        "checks",
        "work",
        "report",
    ] {
        let id = format!("ex-{page_type}");
        let data = dir.join(format!("{page_type}.data.json"));
        let state = dir.join(format!("{page_type}.state.json"));
        let mut args = vec![
            "publish".to_owned(),
            "--id".into(),
            id.clone(),
            "--type".into(),
            page_type.into(),
            "--title".into(),
            "Example".into(),
            "--data".into(),
            data.to_string_lossy().into(),
        ];
        let has_state = matches!(page_type, "checks" | "work" | "report");
        if has_state {
            args.extend(["--state".into(), state.to_string_lossy().into()]);
        }
        let out = cli(&svc)
            .args(&args)
            .assert()
            .code(0)
            .get_output()
            .stdout
            .clone();
        assert_eq!(one_line(&out)["version"], 1, "{page_type}");
        if has_state {
            let want: Value =
                serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
            assert_eq!(
                svc.get(&format!("/pages/{id}")).body["state"],
                want,
                "{page_type}"
            );
        }
    }
}

/// The ask shown in the skill's Decision Cards section publishes as written.
#[test]
fn plugin_skill_inline_ask_publishes() {
    let skill =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/skills/agent-office/SKILL.md");
    let skill = std::fs::read_to_string(skill).unwrap();
    let ask = skill
        .split("```json\n")
        .filter_map(|rest| rest.split("```").next())
        .find(|json| json.starts_with("{\"id\": \"upgrade\""))
        .unwrap();
    let svc = Service::start();
    let out = cli(&svc)
        .args(["publish", "--id", "ask", "--type", "decisions"])
        .args(["--title", "Example", "--data", "-"])
        .write_stdin(format!("{{\"asks\": [{ask}]}}"))
        .assert()
        .code(0)
        .get_output()
        .stdout
        .clone();
    assert_eq!(one_line(&out)["version"], 1);
}

// ---- reply and thread ----

/// Publishes a checks page `p1` and posts a person-made message to it;
/// returns the browser cookie and the message's id.
fn page_with_message(svc: &Service) -> (String, String) {
    svc.publish("p1", SESSION);
    let cookie = svc.pair_browser();
    let message = svc.person_message(&cookie, "p1", 1, "m1");
    (cookie, message)
}

/// Publishes an options page `opts` and submits an answer to it; returns
/// the Submit's id.
fn submit_on_options(svc: &Service) -> String {
    let reply = svc.publish_page("opts", "options", options_data(), SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = svc.post(
        "/answers",
        &json!({"page": "opts", "version": 1, "kind": "answer", "client_id": "s1",
                "data": {"answers": {"q1": "a"}}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

/// Runs `agent-office reply` with `text` on stdin; returns its one line.
fn reply_line(svc: &Service, page: &str, to: &str, text: &str) -> Value {
    one_line(
        &cli(svc)
            .args(["reply", page, "--to", to, "--text", "-"])
            .write_stdin(text.to_owned())
            .assert()
            .success()
            .get_output()
            .stdout,
    )
}

fn reply_texts(svc: &Service) -> Vec<String> {
    let db = common::db(&svc.home);
    let mut stmt = db.prepare("SELECT text FROM replies ORDER BY seq").unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The refusal a command printed on stderr, after checking it exited 3
/// with nothing on stdout.
fn refusal(output: &std::process::Output) -> Value {
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stderr).unwrap()
}

#[test]
fn reply_prints_id_and_thread() {
    let svc = Service::start();
    let (_, message) = page_with_message(&svc);
    let run = |svc: &Service| {
        one_line(
            &cli(svc)
                .args(["reply", "p1", "--to", &message, "--client-id", "c1"])
                .args(["--text", "-"])
                .write_stdin("line one\nline two \r\n\n")
                .assert()
                .success()
                .get_output()
                .stdout,
        )
    };
    let first = run(&svc);
    let id = first["id"].as_str().unwrap().to_owned();
    assert!(ulid::Ulid::from_string(&id).is_ok(), "{id}");
    assert_eq!(first, json!({"id": id, "thread": message}));
    // The same client id repeats the reply.
    assert_eq!(run(&svc), first);
    assert_eq!(reply_texts(&svc), ["line one\nline two "]);

    // From a file, with the default client id (a new ULID): leading line
    // breaks stay, only the final ones go.
    let file = svc.tmp().join("reply.md");
    std::fs::write(&file, "\n\nkept  \n\r\n").unwrap();
    let out = cli(&svc)
        .args(["reply", "p1", "--to", &message, "--text"])
        .arg(&file)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let second = one_line(&out);
    assert_ne!(second["id"], first["id"]);
    assert_eq!(second["thread"], message.as_str());
    assert_eq!(reply_texts(&svc), ["line one\nline two ", "\n\nkept  "]);
    let client_id: String = common::db(&svc.home)
        .query_row(
            "SELECT client_id FROM replies WHERE id = ?1",
            [second["id"].as_str().unwrap()],
            |r| r.get(0),
        )
        .unwrap();
    assert!(ulid::Ulid::from_string(&client_id).is_ok(), "{client_id}");
}

#[test]
fn reply_usage_errors_exit_2() {
    let mut svc = Service::start();
    // With the service stopped, any request would exit 4; each of these
    // exits 2 before one is made.
    svc.stop();
    let to = ulid::Ulid::generate().to_string();
    let missing = svc.tmp().join("missing.md");
    let missing = missing.to_string_lossy().into_owned();
    let latin1 = svc.tmp().join("latin1.md");
    std::fs::write(&latin1, b"caf\xe9").unwrap();
    let latin1 = latin1.to_string_lossy().into_owned();
    let cases: [(&[&str], &str); 5] = [
        (&["reply", "Bad Id", "--to", &to, "--text", "-"], "page id"),
        (&["reply", "p1", "--text", "-"], "--to"),
        (&["reply", "p1", "--to", &to], "--text"),
        (&["reply", "p1", "--to", &to, "--text", &missing], "--text"),
        (&["reply", "p1", "--to", &to, "--text", &latin1], "UTF-8"),
    ];
    for (args, says) in cases {
        let output = cli(&svc)
            .args(args)
            .write_stdin("hi")
            .assert()
            .code(2)
            .get_output()
            .clone();
        assert!(output.stdout.is_empty(), "{args:?}");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains(says), "{args:?}: {err}");
    }
    let output = cli(&svc)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args(["reply", "p1", "--to", &to, "--text", "-"])
        .write_stdin("hi")
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no session id"));
    // For contrast, a good command gets as far as the socket.
    cli(&svc)
        .args(["reply", "p1", "--to", &to, "--text", "-"])
        .write_stdin("hi")
        .assert()
        .code(4);
}

#[test]
fn reply_refusals_exit_3() {
    let svc = Service::start();
    let (cookie, message) = page_with_message(&svc);
    let submit = submit_on_options(&svc);
    svc.publish("theirs", "session-b");
    let other = svc.person_message(&cookie, "theirs", 1, "m1");

    let run = |page: &str, to: &str, text: &str, session: &str| {
        cli(&svc)
            .args([
                "reply",
                page,
                "--to",
                to,
                "--text",
                "-",
                "--session",
                session,
            ])
            .write_stdin(text.to_owned())
            .output()
            .unwrap()
    };
    let err = refusal(&run("opts", &submit, "hi", SESSION));
    assert_eq!(
        (err["code"].as_str(), err["detail"].as_str()),
        (Some("invalid_data"), Some("invalid_data: to"))
    );
    let err = refusal(&run("p1", &message, " \n \n", SESSION));
    assert_eq!(
        (err["code"].as_str(), err["detail"].as_str()),
        (Some("invalid_data"), Some("invalid_data: text"))
    );
    let err = refusal(&run("theirs", &other, "hi", SESSION));
    assert_eq!(err["code"], "not_owner");
    assert!(reply_texts(&svc).is_empty());
}

/// Runs `agent-office thread` and returns its lines.
fn thread_lines(svc: &Service, page: &str, answer: &str) -> Vec<Value> {
    lines(
        &cli(svc)
            .args(["thread", page, answer])
            .assert()
            .success()
            .get_output()
            .stdout,
    )
}

#[test]
fn thread_prints_entries_in_order() {
    let svc = Service::start();
    let (cookie, message) = page_with_message(&svc);
    let first = reply_line(&svc, "p1", &message, "first reply");
    // Entries are ordered by time; keep each a millisecond apart.
    thread::sleep(Duration::from_millis(5));
    let back = svc.browser(
        "POST",
        "/api/pages/p1/answers",
        Some(&cookie),
        &json!({"version": 1, "kind": "message", "client_id": "rb",
                "data": {"text": "reply back", "thread": message}}),
    );
    assert_eq!(back.status, 200, "{}", back.text());
    let back = back.json()["id"].as_str().unwrap().to_owned();
    thread::sleep(Duration::from_millis(5));
    let second = reply_line(&svc, "p1", &back, "second reply");
    assert_eq!(second["thread"], message.as_str());

    let entries = thread_lines(&svc, "p1", &back);
    let ids: Vec<&str> = entries.iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            message.as_str(),
            first["id"].as_str().unwrap(),
            back.as_str(),
            second["id"].as_str().unwrap(),
        ]
    );
    let with_made = |entry: &Value, mut want: Value| {
        want["made_ms"] = entry["made_ms"].clone();
        assert!(entry["made_ms"].is_i64(), "{entry}");
        assert_eq!(*entry, want);
    };
    with_made(
        &entries[0],
        json!({"id": message, "kind": "message", "by_person": true, "text": "from the owner"}),
    );
    with_made(
        &entries[1],
        json!({"id": first["id"], "kind": "reply", "by_person": false,
               "text": "first reply", "to": message}),
    );
    with_made(
        &entries[2],
        json!({"id": back, "kind": "message", "by_person": true, "text": "reply back"}),
    );
    with_made(
        &entries[3],
        json!({"id": second["id"], "kind": "reply", "by_person": false,
               "text": "second reply", "to": back}),
    );
    // Reading changes nothing: the reply-back is still Held.
    assert_eq!(status_of(&svc, &back), "held");
}

#[test]
fn thread_prints_ask_on_an_ask() {
    let svc = Service::start();
    let reply = svc.publish_page("opts", "options", options_data(), SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let cookie = svc.pair_browser();
    let anchor = json!({"item": {"kind": "option", "of": "q1", "id": "a"}, "quote": "A"});
    let comment = |client_id: &str, data: Value| {
        let sent = svc.browser(
            "POST",
            "/api/pages/opts/answers",
            Some(&cookie),
            &json!({"version": 1, "kind": "comment", "client_id": client_id,
                    "data": data, "anchor": anchor}),
        );
        assert_eq!(sent.status, 200, "{}", sent.text());
        sent.json()["id"].as_str().unwrap().to_owned()
    };
    let ask = comment("c1", json!({"text": "Why this one?", "ask": true}));
    let reply = reply_line(&svc, "opts", &ask, "It is faster.");

    let entries = thread_lines(&svc, "opts", &ask);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(
        entries[0],
        json!({"id": ask, "kind": "comment", "by_person": true,
               "made_ms": entries[0]["made_ms"], "text": "Why this one?",
               "anchor": anchor, "ask": true})
    );
    assert_eq!(
        entries[1],
        json!({"id": reply["id"], "kind": "reply", "by_person": false,
               "made_ms": entries[1]["made_ms"], "text": "It is faster.", "to": ask})
    );

    // A plain comment has no `ask`.
    let plain = comment("c2", json!({"text": "Too long."}));
    let entries = thread_lines(&svc, "opts", &plain);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(
        entries[0],
        json!({"id": plain, "kind": "comment", "by_person": true,
               "made_ms": entries[0]["made_ms"], "text": "Too long.", "anchor": anchor})
    );
}

#[test]
fn thread_of_unreplied_message_prints_it_alone() {
    let svc = Service::start();
    let (_, message) = page_with_message(&svc);
    let entries = thread_lines(&svc, "p1", &message);
    assert_eq!(entries.len(), 1, "{entries:?}");
    let made_ms = entries[0]["made_ms"].as_i64().unwrap();
    assert_eq!(
        entries[0],
        json!({"id": message, "kind": "message", "by_person": true, "made_ms": made_ms,
               "text": "from the owner"})
    );
    assert_eq!(status_of(&svc, &message), "held");
}

#[test]
fn thread_usage_errors_exit_2() {
    let mut svc = Service::start();
    svc.stop();
    let answer = ulid::Ulid::generate().to_string();
    let cases: [(&[&str], &str); 3] = [
        (&["thread", "Bad Id", &answer], "page id"),
        (&["thread", "p1"], "ANSWER"),
        (&["thread", "p1", ""], "ANSWER"),
    ];
    for (args, says) in cases {
        let output = cli(&svc).args(args).assert().code(2).get_output().clone();
        assert!(output.stdout.is_empty(), "{args:?}");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains(says), "{args:?}: {err}");
    }
    let output = cli(&svc)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args(["thread", "p1", &answer])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no session id"));
    // For contrast, a good command gets as far as the socket.
    cli(&svc).args(["thread", "p1", &answer]).assert().code(4);
}

#[test]
fn thread_refusals_exit_3() {
    let svc = Service::start();
    let (_, message) = page_with_message(&svc);
    let submit = submit_on_options(&svc);
    let run = |args: &[&str]| cli(&svc).args(args).output().unwrap();

    let err = refusal(&run(&["thread", "opts", &submit]));
    assert_eq!(
        (err["code"].as_str(), err["detail"].as_str()),
        (Some("invalid_data"), Some("invalid_data: answer"))
    );
    let err = refusal(&run(&["thread", "p1", &message, "--session", "session-b"]));
    assert_eq!(err["code"], "not_owner");
    let err = refusal(&run(&["thread", "nope", &message]));
    assert_eq!(err["code"], "not_found");
}

/// Sends a person-made reply-back in the thread `thread` on version 1 of
/// `page`; returns its answer id.
fn reply_back(
    svc: &Service,
    cookie: &str,
    page: &str,
    client_id: &str,
    text: &str,
    thread: &str,
) -> String {
    let reply = svc.browser(
        "POST",
        &format!("/api/pages/{page}/answers"),
        Some(cookie),
        &json!({"version": 1, "kind": "message", "client_id": client_id,
                "data": {"text": text, "thread": thread}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()["id"].as_str().unwrap().to_owned()
}

#[test]
fn take_prints_reply_back_with_its_thread() {
    let svc = Service::start();
    let (cookie, message) = page_with_message(&svc);
    // The agent takes the message and answers it in its thread.
    let taken = one_line(&cli(&svc).arg("take").assert().success().get_output().stdout);
    assert_eq!(taken["id"], message.as_str());
    reply_line(&svc, "p1", &message, "on it");
    let back = reply_back(&svc, &cookie, "p1", "rb", "thanks", &message);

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
    // Exactly the usual eight fields; the thread rides inside `data`.
    assert_eq!(
        line,
        json!({
            "id": back, "page": "p1", "version": 1, "kind": "message",
            "data": {"text": "thanks", "thread": message}, "anchor": null,
            "made_ms": made_ms, "by_person": true,
        })
    );
    assert_eq!(status_of(&svc, &back), "taken");
}

#[test]
fn wait_ignores_reply_events() {
    let svc = Service::start();
    let (_, message) = page_with_message(&svc);
    // Taken first, so nothing is held when the wait starts.
    cli(&svc).arg("take").assert().success();
    let mut events = svc.events();
    let mut child = spawn(&svc, &["wait", "--timeout", "60"], &[]);
    wait_for_waiting(&svc, true, Duration::from_secs(20));
    // The session replies on its page.
    let reply = reply_line(&svc, "p1", &message, "on it");
    // The event went out to every subscriber, `wait` included.
    assert_eq!(
        next_but_listening(&mut events),
        json!({"type": "reply_added", "reply": reply["id"], "page": "p1",
               "thread": message, "session": SESSION})
    );
    thread::sleep(Duration::from_millis(500));
    assert!(child.try_wait().unwrap().is_none(), "wait returned early");
    assert!(waiting(&svc));
    // Only a held answer ends it.
    svc.message("p1", "c1");
    let (code, out, err) = finish(child, Duration::from_secs(20));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"held": 1}));
}

// ---- Update ----

/// The release the update tests install.
const NEW: &str = "0.1.1-pre.2";

/// A feed folder holding a fake release of [`NEW`], and its server.
fn feed_with_release() -> (tempfile::TempDir, common::FeedServer, common::FakeRelease) {
    let feed = common::short_tmp();
    let release = common::fake_release(feed.path(), NEW, 0);
    let server = common::feed_server(feed.path());
    (feed, server, release)
}

/// The user folder the update tests give as `HOME`, so the LaunchAgent
/// plist the command reads is a test one.
fn user_home(svc: &Service) -> std::path::PathBuf {
    svc.tmp().join("user")
}

/// Where the fake `launchctl` (and the fake release's `service install`)
/// log their calls.
fn launchctl_log(svc: &Service) -> std::path::PathBuf {
    svc.tmp().join("launchctl.log")
}

fn launchctl_calls(svc: &Service) -> Vec<String> {
    std::fs::read_to_string(launchctl_log(svc))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// `agent-office update <args>` on `svc`'s home, under test hooks with the
/// feed, the test key, the fake `codesign` and `launchctl`, a test `HOME`,
/// plus `extra`.
fn update_cli(
    svc: &Service,
    server: &common::FeedServer,
    args: &[&str],
    extra: &[(&str, &str)],
) -> std::process::Output {
    let user = user_home(svc);
    let log = launchctl_log(svc);
    let mut more = vec![
        ("HOME", user.to_str().unwrap()),
        ("AGENT_OFFICE_TEST_LAUNCHCTL", common::FAKE_LAUNCHCTL),
        ("AO_FAKE_LAUNCHCTL_LOG", log.to_str().unwrap()),
    ];
    more.extend_from_slice(extra);
    cli(svc)
        .envs(common::update_envs(server, &more))
        .arg("update")
        .args(args)
        .output()
        .unwrap()
}

/// The `{code, detail}` a failed command wrote on stderr (its last line).
fn error_of(out: &std::process::Output) -> Value {
    let err = String::from_utf8_lossy(&out.stderr);
    serde_json::from_str(err.lines().last().unwrap_or_default())
        .unwrap_or_else(|_| panic!("stderr: {err}"))
}

/// Whether the feed served any release archive.
fn downloaded(server: &common::FeedServer) -> bool {
    server.requests().iter().any(|r| r.ends_with(".tar.gz"))
}

/// `update_state`'s `last_install`, read from the database.
fn last_install(home: &Path) -> Option<Value> {
    let json: Option<String> = common::db(home)
        .query_row(
            "SELECT last_install_json FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    json.map(|j| serde_json::from_str(&j).unwrap())
}

/// Writes the test user's installed app's `agent-office`, a script
/// reporting `version`.
fn installed_binary(home: &Path, version: &str) {
    use std::os::unix::fs::PermissionsExt;
    // An installed service's home exists; the binary is outside it.
    std::fs::create_dir_all(home).unwrap();
    let binary = common::installed_binary(home);
    std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
    std::fs::write(
        &binary,
        format!("#!/bin/sh\necho \"agent-office {version}\"\n"),
    )
    .unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Writes the test user's LaunchAgent plist for a service on `home`.
fn launch_agent(svc: &Service, home: &Path) -> std::path::PathBuf {
    let dir = user_home(svc).join("Library/LaunchAgents");
    std::fs::create_dir_all(&dir).unwrap();
    let plist = dir.join(format!("{}.plist", agent_office::launchd::LABEL));
    let targets = agent_office::launchd::Targets {
        logs: svc.tmp().join("logs"),
        ..agent_office::launchd::Targets::for_user(&user_home(svc), home.to_owned())
    };
    let text = agent_office::launchd::render_plist(&targets, agent_office::launchd::DEFAULT_PATH);
    std::fs::write(&plist, text).unwrap();
    plist
}

/// An installed service on `svc`'s home, stopped: the binary reporting
/// `version` and the LaunchAgent plist.
fn installed_service(svc: &Service, version: &str) -> std::path::PathBuf {
    installed_binary(&svc.home, version);
    launch_agent(svc, &svc.home)
}

fn service_lock_held(home: &Path) -> bool {
    agent_office::service::lock::is_held(&agent_office::paths::lock_path(home)).unwrap()
}

fn bootout_line() -> String {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    format!(
        "launchctl bootout gui/{uid}/{}",
        agent_office::launchd::LABEL
    )
}

/// Opening the store for an update ends a run the stopped service left
/// behind, as a service start does.
#[test]
fn update_check_ends_a_leftover_run() {
    use std::os::unix::process::CommandExt;
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    installed_service(&svc, "0.1.0");
    // Its command line is a resume of the session, and it leads its group.
    let mut child = StdCommand::new("/bin/sh")
        .args(["-c", "sleep 60; :", "sh", "--resume", SESSION])
        .process_group(0)
        .spawn()
        .unwrap();
    {
        let store = ao_core::Store::open(&agent_office::paths::db_path(&svc.home)).unwrap();
        let session = ao_core::model::SessionId::parse(SESSION).unwrap();
        store
            .record_signal(
                &session,
                &agent_office::host::default_id(),
                svc.tmp(),
                svc.tmp(),
                ao_core::sessions::Signal::Start,
                false,
                None,
                None,
                None,
                1,
            )
            .unwrap();
        let now = agent_office::service::store_thread::now_ms();
        let run = store.open_bare_run(&session, now).unwrap();
        store.set_run_pid(&run, child.id()).unwrap();
    }
    let out = update_cli(
        &svc,
        &server,
        &["--check"],
        &[("AGENT_OFFICE_RUN_GRACE_MS", "200")],
    );
    let ended = child.try_wait().unwrap().is_some();
    if !ended {
        // SAFETY: a negative pid names the group this test started.
        unsafe { libc::kill(-libc::pid_t::try_from(child.id()).unwrap(), libc::SIGKILL) };
        child.wait().unwrap();
    }
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(ended, "the run's process is still going");
    let outcome: Option<String> = common::db(&svc.home)
        .query_row("SELECT outcome FROM runs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(outcome.as_deref(), Some("service-restarted"));
}

#[test]
fn update_check_prints_without_installing() {
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    installed_service(&svc, "0.1.0");
    let out = update_cli(&svc, &server, &["--check"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        one_line(&out.stdout),
        json!({
            "version": "0.1.0",
            "latest": {
                "version": NEW,
                "url": agent_office::update::release_page(&format!("v{NEW}")),
            },
            "available": true,
            "mode": "notify",
            "channel": "prerelease",
            "last_error": null,
            "last_install": null,
            "plist_outdated": null,
        })
    );
    assert!(
        server
            .requests()
            .contains(&"/update-feed/prerelease.json".to_owned())
    );
    assert!(!downloaded(&server), "{:?}", server.requests());
    assert!(!svc.home.join("updates").exists());
    assert!(launchctl_calls(&svc).is_empty());
    // The check was recorded, and nothing else.
    let latest: Option<String> = common::db(&svc.home)
        .query_row(
            "SELECT latest_version FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(latest.as_deref(), Some(NEW));
    assert_eq!(last_install(&svc.home), None);
    assert!(!service_lock_held(&svc.home));
}

#[test]
fn update_channel_sets_channel_first() {
    // The feed has only a prerelease manifest; a dev build follows the
    // prerelease channel until one is picked.
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    installed_service(&svc, "0.1.0");
    let out = update_cli(&svc, &server, &["--check", "--channel", "stable"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        one_line(&out.stdout),
        json!({
            "version": "0.1.0",
            "latest": null,
            "available": false,
            "mode": "notify",
            "channel": "stable",
            "last_error": null,
            "last_install": null,
            "plist_outdated": null,
        })
    );
    let requests = server.requests();
    assert!(
        requests.contains(&"/update-feed/stable.json".to_owned()),
        "{requests:?}"
    );
    assert!(
        !requests.iter().any(|r| r.contains("prerelease")),
        "{requests:?}"
    );
    let channel: Option<String> = common::db(&svc.home)
        .query_row("SELECT channel FROM update_setting WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(channel.as_deref(), Some("stable"));
}

#[test]
fn update_check_with_to_exits_2() {
    let svc = Service::new(&[]);
    cli(&svc)
        .args(["update", "--check", "--to", NEW])
        .assert()
        .code(2);
}

#[test]
fn update_to_refuses_older_version() {
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    // The installed binary is newer than the release on offer.
    installed_service(&svc, "9.0.0");
    let out = update_cli(&svc, &server, &["--to", NEW], &[]);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    assert_eq!(error_of(&out)["code"], "nothing_to_install");
    assert!(!downloaded(&server), "{:?}", server.requests());
    // Nothing to install isn't an install: it records nothing.
    assert_eq!(last_install(&svc.home), None);

    // A version the channel doesn't name is refused the same way.
    installed_binary(&svc.home, "0.1.0");
    let out = update_cli(&svc, &server, &["--to", "0.1.1-pre.9"], &[]);
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(error_of(&out)["code"], "nothing_to_install");
    assert!(!downloaded(&server), "{:?}", server.requests());
    assert!(!svc.home.join("update-state.json").exists());
    assert!(launchctl_calls(&svc).is_empty());
}

#[test]
fn update_to_refuses_bad_version_as_usage_error() {
    let svc = Service::new(&[]);
    let long = format!("1.0.0-{}", "a".repeat(60));
    for to in ["not-a-version", "", long.as_str()] {
        cli(&svc).args(["update", "--to", to]).assert().code(2);
    }
    assert!(!svc.home.exists());
}

#[test]
fn update_cli_refuses_other_build_on_stopped_path() {
    // Outside test hooks, the stopped path runs only as the installed
    // binary or a build of the same version, since it opens (and may
    // migrate) the live database with its own build.
    let svc = Service::new(&[]);
    let plain = |args: &[&str]| {
        cli(&svc)
            .env_remove("AGENT_OFFICE_TEST_HOOKS")
            .env("HOME", user_home(&svc))
            .arg("update")
            .args(args)
            .output()
            .unwrap()
    };
    installed_service(&svc, "0.1.0");
    for args in [&[][..], &["--check"]] {
        let out = plain(args);
        assert_eq!(out.status.code(), Some(3), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert_eq!(
            error_of(&out),
            json!({"code": "nothing_to_install", "detail": "run the installed agent-office"}),
            "{args:?}"
        );
    }
    // Refused before the store is opened or the lock taken.
    assert!(!agent_office::paths::db_path(&svc.home).exists());
    assert!(!agent_office::paths::lock_path(&svc.home).exists());

    // The installed binary reporting this build's version passes; with no
    // feed in a debug build, the check records `fetch_failed`.
    installed_binary(&svc.home, agent_office::version::VERSION);
    let out = plain(&["--check"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        one_line(&out.stdout)["version"],
        agent_office::version::VERSION
    );
}

#[test]
fn update_cli_refuses_home_without_service() {
    let (_feed, server, _release) = feed_with_release();
    let refused = |svc: &Service, why: &str| {
        let out = update_cli(svc, &server, &[], &[]);
        assert_eq!(out.status.code(), Some(3), "{why}");
        assert!(out.stdout.is_empty(), "{why}");
        let error = error_of(&out);
        assert_eq!(error["code"], "nothing_to_install", "{why}");
        assert_eq!(
            error["detail"], "no installed service in this home",
            "{why}"
        );
    };

    // No home at all: nothing is created.
    let svc = Service::new(&[]);
    refused(&svc, "missing home");
    assert!(!svc.home.exists());

    // A home with no installed binary.
    std::fs::create_dir_all(&svc.home).unwrap();
    launch_agent(&svc, &svc.home);
    refused(&svc, "no binary");

    // An installed binary, but the LaunchAgent runs a service elsewhere.
    installed_binary(&svc.home, "0.1.0");
    let elsewhere = svc.tmp().join("other-home");
    std::fs::create_dir_all(&elsewhere).unwrap();
    launch_agent(&svc, &elsewhere);
    refused(&svc, "plist for another home");

    // An installed binary and no LaunchAgent at all.
    std::fs::remove_dir_all(user_home(&svc)).unwrap();
    refused(&svc, "no plist");

    // Refused before the store is opened, the lock taken or anything fetched.
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    assert!(!agent_office::paths::db_path(&svc.home).exists());
    assert!(!agent_office::paths::lock_path(&svc.home).exists());
    assert!(launchctl_calls(&svc).is_empty());
}

#[test]
fn update_cli_installs_and_reports_new_version() {
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    installed_service(&svc, "0.1.0");
    let out = update_cli(&svc, &server, &[], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(one_line(&out.stdout), json!({"installed": NEW}));
    assert!(downloaded(&server));
    // The job was booted out before the release's own `service install`
    // ran, and that ran once `service.lock` was free.
    assert_eq!(
        launchctl_calls(&svc),
        [bootout_line(), "release service install".to_owned()]
    );
    let bin = svc.home.join(format!(
        "updates/{NEW}/release/agent-office-{NEW}/Agent Office.app/Contents/MacOS"
    ));
    assert_eq!(
        std::fs::read_to_string(bin.join("install.log")).unwrap(),
        "service install\n"
    );
    assert_eq!(
        std::fs::read_to_string(bin.join("lock.log")).unwrap(),
        "0\n"
    );
    // A record copy of the database was written.
    assert!(
        svc.home
            .join(format!("backups/agent-office-pre-{NEW}.sqlite"))
            .is_file()
    );
    // The new service records the outcome when it starts, from the state
    // file; the CLI's own path never sets `installing`.
    let state: Value =
        serde_json::from_slice(&std::fs::read(svc.home.join("update-state.json")).unwrap())
            .unwrap();
    assert_eq!(state["to"], NEW);
    assert_eq!(state["from"], "0.1.0");
    assert_eq!(state["auto"], false);
    let installing: Option<String> = common::db(&svc.home)
        .query_row(
            "SELECT installing_json FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(installing, None);
    assert_eq!(last_install(&svc.home), None);
    assert!(!service_lock_held(&svc.home));
}

#[test]
fn update_cli_install_failure_restarts_old_service() {
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    let plist = installed_service(&svc, "0.1.0");
    let out = update_cli(&svc, &server, &[], &[("AO_FAKE_INSTALL_EXIT", "1")]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(error_of(&out)["code"], "swap_failed");
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    assert_eq!(
        launchctl_calls(&svc),
        [
            bootout_line(),
            "release service install".to_owned(),
            bootout_line(),
            format!(
                "lsregister -f {}",
                user_home(&svc)
                    .join("Applications/Agent Office.app")
                    .display()
            ),
            format!("launchctl bootstrap gui/{uid} {}", plist.display()),
        ]
    );
    // The state file stays for the next start to record; nothing recorded
    // `swap_failed`.
    let state: Value =
        serde_json::from_slice(&std::fs::read(svc.home.join("update-state.json")).unwrap())
            .unwrap();
    assert_eq!(state["to"], NEW);
    assert_eq!(last_install(&svc.home), None);
}

/// `<home>/updates/previous/Agent Office.app`, where an install keeps the
/// app it replaces.
fn kept_app(home: &Path) -> std::path::PathBuf {
    home.join("updates/previous/Agent Office.app")
}

#[test]
fn update_cli_keeps_previous_app() {
    let (_feed, server, _release) = feed_with_release();
    let svc = Service::new(&[]);
    installed_service(&svc, "0.1.0");
    let installed = std::fs::read(common::installed_binary(&svc.home)).unwrap();
    let out = update_cli(&svc, &server, &[], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The installed app was moved into the home before the release's own
    // install ran, so that install found nothing in its place.
    assert_eq!(
        std::fs::read(kept_app(&svc.home).join("Contents/MacOS/agent-office")).unwrap(),
        installed
    );
    assert!(!common::installed_binary(&svc.home).exists());
    let state: Value =
        serde_json::from_slice(&std::fs::read(svc.home.join("update-state.json")).unwrap())
            .unwrap();
    assert_eq!(state["to"], NEW);
    assert_eq!(state["from_schema"], ao_core::db::SCHEMA_VERSION);
    assert_eq!(state["starts"], 0);
}

#[test]
fn update_cli_keeps_previous_app_across_volumes() {
    use std::os::unix::fs::MetadataExt;
    // With the home on another volume (the test hook), the installed app is
    // copied into the home and then removed; on one volume it is renamed.
    for cross in [false, true] {
        let (_feed, server, _release) = feed_with_release();
        let svc = Service::new(&[]);
        installed_service(&svc, "0.1.0");
        let binary = common::installed_binary(&svc.home);
        let installed = std::fs::read(&binary).unwrap();
        let inode = std::fs::metadata(&binary).unwrap().ino();
        let extra: &[(&str, &str)] = if cross {
            &[("AGENT_OFFICE_TEST_CROSS_VOLUME", "1")]
        } else {
            &[]
        };
        let out = update_cli(&svc, &server, &[], extra);
        assert_eq!(
            out.status.code(),
            Some(0),
            "cross {cross}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let kept = kept_app(&svc.home).join("Contents/MacOS/agent-office");
        assert_eq!(std::fs::read(&kept).unwrap(), installed, "cross {cross}");
        assert_eq!(
            std::fs::metadata(&kept).unwrap().ino() != inode,
            cross,
            "cross {cross}: copied only across volumes"
        );
        // The copy went through a temp name, which is gone.
        let temp = kept_app(&svc.home).with_file_name(".Agent Office.app.tmp");
        assert!(!temp.exists(), "cross {cross}");
        assert!(!binary.exists(), "cross {cross}");
    }
}

#[test]
fn update_cli_restores_app_when_release_install_fails() {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    for places in [false, true] {
        let (_feed, server, _release) = feed_with_release();
        let svc = Service::new(&[]);
        let plist = installed_service(&svc, "0.1.0");
        let binary = common::installed_binary(&svc.home);
        let installed = std::fs::read(&binary).unwrap();
        let peek = binary.to_str().unwrap().to_owned();
        let mut extra = vec![
            ("AO_FAKE_INSTALL_EXIT", "1"),
            ("AO_FAKE_LAUNCHCTL_PEEK", peek.as_str()),
        ];
        if places {
            extra.push(("AO_FAKE_INSTALL_PLACES", "1"));
        }
        let out = update_cli(&svc, &server, &[], &extra);
        assert_eq!(out.status.code(), Some(1), "places: {places}");
        assert_eq!(error_of(&out)["code"], "swap_failed");
        // The old app is back before the plist is bootstrapped again, and
        // the job was booted out first (the release's install may have
        // loaded it).
        let old_line = "peek echo \"agent-office 0.1.0\"".to_owned();
        // What the release's install left in place.
        let left = if places {
            format!("peek # A fake agent-office {NEW} for the update tests.")
        } else {
            "peek ".to_owned()
        };
        let calls = launchctl_calls(&svc);
        assert_eq!(
            calls,
            [
                bootout_line(),
                old_line.clone(),
                "release service install".to_owned(),
                bootout_line(),
                left,
                // Put back and registered again.
                format!(
                    "lsregister -f {}",
                    user_home(&svc)
                        .join("Applications/Agent Office.app")
                        .display()
                ),
                old_line.clone(),
                format!("launchctl bootstrap gui/{uid} {}", plist.display()),
                old_line,
            ],
            "places: {places}"
        );
        assert_eq!(
            std::fs::read(&binary).unwrap(),
            installed,
            "places: {places}"
        );
        // The failed app and the kept copy are gone.
        assert!(
            !svc.home.join("updates/previous").exists(),
            "places: {places}"
        );
        let apps: Vec<String> = std::fs::read_dir(user_home(&svc).join("Applications"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(apps, ["Agent Office.app"], "places: {places}");
    }
}

#[cfg(debug_assertions)]
#[test]
fn update_refuses_while_run_open() {
    let (_feed, server, _release) = feed_with_release();
    let envs = common::update_envs(&server, &[]);
    let svc = Service::start_with(&common::env_refs(&envs));
    let reply = svc.post("/test-hooks/open-run", &json!({"session": SESSION}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let out = update_cli(&svc, &server, &[], &[]);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    assert_eq!(error_of(&out)["code"], "run_open");
    // Refused before the check: nothing was fetched.
    assert!(server.requests().is_empty(), "{:?}", server.requests());
}

#[test]
fn update_cli_reports_service_verify_failure() {
    let (_feed, server, _release) = feed_with_release();
    let envs = common::update_envs(&server, &[("AO_FAKE_CODESIGN_EXIT", "1")]);
    let svc = Service::start_with(&common::env_refs(&envs));
    let out = update_cli(&svc, &server, &[], &[]);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    assert_eq!(error_of(&out)["code"], "signature_mismatch");
    // Nothing was replaced, and the service keeps serving.
    assert!(!common::installed_binary(&svc.home).exists());
    assert!(!svc.home.join("update-state.json").exists());
    assert_eq!(svc.get("/ping").status, 200);
}

#[test]
fn update_cli_delegates_to_running_service() {
    let (_feed, server, _release) = feed_with_release();
    let logs = common::short_tmp();
    let log = logs.path().join("launchctl.log");
    let envs = common::update_envs(
        &server,
        &[
            ("AGENT_OFFICE_TEST_LAUNCHCTL", common::FAKE_LAUNCHCTL),
            ("AO_FAKE_LAUNCHCTL_LOG", log.to_str().unwrap()),
        ],
    );
    let mut svc = Service::start_with(&common::env_refs(&envs));
    let child = spawn(
        &svc,
        &["update"],
        &[
            ("AGENT_OFFICE_TEST_HOOKS", "1"),
            ("AGENT_OFFICE_TEST_UPDATE_WAIT_MS", "500"),
        ],
    );
    let (code, out, err) = finish(child, Duration::from_secs(30));
    // The service ran the install and left to restart; nothing restarts it
    // here, so the CLI's wait for the new version runs out.
    let status = svc.wait_exit(Duration::from_secs(15));
    assert_eq!(status.code(), Some(75), "{}", svc.log());
    assert_eq!(code, 4, "{out}{err}");
    assert!(out.is_empty(), "{out}");
    let error: Value = serde_json::from_str(&err).unwrap_or_else(|_| panic!("{err}"));
    assert_eq!(error["code"], "restart_timeout");
    assert!(error["detail"].as_str().unwrap().contains(NEW), "{error}");
    // The service swapped the new app in, in the test user's folder.
    assert!(common::installed_binary(&svc.home).is_file());
}

#[test]
fn update_check_prints_mode_and_last_install() {
    let (_feed, server, _release) = feed_with_release();
    let dialog = common::FakeDialog::new();
    let mut svc = common::dialog_service(&dialog, &common::update_envs(&server, &[]));
    let reply = svc.post("/updates/mode", &json!({"mode": "off"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    // A failed install: the service has no `launchctl` stand-in.
    let reply = svc.post("/updates/install", &json!({}));
    assert_eq!(reply.body["code"], "swap_failed", "{}", reply.body);
    let recorded = last_install(&svc.home).expect("an outcome");

    let out = update_cli(&svc, &server, &["--check"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let line = one_line(&out.stdout);
    assert_eq!(line["version"], agent_office::version::VERSION);
    assert_eq!(line["mode"], "off");
    assert_eq!(line["channel"], "prerelease");
    assert_eq!(line["last_error"], Value::Null);
    assert_eq!(line["last_install"], recorded);
    assert_eq!(line["last_install"]["outcome"], "swap_failed");
    assert_eq!(line["plist_outdated"], false);

    // The same line from the command's own path, with the service stopped.
    svc.stop();
    installed_service(&svc, "0.1.0");
    let out = update_cli(&svc, &server, &["--check"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let line = one_line(&out.stdout);
    assert_eq!(line["version"], "0.1.0");
    assert_eq!(line["mode"], "off");
    assert_eq!(line["channel"], "prerelease");
    assert_eq!(line["last_error"], Value::Null);
    assert_eq!(line["last_install"], recorded);
    assert_eq!(line["plist_outdated"], Value::Null);
}

// ---- update --mode ----

/// `agent-office update <args>` against `svc`, with no test hooks: the
/// mode goes through the running service, which shows the fake dialog.
fn mode_cli(svc: &Service, args: &[&str]) -> std::process::Output {
    cli(svc).arg("update").args(args).output().unwrap()
}

fn update_dialog() -> Vec<String> {
    use agent_office::service::dialog::{TITLE, UPDATE_MESSAGE, dialog_args};
    dialog_args(UPDATE_MESSAGE, TITLE)
}

#[test]
fn update_mode_auto_confirmed_prints_mode() {
    let dialog = common::FakeDialog::new();
    dialog.answer("turn-on");
    let svc = common::dialog_service(&dialog, &[]);
    let out = mode_cli(&svc, &["--mode", "auto"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(one_line(&out.stdout), json!({"mode": "auto"}));
    assert_eq!(common::update_setting(&svc.home).0, "auto");
    assert_eq!(dialog.shown(), vec![update_dialog()]);
}

#[test]
fn update_mode_auto_declined_exits_3() {
    let dialog = common::FakeDialog::new();
    dialog.answer("cancel");
    let svc = common::dialog_service(&dialog, &[]);
    let out = mode_cli(&svc, &["--mode", "auto"]);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    let error = error_of(&out);
    assert_eq!(error["code"], "not_confirmed");
    assert!(
        error["detail"].as_str().unwrap().contains("Turn On"),
        "{error}"
    );
    assert_eq!(common::update_setting(&svc.home).0, "notify");
    assert_eq!(dialog.shown().len(), 1);
}

#[test]
fn update_mode_dialog_open_says_so() {
    let dialog = common::FakeDialog::new();
    dialog.answer("slow 2");
    let svc = common::dialog_service(&dialog, &[]);
    let first = spawn(&svc, &["update", "--mode", "auto"], &[]);
    let deadline = Instant::now() + Duration::from_secs(10);
    while dialog.shown().is_empty() {
        assert!(Instant::now() < deadline, "the dialog never opened");
        thread::sleep(Duration::from_millis(20));
    }
    let out = mode_cli(&svc, &["--mode", "auto"]);
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
    let error = error_of(&out);
    assert_eq!(error["code"], "not_confirmed");
    assert!(
        error["detail"].as_str().unwrap().contains("already open"),
        "{error}"
    );

    let (code, out, err) = finish(first, Duration::from_secs(30));
    assert_eq!(code, 0, "{err}");
    assert_eq!(one_line(out.as_bytes()), json!({"mode": "auto"}));
    assert_eq!(dialog.shown().len(), 1);
}

#[test]
fn update_mode_notify_applies_without_dialog() {
    let dialog = common::FakeDialog::new();
    dialog.answer("turn-on");
    let svc = common::dialog_service(&dialog, &[]);
    for mode in ["off", "notify"] {
        let out = mode_cli(&svc, &["--mode", mode]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(one_line(&out.stdout), json!({"mode": mode}));
        assert_eq!(common::update_setting(&svc.home).0, mode);
    }
    assert!(dialog.shown().is_empty(), "{:?}", dialog.shown());
}

#[test]
fn update_mode_with_channel_sets_channel_first() {
    let dialog = common::FakeDialog::new();
    let svc = common::dialog_service(&dialog, &[]);
    let out = mode_cli(&svc, &["--channel", "stable", "--mode", "notify"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(one_line(&out.stdout), json!({"mode": "notify"}));
    assert_eq!(
        common::update_setting(&svc.home),
        ("notify".to_owned(), Some("stable".to_owned()))
    );

    // The channel is stored before the mode is asked for, so a declined
    // `auto` still leaves it.
    dialog.answer("cancel");
    let out = mode_cli(&svc, &["--channel", "prerelease", "--mode", "auto"]);
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(error_of(&out)["code"], "not_confirmed");
    assert_eq!(
        common::update_setting(&svc.home),
        ("notify".to_owned(), Some("prerelease".to_owned()))
    );
}

#[test]
fn update_mode_with_service_stopped_exits_4() {
    // A home a service ran on, now stopped.
    let mut svc = Service::start();
    svc.stop();
    let out = mode_cli(&svc, &["--channel", "stable", "--mode", "auto"]);
    assert_eq!(out.status.code(), Some(4));
    assert!(out.stdout.is_empty());
    let error = error_of(&out);
    assert_eq!(error["code"], "unreachable");
    assert!(
        error["detail"]
            .as_str()
            .unwrap()
            .contains("running service"),
        "{error}"
    );
    assert_eq!(
        common::update_setting(&svc.home),
        ("notify".to_owned(), None)
    );
    assert!(!service_lock_held(&svc.home));

    // No home at all: still 4, and nothing is created.
    let svc = Service::new(&[]);
    let out = mode_cli(&svc, &["--mode", "notify"]);
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(error_of(&out)["code"], "unreachable");
    assert!(!svc.home.exists());
}

#[test]
fn update_mode_with_check_or_to_exits_2() {
    let dialog = common::FakeDialog::new();
    dialog.answer("turn-on");
    let svc = common::dialog_service(&dialog, &[]);
    for args in [
        &["--mode", "auto", "--check"][..],
        &["--mode", "auto", "--to", NEW][..],
        &["--mode", "sometimes"][..],
    ] {
        let out = mode_cli(&svc, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    assert!(dialog.shown().is_empty(), "{:?}", dialog.shown());
    assert_eq!(common::update_setting(&svc.home).0, "notify");
}

// ---- `service start`, `service stop` and `menu` ----

/// `agent-office <args>` on `svc`'s home under test hooks, with the test
/// user as `HOME`, the fake `launchctl` logging to `launchctl.log`, and
/// `extra`. The real `launchctl` never runs.
fn launchd_cli(svc: &Service, args: &[&str], extra: &[(&str, &str)]) -> std::process::Output {
    cli(svc)
        .env("HOME", user_home(svc))
        .env("AGENT_OFFICE_TEST_HOOKS", "1")
        .env("AGENT_OFFICE_TEST_LAUNCHCTL", common::FAKE_LAUNCHCTL)
        .env("AO_FAKE_LAUNCHCTL_LOG", launchctl_log(svc))
        .envs(extra.iter().copied())
        .args(args)
        .output()
        .unwrap()
}

/// A file of answers for the fake `launchctl print`, one exit status a
/// line (0: loaded); once they run out, the job is not loaded.
fn print_answers(svc: &Service, answers: &[i32]) -> String {
    let file = svc.tmp().join("print-answers");
    let text: String = answers.iter().map(|a| format!("{a}\n")).collect();
    std::fs::write(&file, text).unwrap();
    file.to_str().unwrap().to_owned()
}

/// The test user's installed app's main executable, a script that does
/// nothing.
fn app_executable(svc: &Service) {
    use std::os::unix::fs::PermissionsExt;
    let exe = user_home(svc).join("Applications/Agent Office.app/Contents/MacOS/Agent Office");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn menu_plist(svc: &Service) -> std::path::PathBuf {
    user_home(svc).join("Library/LaunchAgents/local.agent-office.menu.plist")
}

fn gui_target(label: &str) -> String {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    format!("gui/{uid}/{label}")
}

#[test]
fn service_stop_prints_stopped() {
    let svc = Service::new(&[]);
    launch_agent(&svc, &svc.home);
    // Loaded, then still there at the first poll, then gone.
    let answers = print_answers(&svc, &[0, 0]);
    let out = launchd_cli(
        &svc,
        &["service", "stop"],
        &[("AO_FAKE_LAUNCHCTL_PRINT", answers.as_str())],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(one_line(&out.stdout), json!({"stopped": true}));
    assert_eq!(launchctl_calls(&svc), [bootout_line()]);

    // Not loaded: nothing booted out.
    std::fs::remove_file(launchctl_log(&svc)).unwrap();
    let out = launchd_cli(&svc, &["service", "stop"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(one_line(&out.stdout), json!({"stopped": false}));
    assert!(launchctl_calls(&svc).is_empty());
}

#[test]
fn service_stop_bootout_failure_exits_1() {
    let svc = Service::new(&[]);
    launch_agent(&svc, &svc.home);
    let answers = print_answers(&svc, &[0]);
    let out = launchd_cli(
        &svc,
        &["service", "stop"],
        &[
            ("AO_FAKE_LAUNCHCTL_PRINT", answers.as_str()),
            ("AO_FAKE_LAUNCHCTL_FAIL", "bootout"),
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(error_of(&out)["code"], "io");
    assert_eq!(launchctl_calls(&svc), [bootout_line()]);

    // Under test hooks without the stand-in, nothing runs at all.
    let out = cli(&svc)
        .env("HOME", user_home(&svc))
        .env("AGENT_OFFICE_TEST_HOOKS", "1")
        .env_remove("AGENT_OFFICE_TEST_LAUNCHCTL")
        .args(["service", "stop"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}

#[test]
fn service_start_prints_running_version() {
    let svc = Service::start();
    let plist = launch_agent(&svc, &svc.home);
    app_executable(&svc);
    let out = launchd_cli(&svc, &["service", "start"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        one_line(&out.stdout),
        json!({"state": "running", "version": agent_office::version::VERSION})
    );
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    assert_eq!(
        launchctl_calls(&svc),
        [
            format!("launchctl bootstrap gui/{uid} {}", plist.display()),
            format!(
                "launchctl bootstrap gui/{uid} {}",
                menu_plist(&svc).display()
            ),
            format!(
                "launchctl kickstart {}",
                gui_target("local.agent-office.menu")
            ),
        ]
    );
    assert!(menu_plist(&svc).is_file());

    // Both loaded: each is kickstarted, never killed.
    std::fs::remove_file(launchctl_log(&svc)).unwrap();
    let answers = print_answers(&svc, &[0, 0]);
    let out = launchd_cli(
        &svc,
        &["service", "start"],
        &[("AO_FAKE_LAUNCHCTL_PRINT", answers.as_str())],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        launchctl_calls(&svc),
        [
            format!("launchctl kickstart {}", gui_target("local.agent-office")),
            format!(
                "launchctl kickstart {}",
                gui_target("local.agent-office.menu")
            ),
        ]
    );
}

#[test]
fn service_start_ping_timeout_exits_4() {
    let svc = Service::new(&[]);
    std::fs::create_dir_all(&svc.home).unwrap();
    launch_agent(&svc, &svc.home);
    app_executable(&svc);
    let started = Instant::now();
    let out = launchd_cli(
        &svc,
        &["service", "start"],
        &[("AGENT_OFFICE_TEST_START_WAIT_MS", "300")],
    );
    assert_eq!(out.status.code(), Some(4));
    assert!(out.stdout.is_empty());
    assert_eq!(error_of(&out)["code"], "unreachable");
    assert!(started.elapsed() < Duration::from_secs(10));

    // Without the service plist: exit 1, naming install, nothing run.
    std::fs::remove_file(launchctl_log(&svc)).unwrap();
    std::fs::remove_file(user_home(&svc).join("Library/LaunchAgents/local.agent-office.plist"))
        .unwrap();
    let out = launchd_cli(&svc, &["service", "start"], &[]);
    assert_eq!(out.status.code(), Some(1));
    let detail = error_of(&out)["detail"].as_str().unwrap().to_owned();
    assert!(detail.contains("agent-office service install"), "{detail}");
    assert!(launchctl_calls(&svc).is_empty());
}

#[test]
fn menu_command_prints_started() {
    let svc = Service::new(&[]);
    launch_agent(&svc, &svc.home);
    app_executable(&svc);
    let out = launchd_cli(&svc, &["menu"], &[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(one_line(&out.stdout), json!({"menu": "started"}));
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    assert_eq!(
        launchctl_calls(&svc),
        [
            format!(
                "launchctl bootstrap gui/{uid} {}",
                menu_plist(&svc).display()
            ),
            format!(
                "launchctl kickstart {}",
                gui_target("local.agent-office.menu")
            ),
        ]
    );
}

#[test]
fn menu_command_refuses_another_home() {
    let svc = Service::new(&[]);
    // The test user's service runs on another home.
    launch_agent(&svc, &svc.tmp().join("other-home"));
    app_executable(&svc);
    std::fs::write(menu_plist(&svc), "the owner's menu").unwrap();
    let out = launchd_cli(&svc, &["menu"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let detail = error_of(&out)["detail"].as_str().unwrap().to_owned();
    assert!(detail.contains("agent-office service install"), "{detail}");
    assert!(launchctl_calls(&svc).is_empty());
    assert_eq!(
        std::fs::read_to_string(menu_plist(&svc)).unwrap(),
        "the owner's menu"
    );
}

#[test]
fn menu_command_tolerates_a_concurrent_bootstrap() {
    // The service's own start-up loaded the menu between this command's
    // check and its bootstrap: the bootstrap fails, the job is loaded.
    let svc = Service::new(&[]);
    launch_agent(&svc, &svc.home);
    app_executable(&svc);
    let answers = print_answers(&svc, &[113, 0]);
    let out = launchd_cli(
        &svc,
        &["menu"],
        &[
            ("AO_FAKE_LAUNCHCTL_PRINT", answers.as_str()),
            ("AO_FAKE_LAUNCHCTL_FAIL", "bootstrap"),
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(one_line(&out.stdout), json!({"menu": "started"}));
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    assert_eq!(
        launchctl_calls(&svc),
        [
            format!(
                "launchctl bootstrap gui/{uid} {}",
                menu_plist(&svc).display()
            ),
            format!(
                "launchctl kickstart {}",
                gui_target("local.agent-office.menu")
            ),
        ]
    );
}

// ---- The caller's host ----

/// The Codex session the tests below run in.
const CODEX_SESSION: &str = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";
const CLAUDE_ID: &str = "CLAUDE_CODE_SESSION_ID";
const CODEX_ID: &str = CODEX_IDS[0];

/// Makes `cmd` run in a Codex session alone.
fn in_codex(cmd: &mut Command) -> &mut Command {
    cmd.env_remove(CLAUDE_ID).env(CODEX_ID, CODEX_SESSION)
}

/// Runs the hook `event` of `session`, a session of `host`. `outer` is the
/// other app's variable and its session, when that one is outside.
fn run_hook(svc: &Service, host: &str, event: &str, session: &str, outer: Option<(&str, &str)>) {
    let output = cli(svc)
        .env_remove(CLAUDE_ID)
        .envs(outer)
        .args(["hook", "--host", host, event])
        .write_stdin(json!({"session_id": session, "cwd": svc.tmp()}).to_string())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

/// The arguments that publish an empty checks page, with `{}` on stdin.
fn publish_args<'a>(page: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    let args = ["publish", "--id", page, "--type", "checks", "--title", "T"];
    [&args[..], &["--data", "-"], more].concat()
}

/// The session that owns the page, its host and its records folder's name.
fn owner(svc: &Service, page: &str) -> (String, String, String) {
    let (id, host, records): (_, _, String) = common::db(&svc.home)
        .query_row(
            "SELECT s.id, s.host, s.records_dir
               FROM pages p JOIN sessions s ON s.id = p.session_id WHERE p.id = ?1",
            [page],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let records = Path::new(&records).strip_prefix(svc.tmp()).unwrap();
    (id, host, records.to_string_lossy().into_owned())
}

fn owned(session: &str, host: &str, records: &str) -> (String, String, String) {
    (session.into(), host.into(), records.into())
}

/// One request a stand-in got: its method and path, and its JSON body.
type Seen = (String, Value);

/// Runs a command against a stand-in for the service, which answers with
/// `replies` in turn and then 404 `not_found`, as a service that lacks the
/// route does. Returns what was asked and what the command did.
fn with_stand_in(
    replies: &[(u16, Value)],
    set_up: impl FnOnce(&mut Command),
) -> (Vec<Seen>, std::process::Output) {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    let tmp = common::short_tmp();
    let home = tmp.path().join("h");
    std::fs::create_dir(&home).unwrap();
    std::fs::write(agent_office::paths::token_path(&home), "fake-token").unwrap();
    let socket = agent_office::paths::socket_path(&home).unwrap();
    let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    let mut replies = std::collections::VecDeque::from(replies.to_vec());
    // Left blocked on `accept` when the test ends.
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let (head, body) = common::hooks::read_request(&mut stream);
            let line = head.lines().next().unwrap().trim_end_matches(" HTTP/1.1");
            let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
            kept.lock().unwrap().push((line.to_owned(), body));
            let gone = (404, json!({"code": "not_found", "detail": "not_found"}));
            let (status, reply) = replies.pop_front().unwrap_or(gone);
            let reply = reply.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    let mut cmd = Command::from_std(common::hooks::cmd_in(tmp.path(), &home));
    cmd.write_stdin("{}").timeout(Duration::from_secs(20));
    set_up(&mut cmd);
    let output = cmd.output().unwrap();
    let seen = seen.lock().unwrap().clone();
    (seen, output)
}

/// What the service says to a publish.
fn published() -> (u16, Value) {
    let reply = json!({"id": "p1", "version": 1, "took_over_from": null});
    (200, reply)
}

fn stderr_json(output: &std::process::Output) -> Value {
    let err = String::from_utf8_lossy(&output.stderr);
    serde_json::from_str(err.trim()).unwrap_or_else(|_| panic!("not JSON: {err}"))
}

#[test]
fn caller_is_the_only_host_present() {
    let svc = Service::start();
    let output = cli(&svc)
        .args(publish_args("p1", &[]))
        .write_stdin("{}")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(owner(&svc, "p1"), owned(SESSION, "claude-code", "config"));
    // Codex's second variable, as good as the first when it is alone.
    for (page, name) in [("p2", CODEX_ID), ("p3", CODEX_IDS[1])] {
        cli(&svc)
            .env_remove(CLAUDE_ID)
            .env(name, CODEX_SESSION)
            .args(publish_args(page, &[]))
            .write_stdin("{}")
            .assert()
            .success();
        assert_eq!(owner(&svc, page), owned(CODEX_SESSION, "codex", "codex"));
    }

    // The request names a host only when it isn't Claude Code, and nothing
    // is asked before it.
    for (name, session, host) in [
        (CLAUDE_ID, SESSION, None),
        (CODEX_ID, CODEX_SESSION, Some("codex")),
    ] {
        let (seen, _) = with_stand_in(&[published()], |cmd| {
            cmd.env(name, session).args(publish_args("p1", &[]));
        });
        assert_eq!(seen[0].0, "POST /pages");
        assert_eq!(seen[0].1["session"], session);
        assert_eq!(seen[0].1.get("host"), host.map(|h| json!(h)).as_ref());
    }
}

/// The commands that need a session, run where both apps' ids are present.
/// `inner` and `outer` each own a page, `in` and `out`, with one message
/// from the owner on it.
struct TwoSessions {
    svc: Service,
    in_message: String,
    out_message: String,
}

impl TwoSessions {
    fn start(inner: &str, outer: &str) -> Self {
        let svc = Service::start();
        svc.publish("in", inner);
        svc.publish("out", outer);
        let cookie = svc.pair_browser();
        let in_message = svc.person_message(&cookie, "in", 1, "m1");
        let out_message = svc.person_message(&cookie, "out", 1, "m2");
        Self {
            svc,
            in_message,
            out_message,
        }
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        cli(&self.svc)
            .env(CODEX_ID, CODEX_SESSION)
            .args(args)
            .write_stdin("{}")
            .timeout(Duration::from_secs(20))
            .output()
            .unwrap()
    }

    /// Each command, naming the page and the message of `whose` session.
    fn commands<'a>(&'a self, whose: &'a str) -> Vec<Vec<&'a str>> {
        let message = match whose {
            "in" => &self.in_message,
            _ => &self.out_message,
        };
        vec![
            publish_args("new", &[]),
            vec!["answers"],
            vec!["wait", "--timeout", "1"],
            vec!["thread", whose, message],
            vec!["reply", whose, "--to", message, "--text", "-"],
            vec!["take"],
            vec!["delete", whose],
        ]
    }

    /// Every command runs as the inner session.
    fn acts_for(&self, session: &str) {
        let not_owner = |args: &[&str]| {
            let output = self.run(args);
            assert_eq!(refusal(&output)["code"], "not_owner", "{args:?}");
        };
        let theirs = self.commands("out");
        not_owner(&theirs[3]);
        not_owner(&theirs[4]);
        not_owner(&theirs[6]);
        let done: Vec<Value> = self
            .commands("in")
            .iter()
            .map(|args| {
                let output = self.run(args);
                assert!(output.status.success(), "{args:?}: {output:?}");
                one_line(&output.stdout)
            })
            .collect();
        assert_eq!(owner(&self.svc, "new").0, session);
        assert_eq!(done[1]["pages"], json!(["in"]));
        assert_eq!(done[2], json!({"held": 1}));
        assert_eq!(done[3]["id"], self.in_message.as_str());
        assert_eq!(done[4]["thread"], self.in_message.as_str());
        assert_eq!(done[5]["id"], self.in_message.as_str());
        assert_eq!(done[6]["id"], "in");
        assert_eq!(status_of(&self.svc, &self.out_message), "held");
    }

    /// Every command is refused, and nothing changes.
    fn refused(&self) {
        for args in self.commands("in").iter().chain(&self.commands("out")) {
            let output = self.run(args);
            assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
            assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
            let err = String::from_utf8_lossy(&output.stderr);
            for says in ["claude-code", "codex", "--host"] {
                assert!(err.contains(says), "{args:?}: {err}");
            }
        }
        assert_eq!(self.svc.get("/pages/new").status, 404);
        for page in ["in", "out"] {
            assert_eq!(self.svc.get(&format!("/pages/{page}")).status, 200);
        }
        for message in [&self.in_message, &self.out_message] {
            assert_eq!(status_of(&self.svc, message), "held");
        }
        assert!(reply_texts(&self.svc).is_empty());
    }
}

#[test]
fn both_hosts_present_picks_the_inner_session() {
    let two = TwoSessions::start(CODEX_SESSION, SESSION);
    run_hook(&two.svc, "claude-code", "session-start", SESSION, None);
    let outer = Some((CLAUDE_ID, SESSION));
    run_hook(&two.svc, "codex", "session-start", CODEX_SESSION, outer);
    two.acts_for(CODEX_SESSION);
    assert_eq!(owner(&two.svc, "new").1, "codex");

    let two = TwoSessions::start(SESSION, CODEX_SESSION);
    run_hook(&two.svc, "codex", "session-start", CODEX_SESSION, None);
    let outer = Some((CODEX_ID, CODEX_SESSION));
    run_hook(&two.svc, "claude-code", "session-start", SESSION, outer);
    two.acts_for(SESSION);
    assert_eq!(owner(&two.svc, "new").1, "claude-code");
}

#[test]
fn both_hosts_present_is_refused_without_a_record() {
    // Neither was ever heard, then the one that says it is inside alone.
    let two = TwoSessions::start(CODEX_SESSION, SESSION);
    two.refused();
    let outer = Some((CLAUDE_ID, SESSION));
    run_hook(&two.svc, "codex", "session-start", CODEX_SESSION, outer);
    two.refused();
    // Both were, and neither names the other.
    run_hook(&two.svc, "claude-code", "session-start", SESSION, None);
    run_hook(&two.svc, "codex", "session-start", CODEX_SESSION, None);
    two.refused();
}

#[test]
fn both_hosts_present_is_refused_when_records_contradict() {
    let two = TwoSessions::start(CODEX_SESSION, SESSION);
    let codex_hook = |outer| run_hook(&two.svc, "codex", "session-start", CODEX_SESSION, outer);
    codex_hook(Some((CLAUDE_ID, SESSION)));
    let outer = Some((CODEX_ID, CODEX_SESSION));
    run_hook(&two.svc, "claude-code", "session-start", SESSION, outer);
    two.refused();
    // The Codex session goes on outside: its next hook sees no other id.
    codex_hook(None);
    let output = two.run(&publish_args("new", &[]));
    assert!(output.status.success(), "{output:?}");
    assert_eq!(owner(&two.svc, "new").0, SESSION);
}

/// What the question's own failures do to a command.
#[test]
fn both_hosts_present_and_no_answer_from_the_service() {
    let ask = |replies: &[(u16, Value)], ids: [&str; 2]| {
        with_stand_in(replies, |cmd| {
            cmd.envs([(CLAUDE_ID, ids[0]), (CODEX_ID, ids[1])]);
            cmd.args(publish_args("p1", &[]));
        })
    };
    let both = [SESSION, CODEX_SESSION];
    // A service from before the route can't tell.
    let (seen, output) = ask(&[], both);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("--host"));
    let question = format!("GET /inner-session?a={SESSION}&b={CODEX_SESSION}");
    assert_eq!(seen, [(question, Value::Null)]);
    // A failure isn't an answer, and neither is a third session.
    for reply in [
        (500, json!({"code": "store"})),
        (200, json!({"inner": "session-other"})),
        (200, json!({})),
    ] {
        let (seen, output) = ask(std::slice::from_ref(&reply), both);
        assert_eq!(output.status.code(), Some(1), "{reply:?}: {output:?}");
        assert_eq!(seen.len(), 1, "{reply:?}");
    }
    // A malformed id is never sent.
    for ids in [[SESSION, "a b"], ["-x", CODEX_SESSION]] {
        let (seen, output) = ask(&[], ids);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("invalid session id"));
        assert_eq!(seen, []);
    }

    let mut svc = Service::start();
    svc.stop();
    cli(&svc)
        .env(CODEX_ID, CODEX_SESSION)
        .arg("take")
        .assert()
        .code(4);
}

#[test]
fn host_flag_picks_that_hosts_session() {
    let svc = Service::start();
    for (host, want) in [
        ("codex", owned(CODEX_SESSION, "codex", "codex")),
        ("claude-code", owned(SESSION, "claude-code", "config")),
    ] {
        cli(&svc)
            .env(CODEX_ID, CODEX_SESSION)
            .args(publish_args(host, &["--host", host]))
            .write_stdin("{}")
            .assert()
            .success();
        assert_eq!(owner(&svc, host), want);
        let (seen, _) = with_stand_in(&[published()], |cmd| {
            cmd.envs([(CLAUDE_ID, SESSION), (CODEX_ID, CODEX_SESSION)]);
            cmd.args(publish_args("p1", &["--host", host]));
        });
        assert_eq!(seen[0].0, "POST /pages", "{host}");
    }
    // A host without a session here has none to give, whatever else is set.
    let output = cli(&svc)
        .args(["take", "--host", "codex"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(String::from_utf8_lossy(&output.stderr).contains("no session id"));
    for unknown in ["gone", "", "Codex"] {
        let output = cli(&svc)
            .args(["take", "--host", unknown])
            .assert()
            .code(2)
            .get_output()
            .clone();
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains("claude-code and codex"), "{unknown:?}: {err}");
    }
}

#[test]
fn session_flag_matches_its_host() {
    let svc = Service::start();
    for (page, session, host) in [
        ("p1", CODEX_SESSION, "codex"),
        ("p2", "session-other", "claude-code"),
        ("p3", SESSION, "claude-code"),
    ] {
        let run = |args: &[&str]| {
            cli(&svc)
                .env(CODEX_ID, CODEX_SESSION)
                .args(args)
                .write_stdin("{}")
                .assert()
                .success();
        };
        run(&publish_args(page, &["--session", session]));
        let (id, stored, _) = owner(&svc, page);
        assert_eq!((id.as_str(), stored.as_str()), (session, host));
        let answer = svc.message(page, "c1");
        run(&["take", "--session", session]);
        assert_eq!(status_of(&svc, &answer), "taken");
    }
}

/// A second host's variable holds a session of the caller's own too.
#[test]
fn quiet_sessions_leaves_out_each_hosts_own_session() {
    let svc = Service::start();
    for session in [SESSION, CODEX_SESSION, "session-other"] {
        quiet_session(&svc, session, Some("local_a-1"));
    }
    let output = quiet_cli(&svc)
        .env(CODEX_ID, CODEX_SESSION)
        .assert()
        .code(0)
        .get_output()
        .clone();
    assert_eq!(one_line(&output.stdout)["id"], "session-other");
}

/// The same rule as the hook's, for the page's own request.
#[test]
fn codex_records_dir_follows_codex_home() {
    for (codex_home, records) in [
        (None, "/u/someone/.codex"),
        (Some("/work/codex"), "/work/codex"),
        (Some("some/codex"), "some/codex"),
    ] {
        let (seen, _) = with_stand_in(&[published()], |cmd| {
            in_codex(cmd)
                .env("HOME", "/u/someone")
                .env_remove("CODEX_HOME");
            cmd.envs(codex_home.map(|dir| ("CODEX_HOME", dir)));
            cmd.args(publish_args("p1", &[]));
        });
        let sent = Path::new(seen[0].1["records_dir"].as_str().unwrap());
        let folder = Path::new(seen[0].1["folder"].as_str().unwrap());
        assert_eq!(sent, folder.join(records), "{codex_home:?}");
    }
}

// ---- Where the service wakes the session ----

#[test]
fn wait_refuses_without_timeout_in_codex() {
    let mut svc = Service::start();
    svc.publish("p1", CODEX_SESSION);
    let refuse = |svc: &Service| {
        let output = in_codex(&mut cli(svc))
            // Another app's sign, which says nothing here.
            .env("CLAUDE_CODE_SESSION_ATTENDED", "0")
            .arg("wait")
            .timeout(Duration::from_secs(20))
            .output()
            .unwrap();
        let err = refusal(&output);
        assert_eq!(err["code"], "wait_not_needed");
        let detail = err["detail"].as_str().unwrap();
        assert!(detail.contains("end your turn"), "{detail}");
        assert!(detail.contains("wakes"), "{detail}");
    };
    refuse(&svc);
    let session = format!("/sessions/{CODEX_SESSION}");
    assert_eq!(svc.get(&session).body["waiting"], false);
    let output = in_codex(&mut cli(&svc))
        .args(["wait", "--timeout", "1"])
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(
        one_line(&output.stdout),
        json!({"held": 0, "timed_out": true})
    );
    svc.stop();
    refuse(&svc);
}

/// Publishes from the Codex session, and returns the `hooks_not_heard`
/// detail it wrote, if any.
fn hooks_note(svc: &Service) -> Option<String> {
    let output = in_codex(&mut cli(svc))
        .args(publish_args("p1", &[]))
        .write_stdin("{}")
        .assert()
        .success()
        .get_output()
        .clone();
    assert_eq!(one_line(&output.stdout)["id"], "p1");
    if output.stderr.is_empty() {
        return None;
    }
    let err = stderr_json(&output);
    assert_eq!(err["code"], "hooks_not_heard");
    Some(err["detail"].as_str().unwrap().to_owned())
}

#[test]
fn publish_warns_when_codex_hooks_are_not_heard() {
    let svc = Service::start();
    let note = hooks_note(&svc).unwrap();
    for says in [
        "trust",
        "Settings > Hooks",
        "/hooks",
        "can't reach",
        "If they are trusted there already, this version of Codex may not run them.",
        "agent-office take --host codex",
    ] {
        assert!(note.contains(says), "{says}: {note}");
    }
    run_hook(&svc, "codex", "user-prompt-submit", CODEX_SESSION, None);
    assert_eq!(hooks_note(&svc), None);

    // A read that fails says nothing: the page is published all the same.
    let (seen, output) = with_stand_in(&[published()], |cmd| {
        in_codex(cmd).args(publish_args("p1", &[]));
    });
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1].0, format!("GET /sessions/{CODEX_SESSION}"));
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn publish_is_softer_once_hooks_were_heard() {
    let svc = Service::start();
    let softer = || {
        let note = hooks_note(&svc).unwrap();
        for says in [
            "may have stopped",
            "30 minutes",
            "helper agent",
            "agent-office take --host codex",
        ] {
            assert!(note.contains(says), "{says}: {note}");
        }
        assert!(!note.contains("trust"), "{note}");
    };
    run_hook(&svc, "codex", "stop", CODEX_SESSION, None);
    softer();
    run_hook(&svc, "codex", "user-prompt-submit", CODEX_SESSION, None);
    assert_eq!(hooks_note(&svc), None);
    let changed = common::db(&svc.home)
        .execute(
            "UPDATE sessions SET last_hook_ms = last_hook_ms - 31 * 60000 WHERE id = ?1",
            [CODEX_SESSION],
        )
        .unwrap();
    assert_eq!(changed, 1);
    softer();
}

#[test]
fn publish_never_warns_in_claude_code() {
    let (seen, output) = with_stand_in(&[published()], |cmd| {
        cmd.env(CLAUDE_ID, SESSION).args(publish_args("p1", &[]));
    });
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(seen.len(), 1, "{seen:?}");
}

#[test]
fn request_unattended_is_refused_in_codex() {
    let (seen, output) = with_stand_in(&[published()], |cmd| {
        in_codex(cmd).args(publish_args("p1", &["--request-unattended"]));
    });
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("--request-unattended"), "{err}");
    assert_eq!(seen, [], "nothing is sent");
}

// ---- Take where the host cuts long output ----

/// Holds an answer whose line is `len` bytes with its end, in characters of
/// three bytes where it can: the limit counts bytes. Returns its id.
fn answer_of(svc: &Service, client_id: &str, len: usize) -> String {
    let questions: Vec<Value> = (0..8)
        .map(
            |n| json!({"id": format!("q{n}"), "title": "T", "options": [{"id": "a", "name": "A"}]}),
        )
        .collect();
    let page = json!({ "questions": questions });
    svc.publish_page("long", "options", page, CODEX_SESSION);
    let line = |other: &[String]| {
        let other: serde_json::Map<_, _> =
            (0..8).map(|n| (format!("q{n}"), json!(other[n]))).collect();
        let data = json!({"answers": {}, "other": other});
        let line = json!({"id": "0".repeat(26), "page": "long", "version": 1, "kind": "answer",
                          "data": data, "anchor": null, "made_ms": 1_000_000_000_000_i64,
                          "by_person": false});
        (data, line.to_string().len() + 1)
    };
    let mut other = vec!["x".to_owned(); 8];
    let mut left = len - line(&other).1;
    for text in &mut other {
        let wide = (left / 3).min(3_990);
        text.push_str(&"\u{20ac}".repeat(wide));
        left -= wide * 3;
        if left < 3 {
            text.push_str(&"y".repeat(left));
            left = 0;
        }
    }
    let (data, made) = line(&other);
    assert_eq!(made, len);
    let version = svc.get("/pages/long").body["version"].clone();
    let reply = svc.post(
        "/answers",
        &json!({"page": "long", "version": version, "kind": "answer",
                "client_id": client_id, "data": data}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    // Later pages have a two-digit version or more; the tests stay below.
    assert!(version.as_u64().unwrap() < 10);
    reply.body["id"].as_str().unwrap().to_owned()
}

/// `take --host codex` with its output on a pipe.
fn take_in_codex(svc: &Service) -> std::process::Output {
    in_codex(&mut cli(svc))
        .args(["take", "--host", "codex"])
        .output()
        .unwrap()
}

fn ids(out: &[u8]) -> Vec<String> {
    lines(out)
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn take_in_codex_stops_before_its_limit() {
    let svc = Service::start();
    let answers: Vec<String> = (0..3)
        .map(|n| answer_of(&svc, &format!("c{n}"), 4_000))
        .collect();
    let first = take_in_codex(&svc);
    assert!(first.status.success(), "{first:?}");
    assert_eq!(first.stdout.len(), 8_000);
    assert_eq!(ids(&first.stdout), answers[..2]);
    let err = stderr_json(&first);
    assert_eq!(err["code"], "more_held");
    let detail = err["detail"].as_str().unwrap();
    assert!(detail.contains("1 "), "{detail}");
    assert!(detail.contains("still held"), "{detail}");
    let statuses = || {
        let status = |id: &String| status_of(&svc, id);
        answers.iter().map(status).collect::<Vec<_>>()
    };
    assert_eq!(statuses(), ["taken", "taken", "held"]);
    let second = take_in_codex(&svc);
    assert!(second.stderr.is_empty(), "{second:?}");
    assert_eq!(ids(&second.stdout), answers[2..]);
    assert_eq!(statuses(), ["taken"; 3]);
}

/// The limit is 9,000 bytes, line ends included, and an answer after one
/// that doesn't fit waits its turn even when it would fit.
#[test]
fn take_in_codex_counts_every_byte() {
    for (lens, printed) in [
        (&[4_500, 4_500][..], 2),
        (&[4_500, 4_501], 1),
        (&[9_000], 1),
        (&[4_000, 6_000, 600], 1),
    ] {
        let svc = Service::start();
        let answers: Vec<String> = lens
            .iter()
            .enumerate()
            .map(|(n, len)| answer_of(&svc, &format!("c{n}"), *len))
            .collect();
        let output = take_in_codex(&svc);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(ids(&output.stdout), answers[..printed], "{lens:?}");
        assert_eq!(output.stderr.is_empty(), printed == lens.len(), "{lens:?}");
        for id in &answers[printed..] {
            assert_eq!(status_of(&svc, id), "held", "{lens:?}");
        }
    }
}

#[test]
fn take_in_codex_sends_a_long_answer_to_a_file() {
    for len in [30_000, 9_001] {
        let svc = Service::start();
        let long = answer_of(&svc, "c1", len);
        let short = answer_of(&svc, "c2", 600);
        let output = take_in_codex(&svc);
        let err = refusal(&output);
        assert_eq!(err["code"], "answer_too_long");
        for id in [&long, &short] {
            assert_eq!(status_of(&svc, id), "held", "{len}");
        }
        // The command it gives runs as written.
        let command = command_in(&err);
        assert!(!command.contains("--session"), "{command}");
        let out = in_sh(&svc, &command);
        assert!(out.status.success(), "{command}: {out:?}");
        assert!(out.stderr.is_empty(), "{command}: {out:?}");
        let file = String::from_utf8(out.stdout).unwrap();
        let written = std::fs::read(file.trim()).unwrap();
        assert_eq!(written.len(), len + 600);
        assert_eq!(ids(&written), [long.clone(), short.clone()]);
        for id in [&long, &short] {
            assert_eq!(status_of(&svc, id), "taken", "{len}");
        }
    }

    // A take for another session gives a command for that one: run in this
    // session, it leaves this session's own answers alone.
    let svc = Service::start();
    let long = answer_of(&svc, "c1", 9_001);
    let own = "01a2cdd4-fe0c-7310-a9cd-4ea4a9156ae7";
    svc.publish_page("own", "options", options_data(), own);
    let mine = svc.post(
        "/answers",
        &json!({"page": "own", "version": 1, "kind": "message", "client_id": "c2",
                "data": {"text": "for the session it runs in"}}),
    );
    let mine = mine.body["id"].as_str().unwrap().to_owned();
    let output = in_codex(&mut cli(&svc))
        .env(CODEX_ID, own)
        .args(["take", "--host", "codex", "--session", CODEX_SESSION])
        .output()
        .unwrap();
    let command = command_in(&refusal(&output));
    let out = in_sh_as(&svc, own, &command);
    assert!(out.status.success(), "{command}: {out:?}");
    let file = String::from_utf8(out.stdout).unwrap();
    assert_eq!(ids(&std::fs::read(file.trim()).unwrap()), [long]);
    assert_eq!(status_of(&svc, &mine), "held");
}

/// The command in a refusal's `detail`, between its first two backticks.
fn command_in(err: &Value) -> String {
    let detail = err["detail"].as_str().unwrap();
    detail.split('`').nth(1).unwrap().to_owned()
}

/// Runs `command` in a shell of the Codex session, in the service's
/// temporary folder.
fn in_sh(svc: &Service, command: &str) -> std::process::Output {
    in_sh_as(svc, CODEX_SESSION, command)
}

/// The same in the Codex session `session`.
fn in_sh_as(svc: &Service, session: &str, command: &str) -> std::process::Output {
    let bin = Path::new(BIN).parent().unwrap().display();
    let mut sh = StdCommand::new("/bin/sh");
    sh.args(["-c", command])
        .current_dir(svc.tmp())
        .envs(envs(svc))
        .env("TMPDIR", svc.tmp())
        .env("PATH", format!("{bin}:/usr/bin:/bin"))
        .env_remove(CLAUDE_ID)
        .env(CODEX_ID, session)
        .env_remove(CODEX_IDS[1]);
    sh.output().unwrap()
}

/// The command a hook's text names for the answers it left out.
#[test]
fn take_command_a_codex_hook_prints_runs() {
    let svc = Service::start();
    let answers: Vec<String> = (0..2)
        .map(|n| answer_of(&svc, &format!("c{n}"), 8_000))
        .collect();
    let output = in_codex(&mut cli(&svc))
        .args(["hook", "--host", "codex", "user-prompt-submit"])
        .write_stdin(json!({"session_id": CODEX_SESSION, "cwd": svc.tmp()}).to_string())
        .output()
        .unwrap();
    let text = one_line(&output.stdout)["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(status_of(&svc, &answers[1]), "held");
    let last = text.lines().last().unwrap();
    let at = last.find("agent-office take").unwrap();
    let command = last[at..].trim_end_matches(['.', '`']);
    let command = command.split('`').next().unwrap();
    assert_eq!(command, "agent-office take --host codex");
    let out = in_sh(&svc, command);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(ids(&out.stdout), answers[1..]);
    assert_eq!(status_of(&svc, &answers[1]), "taken");
}

/// Whoever reads the output goes away with half of it: nothing counts as
/// taken, what was left out for the limit included.
#[test]
fn take_in_codex_releases_when_stdout_closes_halfway() {
    use std::io::{ErrorKind, Write};
    use std::os::fd::{AsRawFd, OwnedFd};
    use std::os::unix::net::UnixStream;

    let svc = Service::start();
    let answers: Vec<String> = (0..3)
        .map(|n| answer_of(&svc, &format!("c{n}"), 4_450))
        .collect();
    // A socket that is already full. Its buffer is set small, since Linux's
    // own would hold the whole output.
    let (mut reader, mut writer) = UnixStream::pair().unwrap();
    let size: libc::c_int = 4_096;
    // SAFETY: the socket is open, and the value is a c_int of that length.
    let rc = unsafe {
        libc::setsockopt(
            writer.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_SNDBUF,
            (&raw const size).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    assert_eq!(rc, 0);
    writer.set_nonblocking(true).unwrap();
    let mut filled = 0;
    loop {
        match writer.write(&[b'\n'; 512]) {
            Ok(n) => filled += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => panic!("{e}"),
        }
    }
    writer.set_nonblocking(false).unwrap();
    let mut child = StdCommand::new(BIN)
        .current_dir(svc.tmp())
        .envs(envs(&svc))
        .env_remove(CLAUDE_ID)
        .env(CODEX_ID, CODEX_SESSION)
        .env_remove(CODEX_IDS[1])
        .args(["take", "--host", "codex"])
        .stdin(Stdio::null())
        .stdout(OwnedFd::from(writer))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The buffer holds less than the 8,900 bytes, so past its own filling
    // there is some of the output, and never all of it.
    assert!(filled < 8_800, "{filled}");
    let mut read = vec![0; filled + 90];
    reader.read_exact(&mut read).unwrap();
    assert_eq!(read[filled], b'{');
    assert!(child.try_wait().unwrap().is_none(), "it wrote everything");
    assert_eq!(status_of(&svc, &answers[0]), "claimed");
    assert_eq!(status_of(&svc, &answers[2]), "held");
    drop(reader);
    let status = wait_exit(&mut child, Duration::from_secs(20));
    assert_eq!(status.code(), Some(1));
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains("\"output\""), "{err}");
    for id in &answers {
        assert_eq!(status_of(&svc, id), "held");
    }
    // They come whole the next time.
    assert_eq!(ids(&take_in_codex(&svc).stdout), answers[..2]);
}

/// What the limit leaves out is given back before the output is written.
/// When that fails, it is back only once its lease ends, and `more_held`
/// says so.
#[test]
fn take_in_codex_says_when_the_rest_comes_back_later() {
    let claimed = |n: u8, text: &str| {
        json!({"id": format!("01HZZZZZZZZZZZZZZZZZZZZZZ{n}"), "token": format!("t{n}"),
               "page": "p1", "version": 1, "kind": "message", "data": {"text": text},
               "anchor": null, "made_ms": 1, "made_by_person": true})
    };
    let long = "x".repeat(5_000);
    let replies = [
        (
            200,
            json!({"answers": [claimed(1, &long), claimed(2, &long)]}),
        ),
        (500, json!({"code": "store"})),
        (200, json!({"done": 1, "lost": []})),
    ];
    let (seen, output) = with_stand_in(&replies, |cmd| {
        in_codex(cmd).arg("take");
    });
    let paths: Vec<&str> = seen.iter().map(|(line, _)| line.as_str()).collect();
    let posts = ["claim", "release", "ack"].map(|what| format!("POST /answers/{what}"));
    assert_eq!(paths, posts);
    // The one left out is released and never acked.
    assert_eq!(seen[1].1["items"][0]["token"], "t2");
    let taken = json!({"items": [{"id": claimed(1, "")["id"], "token": "t1"}]});
    assert_eq!(seen[2].1, taken);
    assert!(output.status.success(), "{output:?}");
    let err = stderr_json(&output);
    assert_eq!(err["code"], "more_held");
    let detail = err["detail"].as_str().unwrap();
    assert!(detail.contains("30 s"), "{detail}");
}

#[test]
fn take_in_claude_code_has_no_limit() {
    let svc = Service::start();
    let id = answer_of(&svc, "c1", 30_000);
    let output = cli(&svc)
        .args(["take", "--session", CODEX_SESSION])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(output.stdout.len(), 30_000);
    assert_eq!(status_of(&svc, &id), "taken");
}
