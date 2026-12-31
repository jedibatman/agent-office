//! `agent-office hook <event>` against a real service on a temporary home.

mod common;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::{SESSION, Service, wait_exit};
use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_agent-office");
const RUN_LIMIT: Duration = Duration::from_secs(20);
const FIRST_LINE_ONE: &str =
    "agent-office: 1 answer(s) arrived. Each is separate; act on each id once.";
const OVERFLOW: &str = "More answers are held: run agent-office take.";
const STOP_RESTART_WAIT: &str = "After acting on these, start `agent-office wait` in the \
     background again (run_in_background) before ending your turn.";

/// A text's length as Claude Code counts it: UTF-16 code units.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// What one run printed, and how long it took.
struct Run {
    code: i32,
    out: String,
    err: String,
    elapsed: Duration,
}

/// A hook command for `svc`, run from its temporary folder. The session,
/// project, desktop id and attended variables the test runner may have are
/// removed, so each test sets exactly the ones it means.
fn hook_cmd(svc: &Service, event: &str) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(svc.tmp())
        .env("AGENT_OFFICE_HOME", &svc.home)
        .env("CLAUDE_CONFIG_DIR", svc.tmp().join("config"))
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("CLAUDE_PROJECT_DIR")
        .env_remove(DESKTOP_ID)
        .env_remove(ATTENDED)
        .args(["hook", event]);
    cmd
}

/// The variable Claude Code sets to `0` when nobody attends the session
/// (`claude -p`) and to `1` in an interactive one.
const ATTENDED: &str = "CLAUDE_CODE_SESSION_ATTENDED";

/// The variable the desktop app sets to its own id for the session. Tests
/// run from a desktop session inherit it, so every hook here drops it.
const DESKTOP_ID: &str = "CLAUDE_CODE_HOST_SESSION_ID";

/// Runs the hook with `CLAUDE_CODE_SESSION_ATTENDED` set to `attended`.
fn run_attended(svc: &Service, event: &str, input: &Value, attended: &str) -> Run {
    let mut cmd = hook_cmd(svc, event);
    cmd.env(ATTENDED, attended);
    run_with(cmd, &input.to_string())
}

/// Spawns `cmd` with piped stdio and writes `stdin` to it.
fn spawn_with(mut cmd: Command, stdin: &str) -> Child {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    // The hook may give up without reading; a broken pipe is fine.
    let _ = input.write_all(stdin.as_bytes());
    drop(input);
    child
}

/// Waits for a child spawned by `spawn_with` and collects its output.
fn collect(child: Child, started: Instant) -> Run {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let output = rx
        .recv_timeout(RUN_LIMIT)
        .expect("the hook did not exit in time")
        .unwrap();
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8(output.stdout).unwrap(),
        err: String::from_utf8(output.stderr).unwrap(),
        elapsed: started.elapsed(),
    }
}

fn run_with(cmd: Command, stdin: &str) -> Run {
    let started = Instant::now();
    collect(spawn_with(cmd, stdin), started)
}

fn run(svc: &Service, event: &str, input: &Value) -> Run {
    run_with(hook_cmd(svc, event), &input.to_string())
}

/// The stdin Claude Code sends, for `SESSION` in the temporary folder.
fn input(svc: &Service, event_name: &str, extra: Value) -> Value {
    let mut v = json!({
        "session_id": SESSION,
        "transcript_path": svc.tmp().join("t.jsonl"),
        "cwd": svc.tmp(),
        "hook_event_name": event_name,
    });
    for (k, val) in extra.as_object().unwrap() {
        v[k] = val.clone();
    }
    v
}

