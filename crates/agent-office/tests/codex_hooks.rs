//! `agent-office hook --host codex <event>` against a real service on a
//! temporary home.

mod common;

use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use common::Service;
use common::hooks::*;
use serde_json::{Value, json};

const SESSION: &str = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";
const OTHER: &str = "01a2cdd4-eeee-7ee2-90a2-804879aea801";
const OVERFLOW: &str = "More answers are held: run agent-office take --host codex.";

/// A Codex hook for `svc`, run from its temporary folder.
fn hook_cmd(svc: &Service, event: &str) -> Command {
    let mut cmd = cmd_in(svc.tmp(), &svc.home);
    cmd.args(["hook", "--host", "codex", event]);
    cmd
}

fn run(svc: &Service, event: &str, input: &Value) -> Run {
    run_with(hook_cmd(svc, event), &input.to_string())
}

/// The stdin Codex sends for `SESSION`, working in `project`, with `extra`.
fn input(svc: &Service, extra: Value) -> Value {
    let mut v = json!({"session_id": SESSION, "cwd": svc.tmp().join("project"),
                       "model": "m", "permission_mode": "default"});
    for (k, val) in extra.as_object().unwrap() {
        v[k] = val.clone();
    }
    v
}

/// The session's column as text, as stored.
fn stored(svc: &Service, column: &str) -> String {
    common::db(&svc.home)
        .query_row(
            &format!("SELECT CAST({column} AS TEXT) FROM sessions WHERE id = ?1"),
            [SESSION],
            |r| r.get(0),
        )
        .unwrap()
}

/// The reason of a hook that blocks.
fn reason(run: &Run) -> String {
    let v = printed(run);
    assert_eq!(v["decision"], "block", "{v}");
    v["reason"].as_str().unwrap().to_owned()
}

#[test]
fn codex_hooks_deliver_held_answers() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    for (event, name) in [
        ("user-prompt-submit", Some("UserPromptSubmit")),
        ("post-tool-use", Some("PostToolUse")),
        ("stop", None),
    ] {
        let id = svc.message("p1", event);
        let r = run(&svc, event, &input(&svc, json!({})));
        let text = match name {
            Some(name) => context(&r, name),
            None => reason(&r),
        };
        let shown = answer_lines(&text);
        assert_eq!(shown.len(), 1, "{event}: {text}");
        assert_eq!(shown[0]["id"], id.as_str(), "{event}");
        assert!(!text.contains("wait"), "{event}: {text}");
        assert!(r.err.is_empty(), "{event}: {}", r.err);
        assert_eq!(status_of(&svc, &id), "taken", "{event}");
        assert_eq!(session(&svc, SESSION)["turn"], "busy", "{event}");
    }
    assert_eq!(stored(&svc, "host"), "codex");
    let folder = svc.tmp().join("project");
    assert_eq!(Path::new(&stored(&svc, "folder")), folder);
    let records = svc.tmp().join("codex");
    assert_eq!(Path::new(&stored(&svc, "records_dir")), records);
}

/// In a hook, Codex's own variables can only name another session.
#[test]
fn codex_hook_takes_its_id_from_stdin_only() {
    let svc = Service::start();
    svc.publish("p1", OTHER);
    let id = svc.message("p1", "c1");
    let stop = |stdin: Value| {
        let mut cmd = hook_cmd(&svc, "stop");
        cmd.env("CODEX_SESSION_ID", OTHER)
            .env("CODEX_THREAD_ID", OTHER);
        let r = run_with(cmd, &stdin.to_string());
        assert_quiet(&r);
        r
    };
    assert!(stop(input(&svc, json!({}))).err.is_empty());
    assert!(session(&svc, SESSION)["last_hook_ms"].is_i64());
    for none in [json!(null), json!("")] {
        let r = stop(input(&svc, json!({"session_id": none})));
        assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    }
    let other = session(&svc, OTHER);
    assert!(other["last_hook_ms"].is_null(), "{other}");
    assert_eq!(status_of(&svc, &id), "held");
}

