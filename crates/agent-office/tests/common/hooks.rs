//! Helpers for the tests of `agent-office hook`, whichever agent host's.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::Service;

pub const BIN: &str = env!("CARGO_BIN_EXE_agent-office");
/// A hook that takes longer fails its test.
pub const RUN_LIMIT: Duration = Duration::from_secs(20);

/// The variable Claude Code sets to `0` when nobody attends the session
/// (`claude -p`) and to `1` in an interactive one.
pub const ATTENDED: &str = "CLAUDE_CODE_SESSION_ATTENDED";
/// The variable the desktop app sets to its own id for the session.
pub const DESKTOP_ID: &str = "CLAUDE_CODE_HOST_SESSION_ID";
/// The variables the agent hosts set for a session. Tests run from one
/// inherit them, so every command here drops them.
const HOST_VARS: [&str; 6] = [
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_PROJECT_DIR",
    DESKTOP_ID,
    ATTENDED,
    "CODEX_SESSION_ID",
    "CODEX_THREAD_ID",
];

/// An `agent-office` command for `home`, run from `dir`, with none of
/// [`HOST_VARS`], so each test sets exactly the ones it means. The records
/// folders are `config` (Claude Code) and `codex` under `dir`.
pub fn cmd_in(dir: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.current_dir(dir)
        .env("AGENT_OFFICE_HOME", home)
        .env("CLAUDE_CONFIG_DIR", dir.join("config"))
        .env("CODEX_HOME", dir.join("codex"));
    for name in HOST_VARS {
        cmd.env_remove(name);
    }
    cmd
}

/// What one run printed, and how long it took.
pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
    pub elapsed: Duration,
}

/// Spawns `cmd` with piped stdio and writes `stdin` to it.
pub fn spawn_with(mut cmd: Command, stdin: &str) -> Child {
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
pub fn collect(child: Child, started: Instant) -> Run {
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

pub fn run_with(cmd: Command, stdin: &str) -> Run {
    let started = Instant::now();
    collect(spawn_with(cmd, stdin), started)
}

pub fn status_of(svc: &Service, id: &str) -> String {
    super::db(&svc.home)
        .query_row("SELECT status FROM answers WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap()
}

pub fn session(svc: &Service, id: &str) -> Value {
    let reply = svc.get(&format!("/sessions/{id}"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body
}

/// Submits a message with `text` to version 1 of `page`.
pub fn message_text(svc: &Service, page: &str, client_id: &str, text: &str) -> String {
    let reply = svc.post(
        "/answers",
        &json!({"page": page, "version": 1, "kind": "message",
                "client_id": client_id, "data": {"text": text}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

/// The one JSON object a hook printed.
pub fn printed(run: &Run) -> Value {
    assert_eq!(run.code, 0, "{}", run.err);
    let lines: Vec<&str> = run.out.lines().collect();
    assert_eq!(lines.len(), 1, "expected one line: {}", run.out);
    serde_json::from_str(lines[0]).unwrap()
}

/// The `additionalContext` of a hook's output, checking its event name.
pub fn context(run: &Run, event_name: &str) -> String {
    let v = printed(run);
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], event_name, "{v}");
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The answer lines in a delivery text (every line that parses as JSON).
pub fn answer_lines(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(Value::is_object)
        .collect()
}

pub fn assert_quiet(run: &Run) {
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.is_empty(), "stdout: {}", run.out);
}

/// Delays every socket request (or only those to `path`) by `ms` before
/// the service handles it. Debug builds with test hooks only.
#[cfg(debug_assertions)]
pub fn delay_requests(svc: &Service, ms: u64, path: Option<&str>) {
    let reply = svc.post(
        "/test-hooks/delay-requests",
        &json!({"ms": ms, "path": path}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// A stand-in for the service on a temporary home's socket: it keeps the
/// body of every `POST /signals`, answers a claim with no answers, a `GET`
/// it was given a reply for with that reply, and anything else 404
/// `not_found`.
pub struct FakeService {
    pub tmp: TempDir,
    signals: Arc<Mutex<Vec<Value>>>,
}

impl FakeService {
    pub fn start() -> Self {
        Self::start_with(&[])
    }

    /// `gets`: the 200 body for each `GET` path.
    pub fn start_with(gets: &[(&str, &str)]) -> Self {
        let tmp = super::short_tmp();
        let home = tmp.path().join("h");
        fs::create_dir(&home).unwrap();
        fs::write(agent_office::paths::token_path(&home), "fake-token").unwrap();
        let listener =
            UnixListener::bind(agent_office::paths::socket_path(&home).unwrap()).unwrap();
        let signals = Arc::new(Mutex::new(Vec::new()));
        let kept = signals.clone();
        let gets: Vec<(String, String)> = gets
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
                        gets.iter().find(|(get, _)| head.starts_with(get.as_str()))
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

    /// An `agent-office` command that talks to this stand-in (see
    /// [`cmd_in`]).
    pub fn cmd(&self) -> Command {
        cmd_in(self.tmp.path(), &self.tmp.path().join("h"))
    }

    /// Runs `hook <event>` against this stand-in with `stdin`, and returns
    /// the signal bodies it sent.
    pub fn run(&self, event: &str, stdin: &Value) -> Vec<Value> {
        let mut cmd = self.cmd();
        cmd.args(["hook", event]);
        self.sent_by(cmd, stdin)
    }

    /// Runs `hook <event>` against this stand-in with `stdin`.
    pub fn run_hook(&self, event: &str, stdin: &Value) -> Run {
        let mut cmd = self.cmd();
        cmd.args(["hook", event]);
        run_with(cmd, &stdin.to_string())
    }

    /// Runs the hook `cmd` with `stdin`, and returns the signal bodies it
    /// sent.
    pub fn sent_by(&self, cmd: Command, stdin: &Value) -> Vec<Value> {
        self.signals.lock().unwrap().clear();
        let r = run_with(cmd, &stdin.to_string());
        assert_eq!(r.code, 0, "{stdin}: {}", r.err);
        self.signals.lock().unwrap().clone()
    }
}

/// Reads one HTTP/1.1 request: its head, and its body by `content-length`.
pub fn read_request(stream: &mut UnixStream) -> (String, Vec<u8>) {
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