fn status_of(svc: &Service, id: &str) -> String {
    common::db(&svc.home)
        .query_row("SELECT status FROM answers WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
}

fn session(svc: &Service, id: &str) -> Value {
    let reply = svc.get(&format!("/sessions/{id}"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body
}

/// Sends a lifecycle signal directly, as a hook would.
fn record(svc: &Service, id: &str, signal: &str) {
    let reply = svc.post(
        "/signals",
        &json!({"session": id, "folder": "/work/project",
                "records_dir": "/work/config", "signal": signal}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
}

/// Submits a message with `text` to version 1 of `page`.
fn message_text(svc: &Service, page: &str, client_id: &str, text: &str) -> String {
    let reply = svc.post(
        "/answers",
        &json!({"page": page, "version": 1, "kind": "message",
                "client_id": client_id, "data": {"text": text}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

/// The one JSON object a hook printed.
fn printed(run: &Run) -> Value {
    assert_eq!(run.code, 0, "{}", run.err);
    let lines: Vec<&str> = run.out.lines().collect();
    assert_eq!(lines.len(), 1, "expected one line: {}", run.out);
    serde_json::from_str(lines[0]).unwrap()
}

/// The `additionalContext` of a hook's output, checking its event name.
fn context(run: &Run, event_name: &str) -> String {
    let v = printed(run);
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], event_name, "{v}");
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The answer lines in a delivery text (every line that parses as JSON).
fn answer_lines(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(Value::is_object)
        .collect()
}

fn assert_quiet(run: &Run) {
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.is_empty(), "stdout: {}", run.out);
}

#[test]
fn hook_fails_open_when_service_down() {
    let mut svc = Service::start();
    svc.stop();
    for (event, name) in [
        ("session-start", "SessionStart"),
        ("user-prompt-submit", "UserPromptSubmit"),
        ("post-tool-use", "PostToolUse"),
        ("stop", "Stop"),
    ] {
        let r = run(&svc, event, &input(&svc, name, json!({})));
        assert_quiet(&r);
        assert_eq!(r.err.lines().count(), 1, "{event}: {}", r.err);
    }
}

#[test]
fn hook_ignores_bad_stdin() {
    let svc = Service::start();
    // The environment names a session, so a hook that went on would
    // register it.
    let mut cmd = hook_cmd(&svc, "post-tool-use");
    cmd.env("CLAUDE_CODE_SESSION_ID", SESSION);
    let r = run_with(cmd, "this is not json");
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert_eq!(svc.get(&format!("/sessions/{SESSION}")).status, 404);
}

/// The hold-store hook exists only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn hook_gives_up_before_writing_on_slow_service() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let reply = svc.post("/test-hooks/hold-store", &json!({"ms": 20_000}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert!(r.elapsed < Duration::from_secs(7), "took {:?}", r.elapsed);
    assert_eq!(status_of(&svc, &id), "held");
}

#[test]
fn hook_prefers_stdin_session_id() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let mut cmd = hook_cmd(&svc, "post-tool-use");
    cmd.env("CLAUDE_CODE_SESSION_ID", "session-b");
    let r = run_with(cmd, &input(&svc, "PostToolUse", json!({})).to_string());
    let text = context(&r, "PostToolUse");
    assert!(text.contains(&id), "{text}");
    assert_eq!(status_of(&svc, &id), "taken");
    assert!(session(&svc, SESSION)["last_hook_ms"].is_i64());
    assert_eq!(svc.get("/sessions/session-b").status, 404);
}

#[test]
fn hook_records_project_dir_as_folder() {
    let svc = Service::start();
    let project = svc.tmp().join("project");
    let sub = project.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let mut cmd = hook_cmd(&svc, "user-prompt-submit");
    cmd.env("CLAUDE_PROJECT_DIR", &project);
    let r = run_with(
        cmd,
        &input(
            &svc,
            "UserPromptSubmit",
            json!({"cwd": sub, "prompt": "hi"}),
        )
        .to_string(),
    );
    assert_quiet(&r);
    let (folder, config_dir): (String, String) = common::db(&svc.home)
        .query_row(
            "SELECT folder, records_dir FROM sessions WHERE id = ?1",
            [SESSION],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(Path::new(&folder), project);
    assert_eq!(Path::new(&config_dir), svc.tmp().join("config"));
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
}

#[test]
fn post_tool_use_delivers_held_as_context() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({"tool_name": "Bash"})),
    );
    let text = context(&r, "PostToolUse");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert_eq!(lines[0], FIRST_LINE_ONE);
    let line: Value = serde_json::from_str(lines[1]).unwrap();
    let made_ms = line["made_ms"].as_i64().unwrap();
    // The same line `take` prints.
    assert_eq!(
        line,
        json!({
            "id": id, "page": "p1", "version": 1, "kind": "message",
            "data": {"text": "hello"}, "anchor": null, "made_ms": made_ms,
            "by_person": false,
        })
    );
    assert_eq!(status_of(&svc, &id), "taken");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
}

#[test]
fn user_prompt_submit_delivers_held_as_context() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let r = run(
        &svc,
        "user-prompt-submit",
        &input(&svc, "UserPromptSubmit", json!({"prompt": "go on"})),
    );
    let text = context(&r, "UserPromptSubmit");
    assert_eq!(text.lines().next(), Some(FIRST_LINE_ONE));
    assert_eq!(answer_lines(&text)[0]["id"], id.as_str());
    assert_eq!(status_of(&svc, &id), "taken");
}

#[test]
fn post_tool_use_delivers_reply_back_with_its_thread() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let cookie = svc.pair_browser();
    let message = svc.person_message(&cookie, "p1", 1, "m1");
    let hook_input = input(&svc, "PostToolUse", json!({"tool_name": "Bash"}));
    // The agent gets the message, then answers it in its thread.
    let first = context(&run(&svc, "post-tool-use", &hook_input), "PostToolUse");
    assert_eq!(answer_lines(&first)[0]["id"], message.as_str());
    let mut reply_cmd = Command::new(BIN);
    reply_cmd
        .current_dir(svc.tmp())
        .env("AGENT_OFFICE_HOME", &svc.home)
        .env("CLAUDE_CONFIG_DIR", svc.tmp().join("config"))
        .args(["reply", "p1", "--to", &message, "--text", "-"])
        .args(["--session", SESSION]);
    let replied = run_with(reply_cmd, "on it");
    assert_eq!(replied.code, 0, "{}", replied.err);
    let replied: Value = serde_json::from_str(replied.out.trim()).unwrap();
    assert_eq!(replied["thread"], message.as_str());
    // The owner replies back at the longest a message may be, in a
    // character that costs 2 UTF-16 units, so the line nears the budget.
    let text = "\u{1F600}".repeat(4_000);
    let back = svc.browser(
        "POST",
        "/api/pages/p1/answers",
        Some(&cookie),
        &json!({"version": 1, "kind": "message", "client_id": "rb",
                "data": {"text": text, "thread": message}}),
    );
    assert_eq!(back.status, 200, "{}", back.text());
    let back = back.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(status_of(&svc, &back), "held");

    let text_out = context(&run(&svc, "post-tool-use", &hook_input), "PostToolUse");
    assert!(units(&text_out) <= 9_000, "{}", units(&text_out));
    let lines: Vec<&str> = text_out.lines().collect();
    assert_eq!(lines.len(), 2, "{text_out}");
    assert_eq!(lines[0], FIRST_LINE_ONE);
    let line: Value = serde_json::from_str(lines[1]).unwrap();
    let made_ms = line["made_ms"].as_i64().unwrap();
    // The same line `take` prints, with the thread inside `data`.
    assert_eq!(
        line,
        json!({
            "id": back, "page": "p1", "version": 1, "kind": "message",
            "data": {"text": text, "thread": message}, "anchor": null,
            "made_ms": made_ms, "by_person": true,
        })
    );
    assert_eq!(status_of(&svc, &back), "taken");
}

#[test]
fn post_tool_use_in_subagent_delivers_nothing() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let r = run(
        &svc,
        "post-tool-use",
        &input(
            &svc,
            "PostToolUse",
            json!({"agent_id": "agent-1", "agent_type": "Explore"}),
        ),
    );
    assert_quiet(&r);
    assert_eq!(status_of(&svc, &id), "held");
    // The event is still recorded.
    assert!(session(&svc, SESSION)["last_hook_ms"].is_i64());

    // A Stop inside a subagent records `stop_idle` and delivers nothing.
    let r = run(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"agent_id": "agent-1"})),
    );
    assert_quiet(&r);
    assert_eq!(status_of(&svc, &id), "held");
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

#[test]
fn hook_releases_when_stdout_closed() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let ids: Vec<String> = (0..3)
        .map(|i| svc.message("p1", &format!("c{i}")))
        .collect();

    // A pipe whose read end is already closed: every write fails.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut cmd = hook_cmd(&svc, "post-tool-use");
    cmd.stdin(Stdio::piped())
        .stdout(writer)
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    drop(cmd);
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(input(&svc, "PostToolUse", json!({})).to_string().as_bytes())
        .unwrap();
    drop(stdin);
    let status = wait_exit(&mut child, RUN_LIMIT);
    assert_eq!(status.code(), Some(0));
    for id in &ids {
        assert_eq!(status_of(&svc, id), "held", "{id} was not released");
    }
}

#[test]
fn hook_exits_0_when_ack_fails() {
    let mut svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");

    // Fill the pipe first, so the hook blocks writing until the test reads.
    let (mut reader, writer) = std::io::pipe().unwrap();
    let mut filler = writer.try_clone().unwrap();
    let fill = thread::spawn(move || {
        let _ = filler.write_all(&vec![b'\n'; 1 << 20]);
    });
    thread::sleep(Duration::from_millis(300));
    let mut cmd = hook_cmd(&svc, "post-tool-use");
    cmd.stdin(Stdio::piped())
        .stdout(writer)
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    drop(cmd);
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(input(&svc, "PostToolUse", json!({})).to_string().as_bytes())
        .unwrap();
    drop(stdin);

    // Once the answer is claimed, the hook is blocked on the write; stop
    // the service so its ack can't reach it.
    let deadline = Instant::now() + RUN_LIMIT;
    while status_of(&svc, &id) != "claimed" {
        assert!(Instant::now() < deadline, "the hook never claimed");
        thread::sleep(Duration::from_millis(20));
    }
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
    // Never lost: the answer is not Taken, and is Held again once its
    // lease ends.
    assert_ne!(status_of(&svc, &id), "taken");
}

#[test]
fn hook_and_take_race_delivers_each_answer_once() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    // Sixteen held and each side claims at most eight, so both get some.
    let ids: Vec<String> = (0..16)
        .map(|i| svc.message("p1", &format!("c{i}")))
        .collect();

    let started = Instant::now();
    let hook = spawn_with(
        hook_cmd(&svc, "post-tool-use"),
        &input(&svc, "PostToolUse", json!({})).to_string(),
    );
    let mut take = Command::new(BIN);
    take.current_dir(svc.tmp())
        .env("AGENT_OFFICE_HOME", &svc.home)
        .env("CLAUDE_CODE_SESSION_ID", SESSION)
        .env("CLAUDE_CONFIG_DIR", svc.tmp().join("config"))
        .arg("take");
    let take = spawn_with(take, "");
    let hook = collect(hook, started);
    let take = collect(take, started);
    assert_eq!(hook.code, 0, "{}", hook.err);
    assert_eq!(take.code, 0, "{}", take.err);

    let mut seen: HashMap<String, usize> = HashMap::new();
    let hook_lines = answer_lines(&context(&hook, "PostToolUse"));
    let take_lines = answer_lines(&take.out);
    assert!(!hook_lines.is_empty() && !take_lines.is_empty());
    for line in hook_lines {
        *seen
            .entry(line["id"].as_str().unwrap().to_owned())
            .or_default() += 1;
    }
    for line in take_lines {
        *seen
            .entry(line["id"].as_str().unwrap().to_owned())
            .or_default() += 1;
    }
    for id in &ids {
        assert_eq!(seen.get(id), Some(&1), "{id}: {seen:?}");
        assert_eq!(status_of(&svc, id), "taken");
    }
    assert_eq!(seen.len(), 16);
}