/// A session started from Claude Code inherits its variables.
#[test]
fn codex_hook_ignores_claude_variables() {
    let fake = FakeService::start();
    let stdin = json!({"session_id": SESSION, "cwd": "/work/project"});
    let send = |outer: Option<&str>, event: &str| {
        let mut cmd = fake.cmd();
        // Codex's own variable names no session outside, whatever it holds.
        cmd.env("CODEX_SESSION_ID", "session-inherited");
        if let Some(outer) = outer {
            cmd.env("CLAUDE_CODE_SESSION_ID", outer)
                .env(DESKTOP_ID, "local_1")
                .env("CLAUDE_PROJECT_DIR", "/elsewhere")
                .env(ATTENDED, "0");
        }
        cmd.args(["hook", "--host", "codex", event]);
        fake.sent_by(cmd, &stdin)
    };
    for (event, signal) in [
        ("session-start", "start"),
        ("user-prompt-submit", "prompt"),
        ("post-tool-use", "step"),
        ("stop", "stop_idle"),
        ("interrupt", "interrupt"),
    ] {
        let sent = send(Some("session-a"), event);
        assert_eq!(sent.len(), 1, "{event}: {sent:?}");
        let mut body = sent[0].clone();
        assert!(body["path"].is_string(), "{event}: {body}");
        body["path"].take();
        assert_eq!(
            body,
            json!({"session": SESSION, "host": "codex", "folder": "/work/project",
                   "records_dir": fake.tmp.path().join("codex"), "path": null,
                   "signal": signal, "outer_session": "session-a"}),
            "{event}"
        );
        // Without them, or with an id no session can have, the field isn't
        // there: a service from before it refuses it, null too.
        let mut alone = sent;
        alone[0].as_object_mut().unwrap().remove("outer_session");
        for outer in [None, Some(""), Some("a b"), Some("-x")] {
            assert_eq!(send(outer, event), alone, "{event} {outer:?}");
        }
    }
}

#[test]
fn codex_hook_fails_open() {
    let mut svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let good = input(&svc, json!({})).to_string();
    let refused = |args: &[&str], stdin: &str, says: &str| {
        let mut cmd = cmd_in(svc.tmp(), &svc.home);
        cmd.arg("hook").args(args);
        let r = run_with(cmd, stdin);
        assert_quiet(&r);
        assert_eq!(r.err.lines().count(), 1, "{args:?}: {}", r.err);
        assert!(r.err.contains(says), "{args:?}: {}", r.err);
    };
    refused(&["--host", "codex", "stop"], "not json", "stdin");
    let no_folder = json!({"session_id": SESSION}).to_string();
    refused(&["--host", "codex", "stop"], &no_folder, "folder");
    for args in [
        &["--host", "codex", "pre-tool-use"][..],
        &["--host", "codex", "stop", "extra"][..],
        &["--host", "codex"][..],
    ] {
        refused(args, &good, "stop and interrupt");
    }
    for args in [
        &["--host", "gone", "stop"][..],
        &["--host", "", "stop"][..],
        &["--host"][..],
    ] {
        refused(args, &good, "claude-code and codex");
    }
    // `interrupt` is no event of the other host's.
    refused(
        &["--host", "claude-code", "interrupt"],
        &good,
        "post-tool-use and stop",
    );
    assert!(session(&svc, SESSION)["last_hook_ms"].is_null());
    assert_eq!(status_of(&svc, &id), "held");

    svc.stop();
    for event in [
        "session-start",
        "user-prompt-submit",
        "post-tool-use",
        "stop",
        "interrupt",
    ] {
        let r = run(&svc, event, &input(&svc, json!({})));
        assert_quiet(&r);
        assert_eq!(r.err.lines().count(), 1, "{event}: {}", r.err);
    }
}

/// The service wakes a Codex session, so no hook asks for a wait.
#[test]
fn codex_stop_is_quiet_without_a_wait() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    run(&svc, "user-prompt-submit", &input(&svc, json!({})));
    let before = session(&svc, SESSION);
    assert_eq!(before["turn"], "busy");
    assert_eq!(before["owns_pages"], true);
    assert_eq!(before["waiting"], false);
    let r = run(&svc, "stop", &input(&svc, json!({})));
    assert_quiet(&r);
    assert!(r.err.is_empty(), "{}", r.err);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");

    let id = svc.message("p1", "c1");
    let r = run(&svc, "stop", &input(&svc, json!({})));
    let text = reason(&r);
    assert!(text.contains(&id), "{text}");
    assert!(!text.contains("wait"), "{text}");
    // The answer's line is the last one.
    assert_eq!(answer_lines(text.lines().last().unwrap()).len(), 1);

    // The turn went on once for a Stop hook: this one ends it.
    let id = svc.message("p1", "c2");
    let again = input(&svc, json!({"stop_hook_active": true}));
    assert_quiet(&run(&svc, "stop", &again));
    assert_eq!(status_of(&svc, &id), "held");
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
}