#[test]
fn hook_caps_output_and_releases_rest() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let big = "x".repeat(3_000);
    let ids: Vec<String> = (0..8)
        .map(|i| message_text(&svc, "p1", &format!("c{i}"), &big))
        .collect();
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    let text = context(&r, "PostToolUse");
    assert!(units(&text) <= 9_000, "{}", units(&text));
    let delivered: Vec<String> = answer_lines(&text)
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        !delivered.is_empty() && delivered.len() < 8,
        "{delivered:?}"
    );
    assert_eq!(
        text.lines().next().unwrap(),
        format!(
            "agent-office: {} answer(s) arrived. Each is separate; act on each id once.",
            delivered.len()
        )
    );
    assert_eq!(text.lines().last(), Some(OVERFLOW));
    // Delivered in claim order: the first ones submitted.
    assert_eq!(delivered, ids[..delivered.len()]);
    for id in &ids {
        let want = if delivered.contains(id) {
            "taken"
        } else {
            "held"
        };
        assert_eq!(status_of(&svc, id), want, "{id}");
    }
}

#[test]
fn hook_names_oversized_answer_and_releases_it() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    // Control characters print as `\u0001`, six characters each, so this
    // answer's line is well over 9,000 characters.
    let id = message_text(&svc, "p1", "c1", &"\u{1}".repeat(2_000));
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    let text = context(&r, "PostToolUse");
    assert!(units(&text) <= 9_000, "{}", units(&text));
    assert!(answer_lines(&text).is_empty(), "{text}");
    let last = text.lines().last().unwrap();
    assert!(last.starts_with(OVERFLOW), "{last}");
    assert!(last.contains(&id), "{last}");
    assert_eq!(status_of(&svc, &id), "held");
}

#[test]
fn session_start_records_and_takes_nothing() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let r = run(
        &svc,
        "session-start",
        &input(&svc, "SessionStart", json!({"source": "resume"})),
    );
    let text = context(&r, "SessionStart");
    assert!(text.contains("1 answer"), "{text}");
    assert!(text.contains("agent-office wait"), "{text}");
    assert!(text.contains("background"), "{text}");
    assert_eq!(status_of(&svc, &id), "held");
    let status = session(&svc, SESSION);
    assert_eq!(status["turn"], "idle");
    assert!(status["last_hook_ms"].is_i64());
}

#[test]
fn session_start_prints_nothing_for_new_session() {
    let svc = Service::start();
    let r = run(
        &svc,
        "session-start",
        &input(&svc, "SessionStart", json!({"source": "startup"})),
    );
    assert_quiet(&r);
    assert_eq!(r.err, "");
    let status = session(&svc, SESSION);
    assert!(status["last_hook_ms"].is_i64());
    assert_eq!(status["owns_pages"], false);
}

#[test]
fn stop_blocks_with_held_answers() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let r = run(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"stop_hook_active": false})),
    );
    let v = printed(&r);
    assert_eq!(v["decision"], "block", "{v}");
    let reason = v["reason"].as_str().unwrap();
    assert_eq!(reason.lines().next(), Some(FIRST_LINE_ONE));
    assert_eq!(answer_lines(reason)[0]["id"], id.as_str());
    // The background wait exited when the answer was held: start it again.
    assert_eq!(reason.lines().last(), Some(STOP_RESTART_WAIT));
    assert_eq!(status_of(&svc, &id), "taken");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
}

#[test]
fn stop_does_not_block_twice() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    record(&svc, SESSION, "prompt");
    let r = run(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"stop_hook_active": true})),
    );
    assert_quiet(&r);
    assert_eq!(status_of(&svc, &id), "held");
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

#[test]
fn stop_nudges_wait_when_none_connected() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    record(&svc, SESSION, "prompt");
    let r = run(&svc, "stop", &input(&svc, "Stop", json!({})));
    let v = printed(&r);
    assert_eq!(v["decision"], "block", "{v}");
    let reason = v["reason"].as_str().unwrap();
    assert!(reason.contains("agent-office wait"), "{reason}");
    assert!(reason.contains("background"), "{reason}");
    assert!(reason.contains("run_in_background"), "{reason}");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");

    // The next stop in the same chain ends the turn.
    let r = run(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"stop_hook_active": true})),
    );
    assert_quiet(&r);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

#[test]
fn stop_is_quiet_when_wait_connected() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    record(&svc, SESSION, "prompt");
    let _wait = svc.events_for(SESSION);
    assert_eq!(session(&svc, SESSION)["waiting"], true);
    let r = run(&svc, "stop", &input(&svc, "Stop", json!({})));
    assert_quiet(&r);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

#[test]
fn stop_is_quiet_for_session_without_pages() {
    let svc = Service::start();
    record(&svc, SESSION, "prompt");
    let r = run(&svc, "stop", &input(&svc, "Stop", json!({})));
    assert_quiet(&r);
    let status = session(&svc, SESSION);
    assert_eq!(status["turn"], "idle");
    assert_eq!(status["owns_pages"], false);
}

#[test]
fn session_start_is_quiet_in_print_mode() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let start = input(&svc, "SessionStart", json!({"source": "startup"}));
    let r = run_attended(&svc, "session-start", &start, "0");
    assert_quiet(&r);
    assert_eq!(status_of(&svc, &id), "held");
    assert!(session(&svc, SESSION)["last_hook_ms"].is_i64());

    // Only an exact `0` means nobody attends.
    for attended in ["1", ""] {
        let r = run_attended(&svc, "session-start", &start, attended);
        let text = context(&r, "SessionStart");
        assert!(text.contains("agent-office wait"), "{attended:?}: {text}");
    }
}

#[test]
fn stop_in_print_mode_delivers_without_wait_line() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let r = run_attended(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"stop_hook_active": false})),
        "0",
    );
    let v = printed(&r);
    assert_eq!(v["decision"], "block", "{v}");
    let reason = v["reason"].as_str().unwrap();
    let lines: Vec<&str> = reason.lines().collect();
    assert_eq!(lines.len(), 2, "{reason}");
    assert_eq!(lines[0], FIRST_LINE_ONE);
    assert_eq!(answer_lines(reason)[0]["id"], id.as_str());
    assert!(!reason.contains("agent-office wait"), "{reason}");
    assert_eq!(status_of(&svc, &id), "taken");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
}

#[test]
fn stop_never_nudges_in_print_mode() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    record(&svc, SESSION, "prompt");
    let status = session(&svc, SESSION);
    assert_eq!(status["owns_pages"], true);
    assert_eq!(status["waiting"], false);
    assert_eq!(status["run_open"], false);
    let r = run_attended(&svc, "stop", &input(&svc, "Stop", json!({})), "0");
    assert_quiet(&r);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");

    // An attended session in the same state is still nudged.
    record(&svc, SESSION, "prompt");
    let r = run_attended(&svc, "stop", &input(&svc, "Stop", json!({})), "1");
    assert_eq!(printed(&r)["decision"], "block");
}

/// Delays every socket request (or only those to `path`) by `ms` before
/// the service handles it. Debug builds with test hooks only.
#[cfg(debug_assertions)]
fn delay_requests(svc: &Service, ms: u64, path: Option<&str>) {
    let reply = svc.post(
        "/test-hooks/delay-requests",
        &json!({"ms": ms, "path": path}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// Each request fits its 3 s limit, but the record, the claim and the
/// release of the answers left out together cross the 6 s pre-write limit.
#[cfg(debug_assertions)]
#[test]
fn hook_gives_up_after_claiming_before_release() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    let big = "x".repeat(3_000);
    let ids: Vec<String> = (0..8)
        .map(|i| message_text(&svc, "p1", &format!("c{i}"), &big))
        .collect();
    delay_requests(&svc, 2_400, None);
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert!(r.elapsed < Duration::from_secs(7), "took {:?}", r.elapsed);
    // The claim went through before the hook gave up; nothing was taken.
    let claimed = ids
        .iter()
        .filter(|id| status_of(&svc, id) == "claimed")
        .count();
    assert!(claimed > 0, "the claim never went through");
    for id in &ids {
        assert_ne!(status_of(&svc, id), "taken", "{id}");
    }
}

/// After the write, the ack gets one attempt of at most 3 s.
#[cfg(debug_assertions)]
#[test]
fn hook_ack_gives_up_after_3s() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    delay_requests(&svc, 20_000, Some("/answers/ack"));
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    let text = context(&r, "PostToolUse");
    assert!(text.contains(&id), "{text}");
    assert!(
        r.elapsed >= Duration::from_millis(2_900) && r.elapsed < Duration::from_secs(5),
        "took {:?}",
        r.elapsed
    );
    let err: Value = serde_json::from_str(r.err.trim()).unwrap();
    assert_eq!(err["code"], "ack_failed");
    assert_eq!(status_of(&svc, &id), "claimed");
}

#[test]
fn hook_unknown_event_exits_0() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    for args in [&["hook", "pre-compact"][..], &["hook"][..]] {
        let mut cmd = Command::new(BIN);
        cmd.current_dir(svc.tmp())
            .env("AGENT_OFFICE_HOME", &svc.home)
            .env("CLAUDE_CONFIG_DIR", svc.tmp().join("config"))
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CLAUDE_PROJECT_DIR")
            .env_remove(DESKTOP_ID)
            .args(args);
        let r = run_with(cmd, &input(&svc, "PreCompact", json!({})).to_string());
        assert_quiet(&r);
        assert_eq!(r.err.lines().count(), 1, "{args:?}: {}", r.err);
    }
    assert_eq!(status_of(&svc, &id), "held");
}

#[test]
fn stop_is_quiet_for_unknown_session() {
    let svc = Service::start();
    assert_eq!(svc.get(&format!("/sessions/{SESSION}")).status, 404);
    let r = run(&svc, "stop", &input(&svc, "Stop", json!({})));
    assert_quiet(&r);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

/// Characters outside the Basic Multilingual Plane are two UTF-16 units
/// each, which is how Claude Code counts length.
#[test]
fn hook_caps_output_in_utf16_units() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let wide = "\u{1F600}".repeat(2_000);
    let ids: Vec<String> = (0..4)
        .map(|i| message_text(&svc, "p1", &format!("c{i}"), &wide))
        .collect();
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    let text = context(&r, "PostToolUse");
    assert!(units(&text) <= 9_000, "{}", units(&text));
    let delivered = answer_lines(&text).len();
    assert!(delivered >= 1, "{text}");
    assert_eq!(text.lines().last(), Some(OVERFLOW));
    let held = ids
        .iter()
        .filter(|id| status_of(&svc, id) == "held")
        .count();
    assert_eq!(held, 4 - delivered);
}

/// A full claim may have left answers behind, so the text says so.
#[test]
fn hook_full_claim_says_more_may_be_held() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let ids: Vec<String> = (0..10)
        .map(|i| svc.message("p1", &format!("c{i}")))
        .collect();
    let r = run(
        &svc,
        "post-tool-use",
        &input(&svc, "PostToolUse", json!({})),
    );
    let text = context(&r, "PostToolUse");
    assert_eq!(answer_lines(&text).len(), 8, "{text}");
    assert_eq!(text.lines().last(), Some(OVERFLOW));
    let held: Vec<&String> = ids
        .iter()
        .filter(|id| status_of(&svc, id) == "held")
        .collect();
    assert_eq!(held, [&ids[8], &ids[9]]);
}

/// A Stop that runs out of time before deciding still ends the turn.
#[cfg(debug_assertions)]
#[test]
fn stop_records_idle_when_it_gives_up() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    record(&svc, SESSION, "prompt");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
    // Status, claim, 500 ms, status: the second status read crosses 6 s.
    delay_requests(&svc, 2_400, None);
    let r = run(&svc, "stop", &input(&svc, "Stop", json!({})));
    assert_quiet(&r);
    assert!(r.elapsed < Duration::from_secs(10), "took {:?}", r.elapsed);
    delay_requests(&svc, 0, None);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

#[test]
fn hook_sends_its_path() {
    let svc = Service::start();
    let path = "/opt/test-tools/bin:/usr/bin:/bin";
    let mut cmd = hook_cmd(&svc, "user-prompt-submit");
    cmd.env("PATH", path);
    let r = run_with(
        cmd,
        &input(&svc, "UserPromptSubmit", json!({"prompt": "hi"})).to_string(),
    );
    assert_quiet(&r);
    let stored: Option<String> = common::db(&svc.home)
        .query_row(
            "SELECT path_env FROM sessions WHERE id = ?1",
            [SESSION],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored.as_deref(), Some(path));
}