#[test]
fn codex_session_start_counts_held_answers() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let start = |attended: Option<&str>| {
        let mut cmd = hook_cmd(&svc, "session-start");
        cmd.envs(attended.map(|value| (ATTENDED, value)));
        let stdin = input(&svc, json!({"source": "resume"}));
        let r = run_with(cmd, &stdin.to_string());
        assert!(r.err.is_empty(), "{}", r.err);
        r
    };
    // It owns a page with nothing held.
    assert_quiet(&start(None));

    let ids = [svc.message("p1", "c1"), svc.message("p1", "c2")];
    // The second time as inside a Claude Code session nobody attends.
    for attended in [None, Some("0")] {
        let text = context(&start(attended), "SessionStart");
        assert_eq!(
            text,
            "agent-office: 2 answer(s) held for this session. They come with the next message."
        );
    }
    for id in &ids {
        assert_eq!(status_of(&svc, id), "held");
    }
}

/// Keep Questions on Pages reaches no Codex session: Codex's hooks have no
/// question check, and its start says nothing about it.
#[test]
fn codex_has_no_question_check() {
    let svc = Service::start();
    let cookie = svc.pair_browser();
    let on = json!({"on": true});
    let path = "/api/settings/ask-on-pages";
    assert_eq!(svc.browser("POST", path, Some(&cookie), &on).status, 200);
    svc.publish("p1", SESSION);
    svc.message("p1", "c1");
    let start = run(&svc, "session-start", &input(&svc, json!({})));
    let text = context(&start, "SessionStart");
    assert!(!text.contains("questions"), "{text}");
    for tool in [
        "request_user_input",
        "request_user_input_async",
        "AskUserQuestion",
    ] {
        let call = input(&svc, json!({"tool_name": tool, "tool_input": {}}));
        let r = run(&svc, "pre-tool-use", &call);
        assert_quiet(&r);
        assert!(r.err.contains("the hook event must be one of"), "{}", r.err);
    }
}

/// A helper agent's hook carries its parent's id, and may run after the
/// parent's turn has ended.
#[test]
fn codex_helper_hook_keeps_the_turn() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let id = svc.message("p1", "c1");
    let helper = input(&svc, json!({"agent_id": OTHER}));
    let mut last = 0;
    for (before, event, turn) in [
        ("stop_idle", "post-tool-use", "idle"),
        ("stop_idle", "user-prompt-submit", "idle"),
        ("prompt", "stop", "busy"),
        ("prompt", "interrupt", "busy"),
    ] {
        let reply = svc.post(
            "/signals",
            &json!({"session": SESSION, "host": "codex", "folder": "/work/project",
                    "records_dir": "/work/codex", "signal": before}),
        );
        assert_eq!(reply.status, 204, "{}", reply.body);
        let parent = session(&svc, SESSION)["last_hook_ms"].as_i64().unwrap();
        assert!(parent >= last);
        thread::sleep(Duration::from_millis(5));
        assert_quiet(&run(&svc, event, &helper));
        let after = session(&svc, SESSION);
        assert_eq!(after["turn"], turn, "{event}");
        last = after["last_hook_ms"].as_i64().unwrap();
        assert!(last > parent, "{event}");
    }
    assert_eq!(status_of(&svc, &id), "held");
    assert_eq!(stored(&svc, "interrupted"), "0");
}