/// The host reference stored for `SESSION`.
fn stored_host_ref(svc: &Service) -> Option<String> {
    common::db(&svc.home)
        .query_row(
            "SELECT host_ref FROM sessions WHERE id = ?1",
            [SESSION],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn hook_sends_desktop_session_id() {
    let svc = Service::start();
    let mut cmd = hook_cmd(&svc, "user-prompt-submit");
    cmd.env(DESKTOP_ID, "local_0f1e2d3c");
    let r = run_with(
        cmd,
        &input(&svc, "UserPromptSubmit", json!({"prompt": "hi"})).to_string(),
    );
    assert_quiet(&r);
    assert_eq!(r.err, "");
    assert_eq!(stored_host_ref(&svc).as_deref(), Some("local_0f1e2d3c"));
}

#[test]
fn hook_leaves_out_an_odd_desktop_id() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let not_utf8 = OsStr::from_bytes(b"local_\xff");
    for id in [
        None,
        Some(OsStr::new("")),
        Some(OsStr::new("cloud_1")),
        Some(OsStr::new("local_a/b")),
        Some(not_utf8),
    ] {
        let svc = Service::start();
        let mut cmd = hook_cmd(&svc, "user-prompt-submit");
        if let Some(id) = id {
            cmd.env(DESKTOP_ID, id);
        }
        let r = run_with(
            cmd,
            &input(&svc, "UserPromptSubmit", json!({"prompt": "hi"})).to_string(),
        );
        assert_quiet(&r);
        assert_eq!(r.err, "", "{id:?}");
        assert_eq!(session(&svc, SESSION)["turn"], "busy", "{id:?}");
        assert_eq!(stored_host_ref(&svc), None, "{id:?}");
    }
}

/// Opens a run with no answers for `session` through the test hook;
/// returns its id.
#[cfg(debug_assertions)]
fn open_run(svc: &Service, session: &str) -> String {
    let reply = svc.post("/test-hooks/open-run", &json!({"session": session}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["run"].as_str().unwrap().to_owned()
}

/// Closes `run` through the test hook.
#[cfg(debug_assertions)]
fn close_run(svc: &Service, run: &str) {
    let reply = svc.post("/test-hooks/close-run", &json!({"run": run}));
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// Turns the unattended setting on or off through the test hook.
#[cfg(debug_assertions)]
fn set_unattended(svc: &Service, on: bool) {
    let reply = svc.post("/test-hooks/set-unattended", &json!({"on": on}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body["on"], on, "{}", reply.body);
}

#[cfg(debug_assertions)]
#[test]
fn session_start_is_quiet_during_run() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let run_id = open_run(&svc, SESSION);
    assert_eq!(session(&svc, SESSION)["run_open"], true);
    let r = run(
        &svc,
        "session-start",
        &input(&svc, "SessionStart", json!({"source": "resume"})),
    );
    assert_quiet(&r);
    assert_eq!(status_of(&svc, &id), "held");
    assert!(session(&svc, SESSION)["last_hook_ms"].is_i64());

    // Once the run is closed, a start names the held answer again.
    close_run(&svc, &run_id);
    assert_eq!(session(&svc, SESSION)["run_open"], false);
    let r = run(
        &svc,
        "session-start",
        &input(&svc, "SessionStart", json!({"source": "resume"})),
    );
    let text = context(&r, "SessionStart");
    assert!(text.contains("1 answer"), "{text}");
}

#[cfg(debug_assertions)]
#[test]
fn stop_during_run_delivers_without_wait_line() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    set_unattended(&svc, true);
    let reply = svc.post(
        "/pages",
        &json!({"id": "p1", "page_type": "checks", "title": "A Page", "data": {},
                "unattended_requested": true, "session": SESSION,
                "folder": "/work/project", "records_dir": "/work/config"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let cookie = svc.pair_browser();
    let id = svc.person_message(&cookie, "p1", 1, "c1");
    open_run(&svc, SESSION);
    let r = run(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"stop_hook_active": false})),
    );
    let v = printed(&r);
    assert_eq!(v["decision"], "block", "{v}");
    let reason = v["reason"].as_str().unwrap();
    let lines: Vec<&str> = reason.lines().collect();
    assert_eq!(lines.len(), 2, "{reason}");
    assert_eq!(lines[0], FIRST_LINE_ONE);
    assert_eq!(answer_lines(reason)[0]["id"], id.as_str());
    assert!(!reason.contains("agent-office wait"), "{reason}");
    assert!(!reason.contains("background"), "{reason}");
    assert_eq!(status_of(&svc, &id), "taken");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
}

#[cfg(debug_assertions)]
#[test]
fn stop_never_nudges_during_run() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    record(&svc, SESSION, "prompt");
    open_run(&svc, SESSION);
    // A session has at most one open run.
    let reply = svc.post("/test-hooks/open-run", &json!({"session": SESSION}));
    assert_eq!(reply.status, 409, "{}", reply.body);
    assert_eq!(reply.body["code"], "run_open");
    let status = session(&svc, SESSION);
    assert_eq!(status["owns_pages"], true);
    assert_eq!(status["waiting"], false);
    let r = run(&svc, "stop", &input(&svc, "Stop", json!({})));
    assert_quiet(&r);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

/// A Stop whose status read fails can't tell whether a run is open, so it
/// still delivers, as if one were: no wait line, and no nudge.
#[cfg(debug_assertions)]
#[test]
fn stop_delivers_without_wait_line_when_status_fails() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    // The status read is Stop's first store call.
    let reply = svc.post("/test-hooks/fail-next-store-call", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let r = run(
        &svc,
        "stop",
        &input(&svc, "Stop", json!({"stop_hook_active": false})),
    );
    let v = printed(&r);
    assert_eq!(v["decision"], "block", "{v}");
    let reason = v["reason"].as_str().unwrap();
    let lines: Vec<&str> = reason.lines().collect();
    assert_eq!(lines.len(), 2, "{reason}");
    assert_eq!(lines[0], FIRST_LINE_ONE);
    assert_eq!(answer_lines(reason)[0]["id"], id.as_str());
    assert!(!reason.contains("agent-office wait"), "{reason}");
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert_eq!(status_of(&svc, &id), "taken");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
}

/// A stand-in for the service on a temporary home's socket: it keeps the
/// body of every `POST /signals`, answers a claim with no answers, a `GET`
/// it was given a reply for with that reply, and anything else 404
/// `not_found`.
struct FakeService {
    tmp: tempfile::TempDir,
    signals: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
}

impl FakeService {
    fn start() -> Self {
        Self::start_with(&[])
    }

    /// `gets`: the 200 body for each `GET` path.
    fn start_with(gets: &[(&str, &str)]) -> Self {
        use std::os::unix::net::UnixListener;
        let tmp = common::short_tmp();
        let home = tmp.path().join("h");
        std::fs::create_dir(&home).unwrap();
        std::fs::write(agent_office::paths::token_path(&home), "fake-token").unwrap();
        let listener =
            UnixListener::bind(agent_office::paths::socket_path(&home).unwrap()).unwrap();
        let signals = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = signals.clone();
        let gets: HashMap<String, String> = gets
            .iter()
            .map(|(path, body)| (format!("GET {path} "), (*body).to_owned()))
            .collect();
        // Left blocked on `accept` when the test ends.
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let (head, body) = read_request(&mut stream);
                let reply = if head.starts_with("POST /signals ") {
                    kept.lock()
                        .unwrap()
                        .push(serde_json::from_slice(&body).unwrap());
                    "HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n".to_owned()
                } else {
                    let (status, body) = if head.starts_with("POST /answers/claim ") {
                        ("200 OK", r#"{"answers":[]}"#)
                    } else if let Some((_, body)) =
                        gets.iter().find(|(get, _)| head.starts_with(*get))
                    {
                        ("200 OK", body.as_str())
                    } else {
                        (
                            "404 Not Found",
                            r#"{"code":"not_found","detail":"not_found"}"#,
                        )
                    };
                    format!(
                        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n\
                         content-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                };
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        Self { tmp, signals }
    }

    /// Runs `hook <event>` against this stand-in with `stdin`, and returns
    /// the signal bodies it sent.
    fn run(&self, event: &str, stdin: &Value) -> Vec<Value> {
        let r = self.run_hook(event, stdin);
        assert_eq!(r.code, 0, "{event}: {}", r.err);
        self.signals.lock().unwrap().clone()
    }

    /// Runs `hook <event>` against this stand-in with `stdin`.
    fn run_hook(&self, event: &str, stdin: &Value) -> Run {
        self.signals.lock().unwrap().clear();
        let mut cmd = Command::new(BIN);
        cmd.current_dir(self.tmp.path())
            .env("AGENT_OFFICE_HOME", self.tmp.path().join("h"))
            .env("CLAUDE_CONFIG_DIR", self.tmp.path().join("config"))
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CLAUDE_PROJECT_DIR")
            .env_remove(DESKTOP_ID)
            .env_remove(ATTENDED)
            .args(["hook", event]);
        run_with(cmd, &stdin.to_string())
    }
}

/// Reads one HTTP/1.1 request: its head, and its body by `content-length`.
fn read_request(stream: &mut std::os::unix::net::UnixStream) -> (String, Vec<u8>) {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).unwrap_or(0) == 0 {
            break;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let len = head
        .lines()
        .find_map(|l| {
            let (name, value) = l.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().unwrap())
        })
        .unwrap_or(0);
    let mut body = vec![0; len];
    stream.read_exact(&mut body).unwrap();
    (head, body)
}

/// The hook maps each Claude Code hook to its signal, and sends `keep_turn`
/// only for a SessionStart from compaction.
#[test]
fn hook_sends_each_signal_and_keeps_the_turn_only_on_compact_start() {
    let fake = FakeService::start();
    let stdin = |name: &str, extra: Value| {
        let mut v = json!({"session_id": SESSION, "cwd": fake.tmp.path(),
                           "hook_event_name": name});
        for (k, val) in extra.as_object().unwrap() {
            v[k] = val.clone();
        }
        v
    };
    let one = |sent: Vec<Value>, case: &str| -> Value {
        assert_eq!(sent.len(), 1, "{case}: {sent:?}");
        let body = sent.into_iter().next().unwrap();
        let mut keys: Vec<&str> = body
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .filter(|k| *k != "keep_turn")
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["folder", "path", "records_dir", "session", "signal"],
            "{case}"
        );
        assert_eq!(body["session"], SESSION, "{case}");
        assert_eq!(
            Path::new(body["records_dir"].as_str().unwrap()),
            fake.tmp.path().join("config"),
            "{case}"
        );
        body
    };

    for (event, name, signal) in [
        ("session-start", "SessionStart", "start"),
        ("user-prompt-submit", "UserPromptSubmit", "prompt"),
        ("post-tool-use", "PostToolUse", "step"),
        ("stop", "Stop", "stop_idle"),
    ] {
        let body = one(fake.run(event, &stdin(name, json!({}))), event);
        assert_eq!(body["signal"], signal, "{event}");
        assert!(body.get("keep_turn").is_none(), "{event}: {body}");
    }

    // Only a SessionStart from compaction keeps the turn.
    let body = one(
        fake.run(
            "session-start",
            &stdin("SessionStart", json!({"source": "compact"})),
        ),
        "compact",
    );
    assert_eq!(body["signal"], "start");
    assert_eq!(body["keep_turn"], true);
    for source in ["resume", "startup", "clear"] {
        let body = one(
            fake.run(
                "session-start",
                &stdin("SessionStart", json!({"source": source})),
            ),
            source,
        );
        assert_eq!(body["signal"], "start", "{source}");
        assert!(body.get("keep_turn").is_none(), "{source}: {body}");
    }
    let body = one(
        fake.run(
            "post-tool-use",
            &stdin("PostToolUse", json!({"source": "compact"})),
        ),
        "post-tool-use compact",
    );
    assert_eq!(body["signal"], "step");
    assert!(body.get("keep_turn").is_none(), "{body}");

    // An unknown hook sends nothing.
    assert_eq!(
        fake.run("pre-compact", &stdin("PreCompact", json!({}))),
        Vec::<Value>::new()
    );
}

/// The version [`install_skill`] gives, and the line hooks name it with.
const SKILL_VERSION: &str = "0123abcd";
const SKILL_LINE: &str = "agent-office skill version: 0123abcd. If the latest agent-office \
     skill text in this conversation gives another version, or none, or was cut short, load \
     the agent-office skill again before you go on, and follow the new text over the old. If \
     you can't, or you already did and its version still differs, carry on.";

/// Puts a skill whose version line says `version` where install writes it.
fn install_skill(svc: &Service, version: &str) {
    install_skill_in(&svc.home, version);
}

fn install_skill_in(home: &Path, version: &str) {
    let dir = home.join("claude-plugin/plugin/skills/agent-office");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("SKILL.md"),
        format!("# Agent Office\n\nSkill version: `{version}`. More.\n"),
    )
    .unwrap();
}

#[test]
fn delivery_names_the_installed_skill() {
    let svc = Service::start();
    install_skill(&svc, SKILL_VERSION);
    svc.publish("p1", SESSION);
    for (event, name) in [
        ("post-tool-use", "PostToolUse"),
        ("user-prompt-submit", "UserPromptSubmit"),
        ("stop", "Stop"),
    ] {
        let id = svc.message("p1", event);
        let r = run(&svc, event, &input(&svc, name, json!({})));
        let text = match event {
            "stop" => printed(&r)["reason"].as_str().unwrap().to_owned(),
            _ => context(&r, name),
        };
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[..2], [FIRST_LINE_ONE, SKILL_LINE], "{event}");
        let answer: Value = serde_json::from_str(lines[2]).unwrap();
        assert_eq!(answer["id"], json!(id), "{event}");
        assert_eq!(status_of(&svc, &id), "taken", "{event}");
        // Nothing more is held: the hook has nothing to say.
        if event != "stop" {
            assert_quiet(&run(&svc, event, &input(&svc, name, json!({}))));
        }
    }
}

#[test]
fn skill_line_counts_toward_the_limit() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    // An answer sized to fit alone with a few units to spare, and so not
    // with the skill line. A control character prints as `\\u0001`, six
    // units, which gets there within the message limit.
    let probe = message_text(&svc, "p1", "c0", "x");
    let step = input(&svc, "PostToolUse", json!({}));
    let text = context(&run(&svc, "post-tool-use", &step), "PostToolUse");
    assert_eq!(status_of(&svc, &probe), "taken");
    let room = 9_000 - units(&text);
    let id = message_text(&svc, "p1", "c1", &"\u{1}".repeat(room / 6));
    install_skill(&svc, SKILL_VERSION);
    let text = context(&run(&svc, "post-tool-use", &step), "PostToolUse");
    assert!(units(&text) <= 9_000, "{}", units(&text));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert_eq!(lines[0], SKILL_LINE);
    assert!(
        lines[1].starts_with(OVERFLOW) && lines[1].contains(&id),
        "{text}"
    );
    assert_eq!(status_of(&svc, &id), "held");

    std::fs::remove_dir_all(svc.home.join("claude-plugin")).unwrap();
    let text = context(&run(&svc, "post-tool-use", &step), "PostToolUse");
    assert_eq!(answer_lines(&text).len(), 1, "it fits without the line");
}

#[test]
fn hooks_leave_out_an_unknown_skill_version() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let step = input(&svc, "PostToolUse", json!({}));
    for version in [None, Some("unstamped"), Some("0123abc"), Some("")] {
        if let Some(version) = version {
            install_skill(&svc, version);
        }
        svc.message("p1", &format!("c{}", version.map_or(0, |v| v.len() + 1)));
        let text = context(&run(&svc, "post-tool-use", &step), "PostToolUse");
        assert!(!text.contains("skill version"), "{version:?}: {text}");
        assert_eq!(answer_lines(&text).len(), 1, "{version:?}");
    }
}

#[cfg(debug_assertions)]
#[test]
fn session_start_names_the_installed_skill() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    install_skill(&svc, SKILL_VERSION);
    let start = input(&svc, "SessionStart", json!({"source": "compact"}));
    assert_quiet(&run(&svc, "session-start", &start));

    svc.publish("p1", SESSION);
    let text = context(&run(&svc, "session-start", &start), "SessionStart");
    assert!(text.contains("agent-office wait"), "{text}");
    assert_eq!(text.lines().last(), Some(SKILL_LINE));

    // Nobody attends: no wait advice, but still the skill's version.
    let r = run_attended(&svc, "session-start", &start, "0");
    assert_eq!(context(&r, "SessionStart"), SKILL_LINE);

    // The same in a run agent-office opened.
    svc.message("p1", "c1");
    open_run(&svc, SESSION);
    let r = run(&svc, "session-start", &start);
    assert_eq!(context(&r, "SessionStart"), SKILL_LINE);
}

/// The reason a refused question is given, and what the one for `wrap_up`
/// adds.
const REFUSAL: &str = "agent-office: the owner keeps questions on pages (Keep Questions on \
     Pages is on). Publish this as an agent-office page, a single yes or no included, and \
     give its link. Ask in plain words in chat only if agent-office can't be reached or the \
     owner asked to be asked there. A subagent hands the question back to the agent that \
     started it.";
const RECAP_ALONE: &str = " Then call wrap_up again with the recap alone.";
const CARD: &str = "AskUserQuestion";
const TURN_BOX: &str = "mcp__ccd_turn__wrap_up";

/// Turns Keep Questions on Pages on or off, as the owner's menu does.
fn keep_questions(svc: &Service, on: bool) {
    let cookie = svc.pair_browser();
    let reply = svc.browser(
        "POST",
        "/api/settings/ask-on-pages",
        Some(&cookie),
        &json!({"on": on}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json(), json!({"on": on}));
}

/// The stdin of a PreToolUse hook for `tool` with `tool_input`.
fn call(svc: &Service, tool: &str, tool_input: Value) -> Value {
    input(
        svc,
        "PreToolUse",
        json!({"tool_name": tool, "tool_input": tool_input}),
    )
}

/// A question card, as Claude Code sends one.
fn card(svc: &Service) -> Value {
    call(
        svc,
        CARD,
        json!({"questions": [{"question": "Ship the zebra build?", "header": "Ship",
                              "options": [{"label": "Yes"}, {"label": "No"}]}]}),
    )
}

fn pre(svc: &Service, stdin: &Value) -> Run {
    run(svc, "pre-tool-use", stdin)
}

/// The reason a refusal gives, checking its whole shape.
fn refusal(run: &Run) -> String {
    let v = printed(run);
    let reason = v["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert_eq!(
        v,
        json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }})
    );
    assert_eq!(run.err, "");
    reason
}