#[test]
fn codex_interrupt_ends_the_turn_quietly() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    run(&svc, "user-prompt-submit", &input(&svc, json!({})));
    let id = svc.message("p1", "c1");
    assert_eq!(session(&svc, SESSION)["turn"], "busy");
    let r = run(&svc, "interrupt", &input(&svc, json!({})));
    assert_quiet(&r);
    assert!(r.err.is_empty(), "{}", r.err);
    assert_eq!(session(&svc, SESSION)["turn"], "idle");
    assert_eq!(stored(&svc, "interrupted"), "1");
    assert_eq!(status_of(&svc, &id), "held");

    // A service that takes the request and never replies.
    let tmp = common::short_tmp();
    let home = tmp.path().join("h");
    std::fs::create_dir(&home).unwrap();
    std::fs::write(agent_office::paths::token_path(&home), "fake-token").unwrap();
    let silent = UnixListener::bind(agent_office::paths::socket_path(&home).unwrap()).unwrap();
    thread::spawn(move || {
        let mut open = Vec::new();
        for stream in silent.incoming() {
            open.push(stream);
        }
    });
    let mut cmd = cmd_in(tmp.path(), &home);
    cmd.args(["hook", "--host", "codex", "interrupt"]);
    let r = run_with(cmd, &input(&svc, json!({})).to_string());
    assert_quiet(&r);
    assert_eq!(r.err.lines().count(), 1, "{}", r.err);
    // It waited for a reply first, and for no longer than its own limit.
    let took = r.elapsed;
    assert!(took > Duration::from_millis(1_900), "{took:?}: {}", r.err);
    assert!(took < Duration::from_millis(2_500), "{took:?}: {}", r.err);
}

/// Eight answers of three-byte characters: all would fit either limit if it
/// counted characters.
#[test]
fn codex_budget_counts_bytes() {
    let svc = Service::start();
    svc.publish("p1", SESSION);
    let wide = "\u{20ac}".repeat(900);
    let ids: Vec<String> = (0..8)
        .map(|i| message_text(&svc, "p1", &format!("c{i}"), &wide))
        .collect();
    let mut left = ids.as_slice();
    for (event, limit) in [("post-tool-use", 12_000), ("stop", 6_000)] {
        let r = run(&svc, event, &input(&svc, json!({})));
        let text = match event {
            "stop" => reason(&r),
            _ => context(&r, "PostToolUse"),
        };
        assert!(text.len() <= limit, "{event}: {} bytes", text.len());
        // One more would not have fitted.
        let shown = answer_lines(&text);
        let line = text.lines().nth(1).unwrap().len();
        assert!(text.len() + 1 + line > limit, "{event}: {}", text.len());
        let shown: Vec<&str> = shown.iter().map(|a| a["id"].as_str().unwrap()).collect();
        let (now, later) = left.split_at(shown.len());
        assert_eq!(shown, now, "{event}");
        assert_eq!(text.lines().last(), Some(OVERFLOW), "{event}");
        for id in now {
            assert_eq!(status_of(&svc, id), "taken", "{event}");
        }
        for id in later {
            assert_eq!(status_of(&svc, id), "held", "{event}");
        }
        left = later;
    }
    assert!(!left.is_empty());
}

#[test]
fn codex_records_dir_follows_codex_home() {
    let fake = FakeService::start();
    // As the hook's own process sees it.
    let here = fake.tmp.path().canonicalize().unwrap();
    let cases: [(Option<&str>, PathBuf); 4] = [
        (None, "/u/someone/.codex".into()),
        (Some(""), "/u/someone/.codex".into()),
        (Some("/work/codex"), "/work/codex".into()),
        (Some("some/codex"), here.join("some/codex")),
    ];
    for (codex_home, records) in cases {
        let mut cmd = fake.cmd();
        cmd.env("HOME", "/u/someone").env_remove("CODEX_HOME");
        cmd.envs(codex_home.map(|dir| ("CODEX_HOME", dir)));
        cmd.args(["hook", "--host", "codex", "stop"]);
        let stdin = json!({"session_id": SESSION, "cwd": "project"});
        let sent = fake.sent_by(cmd, &stdin);
        assert_eq!(sent.len(), 1, "{codex_home:?}: {sent:?}");
        let sent_as = |field: &str| PathBuf::from(sent[0][field].as_str().unwrap());
        assert_eq!(sent_as("records_dir"), records, "{codex_home:?}");
        assert_eq!(sent_as("folder"), here.join("project"));
    }
}