#[test]
fn pre_tool_use_refuses_a_question_card() {
    let svc = Service::start();
    keep_questions(&svc, true);
    assert_eq!(refusal(&pre(&svc, &card(&svc))), REFUSAL);
    // Whatever its input, even one that isn't valid text.
    for odd in [json!(null), json!("x"), json!({})] {
        assert_eq!(refusal(&pre(&svc, &call(&svc, CARD, odd))), REFUSAL);
    }
    let lone = call(&svc, CARD, json!("LONE"))
        .to_string()
        .replace("LONE", "\\ud800");
    let r = run_with(hook_cmd(&svc, "pre-tool-use"), &lone);
    assert_eq!(refusal(&r), REFUSAL);
}

#[test]
fn pre_tool_use_refuses_a_question_in_the_turn_box() {
    let svc = Service::start();
    keep_questions(&svc, true);
    for asks in [
        json!({"recap": "Done.", "ask": "Merge it?"}),
        json!({"recap": "Done.", "actions": ["commit"]}),
        json!({"recap": "Done.", "actions": [{"label": "Create PR"}], "ask": ""}),
        json!({"recap": "Done.", "ask": "Merge it?", "blocked": true}),
        json!({"recap": "Done.", "ask": {"text": "Merge it?"}}),
    ] {
        let r = pre(&svc, &call(&svc, TURN_BOX, asks.clone()));
        assert_eq!(refusal(&r), format!("{REFUSAL}{RECAP_ALONE}"), "{asks}");
    }
    for quiet in [
        json!({"recap": "Done."}),
        json!({"recap": "Done.", "blocked": true}),
        json!({"recap": "Done.", "ask": "", "actions": []}),
        json!({"recap": "Done.", "ask": " \n\t", "actions": []}),
        json!({"recap": "Done.", "ask": null, "actions": null}),
        json!({"recap": "Done.", "ask": true, "actions": 5}),
        json!({}),
    ] {
        let r = pre(&svc, &call(&svc, TURN_BOX, quiet.clone()));
        assert_quiet(&r);
        assert_eq!(r.err, "", "{quiet}");
    }
    // Any other tool, should the matcher ever let one through.
    let other = call(&svc, "Bash", json!({"ask": "Merge it?"}));
    assert_quiet(&pre(&svc, &other));
}

#[test]
fn pre_tool_use_is_quiet_while_off() {
    let svc = Service::start();
    let asks = call(
        &svc,
        TURN_BOX,
        json!({"recap": "Done.", "ask": "Merge it?"}),
    );
    let quiet = || {
        for stdin in [&card(&svc), &asks] {
            let r = pre(&svc, stdin);
            assert_quiet(&r);
            assert_eq!(r.err, "");
        }
    };
    // It starts off.
    quiet();
    keep_questions(&svc, true);
    refusal(&pre(&svc, &asks));
    keep_questions(&svc, false);
    quiet();
}

#[test]
fn refused_question_names_the_page_route() {
    let svc = Service::start();
    keep_questions(&svc, true);
    let from_card = refusal(&pre(&svc, &card(&svc)));
    let asks = call(
        &svc,
        TURN_BOX,
        json!({"recap": "Done.", "ask": "Merge it?"}),
    );
    let from_box = refusal(&pre(&svc, &asks));
    for reason in [&from_card, &from_box] {
        for phrase in [
            "agent-office page, a single yes or no included",
            "give its link",
            "agent-office can't be reached",
            "the owner asked to be asked there",
            "A subagent hands the question back to the agent that started it.",
        ] {
            assert!(reason.contains(phrase), "{phrase}: {reason}");
        }
    }
    assert!(!from_card.contains("recap"), "{from_card}");
    assert!(from_box.contains("with the recap alone"), "{from_box}");
}

#[test]
fn pre_tool_use_only_ever_denies() {
    let svc = Service::start();
    keep_questions(&svc, true);
    let v = printed(&pre(&svc, &card(&svc)));
    assert_eq!(v.as_object().unwrap().len(), 1, "{v}");
    let output = v["hookSpecificOutput"].as_object().unwrap();
    let mut fields: Vec<&str> = output.keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "hookEventName",
            "permissionDecision",
            "permissionDecisionReason"
        ]
    );
    assert_eq!(output["hookEventName"], "PreToolUse");
    assert_eq!(output["permissionDecision"], "deny");
    // Let through: no decision at all, not an `allow`.
    let recap = call(&svc, TURN_BOX, json!({"recap": "Done."}));
    assert_quiet(&pre(&svc, &recap));
}

#[test]
fn post_tool_use_sends_step_and_pre_tool_use_sends_none() {
    let svc = Service::start();
    keep_questions(&svc, true);
    let last = || session(&svc, SESSION)["last_hook_ms"].as_i64().unwrap();
    refusal(&pre(&svc, &card(&svc)));
    assert_eq!(svc.get(&format!("/sessions/{SESSION}")).status, 404);
    // A tool input the check can't read never costs a step its signal.
    let step = input(
        &svc,
        "PostToolUse",
        json!({"tool_name": 1, "tool_input": "LONE"}),
    )
    .to_string()
    .replace("LONE", "\\ud800");
    let r = run_with(hook_cmd(&svc, "post-tool-use"), &step);
    assert_quiet(&r);
    assert_eq!(r.err, "");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
    let first = last();
    thread::sleep(Duration::from_millis(5));
    refusal(&pre(&svc, &card(&svc)));
    assert_eq!(last(), first);
    assert_quiet(&run_with(hook_cmd(&svc, "post-tool-use"), &step));
    assert!(last() > first);
}

#[test]
fn pre_tool_use_fails_open_when_service_down() {
    let mut svc = Service::start();
    keep_questions(&svc, true);
    svc.stop();
    let r = pre(&svc, &card(&svc));
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert!(!r.err.contains("zebra"), "{}", r.err);
}

/// An older service has no such route; one that answers anything but a
/// plain `true` hasn't said the setting is on.
#[test]
fn pre_tool_use_fails_open_without_the_route() {
    let stdin = json!({"session_id": SESSION, "hook_event_name": "PreToolUse",
                       "tool_name": CARD, "tool_input": {"questions": []}});
    let on = r#"{"ask_on_pages":{"on":true}}"#;
    let fake = FakeService::start_with(&[("/settings", on)]);
    assert_eq!(refusal(&fake.run_hook("pre-tool-use", &stdin)), REFUSAL);

    let mut fakes = vec![FakeService::start()];
    for odd in [
        "",
        "on",
        "{}",
        "[true]",
        r#"{"ask_on_pages":true}"#,
        r#"{"ask_on_pages":{"on":"true"}}"#,
        r#"{"ask_on_pages":{"on":1}}"#,
        r#"{"ask_on_pages":{"on":null}}"#,
    ] {
        fakes.push(FakeService::start_with(&[("/settings", odd)]));
    }
    for fake in &fakes {
        let r = fake.run_hook("pre-tool-use", &stdin);
        assert_quiet(&r);
        assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    }
}

#[cfg(debug_assertions)]
#[test]
fn pre_tool_use_gives_up_on_a_slow_service() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    keep_questions(&svc, true);
    let reply = svc.post("/test-hooks/hold-store", &json!({"ms": 20_000}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let r = pre(&svc, &card(&svc));
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert!(r.elapsed < Duration::from_secs(4), "took {:?}", r.elapsed);
}

#[test]
fn pre_tool_use_ignores_input_it_cannot_read() {
    let svc = Service::start();
    keep_questions(&svc, true);
    let mut no_input = call(&svc, TURN_BOX, json!(null));
    no_input.as_object_mut().unwrap().remove("tool_input");
    for odd in [
        input(&svc, "PreToolUse", json!({})),
        input(&svc, "PreToolUse", json!({"tool_name": null})),
        input(&svc, "PreToolUse", json!({"tool_name": ["zebra"]})),
        no_input,
        call(&svc, TURN_BOX, json!(null)),
        call(&svc, TURN_BOX, json!("ask: zebra?")),
        call(&svc, TURN_BOX, json!([{"ask": "zebra?"}])),
    ] {
        let r = pre(&svc, &odd);
        assert_quiet(&r);
        assert!(!r.err.contains("zebra"), "{odd}: {}", r.err);
    }
    // A `wrap_up` whose text can't be decoded.
    let lone = call(&svc, TURN_BOX, json!({"ask": "zebra LONE"}))
        .to_string()
        .replace("LONE", "\\ud800");
    let r = run_with(hook_cmd(&svc, "pre-tool-use"), &lone);
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    assert!(!r.err.contains("zebra"), "{}", r.err);
}

#[test]
fn pre_tool_use_refuses_a_subagents_question() {
    let svc = Service::start();
    keep_questions(&svc, true);
    record(&svc, SESSION, "start");
    let before = session(&svc, SESSION);
    let mut stdin = card(&svc);
    stdin["agent_id"] = json!("agent-1");
    stdin["agent_type"] = json!("Explore");
    thread::sleep(Duration::from_millis(5));
    assert_eq!(refusal(&pre(&svc, &stdin)), REFUSAL);
    let after = session(&svc, SESSION);
    assert_eq!(after["turn"], before["turn"]);
    assert_eq!(after["last_hook_ms"], before["last_hook_ms"]);
}

#[test]
fn pre_tool_use_records_and_takes_nothing() {
    let svc = Service::start();
    keep_questions(&svc, true);
    svc.publish("p1", SESSION);
    record(&svc, SESSION, "start");
    let id = svc.message("p1", "c1");
    let before = session(&svc, SESSION);
    assert!(before["last_hook_ms"].is_i64(), "{before}");
    thread::sleep(Duration::from_millis(5));
    refusal(&pre(&svc, &card(&svc)));
    assert_eq!(status_of(&svc, &id), "held");
    let after = session(&svc, SESSION);
    assert_eq!(after["turn"], before["turn"]);
    assert_eq!(after["last_hook_ms"], before["last_hook_ms"]);
    // The service's log never holds a tool's input.
    assert!(!svc.log().contains("zebra"));
}

#[test]
fn pre_tool_use_is_quiet_in_print_mode() {
    let svc = Service::start();
    keep_questions(&svc, true);
    let r = run_attended(&svc, "pre-tool-use", &card(&svc), "0");
    assert_quiet(&r);
    assert_eq!(r.err, "");
    let r = run_attended(&svc, "pre-tool-use", &card(&svc), "1");
    assert_eq!(refusal(&r), REFUSAL);
}

/// What SessionStart says while Keep Questions on Pages is on.
const QUESTION_LINE: &str = "agent-office: the owner keeps questions on pages. Put every \
     question to them on an agent-office page, a single yes or no included, not in chat.";

#[test]
fn session_start_says_questions_go_on_pages() {
    let svc = Service::start();
    let start = |id: &str, source: &str| {
        let extra = json!({"session_id": id, "source": source});
        run(&svc, "session-start", &input(&svc, "SessionStart", extra))
    };
    keep_questions(&svc, true);
    for source in ["startup", "resume", "clear", "compact"] {
        let r = start(SESSION, source);
        assert_eq!(context(&r, "SessionStart"), QUESTION_LINE, "{source}");
        assert_eq!(r.err, "", "{source}");
    }
    assert_eq!(session(&svc, SESSION)["owns_pages"], false);

    // Nobody attends, or a subagent: no line.
    let stdin = input(&svc, "SessionStart", json!({"source": "startup"}));
    assert_quiet(&run_attended(&svc, "session-start", &stdin, "0"));
    let subagent = input(&svc, "SessionStart", json!({"agent_id": "agent-1"}));
    assert_quiet(&run(&svc, "session-start", &subagent));

    keep_questions(&svc, false);
    let r = start("session-b", "startup");
    assert_quiet(&r);
    assert_eq!(r.err, "");
}

#[cfg(debug_assertions)]
#[test]
fn session_start_question_line_follows_the_others() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    install_skill(&svc, SKILL_VERSION);
    svc.publish("p1", SESSION);
    let start = input(&svc, "SessionStart", json!({"source": "resume"}));
    let off = context(&run(&svc, "session-start", &start), "SessionStart");
    keep_questions(&svc, true);
    let on = context(&run(&svc, "session-start", &start), "SessionStart");
    assert_eq!(on, format!("{off}\n{QUESTION_LINE}"));
    let lines: Vec<&str> = on.lines().collect();
    assert_eq!(lines.len(), 3, "{on}");
    assert!(lines[0].contains("agent-office wait"), "{on}");
    assert_eq!(lines[1..], [SKILL_LINE, QUESTION_LINE]);

    // Nobody attends, or a run agent-office opened: only the skill line.
    let r = run_attended(&svc, "session-start", &start, "0");
    assert_eq!(context(&r, "SessionStart"), SKILL_LINE);
    open_run(&svc, SESSION);
    let r = run(&svc, "session-start", &start);
    assert_eq!(context(&r, "SessionStart"), SKILL_LINE);
}

#[cfg(debug_assertions)]
#[test]
fn session_start_keeps_its_advice_without_the_setting() {
    let assert_advice = |r: &Run| {
        let text = context(r, "SessionStart");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].contains("agent-office wait"), "{text}");
        assert_eq!(lines[1], SKILL_LINE);
        assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    };

    // An older service has no such route; an odd reply says nothing.
    let status_path = format!("/sessions/{SESSION}");
    let owner = r#"{"held":0,"owns_pages":true,"waiting":false,"run_open":false}"#;
    let start = json!({"session_id": SESSION, "hook_event_name": "SessionStart",
                       "source": "resume"});
    for gets in [
        &[(status_path.as_str(), owner)][..],
        &[(status_path.as_str(), owner), ("/settings", "{}")][..],
    ] {
        let fake = FakeService::start_with(gets);
        install_skill_in(&fake.tmp.path().join("h"), SKILL_VERSION);
        assert_advice(&fake.run_hook("session-start", &start));
    }

    // Too slow: the read gets 1 s, not a request's 3 s.
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    install_skill(&svc, SKILL_VERSION);
    svc.publish("p1", SESSION);
    keep_questions(&svc, true);
    delay_requests(&svc, 5_000, Some("/settings"));
    let start = input(&svc, "SessionStart", json!({"source": "resume"}));
    let r = run(&svc, "session-start", &start);
    assert_advice(&r);
    assert!(
        r.elapsed < Duration::from_millis(2_500),
        "took {:?}",
        r.elapsed
    );

    // A session that owns nothing gets nothing.
    let other = input(&svc, "SessionStart", json!({"session_id": "session-b"}));
    let r = run(&svc, "session-start", &other);
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
}

/// The record and the status take 5.6 s of the 6 s before the write, so
/// the settings read gets what is left, not its whole second.
#[cfg(debug_assertions)]
#[test]
fn session_start_reads_the_setting_in_the_time_left() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    svc.publish("p1", SESSION);
    keep_questions(&svc, true);
    delay_requests(&svc, 2_800, None);
    let start = input(&svc, "SessionStart", json!({"source": "resume"}));
    let r = run(&svc, "session-start", &start);
    let text = context(&r, "SessionStart");
    assert!(text.contains("agent-office wait"), "{text}");
    assert!(!text.contains(QUESTION_LINE), "{text}");
    assert!(
        r.elapsed < Duration::from_millis(6_400),
        "took {:?}",
        r.elapsed
    );
}
