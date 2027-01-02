//! The service, its socket authentication and the agent API, driven over
//! the socket of a spawned `agent-office service run`.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use agent_office::paths;
use agent_office::service::status_for;
use ao_core::Error;
use ao_core::assets::MAX_ASSET_BYTES;
use ao_core::model::{AnswerStatus, PageType};
use common::*;
use serde_json::{Value, json};

fn options_data() -> Value {
    let fixture: Value =
        serde_json::from_str(include_str!("../../ao-core/tests/fixtures/options.json")).unwrap();
    fixture["data"].clone()
}

fn ids(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

// ---- Authentication ----

#[test]
fn request_without_token_is_401() {
    let svc = Service::start();
    for (method, path) in [
        ("GET", "/pages"),
        ("GET", "/ping"),
        ("GET", "/events"),
        ("GET", "/no-such-route"),
    ] {
        let reply = svc.request(method, path, None, None);
        assert_eq!(reply.status, 401, "{method} {path}");
        assert_eq!(reply.body["code"], "unauthorized");
    }
    let reply = svc.request(
        "POST",
        "/pages",
        None,
        Some(
            &json!({"id": "p", "page_type": "checks", "title": "t", "data": {},
                     "session": SESSION, "folder": "/f", "records_dir": "/c"}),
        ),
    );
    assert_eq!(reply.status, 401);
    assert_eq!(svc.get("/pages").body["pages"], json!([]));
}

#[test]
fn wrong_token_is_401() {
    let svc = Service::start();
    let good = svc.token();
    let mut flipped: Vec<u8> = good.clone().into_bytes();
    flipped[0] = if flipped[0] == b'a' { b'b' } else { b'a' };
    let flipped = String::from_utf8(flipped).unwrap();
    for token in [flipped.as_str(), "", "short", &good[..good.len() - 1]] {
        let reply = svc.request("GET", "/ping", Some(token), None);
        assert_eq!(reply.status, 401, "token {token:?}");
        assert_eq!(reply.body["code"], "unauthorized");
    }
    assert_eq!(svc.request("GET", "/ping", Some(&good), None).status, 200);
}

#[test]
fn token_changes_on_restart() {
    let mut svc = Service::start();
    let first = svc.token();
    assert_eq!(first.len(), 64);
    assert!(first.bytes().all(|b| b.is_ascii_hexdigit()));
    svc.restart();
    let second = svc.token();
    assert_ne!(first, second);
    assert_eq!(svc.request("GET", "/ping", Some(&first), None).status, 401);
    assert_eq!(svc.request("GET", "/ping", Some(&second), None).status, 200);
}

#[test]
fn socket_and_home_permissions_are_owner_only() {
    let svc = Service::start();
    assert_eq!(mode(&svc.home), 0o700);
    assert_eq!(mode(&svc.socket()), 0o600);
    assert_eq!(mode(&svc.token_path()), 0o600);
    assert_eq!(mode(&paths::service_json_path(&svc.home)), 0o600);
    assert!(svc.socket().starts_with(&svc.home));
    // No temp file is left behind by the atomic writes.
    let leftovers: Vec<_> = fs::read_dir(&svc.home)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

// ---- Start-up ----

#[test]
fn long_home_path_fails_with_named_limit() {
    let tmp = short_tmp();
    let mut home = tmp.path().to_path_buf();
    while home.as_os_str().len() < 110 {
        home.push("deep-folder");
    }
    let expected = home.join("agent-office.sock").as_os_str().len();
    match paths::socket_path(&home) {
        Err(Error::SocketPathTooLong { len, max }) => assert_eq!((len, max), (expected, 103)),
        other => panic!("expected SocketPathTooLong, got {other:?}"),
    }
    let log = tmp.path().join("long.log");
    let mut child = spawn_service(&home, &log, &[]);
    let status = wait_exit(&mut child, Duration::from_secs(10));
    assert!(!status.success());
    let text = read_file(&log);
    assert!(text.contains("socket_path_too_long"), "{text}");
    assert!(text.contains("103"), "{text}");
    assert!(text.contains(&expected.to_string()), "{text}");
}

#[test]
fn relative_home_is_refused() {
    let tmp = short_tmp();
    let mut child = Command::new(env!("CARGO_BIN_EXE_agent-office"))
        .args(["service", "run"])
        .current_dir(tmp.path())
        .env("AGENT_OFFICE_HOME", "rel/home")
        .env("AGENT_OFFICE_PORT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let status = wait_exit(&mut child, Duration::from_secs(10));
    assert_eq!(status.code(), Some(1));
    let mut err = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut err).unwrap();
    assert!(err.contains("AGENT_OFFICE_HOME"), "{err}");
    assert!(err.contains("rel/home"), "{err}");
    assert!(!tmp.path().join("rel").exists());
}

/// A test that fails must not leave its service running on the machine.
#[test]
fn a_panicking_test_stops_its_service() {
    let svc = Service::new(&[]);
    let pid = AtomicI32::new(0);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let child = svc.spawn("service.log");
        pid.store(i32::try_from(child.id()).unwrap(), Ordering::SeqCst);
        std::panic::resume_unwind(Box::new("the test failed"));
    }));
    assert!(failed.is_err());
    // SAFETY: signal 0 only checks that the pid exists.
    let gone = unsafe { libc::kill(pid.load(Ordering::SeqCst), 0) } == -1;
    assert!(gone, "the service still runs");
}

#[test]
fn second_service_refuses_to_start() {
    let svc = Service::start();
    let token = svc.token();
    let mut second = svc.spawn("second.log");
    let status = wait_exit(&mut second, Duration::from_secs(10));
    assert!(!status.success());
    let text = read_file(&svc.tmp().join("second.log"));
    assert!(text.contains("already_running"), "{text}");
    // The first keeps running, and the second never touched its token.
    assert_eq!(svc.token(), token);
    assert_eq!(svc.get("/ping").status, 200);
}

#[test]
fn port_zero_writes_actual_port() {
    let svc = Service::start();
    let info = svc.info();
    let port = info["port"].as_u64().unwrap() as u16;
    assert_ne!(port, 0);
    assert_eq!(info["pid"].as_u64().unwrap() as u32, svc.pid());
    let reply = tcp_request(port, "GET", "/healthz");
    assert_eq!(reply.status, 200);
    // TCP serves no socket route: a GET gets the app shell, anything else
    // the JSON 404.
    let host = format!("127.0.0.1:{port}");
    for path in ["/pages", "/ping"] {
        let reply = tcp_raw(port, "GET", path, Some(&host), &[], None);
        assert_eq!(reply.status, 200, "GET {path}");
        let content_type = reply.header("content-type").unwrap_or_default();
        assert!(content_type.starts_with("text/html"), "{content_type}");
    }
    for (method, path) in [("POST", "/healthz"), ("POST", "/pages")] {
        let reply = tcp_request(port, method, path);
        assert_eq!(reply.status, 404, "{method} {path}");
        assert_eq!(reply.body["code"], "not_found");
    }
    // Unknown TCP routes never grow the log.
    assert!(!svc.log().contains("not_found"), "{}", svc.log());
}

#[test]
fn port_clash_names_the_address() {
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let svc = Service::new(&[("AGENT_OFFICE_PORT", &port)]);
    let mut child = svc.spawn("clash.log");
    let status = wait_exit(&mut child, Duration::from_secs(10));
    assert_eq!(status.code(), Some(1));
    let text = read_file(&svc.tmp().join("clash.log"));
    assert!(text.contains(&format!("127.0.0.1:{port}")), "{text}");
}

#[test]
fn stale_socket_is_replaced_on_start() {
    let mut svc = Service::new(&[]);
    fs::create_dir_all(&svc.home).unwrap();
    fs::set_permissions(&svc.home, fs::Permissions::from_mode(0o755)).unwrap();
    let stale = svc.socket();
    drop(UnixListener::bind(&stale).unwrap());
    assert!(stale.exists());
    svc.launch();
    assert_eq!(svc.get("/ping").status, 200);
    assert_eq!(mode(&svc.home), 0o700);
}

#[test]
fn startup_closes_open_runs() {
    let mut svc = Service::new(&[]);
    fs::create_dir_all(&svc.home).unwrap();
    {
        // run-0 ended just now, so the prune at start keeps it.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let db = db(&svc.home);
        db.execute_batch(&format!(
            "INSERT INTO runs (id, session_id, started_ms) VALUES ('run-1', 'session-a', 1);
             INSERT INTO runs (id, session_id, started_ms, ended_ms, outcome)
                  VALUES ('run-0', 'session-a', {start}, {now}, 'done');",
            start = now - 1_000,
        ))
        .unwrap();
    }
    svc.launch();
    // launch() returns after the first request (/ping) was served.
    let db = db(&svc.home);
    let (ended, outcome): (Option<i64>, Option<String>) = db
        .query_row(
            "SELECT ended_ms, outcome FROM runs WHERE id = 'run-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(ended.is_some());
    assert_eq!(outcome.as_deref(), Some("service-restarted"));
    let kept: String = db
        .query_row("SELECT outcome FROM runs WHERE id = 'run-0'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(kept, "done");
}

// ---- Pages ----

#[test]
fn publish_then_get_over_socket() {
    let svc = Service::start();
    let reply = svc.publish_page("lab-03", "options", options_data(), SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        reply.body,
        json!({"id": "lab-03", "version": 1, "took_over_from": null, "changed_type_from": null})
    );
    let page = svc.get("/pages/lab-03");
    assert_eq!(page.status, 200);
    assert_eq!(page.body["id"], "lab-03");
    assert_eq!(page.body["page_type"], "options");
    assert_eq!(page.body["version"], 1);
    assert_eq!(page.body["session"], SESSION);
    assert_eq!(page.body["data"], options_data());
    assert_eq!(page.body["revision"], 1);
    assert!(page.body["boot"].is_string());
    assert_eq!(page.body["seq"], 1);

    // A state patch, with and without a revision guard.
    let reply = svc.patch(
        "/pages/lab-03/state?if_revision=1",
        &json!({"status": "Reading"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, json!({"revision": 2}));
    let reply = svc.patch("/pages/lab-03/state", &json!({"status": null}));
    assert_eq!(reply.body, json!({"revision": 3}));
    assert_eq!(svc.get("/pages/lab-03").body["state"].get("status"), None);

    // Another type from its owner: the reply names the type it had.
    let plan = json!({"sections": [{"heading": "One", "body": "Do it."}], "questions": []});
    let reply = svc.publish_page("lab-03", "plan", plan.clone(), SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        reply.body,
        json!({"id": "lab-03", "version": 2, "took_over_from": null,
               "changed_type_from": "options"})
    );
    let page = svc.get("/pages/lab-03").body;
    assert_eq!(page["page_type"], "plan");
    assert_eq!(page["data"], plan);
}

#[test]
fn get_pages_lists_summaries_over_socket() {
    let svc = Service::start();
    svc.publish("first", SESSION);
    svc.publish("second", "session-b");
    let reply = svc.get("/pages");
    assert_eq!(reply.status, 200);
    let pages = reply.body["pages"].as_array().unwrap();
    let mut listed: Vec<&str> = pages.iter().map(|p| p["id"].as_str().unwrap()).collect();
    listed.sort();
    assert_eq!(listed, ["first", "second"]);
    for p in pages {
        assert_eq!(p["page_type"], "checks");
        assert_eq!(p["version"], 1);
        assert!(p.get("data").is_none());
    }
    // The listing carries the position it was read at.
    assert!(reply.body["boot"].is_string());
    assert_eq!(reply.body["seq"], 2);
}

#[test]
fn unknown_page_is_404_not_found() {
    let svc = Service::start();
    let reply = svc.get("/pages/no-such-page");
    assert_eq!(reply.status, 404);
    assert_eq!(reply.body["code"], "not_found");
    assert!(reply.body["detail"].is_string());
    let reply = svc.patch("/pages/no-such-page/state", &json!({}));
    assert_eq!(reply.status, 404);
    assert_eq!(reply.body["code"], "not_found");
    // An unknown route is refused in the same shape.
    let reply = svc.get("/no-such-route");
    assert_eq!(reply.status, 404);
    assert_eq!(reply.body["code"], "not_found");
    // So is a known route with the wrong method.
    for (method, path) in [
        ("DELETE", "/pages"),
        ("POST", "/ping"),
        ("GET", "/answers/claim"),
    ] {
        let reply = svc.request(method, path, Some(&svc.token()), None);
        assert_eq!(reply.status, 404, "{method} {path}");
        assert_eq!(reply.body["code"], "not_found");
    }
}

// ---- Deleting pages ----

#[test]
fn delete_page_over_socket() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    svc.publish("p", SESSION);
    let mut events = svc.events();
    let reply = svc.delete("/pages/p", &json!({"session": SESSION}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    // Only the id and the last version: the discard count is the browser's.
    assert_eq!(reply.body, json!({"id": "p", "last_version": 2}));
    let read = svc.get("/pages/p");
    assert_eq!(read.status, 404);
    assert_eq!(read.body["code"], "not_found");
    assert_eq!(
        events.next().data["event"],
        json!({"type": "page_deleted", "page": "p", "version": 2, "session": SESSION})
    );
    // Gone: a second delete finds nothing.
    let again = svc.delete("/pages/p", &json!({"session": SESSION}));
    assert_eq!(again.status, 404);
    assert_eq!(again.body["code"], "not_found");
}

#[test]
fn delete_refusals_over_socket() {
    let svc = Service::start();
    svc.publish("mine", SESSION);
    let work = svc.publish_page("w", "work", json!({"summary": "s"}), SESSION);
    assert_eq!(work.status, 200, "{}", work.body);
    svc.publish("held", SESSION);
    svc.message("held", "c1");
    let refused = |reply: Reply, status: u16, code: &str| {
        assert_eq!(
            (reply.status, reply.body["code"].as_str()),
            (status, Some(code)),
            "{}",
            reply.body
        );
        reply.body["detail"].as_str().unwrap().to_owned()
    };
    refused(
        svc.delete("/pages/mine", &json!({"session": "session-b"})),
        409,
        "not_owner",
    );
    refused(
        svc.delete("/pages/w", &json!({"session": SESSION})),
        409,
        "protected",
    );
    let detail = refused(
        svc.delete("/pages/held", &json!({"session": SESSION})),
        409,
        "answers_pending",
    );
    assert_eq!(detail, "answers_pending: held=1 claimed=0");
    let detail = refused(
        svc.delete("/pages/mine", &json!({"session": "--x"})),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: session");
    let detail = refused(
        svc.delete("/pages/mine", &json!({"session": SESSION, "extra": true})),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: extra");
    let detail = refused(svc.delete("/pages/mine", &json!({})), 422, "invalid_data");
    assert_eq!(detail, "invalid_data: body");
    // The body is one object: an array is refused whole.
    let detail = refused(
        svc.delete("/pages/mine", &json!([{"session": SESSION}])),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: body");
    // Nothing was removed.
    for id in ["mine", "w", "held"] {
        assert_eq!(svc.get(&format!("/pages/{id}")).status, 200, "{id}");
    }
    assert_eq!(
        svc.get(&format!("/answers/held?session={SESSION}")).body["count"],
        1
    );
    // With force, the work page goes.
    let reply = svc.delete("/pages/w", &json!({"session": SESSION, "force": true}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, json!({"id": "w", "last_version": 1}));
}

#[test]
fn delete_logs_ids_and_codes_only() {
    const TITLE: &str = "Secret Title Nobody Logs";
    const DATA: &str = "secret-data-nobody-logs";
    const TEXT: &str = "secret-message-nobody-logs";
    let svc = Service::start();
    for id in ["gone-page", "kept-page"] {
        let reply = svc.post(
            "/pages",
            &json!({"id": id, "page_type": "checks", "title": TITLE,
                    "data": {"summary": DATA}, "session": SESSION,
                    "folder": "/f", "records_dir": "/c"}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    }
    let sent = svc.post(
        "/answers",
        &json!({"page": "kept-page", "version": 1, "kind": "message",
                "client_id": "c1", "data": {"text": TEXT}}),
    );
    assert_eq!(sent.status, 200, "{}", sent.body);
    let deleted = svc.delete("/pages/gone-page", &json!({"session": SESSION}));
    assert_eq!(deleted.status, 200, "{}", deleted.body);
    let refused = svc.delete("/pages/kept-page", &json!({"session": SESSION}));
    assert_eq!(refused.status, 409, "{}", refused.body);

    let log = svc.log();
    let deleted_lines: Vec<&str> = log.lines().filter(|l| l.contains("page deleted")).collect();
    assert_eq!(deleted_lines.len(), 1, "{log}");
    let line = deleted_lines[0];
    assert!(line.contains("INFO"), "{line}");
    assert!(line.contains("delete_page"), "{line}");
    assert!(line.contains("gone-page"), "{line}");
    let refusal = log
        .lines()
        .find(|l| l.contains("kept-page") && l.contains("answers_pending"))
        .unwrap_or_else(|| panic!("no refusal logged: {log}"));
    assert!(refusal.contains("delete_page"), "{refusal}");
    for secret in [TITLE, DATA, TEXT, "Secret"] {
        assert!(!log.contains(secret), "{secret} in the log: {log}");
    }
}

// ---- Images ----

/// Text put inside uploaded images, to look for in the log.
const MARKER: &str = "ao-marker-7f3";

/// A 300 by 200 PNG with [`MARKER`] in a `tEXt` chunk after its header.
fn marked_png() -> Vec<u8> {
    let mut png = images::png(300, 200, None);
    let text = images::chunk(b"tEXt", format!("Comment\0{MARKER}").as_bytes());
    png.splice(images::PNG_HEADER_LEN..images::PNG_HEADER_LEN, text);
    png
}

/// A PNG of one byte more than the limit, with [`MARKER`] in its padding.
fn oversized_png() -> Vec<u8> {
    let mut png = images::png(4, 4, Some(MAX_ASSET_BYTES + 1));
    png[1_000..1_000 + MARKER.len()].copy_from_slice(MARKER.as_bytes());
    png
}

/// A GIF with [`MARKER`] after its end.
fn marked_gif() -> Vec<u8> {
    [images::GIF, MARKER.as_bytes()].concat()
}

fn assets_stored(svc: &Service) -> i64 {
    db(&svc.home)
        .query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn asset_upload_over_socket_returns_its_id() {
    let svc = Service::start();
    let token = svc.token();
    let png = marked_png();
    let id = sha256_hex(&png);
    for existing in [false, true] {
        let reply = svc.upload(Some(&token), &png);
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert_eq!(
            reply.body,
            json!({"asset": id, "media_type": "image/png", "width": 300, "height": 200,
                   "bytes": png.len(), "existing": existing})
        );
    }
    assert_eq!(assets_stored(&svc), 1);
    let log = svc.log();
    let stored: Vec<&str> = log.lines().filter(|l| l.contains(&id)).collect();
    assert_eq!(stored.len(), 2, "{log}");
    assert!(stored.iter().all(|l| l.contains("/assets")), "{log}");
    assert!(!log.contains(MARKER), "{log}");
}

#[test]
fn asset_upload_refusals_over_socket() {
    let svc = Service::start();
    let token = svc.token();
    let too_large = json!({"code": "too_large", "detail": "too_large: asset"});
    let not_image = json!({"code": "invalid_data", "detail": "invalid_data: body"});
    for (what, body, status, expected) in [
        ("oversized", oversized_png(), 413, &too_large),
        ("empty", Vec::new(), 422, &not_image),
        ("GIF", marked_gif(), 422, &not_image),
    ] {
        let reply = svc.upload(Some(&token), &body);
        assert_eq!(reply.status, status, "{what}: {}", reply.body);
        assert_eq!(reply.body, *expected, "{what}");
    }
    // The token is checked before the body is, whatever its size.
    for body in [marked_png(), oversized_png()] {
        let reply = svc.upload(None, &body);
        assert_eq!(reply.status, 401, "{}", reply.body);
        assert_eq!(reply.body["code"], "unauthorized");
    }
    assert_eq!(assets_stored(&svc), 0);

    // One that is stored, so its line is checked with the refusals'. The
    // lines are compared whole, so nothing of an image can be in them, not
    // even its bytes printed as numbers.
    let png = marked_png();
    assert_eq!(svc.upload(Some(&token), &png).status, 200);
    let refused =
        |code: &str| format!(r#"WARN request refused route="/assets" page="-" code="{code}""#);
    let log = svc.log();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("/assets"))
        .map(|l| {
            l.split_once(' ')
                .expect("a timestamp comes first")
                .1
                .trim_start()
        })
        .collect();
    assert_eq!(
        lines,
        [
            refused("too_large"),
            refused("invalid_data"),
            refused("invalid_data"),
            format!(
                r#"INFO image stored route="/assets" asset="{}""#,
                sha256_hex(&png)
            ),
        ]
    );
    assert!(log.contains("unauthorized"), "{log}");
    assert!(!log.contains(MARKER), "{log}");
}

/// Sends the head of a 4 MiB upload and only `sent` bytes of its body, then
/// keeps the socket open and reads the reply: its status and JSON body.
fn unfinished_upload(svc: &Service, sent: usize) -> (u16, Value) {
    let mut stream = std::os::unix::net::UnixStream::connect(svc.socket()).unwrap();
    let limit = Some(Duration::from_secs(30));
    stream.set_read_timeout(limit).unwrap();
    stream.set_write_timeout(limit).unwrap();
    let mut request = format!(
        "POST /assets HTTP/1.1\r\nHost: localhost\r\n{TOKEN_HEADER}: {}\r\n\
         Content-Length: 4194304\r\n\r\n",
        svc.token()
    )
    .into_bytes();
    request.resize(request.len() + sent, 0);
    // The service may refuse and close its side before reading all of it.
    if let Err(e) = stream.write_all(&request) {
        use std::io::ErrorKind::{BrokenPipe, ConnectionReset, NotConnected};
        assert!(
            matches!(e.kind(), BrokenPipe | ConnectionReset | NotConnected),
            "{e}"
        );
    }
    let mut reply = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let n = stream.read(&mut chunk).expect("no reply to the part sent");
        assert!(n > 0, "closed after {:?}", String::from_utf8_lossy(&reply));
        reply.extend_from_slice(&chunk[..n]);
        let text = String::from_utf8_lossy(&reply);
        if let Some((head, body)) = text.split_once("\r\n\r\n")
            && let Ok(body) = serde_json::from_str(body)
        {
            let status = head.split(' ').nth(1).unwrap().parse().unwrap();
            return (status, body);
        }
    }
}

#[test]
fn asset_body_limit_is_exact_and_the_routes_own() {
    let svc = Service::start();
    let png = images::png(4, 4, Some(MAX_ASSET_BYTES));
    let reply = svc.upload(Some(&svc.token()), &png);
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body["bytes"], 2_097_152);
    assert_eq!(reply.body["asset"], sha256_hex(&png));
    // The limit applies as the body is read: past 2 MiB the reply comes
    // without waiting for the rest.
    assert_eq!(
        unfinished_upload(&svc, MAX_ASSET_BYTES + 64 * 1024),
        (
            413,
            json!({"code": "too_large", "detail": "too_large: asset"})
        )
    );
    // Another route still reads a body over 2 MiB, up to its own 4 MiB.
    let page = json!({"id": "p", "page_type": "checks", "title": "t", "data": {},
                      "session": SESSION, "folder": "/f", "records_dir": "/c"});
    let padded = [vec![b' '; 3 * 1024 * 1024], page.to_string().into_bytes()].concat();
    let stream = std::os::unix::net::UnixStream::connect(svc.socket()).unwrap();
    let token = svc.token();
    let headers = [(TOKEN_HEADER, token.as_str())];
    let (status, body) = http(stream, "POST", "/pages", &headers, Some(&padded)).unwrap();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
}

/// The fail-next-store-call hook exists only in debug builds.
#[cfg(debug_assertions)]
#[test]
fn refused_uploads_never_reach_the_store() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let token = svc.token();
    let reply = svc.post("/test-hooks/fail-next-store-call", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    for (body, status) in [(oversized_png(), 413), (vec![], 422), (marked_gif(), 422)] {
        let reply = svc.upload(Some(&token), &body);
        assert_eq!(reply.status, status, "{}", reply.body);
    }
    // The hook is still set, so none of those was a store call.
    let reply = svc.upload(Some(&token), &marked_png());
    assert_eq!(reply.status, 500, "{}", reply.body);
    assert_eq!(svc.upload(Some(&token), &marked_png()).status, 200);
}

// ---- Answers ----

#[test]
fn socket_submit_is_never_person_made() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let reply = svc.post(
        "/answers",
        &json!({"page": "p", "version": 1, "kind": "message", "client_id": "c1",
                "data": {"text": "from a person, it says"}, "made_by_person": true}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 8}));
    assert_eq!(claimed.status, 200);
    let answers = claimed.body["answers"].as_array().unwrap();
    assert_eq!(answers.len(), 1);
    // The whole answer a claim gives: no client id and no page type.
    let (token, made_ms) = (&answers[0]["token"], &answers[0]["made_ms"]);
    assert!(token.is_string() && made_ms.is_i64(), "{}", answers[0]);
    assert_eq!(
        answers[0],
        json!({"id": reply.body["id"], "token": token, "page": "p", "version": 1,
               "kind": "message", "data": {"text": "from a person, it says"},
               "anchor": null, "made_ms": made_ms, "made_by_person": false})
    );
    let stored: bool = db(&svc.home)
        .query_row("SELECT made_by_person FROM answers", [], |r| r.get(0))
        .unwrap();
    assert!(!stored);
}

/// The browser routes add the only way to make a person-made answer, and
/// only over TCP: the socket has no such route and still ignores the flag.
#[test]
fn socket_submit_is_still_never_person_made_with_browser_routes() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let message = json!({"version": 1, "kind": "message", "client_id": "c1",
                         "data": {"text": "hi"}, "made_by_person": true});
    for path in ["/api/pages/p/answers", "/pages/p/answers"] {
        let reply = svc.post(path, &message);
        assert_eq!(reply.status, 404, "{path}");
        assert_eq!(reply.body["code"], "not_found", "{path}");
    }
    let mut socket = message.clone();
    socket["page"] = json!("p");
    let reply = svc.post("/answers", &socket);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let stored: Vec<bool> = db(&svc.home)
        .prepare("SELECT made_by_person FROM answers")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(stored, [false]);

    // Over TCP, a paired browser's submit is person-made, and the flag in
    // its body is refused rather than read.
    let port = svc.info()["port"].as_u64().unwrap() as u16;
    let host = format!("127.0.0.1:{port}");
    let origin = format!("http://{host}");
    let code = svc.post("/pair-codes", &json!({})).body["code"]
        .as_str()
        .unwrap()
        .to_owned();
    let headers = [("Origin", origin.as_str()), ("X-Agent-Office", "1")];
    let body = serde_json::to_vec(&json!({"code": code})).unwrap();
    let paired = tcp_raw(
        port,
        "POST",
        "/api/pair",
        Some(&host),
        &headers,
        Some(&body),
    );
    assert_eq!(paired.status, 204);
    let cookie = paired
        .header("set-cookie")
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let headers = [
        ("Origin", origin.as_str()),
        ("X-Agent-Office", "1"),
        ("Cookie", cookie.as_str()),
    ];
    let path = "/api/pages/p/answers";
    let flagged = serde_json::to_vec(&message).unwrap();
    let refused = tcp_raw(port, "POST", path, Some(&host), &headers, Some(&flagged));
    assert_eq!(refused.status, 422);
    let mut browser = message.clone();
    browser.as_object_mut().unwrap().remove("made_by_person");
    browser["client_id"] = json!("c2");
    let browser = serde_json::to_vec(&browser).unwrap();
    let sent = tcp_raw(port, "POST", path, Some(&host), &headers, Some(&browser));
    assert_eq!(sent.status, 200, "{}", sent.text());
    let stored: Vec<bool> = db(&svc.home)
        .prepare("SELECT made_by_person FROM answers ORDER BY seq")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(stored, [false, true]);
}

#[test]
fn claim_renew_ack_over_socket() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let a = svc.message("p", "c1");
    let b = svc.message("p", "c2");

    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 8}));
    assert_eq!(claimed.status, 200);
    let answers = claimed.body["answers"].as_array().unwrap().clone();
    assert_eq!(answers.len(), 2);
    assert_eq!(
        (answers[0]["id"].as_str(), answers[1]["id"].as_str()),
        (Some(a.as_str()), Some(b.as_str()))
    );
    for c in &answers {
        assert_eq!(c["page"], "p");
        assert_eq!(c["kind"], "message");
        assert_eq!(c["data"], json!({"text": "hello"}));
        assert_eq!(c["token"].as_str().unwrap().len(), 32);
    }
    let items: Vec<Value> = answers
        .iter()
        .map(|c| json!({"id": c["id"], "token": c["token"]}))
        .collect();

    let renewed = svc.post("/answers/renew", &json!({"items": items}));
    assert_eq!(renewed.status, 200);
    assert_eq!(renewed.body, json!({"done": [a, b], "lost": []}));

    // One good item and one with a wrong token: the good one is acked.
    let wrong = json!({"id": b, "token": "0".repeat(32)});
    let acked = svc.post("/answers/ack", &json!({"items": [items[0], wrong]}));
    assert_eq!(acked.status, 200);
    assert_eq!(
        acked.body,
        json!({"done": [a], "lost": [{"id": b, "code": "lease_lost"}]})
    );
    let acked = svc.post("/answers/ack", &json!({"items": [items[1]]}));
    assert_eq!(acked.body, json!({"done": [b], "lost": []}));

    // Taken answers can't be renewed or released.
    let renewed = svc.post("/answers/renew", &json!({"items": [items[0]]}));
    assert_eq!(
        renewed.body,
        json!({"done": [], "lost": [{"id": a, "code": "lease_lost"}]})
    );
    let released = svc.post("/answers/release", &json!({"items": [items[1]]}));
    assert_eq!(
        released.body,
        json!({"done": [], "lost": [{"id": b, "code": "lease_lost"}]})
    );

    let statuses: Vec<String> = {
        let db = db(&svc.home);
        let mut stmt = db
            .prepare("SELECT status FROM answers ORDER BY seq")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    assert_eq!(statuses, ["taken", "taken"]);
    assert_eq!(
        svc.get(&format!("/answers/held?session={SESSION}")).body,
        json!({"count": 0, "pages": [], "rewriting": []})
    );
}

#[test]
fn release_returns_answer_to_held() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let a = svc.message("p", "c1");
    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    let c = &claimed.body["answers"][0];
    let released = svc.post(
        "/answers/release",
        &json!({"items": [{"id": c["id"], "token": c["token"]}]}),
    );
    assert_eq!(released.body, json!({"done": [a], "lost": []}));
    assert_eq!(
        svc.get(&format!("/answers/held?session={SESSION}")).body,
        json!({"count": 1, "pages": ["p"], "rewriting": []})
    );
}

#[test]
fn lease_sweep_returns_expired_claims_to_held() {
    let svc = Service::start_with(&[("AGENT_OFFICE_SWEEP_MS", "50")]);
    svc.publish("p", SESSION);
    let a = svc.message("p", "c1");
    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    let token = claimed.body["answers"][0]["token"].clone();
    // End the lease now rather than waiting out the 30 s.
    db(&svc.home)
        .execute_batch("UPDATE answers SET lease_until_ms = 1")
        .unwrap();
    let held = format!("/answers/held?session={SESSION}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while svc.get(&held).body["count"] != 1 {
        assert!(Instant::now() < deadline, "the sweep never ran");
        std::thread::sleep(Duration::from_millis(20));
    }
    let acked = svc.post(
        "/answers/ack",
        &json!({"items": [{"id": a, "token": token}]}),
    );
    assert_eq!(acked.body["lost"], json!([{"id": a, "code": "lease_lost"}]));
}

/// Uploads an image that no page uses and returns its id.
fn upload_image(svc: &Service) -> String {
    let reply = svc.upload(Some(&svc.token()), &images::png(3, 3, None));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["asset"].as_str().unwrap().to_owned()
}

/// Waits for `text` in the service's log.
fn wait_for_log(svc: &Service, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !svc.log().contains(text) {
        assert!(Instant::now() < deadline, "no {text} logged: {}", svc.log());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn sweep_and_prune_log_their_counts() {
    let mut svc = Service::start_with(&[("AGENT_OFFICE_SWEEP_MS", "50")]);
    svc.publish("p", SESSION);
    let a = svc.message("p", "c1");
    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    assert_eq!(claimed.status, 200, "{}", claimed.body);
    db(&svc.home)
        .execute_batch("UPDATE answers SET lease_until_ms = 1")
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !svc.log().contains("expired=1") {
        assert!(
            Instant::now() < deadline,
            "no expiry count logged: {}",
            svc.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // Take the answer, then make it older than the 7 days kept; the prune
    // that runs at start-up removes it.
    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    let token = claimed.body["answers"][0]["token"].clone();
    let acked = svc.post(
        "/answers/ack",
        &json!({"items": [{"id": a, "token": token}]}),
    );
    assert_eq!(acked.body["done"], json!([a]));
    let asset = upload_image(&svc);
    svc.stop();
    db(&svc.home)
        .execute_batch("UPDATE answers SET taken_ms = 1; UPDATE assets SET uploaded_ms = 1")
        .unwrap();
    svc.launch();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !svc.log().contains("pruned=1") {
        assert!(
            Instant::now() < deadline,
            "no prune count logged: {}",
            svc.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    wait_for_log(&svc, "pruned_assets=1");
    assert_eq!(assets_stored(&svc), 0);
    // Counts only: no answer, page or image ids.
    for line in svc.log().lines().filter(|l| {
        ["expired=", "pruned=", "pruned_assets="]
            .iter()
            .any(|count| l.contains(count))
    }) {
        assert!(
            !line.contains(&a) && !line.contains(" p ") && !line.contains(&asset),
            "{line}"
        );
    }
}

#[test]
fn prune_assets_runs_when_another_part_fails() {
    let mut svc = Service::start();
    svc.publish("p", SESSION);
    svc.message("p", "c1");
    upload_image(&svc);
    svc.stop();
    // An answer old enough to go, in a table that refuses deletes.
    db(&svc.home)
        .execute_batch(
            "UPDATE answers SET status = 'taken', taken_ms = 1;
             UPDATE assets SET uploaded_ms = 1;
             CREATE TRIGGER stop BEFORE DELETE ON answers
             BEGIN SELECT RAISE(ABORT, 'stopped'); END",
        )
        .unwrap();
    svc.launch();
    wait_for_log(&svc, "pruned_assets=1");
    wait_for_log(&svc, "store job failed");
    let log = svc.log();
    let failure = log.lines().find(|l| l.contains("store job failed"));
    assert!(failure.unwrap().contains(r#"job="prune""#), "{log}");
    assert_eq!(assets_stored(&svc), 0);
    let answers: i64 = db(&svc.home)
        .query_row("SELECT count(*) FROM answers", [], |r| r.get(0))
        .unwrap();
    assert_eq!(answers, 1);
}

#[test]
fn held_route_returns_count_and_pages() {
    let svc = Service::start();
    svc.publish("first", SESSION);
    svc.publish("second", SESSION);
    svc.publish("other", "session-b");
    svc.message("first", "c1");
    svc.message("second", "c2");
    svc.message("first", "c3");
    svc.message("other", "c4");
    let reply = svc.get(&format!("/answers/held?session={SESSION}"));
    assert_eq!(reply.status, 200);
    assert_eq!(
        reply.body,
        json!({"count": 3, "pages": ["first", "second"], "rewriting": []})
    );
    let reply = svc.get("/answers/held?session=session-b");
    assert_eq!(
        reply.body,
        json!({"count": 1, "pages": ["other"], "rewriting": []})
    );
    let reply = svc.get("/answers/held");
    assert_eq!(reply.status, 422);
    assert_eq!(reply.body["code"], "invalid_data");
}

#[test]
fn bad_session_or_folder_is_refused_over_socket() {
    let svc = Service::start();
    let page = |session: &str, folder: &str, records_dir: &str| {
        json!({"id": "p", "page_type": "checks", "title": "t", "data": {},
               "session": session, "folder": folder, "records_dir": records_dir})
    };
    let refused = |reply: Reply, path: &str| {
        assert_eq!(reply.status, 422, "{}", reply.body);
        assert_eq!(reply.body["code"], "invalid_data");
        assert_eq!(reply.body["detail"], format!("invalid_data: {path}"));
    };
    for bad in ["", "--exec=evil", "a\nb", "a b"] {
        refused(svc.post("/pages", &page(bad, "/f", "/c")), "session");
        refused(
            svc.post("/answers/claim", &json!({"session": bad, "max": 1})),
            "session",
        );
    }
    refused(svc.get("/answers/held?session=-x"), "session");
    refused(
        svc.post("/pages", &page(SESSION, "rel/dir", "/c")),
        "folder",
    );
    refused(svc.post("/pages", &page(SESSION, "/f", "")), "records_dir");
    refused(
        svc.post("/pages", &page(SESSION, "/f", "rel/records")),
        "records_dir",
    );
    assert_eq!(svc.get("/pages").body["pages"], json!([]));
    // A UUID session id is fine.
    let uuid = "3f2a9c1e-7b4d-4e8a-9f60-1c2d3e4f5a6b";
    assert_eq!(svc.post("/pages", &page(uuid, "/f", "/c")).status, 200);
    let reply = svc.post("/answers/claim", &json!({"session": uuid, "max": 1}));
    assert_eq!(reply.status, 200, "{}", reply.body);
}

fn nested(levels: usize) -> Value {
    let mut v = json!(1);
    for _ in 0..levels {
        v = Value::Array(vec![v]);
    }
    v
}

#[test]
fn deep_json_is_too_large_over_socket() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let too_deep = |reply: Reply| {
        assert_eq!(reply.status, 413, "{}", reply.body);
        assert_eq!(reply.body["code"], "too_large");
        assert_eq!(reply.body["detail"], "too_large: depth");
    };
    // 200 levels: far past the limit of 32, and past serde's own 128.
    too_deep(svc.publish_page("deep", "checks", json!({"x": nested(200)}), SESSION));
    too_deep(svc.post(
        "/answers",
        &json!({"page": "p", "version": 1, "kind": "message", "client_id": "c",
                "data": {"text": nested(200)}}),
    ));
    too_deep(svc.patch("/pages/p/state", &json!({"x": nested(200)})));
    // Data at exactly 32 levels passes the depth check and fails only on
    // shape; at 33 it is too deep.
    let reply = svc.publish_page("edge", "checks", json!({"x": nested(31)}), SESSION);
    assert_eq!(reply.status, 422, "{}", reply.body);
    too_deep(svc.publish_page("edge", "checks", json!({"x": nested(32)}), SESSION));
}

#[test]
fn long_path_in_detail_is_capped() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let key = "k".repeat(1000);
    let reply = svc.patch(
        "/pages/p/state",
        &json!({"steps": {key: {"name": "A", "state": "maybe"}}}),
    );
    assert_eq!(reply.status, 422, "{}", reply.body);
    let detail = reply.body["detail"].as_str().unwrap();
    assert!(detail.starts_with("invalid_data: steps[\""), "{detail}");
    assert!(
        detail.chars().count() <= 220,
        "{} chars",
        detail.chars().count()
    );

    // A field a choice doesn't have is named in the path of `unclear_choice`.
    let choice = json!({"name": "A", "effect": "B", ("k".repeat(1000)): 1});
    let ask = json!({"id": "a", "name": "A", "change": "c", "choices": [choice]});
    let reply = svc.publish_page("d", "decisions", json!({"asks": [ask]}), SESSION);
    assert_eq!(reply.status, 422, "{}", reply.body);
    let detail = reply.body["detail"].as_str().unwrap();
    assert!(
        detail.starts_with("unclear_choice: asks[0].choices[0].kkk"),
        "{detail}"
    );
    assert!(!detail.contains(&"k".repeat(200)), "{detail}");
}

/// Run as a child process by `concurrent_claimers_get_each_answer_once`:
/// claims and acks until a claim comes back empty, printing each acked id.
#[test]
#[ignore = "helper process for concurrent_claimers_get_each_answer_once"]
fn claimer_process() {
    let Ok(socket) = std::env::var("AO_CLAIMER_SOCKET") else {
        return;
    };
    let token = std::env::var("AO_CLAIMER_TOKEN").unwrap();
    let socket = std::path::PathBuf::from(socket);
    // Say ready, then wait for the start file, so every claimer's first
    // claim goes out at about the same moment.
    let barrier = std::path::PathBuf::from(std::env::var("AO_CLAIMER_BARRIER").unwrap());
    fs::write(barrier.join(format!("ready-{}", std::process::id())), "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !barrier.join("start").exists() {
        assert!(Instant::now() < deadline, "never told to start");
        std::thread::sleep(Duration::from_millis(1));
    }
    let call = |path: &str, body: Value| {
        let reply = try_request(&socket, "POST", path, Some(&token), Some(&body)).unwrap();
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    };
    loop {
        let claimed = call("/answers/claim", json!({"session": SESSION, "max": 2}));
        let answers = claimed["answers"].as_array().unwrap();
        if answers.is_empty() {
            break;
        }
        let items: Vec<Value> = answers
            .iter()
            .map(|c| json!({"id": c["id"], "token": c["token"]}))
            .collect();
        let acked = call("/answers/ack", json!({"items": items}));
        assert_eq!(acked["lost"], json!([]));
        for id in ids(&acked["done"]) {
            println!("acked {id}");
        }
    }
}

#[test]
fn concurrent_claimers_get_each_answer_once() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let submitted: BTreeSet<String> = (0..50)
        .map(|i| svc.message("p", &format!("c{i}")))
        .collect();
    assert_eq!(submitted.len(), 50);

    let barrier = short_tmp();
    let me = std::env::current_exe().unwrap();
    let children: Vec<_> = (0..8)
        .map(|_| {
            Command::new(&me)
                .args([
                    "claimer_process",
                    "--exact",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env("AO_CLAIMER_SOCKET", svc.socket())
                .env("AO_CLAIMER_TOKEN", svc.token())
                .env("AO_CLAIMER_BARRIER", barrier.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap()
        })
        .collect();
    let deadline = Instant::now() + Duration::from_secs(30);
    while fs::read_dir(barrier.path()).unwrap().count() < children.len() {
        assert!(Instant::now() < deadline, "the claimers never got ready");
        std::thread::sleep(Duration::from_millis(5));
    }
    fs::write(barrier.path().join("start"), "").unwrap();
    let mut acked = Vec::new();
    let mut busy_children = 0;
    for child in children {
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        // libtest's own "test claimer_process ... " can start the first
        // line, so look for the marker anywhere in a line.
        let mine: Vec<String> = text
            .lines()
            .filter_map(|l| l.split_once("acked ").map(|(_, id)| id.trim().to_owned()))
            .collect();
        if !mine.is_empty() {
            busy_children += 1;
        }
        acked.extend(mine);
    }
    assert!(busy_children >= 2, "the claims never overlapped");
    let unique: BTreeSet<String> = acked.iter().cloned().collect();
    assert_eq!(unique, submitted, "every answer is acked");
    assert_eq!(acked.len(), 50, "no answer is acked twice");
}

// ---- Events ----

#[test]
fn events_stream_delivers_page_changed() {
    let svc = Service::start();
    let mut events = svc.events();
    svc.publish("p", SESSION);
    let frame = events.next();
    assert_eq!(frame.data["seq"], 1);
    assert_eq!(frame.id.as_deref(), Some("1"));
    assert!(frame.data["boot"].is_string());
    assert_eq!(
        frame.data["event"],
        json!({"type": "page_changed", "page": "p", "version": 1, "revision": 1, "session": SESSION})
    );
    svc.message("p", "c1");
    let frame = events.next();
    assert_eq!(frame.id.as_deref(), Some("2"));
    assert_eq!(frame.data["event"]["type"], "answer_changed");
    assert_eq!(frame.data["event"]["status"], "held");
}

#[test]
fn lagged_subscriber_gets_resync() {
    const PATCHES: u64 = 2_500;
    let svc = Service::start();
    svc.publish("p", SESSION);
    // Subscribed, but not reading: once the socket's buffers fill, this
    // subscriber falls more than the 1024-event buffer behind.
    let mut events = svc.events();
    for i in 0..PATCHES {
        let reply = svc.patch("/pages/p/state", &json!({"status": format!("step {i}")}));
        assert_eq!(reply.status, 200);
    }
    let last = PATCHES + 1;
    let mut seen_resync = false;
    let mut before_resync = None;
    let mut previous = 1;
    loop {
        let frame = events.next();
        if frame.data["event"]["type"] == "resync" {
            // A Resync is never a resume point: it carries no SSE id.
            assert_eq!(frame.id, None);
            seen_resync = true;
            before_resync = Some(previous);
            continue;
        }
        let seq = frame.data["seq"].as_u64().unwrap();
        assert_eq!(frame.id, Some(seq.to_string()));
        assert!(seq > previous);
        if let Some(before) = before_resync.take() {
            assert!(seq > before + 1, "the resync stood for no gap");
        }
        previous = seq;
        if seq == last {
            break;
        }
    }
    assert!(seen_resync, "no resync after {PATCHES} unread events");
}

// ---- Sessions ----

/// Posts one lifecycle signal for `session` with absolute folders.
fn signal(svc: &Service, session: &str, signal: &str) -> Reply {
    svc.post(
        "/signals",
        &json!({"session": session, "folder": "/work/project",
                "records_dir": "/work/config", "signal": signal}),
    )
}

/// The session's `waiting` flag.
fn waiting(svc: &Service, session: &str) -> bool {
    let reply = svc.get(&format!("/sessions/{session}"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["waiting"].as_bool().unwrap()
}

/// Polls until the session's `waiting` flag reads `want`, or fails after
/// `limit`.
fn wait_for_waiting(svc: &Service, session: &str, want: bool, limit: Duration) {
    let deadline = Instant::now() + limit;
    while waiting(svc, session) != want {
        assert!(
            Instant::now() < deadline,
            "waiting never became {want} within {limit:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn session_routes_over_socket() {
    let svc = Service::start();
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let reply = svc.post(
        "/signals",
        &json!({"session": SESSION, "folder": "/work/project",
                "records_dir": "/work/config", "signal": "start",
                "path": "/usr/bin:/bin"}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
    assert_eq!(reply.body, Value::Null);
    let (path_env, records_dir): (Option<String>, String) = db(&svc.home)
        .query_row(
            "SELECT path_env, records_dir FROM sessions WHERE id = ?1",
            [SESSION],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(path_env.as_deref(), Some("/usr/bin:/bin"));
    assert_eq!(records_dir, "/work/config");
    let reply = svc.get(&format!("/sessions/{SESSION}"));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let last_hook_ms = reply.body["last_hook_ms"].as_i64().unwrap();
    assert!(last_hook_ms >= before, "{}", reply.body);
    assert_eq!(
        reply.body,
        json!({"id": SESSION, "turn": "idle", "last_hook_ms": last_hook_ms,
               "owns_pages": false, "held": 0, "waiting": false, "run_open": false})
    );

    // A prompt starts a turn; `keep_turn` is optional and may be false.
    let reply = svc.post(
        "/signals",
        &json!({"session": SESSION, "folder": "/work/project",
                "records_dir": "/work/config", "signal": "prompt",
                "keep_turn": false}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
    assert_eq!(
        svc.get(&format!("/sessions/{SESSION}")).body["turn"],
        "busy"
    );

    // A start that keeps the turn leaves it busy.
    let reply = svc.post(
        "/signals",
        &json!({"session": SESSION, "folder": "/work/project",
                "records_dir": "/work/config", "signal": "start",
                "keep_turn": true}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
    assert_eq!(
        svc.get(&format!("/sessions/{SESSION}")).body["turn"],
        "busy"
    );

    // Pages and held answers show up in the status.
    svc.publish("p", SESSION);
    svc.message("p", "c1");
    let body = svc.get(&format!("/sessions/{SESSION}")).body;
    assert_eq!(body["owns_pages"], true);
    assert_eq!(body["held"], 1);

    // `hook` is an ordinary session id.
    assert_eq!(svc.get("/sessions/hook").status, 404);
    assert_eq!(signal(&svc, "hook", "prompt").status, 204);
    let reply = svc.get("/sessions/hook");
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body["id"], "hook");
    assert_eq!(reply.body["turn"], "busy");
    assert_eq!(reply.body["waiting"], false);
    let _events = svc.events_for("hook");
    assert_eq!(svc.get("/sessions/hook").body["waiting"], true);

    // Both routes need the token.
    let path = format!("/sessions/{SESSION}");
    assert_eq!(svc.request("GET", &path, None, None).status, 401);
    let body = json!({"session": SESSION, "folder": "/f", "records_dir": "/c",
                      "signal": "stop_idle"});
    let reply = svc.request("POST", "/signals", None, Some(&body));
    assert_eq!(reply.status, 401);
}

#[test]
fn post_session_hook_refuses_bad_fields() {
    let svc = Service::start();
    let refused = |body: Value, path: &str| {
        let reply = svc.post("/signals", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.body);
        assert_eq!(reply.body["code"], "invalid_data");
        assert_eq!(reply.body["detail"], format!("invalid_data: {path}"));
    };
    let body = |session: &str, folder: &str, records_dir: &str, signal: &str| {
        json!({"session": session, "folder": folder, "records_dir": records_dir,
               "signal": signal})
    };
    for bad in ["", "--x", "-x", "a\nb", "a b"] {
        refused(body(bad, "/f", "/c", "start"), "session");
    }
    refused(body(SESSION, "rel/dir", "/c", "start"), "folder");
    refused(body(SESSION, "/f", "rel/dir", "start"), "records_dir");
    refused(body(SESSION, "/f", "", "start"), "records_dir");
    for bad in ["pre_compact", "session_start", "Start", ""] {
        refused(body(SESSION, "/f", "/c", bad), "signal");
    }
    refused(
        json!({"session": SESSION, "folder": "/f", "records_dir": "/c",
               "signal": 7}),
        "signal",
    );
    refused(
        json!({"session": SESSION, "folder": "/f", "records_dir": "/c",
               "signal": "start", "keep_turn": "yes"}),
        "keep_turn",
    );
    // Nothing was written by any refused signal.
    assert_eq!(svc.get(&format!("/sessions/{SESSION}")).status, 404);
}

#[test]
fn signal_route_takes_host_ref() {
    let svc = Service::start();
    let stored = || -> Option<String> {
        db(&svc.home)
            .query_row(
                "SELECT host_ref FROM sessions WHERE id = ?1",
                [SESSION],
                |r| r.get(0),
            )
            .unwrap()
    };
    let signal = |host_ref: Value| {
        svc.post(
            "/signals",
            &json!({"session": SESSION, "folder": "/work/project",
                    "records_dir": "/work/config", "signal": "start",
                    "host_ref": host_ref}),
        )
    };
    let reply = signal(json!("ref_1"));
    assert_eq!(reply.status, 204, "{}", reply.body);
    assert_eq!(stored().as_deref(), Some("ref_1"));
    let reply = signal(Value::Null);
    assert_eq!(reply.status, 204, "{}", reply.body);
    assert_eq!(stored().as_deref(), Some("ref_1"));
    let reply = signal(json!("a/b"));
    assert_eq!(reply.status, 422, "{}", reply.body);
    assert_eq!(
        reply.body,
        json!({"code": "invalid_data", "detail": "invalid_data: host_ref"})
    );
    assert_eq!(stored().as_deref(), Some("ref_1"));
}

/// A signal's body from `session`, with `host` when one is given.
fn signal_with_host(session: &str, host: Option<Value>) -> Value {
    let mut body = json!({"session": session, "folder": "/work/project",
                          "records_dir": "/work/config", "signal": "start"});
    if let Some(host) = host {
        body["host"] = host;
    }
    body
}

/// A publish's body for `page` from `session`, with `host` when one is given.
fn publish_with_host(page: &str, session: &str, host: Option<Value>) -> Value {
    let mut body = json!({"id": page, "page_type": "checks", "title": "A Page", "data": {},
                          "session": session, "folder": "/work/project",
                          "records_dir": "/work/config"});
    if let Some(host) = host {
        body["host"] = host;
    }
    body
}

#[test]
fn host_defaults_to_the_first_host_over_socket() {
    let svc = Service::start();
    let other = || Some(json!("other-host"));
    for (route, session, body, want) in [
        (
            "/signals",
            "s-signal",
            signal_with_host("s-signal", None),
            "claude-code",
        ),
        (
            "/pages",
            "s-page",
            publish_with_host("p1", "s-page", None),
            "claude-code",
        ),
        (
            "/signals",
            "s-null",
            signal_with_host("s-null", Some(Value::Null)),
            "claude-code",
        ),
        (
            "/pages",
            "s-page-null",
            publish_with_host("p2", "s-page-null", Some(Value::Null)),
            "claude-code",
        ),
        (
            "/signals",
            "s-other",
            signal_with_host("s-other", other()),
            "other-host",
        ),
        (
            "/pages",
            "s-page-other",
            publish_with_host("p3", "s-page-other", other()),
            "other-host",
        ),
    ] {
        let reply = svc.post(route, &body);
        assert!(
            matches!(reply.status, 200 | 204),
            "{session}: {}",
            reply.body
        );
        let stored: String = db(&svc.home)
            .query_row("SELECT host FROM sessions WHERE id = ?1", [session], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, want, "{session}");
    }
}

#[test]
fn malformed_host_is_422_over_socket() {
    let svc = Service::start();
    // Every session and page row, and nothing else a refused request could
    // have written: a publish that got further would add to all of these.
    let written = || -> Vec<(String, String)> {
        let conn = db(&svc.home);
        let mut stmt = conn
            .prepare(
                "SELECT 'session', concat_ws('|', id, folder, records_dir, first_seen_ms,
                                             last_seen_ms, turn, last_hook_ms, host)
                   FROM sessions
                 UNION ALL
                 SELECT 'page', concat_ws('|', id, session_id, current_version) FROM pages
                 UNION ALL
                 SELECT 'version', concat_ws('|', page_id, version) FROM page_versions
                 ORDER BY 1, 2",
            )
            .unwrap();
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    let refuse_all = |session: &str, page: &str| {
        let before = written();
        let too_long = "x".repeat(33);
        for bad in ["Bad Host", "", &too_long, "Host", "a/b", "1host"] {
            for (route, body) in [
                ("/signals", signal_with_host(session, Some(json!(bad)))),
                ("/pages", publish_with_host(page, session, Some(json!(bad)))),
            ] {
                let reply = svc.post(route, &body);
                assert_eq!(reply.status, 422, "{route} {bad:?}: {}", reply.body);
                assert_eq!(
                    reply.body,
                    json!({"code": "invalid_data", "detail": "invalid_data: host"}),
                    "{route} {bad:?}"
                );
                assert_eq!(written(), before, "{route} {bad:?}");
            }
        }
        before.len()
    };
    assert_eq!(refuse_all(SESSION, "p"), 0, "an empty database");

    // Nor is a session or page that is there changed. Both routes take a
    // good host, so it is the value that was refused above, not the field.
    let good = || Some(json!("other-host"));
    let reply = svc.post("/pages", &publish_with_host("p", SESSION, good()));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = svc.post("/signals", &signal_with_host(SESSION, good()));
    assert_eq!(reply.status, 204, "{}", reply.body);
    assert_eq!(refuse_all(SESSION, "p"), 3, "a session, a page, a version");
}

#[test]
fn old_hook_route_and_fields_are_refused() {
    let svc = Service::start();
    let old = json!({"session": SESSION, "folder": "/f", "config_dir": "/c",
                     "event": "session_start"});
    let reply = svc.post("/sessions/hook", &old);
    assert_eq!(reply.status, 404, "{}", reply.body);
    assert_eq!(reply.body["code"], "not_found");

    let reply = svc.post(
        "/pages",
        &json!({"id": "p", "page_type": "checks", "title": "t", "data": {},
                "session": SESSION, "folder": "/f", "config_dir": "/c"}),
    );
    assert_eq!(reply.status, 422, "{}", reply.body);
    assert_eq!(reply.body["code"], "invalid_data");
    assert_eq!(reply.body["detail"], "invalid_data: config_dir");

    // An old field is refused even beside every new one.
    for (field, value) in [
        ("event", json!("session_start")),
        ("source", json!("compact")),
        ("config_dir", json!("/c")),
    ] {
        let mut body = json!({"session": SESSION, "folder": "/f", "records_dir": "/c",
                              "signal": "start"});
        body[field] = value;
        let reply = svc.post("/signals", &body);
        assert_eq!(reply.status, 422, "{field}: {}", reply.body);
        assert_eq!(reply.body["code"], "invalid_data");
        assert_eq!(reply.body["detail"], format!("invalid_data: {field}"));
    }

    // Nothing was written.
    assert_eq!(svc.get(&format!("/sessions/{SESSION}")).status, 404);
    assert_eq!(svc.get("/pages").body["pages"], json!([]));
}

#[test]
fn get_session_unknown_is_404() {
    let svc = Service::start();
    let reply = svc.get("/sessions/never-seen");
    assert_eq!(reply.status, 404, "{}", reply.body);
    assert_eq!(reply.body["code"], "not_found");
    // A malformed id is refused, not looked up.
    let reply = svc.get("/sessions/-x");
    assert_eq!(reply.status, 422, "{}", reply.body);
    assert_eq!(reply.body["detail"], "invalid_data: session");
}

#[test]
fn events_with_bad_session_is_422() {
    let svc = Service::start();
    for path in [
        "/events?session=--x",
        "/events?session=",
        "/events?session=a%20b",
    ] {
        // The reply is a plain JSON error, so the request reads to its end.
        let reply = svc.get(path);
        assert_eq!(reply.status, 422, "{path}: {}", reply.body);
        assert_eq!(reply.body["code"], "invalid_data");
        assert_eq!(reply.body["detail"], "invalid_data: session");
    }
}

#[test]
fn events_without_session_counts_for_none() {
    let svc = Service::start();
    assert_eq!(signal(&svc, SESSION, "start").status, 204);
    let mut events = svc.events();
    assert!(!waiting(&svc, SESSION));
    // The stream still works as in M1.
    svc.publish("p", SESSION);
    assert_eq!(events.next().data["event"]["type"], "page_changed");
    assert!(!waiting(&svc, SESSION));
}

#[test]
fn waiting_counts_events_subscriber_with_session() {
    let svc = Service::start();
    assert_eq!(signal(&svc, SESSION, "start").status, 204);
    assert_eq!(signal(&svc, "session-b", "start").status, 204);
    assert!(!waiting(&svc, SESSION));
    let mut events = svc.events_for(SESSION);
    assert!(waiting(&svc, SESSION));
    assert!(!waiting(&svc, "session-b"));
    // A named stream carries every event, as the plain one does.
    svc.publish("p", "session-b");
    assert_eq!(events.next().data["event"]["type"], "page_changed");
    assert!(waiting(&svc, SESSION));
}

#[test]
fn waiting_drops_when_subscriber_disconnects() {
    // The service notices the close (EOF, or at worst the 15 s
    // keep-alive); 25 s covers both.
    const LIMIT: Duration = Duration::from_secs(25);
    let svc = Service::start();
    assert_eq!(signal(&svc, SESSION, "start").status, 204);
    let first = svc.events_for(SESSION);
    let second = svc.events_for(SESSION);
    assert!(waiting(&svc, SESSION));
    // With no traffic on the stream, the drop is still noticed and counted.
    drop(first);
    drop(second);
    wait_for_waiting(&svc, SESSION, false, LIMIT);
    // A new subscriber counts again.
    let third = svc.events_for(SESSION);
    assert!(waiting(&svc, SESSION));
    drop(third);
    wait_for_waiting(&svc, SESSION, false, LIMIT);
}

#[test]
fn waiting_is_zero_after_service_restart() {
    let mut svc = Service::start();
    assert_eq!(signal(&svc, SESSION, "start").status, 204);
    let events = svc.events_for(SESSION);
    assert!(waiting(&svc, SESSION));
    svc.restart();
    // The session is still known, and nobody is waiting for it.
    assert!(!waiting(&svc, SESSION));
    drop(events);
    // A subscriber that reconnects counts again.
    let _again = svc.events_for(SESSION);
    assert!(waiting(&svc, SESSION));
}

#[test]
fn first_and_last_wait_send_listening_changed() {
    let svc = Service::start();
    assert_eq!(signal(&svc, SESSION, "start").status, 204);
    let listening = json!({"type": "listening_changed", "session": SESSION});
    let mut feed = svc.events();
    // A publish marks how far the feed was read: nothing came before it.
    let nothing_more = |feed: &mut Events, page: &str| {
        svc.publish(page, "session-b");
        let event = feed.next().data["event"].clone();
        assert_eq!(event["type"], "page_changed", "{event}");
        assert_eq!(event["page"], page);
    };

    let first = svc.events_for(SESSION);
    assert_eq!(feed.next().data["event"], listening);
    let second = svc.events_for(SESSION);
    nothing_more(&mut feed, "both-connected");

    // The service notices a close at once, or at worst at the 15 s
    // keep-alive; the feed's own read limit is longer.
    drop(first);
    std::thread::sleep(Duration::from_millis(300));
    nothing_more(&mut feed, "one-left");
    drop(second);
    assert_eq!(feed.next().data["event"], listening);
    wait_for_waiting(&svc, SESSION, false, Duration::from_secs(25));
    nothing_more(&mut feed, "none-left");
}

// ---- Two sessions, one inside the other ----

#[test]
fn inner_session_over_socket() {
    let svc = Service::start();
    let signal = |session: &str, outer: Value| {
        let mut body = json!({"session": session, "folder": "/work/project",
                              "records_dir": "/work/config", "signal": "prompt"});
        if !outer.is_null() {
            body["outer_session"] = outer;
        }
        svc.post("/signals", &body)
    };
    assert_eq!(signal("inside", json!("outside")).status, 204);
    assert_eq!(signal("outside", Value::Null).status, 204);
    let ask = |query: &str| {
        let reply = svc.get(&format!("/inner-session?{query}"));
        (reply.status, reply.body)
    };
    let inside = json!({"inner": "inside"});
    assert_eq!(ask("a=inside&b=outside"), (200, inside.clone()));
    assert_eq!(ask("a=outside&b=inside"), (200, inside));
    let unknown = json!({"inner": null, "reason": "unknown"});
    assert_eq!(ask("a=x&b=y"), (200, unknown));
    assert_eq!(signal("outside", json!("inside")).status, 204);
    let contradiction = json!({"inner": null, "reason": "contradiction"});
    assert_eq!(ask("a=inside&b=outside"), (200, contradiction));

    let refused = |reply: (u16, Value), path: &str| {
        assert_eq!(reply.0, 422, "{}", reply.1);
        assert_eq!(reply.1["code"], "invalid_data");
        assert_eq!(reply.1["detail"], format!("invalid_data: {path}"));
    };
    refused(ask("a=-x&b=outside"), "a");
    refused(ask("a=inside&b=a%20b"), "b");
    refused(ask("b=outside"), "a");
    refused(ask("a=inside"), "b");
    let bad = signal("inside", json!("a b"));
    refused((bad.status, bad.body), "outer_session");
    // Asking changed nothing.
    assert_eq!(svc.get("/sessions/x").status, 404);

    // Not on the browser's side.
    let cookie = svc.pair_browser();
    let api = svc.browser(
        "GET",
        "/api/inner-session?a=x&b=y",
        Some(&cookie),
        &json!({}),
    );
    assert_eq!(api.status, 404);
}

// ---- Quiet sessions ----

/// Publishes an open report for `session`, titled `title`.
fn open_report(svc: &Service, page: &str, session: &str, title: &str) {
    let reply = svc.post(
        "/pages",
        &json!({"id": page, "page_type": "report", "title": title,
                "data": {"format": "markdown", "body": "B"}, "session": session,
                "folder": "/work/project", "records_dir": "/work/config"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// The ids `GET /quiet-sessions` returns, in its order.
fn quiet_ids(svc: &Service) -> Vec<String> {
    let reply = svc.get("/quiet-sessions");
    assert_eq!(reply.status, 200, "{}", reply.body);
    let sessions = reply.body["sessions"].as_array().unwrap();
    sessions
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn quiet_sessions_route_leaves_out_connected_waits() {
    let svc = Service::start();
    assert_eq!(svc.get("/quiet-sessions").body, json!({"sessions": []}));
    open_report(&svc, "p1", SESSION, "A Page");
    open_report(&svc, "p2", "session-b", "A Page");
    assert_eq!(quiet_ids(&svc), [SESSION, "session-b"]);

    let events = svc.events_for(SESSION);
    assert_eq!(
        svc.get("/quiet-sessions").body,
        json!({"sessions": [{
            "id": "session-b", "label": "project", "turn": "idle", "last_hook_ms": null,
            "held": 0, "host": "claude-code", "host_ref": null,
            "pages": [{"id": "p2", "title": "A Page"}], "ref_moved_on": false,
        }]})
    );
    // An `/events` stream that names no session is no wait.
    let _plain = svc.events();
    assert_eq!(quiet_ids(&svc), ["session-b"]);

    drop(events);
    wait_for_waiting(&svc, SESSION, false, Duration::from_secs(25));
    assert_eq!(quiet_ids(&svc), [SESSION, "session-b"]);
}

/// Waits are counted after the store read: one that connects while the
/// read is held up counts.
#[cfg(debug_assertions)]
#[test]
fn quiet_sessions_route_counts_waits_after_the_read() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    open_report(&svc, "p1", SESSION, "A Page");
    open_report(&svc, "p2", "session-b", "A Page");
    let held = svc.post("/test-hooks/hold-store", &json!({"ms": 4000}));
    assert_eq!(held.status, 200, "{}", held.body);
    std::thread::scope(|scope| {
        let read = scope.spawn(|| quiet_ids(&svc));
        std::thread::sleep(Duration::from_millis(1000));
        let _events = svc.events_for(SESSION);
        assert!(!read.is_finished(), "the read wasn't held up");
        assert_eq!(read.join().unwrap(), ["session-b"]);
    });
}

#[test]
fn quiet_sessions_route_leaves_out_hosts_the_service_wakes() {
    let svc = Service::start();
    let publish = |page: &str, session: &str, host: &str| {
        let reply = svc.post(
            "/pages",
            &json!({"id": page, "page_type": "report", "title": "A Page",
                    "data": {"format": "markdown", "body": "B"}, "session": session,
                    "host": host, "folder": "/work/project", "records_dir": "/work/config"}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    };
    publish("p1", "session-codex", "codex");
    publish("p2", SESSION, "claude-code");
    // One of a host this build doesn't have needs a wait for all it knows.
    publish("p3", "session-gone", "gone");
    assert_eq!(quiet_ids(&svc), [SESSION, "session-gone"]);
}

#[test]
fn quiet_sessions_route_is_socket_only() {
    let svc = Service::start();
    open_report(&svc, "p1", "session-nobody-shows", "Title Nobody Shows");
    let reply = svc.request("GET", "/quiet-sessions", None, None);
    assert_eq!(reply.status, 401);
    assert_eq!(reply.body["code"], "unauthorized");

    let cookie = svc.pair_browser();
    let shell = svc.browser("GET", "/quiet-sessions", Some(&cookie), &json!({}));
    assert_eq!(shell.status, 200);
    let content_type = shell.header("content-type").unwrap_or_default();
    assert!(content_type.starts_with("text/html"), "{content_type}");
    for private in ["session-nobody-shows", "Title Nobody Shows"] {
        assert!(!shell.text().contains(private), "{}", shell.text());
    }
    let api = svc.browser("GET", "/api/quiet-sessions", Some(&cookie), &json!({}));
    assert_eq!(api.status, 404);
    assert_eq!(api.json()["code"], "not_found");
}

#[test]
fn quiet_sessions_route_logs_a_count_only() {
    let svc = Service::start();
    let reply = svc.post(
        "/signals",
        &json!({"session": SESSION, "folder": "/work/label-nobody-logs",
                "records_dir": "/work/config", "signal": "start",
                "host_ref": "local_ref-nobody-logs"}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
    open_report(&svc, "p1", SESSION, "Title Nobody Logs");
    let session = svc.get("/quiet-sessions").body["sessions"][0].clone();
    assert_eq!(session["label"], "label-nobody-logs");
    assert_eq!(session["host_ref"], "local_ref-nobody-logs");
    assert_eq!(session["pages"][0]["title"], "Title Nobody Logs");

    let log = svc.log();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("route=\"quiet_sessions\""))
        .collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(lines[0].contains("INFO"), "{}", lines[0]);
    assert!(lines[0].contains("sessions=1"), "{}", lines[0]);
    assert!(!lines[0].contains(SESSION), "{}", lines[0]);
    for private in ["Title Nobody Logs", "ref-nobody-logs", "label-nobody-logs"] {
        assert!(!log.contains(private), "{private} in the log: {log}");
    }
}

// ---- Settings ----

#[test]
fn settings_route_is_read_only_over_socket() {
    let svc = Service::start();
    let reply = svc.request("GET", "/settings", None, None);
    assert_eq!(reply.status, 401, "{}", reply.body);
    assert_eq!(reply.body["code"], "unauthorized");

    for on in [false, true] {
        // No socket route turns it on, so the test writes the row.
        db(&svc.home)
            .execute(
                "UPDATE settings SET is_on = ?1 WHERE name = 'ask_on_pages'",
                [on],
            )
            .unwrap();
        let want = json!({"ask_on_pages": {"on": on}});
        let reply = svc.get("/settings");
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert_eq!(reply.body, want);

        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            for path in ["/settings", "/settings/ask-on-pages"] {
                for body in [
                    json!({"on": !on}),
                    json!({"ask_on_pages": !on}),
                    json!({"ask_on_pages": {"on": !on}}),
                ] {
                    let reply = svc.request(method, path, Some(&svc.token()), Some(&body));
                    assert_eq!(reply.status, 404, "{method} {path}: {}", reply.body);
                    assert_eq!(reply.body["code"], "not_found", "{method} {path}");
                }
            }
        }
        assert_eq!(svc.get("/settings").body, want);
    }
}

/// A setting that can't be read is an error, never "off": a hook lets the
/// tool run either way, so only the reply and the log tell the two apart.
#[test]
fn settings_route_reports_a_failed_read() {
    let svc = Service::start();
    db(&svc.home).execute("DELETE FROM settings", []).unwrap();
    let reply = svc.get("/settings");
    assert_eq!(reply.status, 500, "{}", reply.body);
    assert_eq!(reply.body["code"], "db");
}

// ---- Replies and threads ----

/// An options page with one question, so a Submit can be made on it.
fn one_question() -> Value {
    json!({"questions": [{"id": "q1", "title": "Pick one", "options": [
        {"id": "a", "name": "A"}, {"id": "b", "name": "B"}
    ]}]})
}

/// Publishes `one_question` as `page` for `SESSION` and submits an agent
/// Submit to it; returns the Submit's id.
fn submit_on(svc: &Service, page: &str) -> String {
    let reply = svc.publish_page(page, "options", one_question(), SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = svc.post(
        "/answers",
        &json!({"page": page, "version": 1, "kind": "answer", "client_id": "s1",
                "data": {"answers": {"q1": "a"}}}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

/// Posts `SESSION`'s reply to `to` on `page`.
fn post_reply(svc: &Service, page: &str, to: &str, client_id: &str, text: &str) -> Reply {
    svc.post(
        &format!("/pages/{page}/replies"),
        &json!({"session": SESSION, "to": to, "client_id": client_id, "text": text}),
    )
}

fn replies_stored(svc: &Service) -> i64 {
    db(&svc.home)
        .query_row("SELECT count(*) FROM replies", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn reply_over_socket() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let cookie = svc.pair_browser();
    let message = svc.person_message(&cookie, "p", 1, "m1");
    let mut events = svc.events();

    let first = post_reply(&svc, "p", &message, "c1", "On it.");
    assert_eq!(first.status, 200, "{}", first.body);
    let id = first.body["id"].as_str().unwrap().to_owned();
    assert!(ulid::Ulid::from_string(&id).is_ok(), "{id}");
    assert_eq!(first.body, json!({"id": id, "thread": message}));
    // The same client id, target and text: the same reply back.
    let again = post_reply(&svc, "p", &message, "c1", "On it.");
    assert_eq!(again.status, 200, "{}", again.body);
    assert_eq!(again.body, first.body);
    assert_eq!(replies_stored(&svc), 1);
    // The page read lists exactly that one reply.
    let page = svc.browser("GET", "/api/pages/p", Some(&cookie), &json!({}));
    assert_eq!(page.status, 200, "{}", page.text());
    let replies = page.json()["replies"].clone();
    assert_eq!(replies.as_array().map(Vec::len), Some(1), "{replies}");
    assert_eq!(replies[0]["id"], id.as_str());
    assert_eq!(replies[0]["thread"], message.as_str());

    // One event for the stored reply; the resend sends none, so the next
    // event is the state patch's.
    assert_eq!(
        events.next().data["event"],
        json!({"type": "reply_added", "reply": id, "page": "p", "thread": message,
               "session": SESSION})
    );
    assert_eq!(
        svc.patch("/pages/p/state", &json!({"status": "x"})).status,
        200
    );
    assert_eq!(events.next().data["event"]["type"], "page_changed");
}

#[test]
fn reply_refusals_over_socket() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    svc.publish("theirs", "session-b");
    let submit = submit_on(&svc, "q");
    let cookie = svc.pair_browser();
    let message = svc.person_message(&cookie, "p", 1, "m1");
    let other = svc.person_message(&cookie, "theirs", 1, "m1");
    assert_eq!(post_reply(&svc, "p", &message, "used", "first").status, 200);

    let refused = |reply: Reply, status: u16, code: &str| {
        assert_eq!(
            (reply.status, reply.body["code"].as_str()),
            (status, Some(code)),
            "{}",
            reply.body
        );
        reply.body["detail"].as_str().unwrap().to_owned()
    };
    let body = |session: &str, to: &str, client_id: &str, text: &str| {
        let mut body = json!({"session": session, "to": to});
        body["client_id"] = json!(client_id);
        body["text"] = json!(text);
        body
    };
    let detail = refused(
        svc.post("/pages/p/replies", &body("--x", &message, "c1", "hi")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: session");
    let mut extra = body(SESSION, &message, "c1", "hi");
    extra["extra"] = json!(true);
    refused(svc.post("/pages/p/replies", &extra), 422, "invalid_data");
    let mut missing = body(SESSION, &message, "c1", "hi");
    missing.as_object_mut().unwrap().remove("text");
    refused(svc.post("/pages/p/replies", &missing), 422, "invalid_data");
    let detail = refused(
        post_reply(&svc, "q", &submit, "c1", "hi"),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: to");
    let detail = refused(
        post_reply(&svc, "p", &message, "c1", " \n\t"),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: text");
    let detail = refused(
        post_reply(&svc, "p", &message, "", "hi"),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: client_id");
    refused(
        post_reply(&svc, "p", &message, "c1", &"x".repeat(4001)),
        413,
        "too_large",
    );
    refused(
        post_reply(&svc, "nope", &message, "c1", "hi"),
        404,
        "not_found",
    );
    refused(
        post_reply(&svc, "theirs", &other, "c1", "hi"),
        409,
        "not_owner",
    );
    refused(
        post_reply(&svc, "p", &message, "used", "other text"),
        409,
        "client_id_reused",
    );
    let detail = refused(
        svc.post("/pages/%FF/replies", &body(SESSION, &message, "c1", "hi")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: id");
    // Nothing but the first reply was stored.
    assert_eq!(replies_stored(&svc), 1);
}

#[test]
fn reply_logs_ids_and_codes_only() {
    const MARKER: &str = "secret-reply-nobody-logs";
    let svc = Service::start();
    svc.publish("reply-page", SESSION);
    svc.publish("their-page", "session-b");
    let cookie = svc.pair_browser();
    let message = svc.person_message(&cookie, "reply-page", 1, "m1");
    let other = svc.person_message(&cookie, "their-page", 1, "m1");
    let stored = post_reply(&svc, "reply-page", &message, "c1", MARKER);
    assert_eq!(stored.status, 200, "{}", stored.body);
    let id = stored.body["id"].as_str().unwrap();
    let refused = post_reply(&svc, "their-page", &other, "c1", MARKER);
    assert_eq!(refused.status, 409, "{}", refused.body);

    let log = svc.log();
    let line = log
        .lines()
        .find(|l| l.contains(id))
        .unwrap_or_else(|| panic!("no reply logged: {log}"));
    assert!(line.contains("INFO"), "{line}");
    assert!(line.contains("route=\"reply\""), "{line}");
    assert!(line.contains("reply-page"), "{line}");
    let refusal = log
        .lines()
        .find(|l| l.contains("their-page") && l.contains("not_owner"))
        .unwrap_or_else(|| panic!("no refusal logged: {log}"));
    assert!(refusal.contains("route=\"reply\""), "{refusal}");
    assert!(!log.contains(MARKER), "the text is in the log: {log}");
}

#[test]
fn thread_over_socket() {
    let svc = Service::start();
    svc.publish("p", SESSION);
    let submit = submit_on(&svc, "q");
    let cookie = svc.pair_browser();
    let message = svc.person_message(&cookie, "p", 1, "m1");
    let first = post_reply(&svc, "p", &message, "c1", "first reply");
    let second = post_reply(&svc, "p", &message, "c2", "second reply");
    let mut events = svc.events();

    let path = format!("/pages/p/threads/{message}?session={SESSION}");
    let read = svc.get(&path);
    assert_eq!(read.status, 200, "{}", read.body);
    assert_eq!(read.body["thread"], message);
    let entries = read.body["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 3, "{}", read.body);
    let made_ms = entries[0]["made_ms"].as_i64().unwrap();
    assert_eq!(
        entries[0],
        json!({"id": message, "kind": "message", "by_person": true, "made_ms": made_ms,
               "text": "from the owner"})
    );
    for (entry, (reply, text)) in entries[1..]
        .iter()
        .zip([(&first, "first reply"), (&second, "second reply")])
    {
        let made_ms = entry["made_ms"].as_i64().unwrap();
        assert_eq!(
            *entry,
            json!({"id": reply.body["id"], "kind": "reply", "by_person": false,
                   "made_ms": made_ms, "text": text, "to": message})
        );
    }

    let refused = |reply: Reply, status: u16, code: &str| {
        assert_eq!(
            (reply.status, reply.body["code"].as_str()),
            (status, Some(code)),
            "{}",
            reply.body
        );
        reply.body["detail"].as_str().unwrap().to_owned()
    };
    refused(
        svc.get(&format!("/pages/p/threads/{message}?session=session-b")),
        409,
        "not_owner",
    );
    let detail = refused(
        svc.get(&format!("/pages/q/threads/{submit}?session={SESSION}")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: answer");
    let detail = refused(
        svc.get(&format!("/pages/p/threads/{message}")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: session");
    let detail = refused(
        svc.get(&format!("/pages/p/threads/{message}?session=--x")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: session");
    let detail = refused(
        svc.get(&format!("/pages/%FF/threads/{message}?session={SESSION}")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: id");
    let detail = refused(
        svc.get(&format!("/pages/p/threads/%FF?session={SESSION}")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: answer");
    let detail = refused(
        svc.get(&format!("/pages/p/threads/nope?session={SESSION}")),
        422,
        "invalid_data",
    );
    assert_eq!(detail, "invalid_data: answer");
    refused(
        svc.get(&format!("/pages/nope/threads/{message}?session={SESSION}")),
        404,
        "not_found",
    );

    // Reads send no event: the next one is the state patch's.
    assert_eq!(
        svc.patch("/pages/p/state", &json!({"status": "x"})).status,
        200
    );
    assert_eq!(events.next().data["event"]["type"], "page_changed");
    // The read's log line carries the entry count, never the text.
    let log = svc.log();
    assert!(
        log.lines()
            .any(|l| l.contains("route=\"thread\"") && l.contains("entries=3")),
        "{log}"
    );
    for text in ["from the owner", "first reply", "second reply"] {
        assert!(!log.contains(text), "{text} in the log: {log}");
    }
}

// ---- Errors and logs ----

/// A connection that gives these bytes, then is reset.
struct ResetAfter(&'static [u8]);

impl Read for ResetAfter {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.0.is_empty() {
            return Err(std::io::ErrorKind::ConnectionReset.into());
        }
        self.0.read(buf)
    }
}

impl Write for ResetAfter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn read_until_reset(reply: &'static str) -> std::io::Result<Raw> {
    http_raw(ResetAfter(reply.as_bytes()), "GET", "/", None, &[], None)
}

#[test]
fn reply_cut_off_by_a_reset_is_an_error() {
    for reply in [
        "",
        "HTTP/1.1 413 X\r\nContent-Length: 12\r\n\r\n",
        "HTTP/1.1 413 X\r\nContent-Length: 12\r\n\r\n{\"code\"",
        "HTTP/1.1 200 X\r\n\r\nof unknown length",
        "HTTP/1.1 200 X\r\nTransfer-Encoding: chunked\r\n\r\n",
        "HTTP/1.1 200 X\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhel",
        "HTTP/1.1 200 X\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n",
    ] {
        assert!(read_until_reset(reply).is_err(), "{reply:?}");
    }
}

#[test]
#[should_panic(expected = "reply has no header end")]
fn reply_head_cut_off_by_a_reset_panics() {
    let _ = read_until_reset("HTTP/1.1 413 X\r\nContent-Length: 12\r\n");
}

#[test]
fn whole_reply_before_a_reset_is_read() {
    for (reply, body) in [
        (
            "HTTP/1.1 413 X\r\nContent-Length: 12\r\n\r\n{\"code\":\"x\"}",
            "{\"code\":\"x\"}",
        ),
        ("HTTP/1.1 413 X\r\n\r\n", ""),
        (
            "HTTP/1.1 413 X\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
            "hello",
        ),
    ] {
        let raw = read_until_reset(reply).unwrap();
        assert_eq!((raw.status, raw.body.as_slice()), (413, body.as_bytes()));
    }
}

#[test]
fn error_codes_map_to_http_status() {
    use ao_core::Error as E;
    use ao_core::error::TypeChangeRefusal;
    let type_refused = |why| E::TypeChangeRefused {
        current: PageType::Options,
        why,
    };
    let all: Vec<(E, u16)> = vec![
        (E::NotFound, 404),
        (E::Exists, 409),
        (E::StaleVersion { current: 2 }, 409),
        (E::RevisionMismatch { current: 2 }, 409),
        (E::ClientIdReused, 409),
        (E::LeaseLost, 409),
        (
            E::BadTransition {
                from: AnswerStatus::Taken,
                op: "set_aside",
            },
            409,
        ),
        (E::VersionGone, 409),
        (E::RunOpen, 409),
        (E::NotOwner, 409),
        (E::Protected, 409),
        (
            E::AnswersPending {
                held: 1,
                claimed: 0,
            },
            409,
        ),
        (E::PageRewriting, 409),
        (type_refused(TypeChangeRefusal::LiveRows), 409),
        (type_refused(TypeChangeRefusal::NotOwner), 409),
        (E::TooLarge { what: "bytes" }, 413),
        (
            E::InvalidData {
                path: "data".into(),
            },
            422,
        ),
        (
            E::MissingWhy {
                path: "questions[0].options[0].why".into(),
            },
            422,
        ),
        (
            E::StrayWhy {
                path: "questions[0].options[1].why".into(),
            },
            422,
        ),
        (
            E::UnclearChoice {
                path: "asks[0].choices".into(),
            },
            422,
        ),
        (E::SocketPathTooLong { len: 120, max: 103 }, 500),
        (E::AlreadyRunning, 500),
        (E::Io(std::io::Error::other("x")), 500),
        (E::Db(rusqlite::Error::InvalidQuery), 500),
    ];
    for (e, status) in &all {
        assert_eq!(status_for(e).as_u16(), *status, "{}", e.code());
    }

    // The same mapping, end to end for every error a route can return.
    let svc = Service::start();
    let check = |reply: Reply, status: u16, code: &str| {
        assert_eq!(
            (reply.status, reply.body["code"].as_str()),
            (status, Some(code)),
            "{}",
            reply.body
        );
        assert!(reply.body["detail"].is_string());
    };
    svc.publish("p", SESSION);
    check(svc.get("/pages/nope"), 404, "not_found");
    let mut create_only = json!({"id": "p", "page_type": "checks", "title": "t", "data": {},
                                 "session": SESSION, "folder": "/f", "records_dir": "/c",
                                 "create_only": true});
    check(svc.post("/pages", &create_only), 409, "exists");
    check(
        svc.patch("/pages/p/state?if_revision=9", &json!({})),
        409,
        "revision_mismatch",
    );
    check(
        svc.patch("/pages/p/state?if_revision=x", &json!({})),
        422,
        "invalid_data",
    );
    svc.message("p", "same");
    // Deletes refused by the store: another session's page, a work page
    // without force, and a page with a Held answer.
    check(
        svc.delete("/pages/p", &json!({"session": "session-b"})),
        409,
        "not_owner",
    );
    let work = svc.publish_page("w", "work", json!({"summary": "s"}), SESSION);
    assert_eq!(work.status, 200, "{}", work.body);
    check(
        svc.publish_page("w", "options", options_data(), SESSION),
        409,
        "type_change_refused",
    );
    check(
        svc.delete("/pages/w", &json!({"session": SESSION})),
        409,
        "protected",
    );
    check(
        svc.delete("/pages/p", &json!({"session": SESSION})),
        409,
        "answers_pending",
    );
    check(
        svc.post(
            "/answers",
            &json!({"page": "p", "version": 1, "kind": "message",
                                     "client_id": "same", "data": {"text": "different"}}),
        ),
        409,
        "client_id_reused",
    );
    // Versions 2 to 12; version 1 is pruned (10 are kept).
    for _ in 0..11 {
        svc.publish("p", SESSION);
    }
    check(
        svc.post(
            "/answers",
            &json!({"page": "p", "version": 12, "kind": "answer",
                                     "client_id": "x1", "data": {}}),
        ),
        422,
        "invalid_data",
    );
    check(
        svc.post(
            "/answers",
            &json!({"page": "p", "version": 1, "kind": "message",
                                     "client_id": "x2", "data": {"text": "late"}}),
        ),
        409,
        "version_gone",
    );
    svc.publish_page("q", "options", options_data(), SESSION);
    svc.publish_page("q", "options", options_data(), SESSION);
    check(
        svc.post(
            "/answers",
            &json!({"page": "q", "version": 1, "kind": "answer",
                                     "client_id": "x3", "data": {"answers": {}}}),
        ),
        409,
        "stale_version",
    );
    let patched = svc.patch("/pages/q/state", &json!({"rewriting": true}));
    assert_eq!(patched.status, 200, "{}", patched.body);
    check(
        svc.post(
            "/answers",
            &json!({"page": "q", "version": 2, "kind": "answer",
                                     "client_id": "x4", "data": {"answers": {}}}),
        ),
        409,
        "page_rewriting",
    );
    db(&svc.home)
        .execute_batch("INSERT INTO runs (id, session_id, started_ms) VALUES ('r', 'session-a', 1)")
        .unwrap();
    check(
        svc.publish_page("p", "checks", json!({}), "session-b"),
        409,
        "run_open",
    );
    let big = "x".repeat(600 * 1024);
    check(
        svc.publish_page("big", "checks", json!({"summary": big}), SESSION),
        413,
        "too_large",
    );
    let huge = "x".repeat(5 * 1024 * 1024);
    check(
        svc.publish_page("huge", "checks", json!({"summary": huge}), SESSION),
        413,
        "too_large",
    );
    check(
        svc.publish_page("bad", "checks", json!({"nope": 1}), SESSION),
        422,
        "invalid_data",
    );
    create_only["page_type"] = json!("nonsense");
    check(svc.post("/pages", &create_only), 422, "invalid_data");
    check(
        svc.request(
            "POST",
            "/pages",
            Some(&svc.token()),
            Some(&json!("not an object")),
        ),
        422,
        "invalid_data",
    );
    check(svc.get("/pages/Not_An_Id"), 422, "invalid_data");
}

#[test]
fn undecodable_page_id_is_json_invalid_data() {
    let svc = Service::start();
    let token = svc.token();
    for (method, path, body) in [
        ("GET", "/pages/%FF", None),
        ("PATCH", "/pages/%FF/state", Some(json!({}))),
        ("DELETE", "/pages/%FF", Some(json!({"session": SESSION}))),
    ] {
        let reply = svc.request(method, path, Some(&token), body.as_ref());
        assert_eq!(reply.status, 422, "{method} {path}: {}", reply.body);
        assert_eq!(
            reply.body,
            json!({"code": "invalid_data", "detail": "invalid_data: id"}),
            "{method} {path}"
        );
    }
}

#[cfg(debug_assertions)]
#[test]
fn internal_error_is_500() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    assert_eq!(
        svc.post("/test-hooks/fail-next-store-call", &json!({}))
            .status,
        200
    );
    let reply = svc.get("/pages");
    assert_eq!(reply.status, 500);
    assert_eq!(reply.body["code"], "io");
    // Only the next call fails.
    assert_eq!(svc.get("/pages").status, 200);
}

#[test]
fn failing_publish_logs_no_content() {
    const TITLE: &str = "Secret Title Nobody Logs";
    const DATA: &str = "secret-data-nobody-logs";
    let svc = Service::start();
    let reply = svc.post(
        "/pages",
        &json!({"id": "leaky-page", "page_type": "options", "title": TITLE,
                "data": {"summary": DATA, "questions": [{"id": DATA, "title": DATA}]},
                "session": SESSION, "folder": "/f", "records_dir": "/c"}),
    );
    assert_eq!(reply.status, 422);
    assert_eq!(reply.body["code"], "invalid_data");
    let reply = svc.post(
        "/pages",
        &json!({"id": "leaky-page", "page_type": "options", "title": TITLE,
                "data": {"summary": DATA, DATA: true},
                "session": SESSION, "folder": "/f", "records_dir": "/c"}),
    );
    assert_eq!(reply.status, 422);
    // A body the service can't parse at all.
    let reply = svc.request(
        "POST",
        "/pages",
        Some(&svc.token()),
        Some(&json!({"id": "leaky-page", "page_type": DATA, "title": TITLE})),
    );
    assert_eq!(reply.status, 422);
    assert!(!reply.body.to_string().contains(DATA));

    let log = svc.log();
    assert!(log.contains("leaky-page"), "{log}");
    assert!(log.contains("invalid_data"), "{log}");
    assert!(!log.contains(TITLE), "{log}");
    assert!(!log.contains("Secret"), "{log}");
    assert!(!log.contains(DATA), "{log}");
}

// ---- Health and test hooks ----

#[cfg(debug_assertions)]
#[test]
fn healthz_answers_while_store_is_busy() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let port = svc.info()["port"].as_u64().unwrap() as u16;
    let reply = svc.post("/test-hooks/hold-store", &json!({"ms": 3000}));
    assert_eq!(reply.status, 200);
    let socket = svc.socket();
    let token = svc.token();
    let blocked = std::thread::spawn(move || {
        let started = Instant::now();
        let reply = try_request(&socket, "GET", "/pages", Some(&token), None).unwrap();
        (reply.status, started.elapsed())
    });
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    assert_eq!(tcp_request(port, "GET", "/healthz").status, 200);
    assert_eq!(svc.get("/ping").status, 200);
    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(!blocked.is_finished(), "the store was not busy");
    let (status, waited) = blocked.join().unwrap();
    assert_eq!(status, 200);
    assert!(waited >= Duration::from_millis(2000), "{waited:?}");
}

/// A debug build has no test hooks unless `AGENT_OFFICE_TEST_HOOKS=1`.
#[cfg(debug_assertions)]
#[test]
fn test_hooks_need_the_variable() {
    let svc = Service::start();
    let reply = svc.post("/test-hooks/set-unattended", &json!({"on": true}));
    assert_eq!(reply.status, 404, "{}", reply.body);
}

#[cfg(not(debug_assertions))]
#[test]
fn test_hooks_are_off_in_release_builds() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let reply = svc.post("/test-hooks/hold-store", &json!({"ms": 5000}));
    assert_eq!(reply.status, 404);
    let reply = svc.post("/test-hooks/fail-next-store-call", &json!({}));
    assert_eq!(reply.status, 404);
    // Nothing turns the unattended setting on without the dialog.
    let reply = svc.post("/test-hooks/set-unattended", &json!({"on": true}));
    assert_eq!(reply.status, 404);
    let reply = svc.post("/test-hooks/open-run", &json!({"session": SESSION}));
    assert_eq!(reply.status, 404);
    let reply = svc.post("/test-hooks/close-run", &json!({"run": "r"}));
    assert_eq!(reply.status, 404);
    let started = Instant::now();
    assert_eq!(svc.get("/pages").status, 200);
    assert!(started.elapsed() < Duration::from_secs(1));
}

// ---- Version in status ----

#[test]
fn status_reports_running_version() {
    let svc = Service::start();
    let out = Command::new(env!("CARGO_BIN_EXE_agent-office"))
        .args(["service", "status"])
        .env("AGENT_OFFICE_HOME", &svc.home)
        .output()
        .unwrap();
    assert!(out.status.success());
    let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(reply["state"], "running");
    assert_eq!(reply["version"], agent_office::version::VERSION);
    assert_eq!(svc.get("/ping").body["version"], reply["version"]);
}

/// `agent-office service check --home <home>`: exit code, stdout, stderr.
fn service_check(home: &std::path::Path) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_agent-office"))
        .args(["service", "check", "--home"])
        .arg(home)
        .env_remove("AGENT_OFFICE_HOME")
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

// ---- service check ----

#[test]
fn service_check_migrates_empty_home() {
    let tmp = short_tmp();
    let home = tmp.path().join("h");
    let (code, stdout, stderr) = service_check(&home);
    assert_eq!(code, Some(0), "{stderr}");
    let reply: Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(
        reply,
        json!({
            "version": agent_office::version::VERSION,
            "schema": ao_core::db::SCHEMA_VERSION,
            "integrity": "ok",
        })
    );
    assert!(paths::db_path(&home).is_file());
}

#[test]
fn service_check_refuses_locked_home() {
    let tmp = short_tmp();
    let home = tmp.path().join("h");
    fs::create_dir_all(&home).unwrap();
    drop(ao_core::open(&paths::db_path(&home)).unwrap());
    // Back to a rollback journal: any open through `ao_core::open` flips
    // the file to WAL again and changes its bytes, so a touch is caught.
    rusqlite::Connection::open(paths::db_path(&home))
        .unwrap()
        .pragma_update(None, "journal_mode", "delete")
        .unwrap();
    let before = fs::read(paths::db_path(&home)).unwrap();
    let listing = |dir: &std::path::Path| {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    let _held = agent_office::service::lock::acquire(&paths::lock_path(&home)).unwrap();
    let names = listing(&home);

    let (code, stdout, stderr) = service_check(&home);
    assert_eq!(code, Some(1), "{stdout}");
    let reply: Value = serde_json::from_str(stderr.trim()).unwrap();
    assert_eq!(reply["code"], "already_running");
    assert_eq!(fs::read(paths::db_path(&home)).unwrap(), before);
    assert_eq!(listing(&home), names);
}

/// The host the database gives a row that names none, which is what the
/// sessions of earlier releases got, is the one a request that names none
/// stands for.
#[test]
fn default_id_is_the_migrations_default() {
    let tmp = short_tmp();
    let conn = ao_core::open(&tmp.path().join("agent-office.sqlite")).unwrap();
    let host: String = conn
        .query_row(
            "INSERT INTO sessions (id, folder, records_dir, first_seen_ms, last_seen_ms)
             VALUES ('s1', '/f', '/c', 1, 2) RETURNING host",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(host, agent_office::host::default_id().as_str());
}

#[test]
fn service_check_refuses_newer_schema() {
    let tmp = short_tmp();
    let home = tmp.path().join("h");
    fs::create_dir_all(&home).unwrap();
    drop(ao_core::open(&paths::db_path(&home)).unwrap());
    let conn = rusqlite::Connection::open(paths::db_path(&home)).unwrap();
    conn.pragma_update(None, "user_version", ao_core::db::SCHEMA_VERSION + 1)
        .unwrap();
    drop(conn);

    let (code, stdout, stderr) = service_check(&home);
    assert_eq!(code, Some(1), "{stdout}");
    assert!(stdout.is_empty(), "{stdout}");
    let reply: Value = serde_json::from_str(stderr.trim()).unwrap();
    assert_eq!(reply["code"], "io", "{stderr}");
    assert!(
        reply["detail"]
            .as_str()
            .unwrap()
            .contains("newer than this build"),
        "{stderr}"
    );
}

#[test]
fn service_check_refuses_relative_home() {
    let tmp = short_tmp();
    let out = Command::new(env!("CARGO_BIN_EXE_agent-office"))
        .args(["service", "check", "--home", "rel/home"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let reply: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert!(reply["detail"].as_str().unwrap().contains("absolute"));
    assert!(!tmp.path().join("rel").exists());
}

// ---- Updates ----

/// The release the update tests install.
const NEW: &str = "0.1.1-pre.2";
const FAKE_HOST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-claude.sh");

/// A feed folder holding a fake release of [`NEW`], and its server.
fn feed_with_release() -> (tempfile::TempDir, FeedServer, FakeRelease) {
    let feed = short_tmp();
    let release = fake_release(feed.path(), NEW, 0);
    let server = feed_server(feed.path());
    (feed, server, release)
}

/// `update_state`'s `last_install`, read from the database.
fn last_install(home: &std::path::Path) -> Option<Value> {
    let json: Option<String> = db(home)
        .query_row(
            "SELECT last_install_json FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    json.map(|j| serde_json::from_str(&j).unwrap())
}

fn installing(home: &std::path::Path) -> Option<String> {
    db(home)
        .query_row(
            "SELECT installing_json FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn agent_settings_route_refuses_mode() {
    let svc = Service::start();
    for body in [
        json!({"mode": "auto"}),
        json!({"channel": "stable", "mode": "off"}),
        json!({"channel": "sometimes"}),
    ] {
        let reply = svc.post("/updates/settings", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.body);
        assert_eq!(reply.body["code"], "invalid_data");
    }
    let stored = || -> (String, Option<String>) {
        db(&svc.home)
            .query_row(
                "SELECT mode, channel FROM update_setting WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    };
    assert_eq!(stored(), ("notify".to_owned(), None));

    // The channel alone is taken.
    let reply = svc.post("/updates/settings", &json!({"channel": "stable"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        reply.body,
        json!({"mode": "notify", "channel": "stable", "channel_picked": true})
    );
    assert_eq!(stored(), ("notify".to_owned(), Some("stable".to_owned())));
}

#[test]
fn update_check_route_answers_over_socket() {
    let (_feed, server, _release) = feed_with_release();
    let envs = update_envs(&server, &[]);
    let svc = Service::start_with(&env_refs(&envs));
    let reply = svc.post("/updates/check", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        reply.body,
        json!({
            "version": agent_office::version::VERSION,
            "latest": {
                "version": NEW,
                "url": agent_office::update::release_page(&format!("v{NEW}")),
            },
            "available": true,
            "mode": "notify",
            "channel": "prerelease",
            "last_error": null,
            "last_install": null,
            "plist_outdated": false,
        })
    );
    assert!(
        server
            .requests()
            .contains(&"/update-feed/prerelease.json".to_owned())
    );

    // The error and the last install are the stored ones.
    let reply = svc.post("/updates/install", &json!({}));
    assert_eq!(reply.status, 500, "{}", reply.body);
    assert_eq!(reply.body["code"], "swap_failed");
    server.missing("/update-feed/prerelease.json.minisig");
    let reply = svc.post("/updates/check", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        reply.body["last_error"]["code"], "bad_signature",
        "{}",
        reply.body
    );
    let last = &reply.body["last_install"];
    assert_eq!(last["outcome"], "swap_failed", "{}", reply.body);
    assert_eq!(last["to"], NEW);
    assert_eq!(last["from"], agent_office::version::VERSION);
    assert!(last["ms"].as_i64().unwrap() > 0);
}

// ---- The update mode ----

/// The `{mode, confirmed, dialog_open}` a mode request answers.
fn mode_reply(mode: &str, confirmed: bool, dialog_open: bool) -> Value {
    json!({"mode": mode, "confirmed": confirmed, "dialog_open": dialog_open})
}

/// The argv of a dialog showing the update message.
fn update_dialog() -> Vec<String> {
    use agent_office::service::dialog::{TITLE, UPDATE_MESSAGE, dialog_args};
    dialog_args(UPDATE_MESSAGE, TITLE)
}

/// Publishes a page and checks that the next event on `events` is its
/// `page_changed`, so no `update_changed` was sent before it.
fn no_update_event(svc: &Service, events: &mut Events, page: &str) {
    svc.publish(page, SESSION);
    let event = events.next().data["event"].clone();
    assert_eq!(event["type"], "page_changed", "{event}");
}

fn next_update_event(events: &mut Events) {
    assert_eq!(
        events.next().data["event"],
        json!({"type": "update_changed"})
    );
}

#[test]
fn agent_mode_route_sets_off_and_notify_without_dialog() {
    let dialog = FakeDialog::new();
    // Turn On, so a dialog shown in error would change the mode.
    dialog.answer("turn-on");
    let svc = dialog_service(&dialog, &[]);
    let mut events = svc.events();
    for mode in ["off", "notify"] {
        let reply = svc.post("/updates/mode", &json!({"mode": mode}));
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert_eq!(reply.body, mode_reply(mode, true, false));
        assert_eq!(update_setting(&svc.home).0, mode);
        next_update_event(&mut events);
    }
    // The mode it already has: no change, no event.
    let reply = svc.post("/updates/mode", &json!({"mode": "notify"}));
    assert_eq!(reply.body, mode_reply("notify", true, false));
    no_update_event(&svc, &mut events, "p");
    assert!(dialog.shown().is_empty(), "{:?}", dialog.shown());
}

#[test]
fn agent_mode_route_auto_needs_turn_on() {
    let dialog = FakeDialog::new();
    dialog.answer("turn-on");
    let svc = dialog_service(&dialog, &[]);
    let mut events = svc.events();
    let reply = svc.post("/updates/mode", &json!({"mode": "auto"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, mode_reply("auto", true, false));
    assert_eq!(dialog.shown(), vec![update_dialog()]);
    assert_eq!(update_setting(&svc.home), ("auto".to_owned(), None));
    next_update_event(&mut events);
    no_update_event(&svc, &mut events, "p");
}

#[test]
fn agent_mode_route_auto_declined_keeps_mode() {
    let dialog = FakeDialog::new();
    dialog.answer("cancel");
    let svc = dialog_service(&dialog, &[]);
    let mut events = svc.events();
    let reply = svc.post("/updates/mode", &json!({"mode": "auto"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, mode_reply("notify", false, false));
    assert_eq!(dialog.shown(), vec![update_dialog()]);
    assert_eq!(update_setting(&svc.home), ("notify".to_owned(), None));
    no_update_event(&svc, &mut events, "p");
}

/// Waits up to 10 s for the fake to have shown `count` dialogs.
fn wait_shown(dialog: &FakeDialog, count: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while dialog.shown().len() < count {
        assert!(Instant::now() < deadline, "the dialog never opened");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn agent_mode_route_reports_dialog_open() {
    let dialog = FakeDialog::new();
    dialog.answer("slow 2");
    let svc = dialog_service(&dialog, &[]);
    let first = {
        let (socket, token) = (svc.socket(), svc.token());
        std::thread::spawn(move || {
            try_request(
                &socket,
                "POST",
                "/updates/mode",
                Some(&token),
                Some(&json!({"mode": "auto"})),
            )
            .unwrap()
        })
    };
    wait_shown(&dialog, 1);
    let started = Instant::now();
    let second = svc.post("/updates/mode", &json!({"mode": "auto"}));
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(second.status, 200, "{}", second.body);
    assert_eq!(second.body, mode_reply("notify", false, true));

    let first = first.join().unwrap();
    assert_eq!(first.status, 200, "{}", first.body);
    assert_eq!(first.body, mode_reply("auto", true, false));
    // The fake ran once.
    assert_eq!(dialog.shown(), vec![update_dialog()]);
}

#[test]
fn mode_request_dropped_during_dialog_changes_nothing() {
    use std::io::Write;
    let dialog = FakeDialog::new();
    dialog.answer("slow 2");
    let svc = dialog_service(&dialog, &[]);
    let mut events = svc.events();
    let started = Instant::now();
    let mut stream = std::os::unix::net::UnixStream::connect(svc.socket()).unwrap();
    let body = json!({"mode": "auto"}).to_string();
    write!(
        stream,
        "POST /updates/mode HTTP/1.1\r\nHost: localhost\r\n{TOKEN_HEADER}: {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        svc.token(),
        body.len()
    )
    .unwrap();
    stream.flush().unwrap();
    wait_shown(&dialog, 1);
    std::thread::sleep(Duration::from_millis(500).saturating_sub(started.elapsed()));
    // The client goes away while the dialog is open.
    let _ = stream.shutdown(std::net::Shutdown::Both);
    drop(stream);

    // Past the fake's Turn On.
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(update_setting(&svc.home), ("notify".to_owned(), None));
    no_update_event(&svc, &mut events, "p");
    assert_eq!(dialog.shown().len(), 1);
}

#[test]
fn agent_mode_route_without_stand_in_declines() {
    // Test hooks on and no `AGENT_OFFICE_OSASCRIPT`: no program runs.
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let reply = svc.post("/updates/mode", &json!({"mode": "auto"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, mode_reply("notify", false, false));
    assert_eq!(update_setting(&svc.home), ("notify".to_owned(), None));
}

#[test]
fn agent_mode_route_auto_when_auto_shows_no_dialog() {
    let dialog = FakeDialog::new();
    dialog.answer("turn-on");
    let svc = dialog_service(&dialog, &[]);
    let reply = svc.post("/updates/mode", &json!({"mode": "auto"}));
    assert_eq!(reply.body, mode_reply("auto", true, false));
    assert_eq!(dialog.shown().len(), 1);

    let mut events = svc.events();
    dialog.answer("cancel");
    let reply = svc.post("/updates/mode", &json!({"mode": "auto"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, mode_reply("auto", true, false));
    assert_eq!(dialog.shown().len(), 1, "a second dialog was shown");
    assert_eq!(update_setting(&svc.home).0, "auto");
    no_update_event(&svc, &mut events, "p");
}

#[test]
fn agent_mode_route_rejects_bad_body() {
    let dialog = FakeDialog::new();
    dialog.answer("turn-on");
    let svc = dialog_service(&dialog, &[]);
    for body in [
        json!({"mode": "sometimes"}),
        json!({"mode": "auto", "channel": "stable"}),
        json!({"channel": "stable"}),
        json!({}),
        json!("auto"),
        json!(["auto"]),
        json!([{"mode": "auto"}]),
    ] {
        let reply = svc.post("/updates/mode", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.body);
        assert_eq!(reply.body["code"], "invalid_data", "{body}");
    }
    // Bytes after the object are refused too.
    for raw in [&br#"{"mode":"auto"}x"#[..], br#"{"mode":"auto"} {}"#] {
        let stream = std::os::unix::net::UnixStream::connect(svc.socket()).unwrap();
        let token = svc.token();
        let (status, body) = http(
            stream,
            "POST",
            "/updates/mode",
            &[(TOKEN_HEADER, token.as_str())],
            Some(raw),
        )
        .unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 422, "{body}");
        assert_eq!(
            body,
            json!({"code": "invalid_data", "detail": "invalid_data: body"})
        );
    }
    assert!(dialog.shown().is_empty(), "{:?}", dialog.shown());
    assert_eq!(update_setting(&svc.home), ("notify".to_owned(), None));
}

#[test]
fn agent_install_route_refuses_bad_to() {
    let (_feed, server, _release) = feed_with_release();
    let envs = update_envs(&server, &[]);
    let svc = Service::start_with(&env_refs(&envs));
    let long = format!("1.0.0-{}", "a".repeat(60));
    for to in [json!("not-a-version"), json!(""), json!(long), json!(3)] {
        let reply = svc.post("/updates/install", &json!({ "to": to }));
        assert_eq!(reply.status, 422, "{to}: {}", reply.body);
        assert_eq!(
            reply.body,
            json!({"code": "invalid_data", "detail": "invalid_data: to"}),
            "{to}"
        );
    }
    // Refused before the lock: nothing fetched, nothing recorded.
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    assert!(!svc.home.join("update.lock").exists());
    assert_eq!(last_install(&svc.home), None);
}

#[test]
fn trailing_bytes_after_body_are_invalid_data() {
    // A route from before self-update refuses bytes after the object too.
    let svc = Service::start();
    svc.publish("p", SESSION);
    for raw in [&b"{}x"[..], b"{} {}", b"[]"] {
        let stream = std::os::unix::net::UnixStream::connect(svc.socket()).unwrap();
        let token = svc.token();
        let (status, body) = http(
            stream,
            "PATCH",
            "/pages/p/state?if_revision=0",
            &[(TOKEN_HEADER, token.as_str())],
            Some(raw),
        )
        .unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 422, "{}: {body}", String::from_utf8_lossy(raw));
        assert_eq!(
            body,
            json!({"code": "invalid_data", "detail": "invalid_data: body"})
        );
    }
}

#[test]
fn installing_cleared_at_start() {
    let mut svc = Service::start();
    svc.stop();
    db(&svc.home)
        .execute(
            "UPDATE update_state SET installing_json = ?1 WHERE id = 1",
            [r#"{"to":"0.2.0","started_ms":1}"#],
        )
        .unwrap();
    svc.launch();
    // Cleared before the first request (the readiness ping) was served.
    assert_eq!(installing(&svc.home), None);
    let cookie = svc.pair_browser();
    let reply = svc.browser("GET", "/api/updates", Some(&cookie), &Value::Null);
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["installing"], Value::Null);
    // Nothing else was recorded.
    assert_eq!(last_install(&svc.home), None);
}

/// Writes `<home>/update-state.json` with `text`.
fn write_state_file(svc: &Service, text: &str) {
    fs::create_dir_all(&svc.home).unwrap();
    fs::write(svc.home.join("update-state.json"), text).unwrap();
}

#[test]
fn restart_records_outcome_once() {
    let mut svc = Service::new(&[]);
    let version = agent_office::version::VERSION;
    write_state_file(
        &svc,
        &json!({"from": "0.1.0", "to": version, "started_ms": 5, "auto": false}).to_string(),
    );
    svc.launch();
    assert!(!svc.home.join("update-state.json").exists());
    let recorded = last_install(&svc.home).expect("an outcome");
    assert_eq!(recorded["from"], "0.1.0");
    assert_eq!(recorded["to"], version);
    assert_eq!(recorded["outcome"], "installed");
    assert_eq!(installing(&svc.home), None);

    // A second start records nothing more.
    svc.restart();
    assert_eq!(last_install(&svc.home), Some(recorded));
}

#[test]
fn restart_records_not_applied_for_other_version() {
    let mut svc = Service::new(&[]);
    write_state_file(
        &svc,
        &json!({"from": "0.1.0", "to": "9.9.9", "started_ms": 5, "auto": true}).to_string(),
    );
    svc.launch();
    assert!(!svc.home.join("update-state.json").exists());
    let recorded = last_install(&svc.home).expect("an outcome");
    assert_eq!(recorded["to"], "9.9.9");
    assert_eq!(recorded["outcome"], "not_applied");
}

#[test]
fn restart_ignores_garbled_state_file() {
    let mut svc = Service::new(&[]);
    write_state_file(&svc, "{not json");
    svc.launch();
    assert!(!svc.home.join("update-state.json").exists());
    assert_eq!(last_install(&svc.home), None);
    assert_eq!(svc.get("/ping").status, 200);
    svc.publish("p", SESSION);
}

#[test]
fn swap_uses_launchctl_stand_in() {
    let (_feed, server, release) = feed_with_release();
    let logs = short_tmp();
    let log = logs.path().join("launchctl.log");
    let envs = update_envs(
        &server,
        &[
            ("AGENT_OFFICE_TEST_LAUNCHCTL", FAKE_LAUNCHCTL),
            ("AO_FAKE_LAUNCHCTL_LOG", log.to_str().unwrap()),
        ],
    );
    let mut svc = Service::start_with(&env_refs(&envs));
    let reply = svc.post("/updates/install", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(reply.body, json!({"restarting": NEW}));
    let status = svc.wait_exit(Duration::from_secs(15));
    assert_eq!(status.code(), Some(75), "{}", svc.log());

    // The app went into the test user's applications folder, never the
    // real one, and was registered through the stand-in.
    let installed = common::installed_binary(&svc.home);
    let app = installed.ancestors().nth(3).unwrap().to_owned();
    assert_eq!(
        app,
        common::user_home(&svc.home).join("Applications/Agent Office.app")
    );
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!("lsregister -f {}\n", app.display())
    );
    assert_eq!(
        fs::read_to_string(app.join("Contents/Info.plist")).unwrap(),
        "fake app\n"
    );
    let binary = fs::read_to_string(&installed).unwrap();
    assert!(
        binary.contains(&format!("fake agent-office {NEW}")),
        "{binary}"
    );
    assert_eq!(mode(&installed), 0o755);
    // The old one the swap left at the release's path is gone.
    assert!(
        !svc.home
            .join(format!(
                "updates/{NEW}/release/agent-office-{NEW}/Agent Office.app"
            ))
            .exists()
    );
    let state: Value =
        serde_json::from_slice(&fs::read(svc.home.join("update-state.json")).unwrap()).unwrap();
    assert_eq!(state["to"], NEW);
    assert_eq!(state["from"], agent_office::version::VERSION);
    assert_eq!(state["auto"], false);
    assert!(release.size > 0);

    // With test hooks on and no stand-in, the swap stops before replacing
    // anything, and runs neither real tool.
    let envs = update_envs(&server, &[]);
    let svc = Service::start_with(&env_refs(&envs));
    let installed = common::installed_binary(&svc.home);
    fs::create_dir_all(installed.parent().unwrap()).unwrap();
    fs::write(&installed, "installed before").unwrap();
    let reply = svc.post("/updates/install", &json!({}));
    assert_eq!(reply.status, 500, "{}", reply.body);
    assert_eq!(reply.body["code"], "swap_failed");
    assert_eq!(fs::read_to_string(&installed).unwrap(), "installed before");
    assert!(!installed.with_file_name("Agent Office").exists());
    assert!(!svc.home.join("update-state.json").exists());
    assert_eq!(last_install(&svc.home).unwrap()["outcome"], "swap_failed");
    assert_eq!(installing(&svc.home), None);
    // It keeps serving.
    assert_eq!(svc.get("/ping").status, 200);
}

/// A service (not started) on a home whose host integration carries
/// another version, with `PATH` set to a folder holding only the fake host
/// program, then `/usr/bin:/bin`, so the real one can't run, and `HOME` set
/// to an empty folder. With `installed_copy`, the service runs from a copy
/// of the built binary as the installed app's `agent-office` in that
/// folder's `Applications`. Returns the folder where the fake records what
/// it was asked, and the folder holding it all.
fn integration_home(installed_copy: bool) -> (Service, PathBuf, tempfile::TempDir) {
    let outside = short_tmp();
    let fake_bin = outside.path().join("fakebin");
    fs::create_dir_all(&fake_bin).unwrap();
    fs::copy(FAKE_HOST, fake_bin.join("claude")).unwrap();
    fs::set_permissions(fake_bin.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();
    let fake_dir = outside.path().join("fake");
    fs::create_dir_all(&fake_dir).unwrap();
    let user = outside.path().join("user");
    fs::create_dir_all(&user).unwrap();
    let path = format!("{}:/usr/bin:/bin", fake_bin.display());
    let mut svc = Service::new(&[
        ("PATH", path.as_str()),
        ("HOME", user.to_str().unwrap()),
        ("AO_FAKE_DIR", fake_dir.to_str().unwrap()),
    ]);
    let manifest = svc.home.join("claude-plugin/plugin/.claude-plugin");
    fs::create_dir_all(&manifest).unwrap();
    fs::write(manifest.join("plugin.json"), OLD_PLUGIN).unwrap();
    if installed_copy {
        let binary = user.join("Applications/Agent Office.app/Contents/MacOS/agent-office");
        fs::create_dir_all(binary.parent().unwrap()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_agent-office"), &binary).unwrap();
        svc = svc.with_program(binary);
    }
    (svc, fake_dir, outside)
}

const OLD_PLUGIN: &str = r#"{"name": "agent-office", "version": "0.0.1-old"}"#;

fn plugin_json(home: &std::path::Path) -> String {
    fs::read_to_string(home.join("claude-plugin/plugin/.claude-plugin/plugin.json")).unwrap()
}

/// What the fake host program recorded: one `<step>.argv` file per call.
fn fake_host_calls(fake_dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(fake_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".argv"))
        .collect();
    names.sort();
    names
        .iter()
        .map(|n| {
            fs::read_to_string(fake_dir.join(n))
                .unwrap()
                .lines()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn start_rewrites_plugin_when_version_differs() {
    let (mut svc, fake_dir, _outside) = integration_home(true);
    let started = Instant::now();
    svc.launch();
    // Serving didn't wait for the integration.
    assert!(started.elapsed() < Duration::from_secs(20));
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let manifest: Value = serde_json::from_str(&plugin_json(&svc.home)).unwrap();
        let calls = fake_host_calls(&fake_dir);
        if manifest["version"] == agent_office::version::VERSION && calls.len() == 2 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the integration wasn't brought to version: {manifest} {calls:?}\n{}",
            svc.log()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut calls = fake_host_calls(&fake_dir);
    calls.sort();
    assert_eq!(
        calls,
        [
            "plugin marketplace update agent-office",
            "plugin update agent-office@agent-office --scope user",
        ]
    );
}

/// The first start after an update from a version without Codex's plugins.
#[test]
fn start_writes_missing_codex_plugins() {
    let (mut svc, fake_dir, _outside) = integration_home(true);
    let current = json!({"name": "agent-office", "version": agent_office::version::VERSION});
    let claude = svc
        .home
        .join("claude-plugin/plugin/.claude-plugin/plugin.json");
    fs::write(&claude, current.to_string()).unwrap();
    svc.launch();
    let manifest = svc
        .home
        .join("codex-plugins/agent-office/.codex-plugin/plugin.json");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !manifest.is_file() {
        assert!(Instant::now() < deadline, "not written\n{}", svc.log());
        std::thread::sleep(Duration::from_millis(50));
    }
    let written: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(written["version"], agent_office::version::VERSION);
    assert!(
        svc.home
            .join("codex-plugins/agent-office-hooks/hooks/hooks.json")
            .is_file()
    );
    // Long enough for a write or a refresh of the other one to show.
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(plugin_json(&svc.home), current.to_string());
    assert!(fake_host_calls(&fake_dir).is_empty());
}

#[test]
fn start_leaves_integration_alone_outside_home_bin() {
    // The same home and PATH, with the built binary run from the build
    // folder.
    let (mut svc, fake_dir, _outside) = integration_home(false);
    svc.launch();
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(plugin_json(&svc.home), OLD_PLUGIN);
    assert!(!svc.home.join("codex-plugins").exists());
    assert!(fake_host_calls(&fake_dir).is_empty());
    assert_eq!(fs::read_dir(&fake_dir).unwrap().count(), 0, "the fake ran");
}

#[test]
fn auto_install_skips_dev_build() {
    // Every test service is a dev build.
    assert!(agent_office::update::dev_build());
    let (_feed, server, release) = feed_with_release();
    let notices = short_tmp();
    let record = notices.path().join("posts");
    let fake_notifier = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake-notifier.sh"
    );
    let envs = update_envs(
        &server,
        &[
            ("AGENT_OFFICE_UPDATE_FIRST_CHECK_MS", "100"),
            ("AGENT_OFFICE_UPDATE_RELOOK_MS", "100"),
            ("AGENT_OFFICE_NOTIFIER", fake_notifier),
            ("AO_NOTIFY_LOG", record.to_str().unwrap()),
        ],
    );
    let mut svc = Service::new(&env_refs(&envs));
    fs::create_dir_all(&svc.home).unwrap();
    db(&svc.home)
        .execute("UPDATE update_setting SET mode = 'auto' WHERE id = 1", [])
        .unwrap();
    svc.launch();

    let posts = || -> Vec<Value> {
        fs::read_to_string(&record)
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    };
    let deadline = Instant::now() + Duration::from_secs(15);
    while posts().is_empty() {
        assert!(Instant::now() < deadline, "no notice\n{}", svc.log());
        std::thread::sleep(Duration::from_millis(50));
    }
    // Many re-looks later, nothing was downloaded or installed.
    std::thread::sleep(Duration::from_millis(1000));
    let asset = release.archive.file_name().unwrap().to_str().unwrap();
    let requests = server.requests();
    assert!(
        requests.iter().any(|p| p == "/update-feed/prerelease.json"),
        "{requests:?}"
    );
    assert!(!requests.iter().any(|p| p.ends_with(asset)), "{requests:?}");
    assert_eq!(
        posts(),
        [json!([
            "post-update",
            "Update available",
            format!("Agent Office {NEW} is out. Run agent-office update to install it.")
        ])]
    );
    assert_eq!(last_install(&svc.home), None);
    assert_eq!(update_setting(&svc.home).0, "auto");
    assert_eq!(svc.get("/ping").status, 200);
}

// ---- The start guard ----
//
// Each failing start runs this test build as the "new" version: the test
// user's applications folder (under the temp `HOME`, as `Targets` reads it)
// holds a test app whose `agent-office` is a link to the build, the home
// holds a kept previous app whose `agent-office` is a recording script, and
// `update-state.json` names this build as `to`. `launchctl` and `lsregister`
// are the fake, and the notifier the fake helper.

const SCHEMA: u32 = ao_core::db::SCHEMA_VERSION;
const FAKE_NOTIFIER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-notifier.sh"
);
const GUARD_WAIT: Duration = Duration::from_secs(30);

/// A home set up for a guarded start.
struct GuardRig {
    svc: Service,
    logs: tempfile::TempDir,
    envs: Vec<(String, String)>,
}

impl GuardRig {
    /// An installed test app, a kept previous app, an up-to-date database
    /// and a state file naming this build as `to` with `from_schema` and
    /// `starts`.
    fn new(from_schema: Option<u32>, starts: u32) -> Self {
        let rig = Self::bare();
        rig.database();
        rig.test_app();
        rig.previous_app();
        rig.state_file(&json!({
            "from": "0.1.0",
            "to": agent_office::version::VERSION,
            "started_ms": 5,
            "auto": false,
            "from_schema": from_schema,
            "starts": starts,
        }));
        rig
    }

    /// A home with nothing in it yet.
    fn bare() -> Self {
        let logs = short_tmp();
        let path = |name: &str| logs.path().join(name).to_str().unwrap().to_owned();
        let envs = vec![
            ("AGENT_OFFICE_TEST_HOOKS".to_owned(), "1".to_owned()),
            (
                "AGENT_OFFICE_TEST_LAUNCHCTL".to_owned(),
                FAKE_LAUNCHCTL.to_owned(),
            ),
            ("AO_FAKE_LAUNCHCTL_LOG".to_owned(), path("launchctl.log")),
            ("AGENT_OFFICE_NOTIFIER".to_owned(), FAKE_NOTIFIER.to_owned()),
            ("AO_NOTIFY_LOG".to_owned(), path("posts")),
        ];
        let svc = Service::new(&env_refs(&envs));
        Self { svc, logs, envs }
    }

    fn home(&self) -> &std::path::Path {
        &self.svc.home
    }

    fn user(&self) -> PathBuf {
        user_home(self.home())
    }

    /// `~/Applications/Agent Office.app` under the test user.
    fn installed_app(&self) -> PathBuf {
        self.user().join("Applications/Agent Office.app")
    }

    /// `<home>/updates/previous/Agent Office.app`.
    fn kept_app(&self) -> PathBuf {
        self.home().join("updates/previous/Agent Office.app")
    }

    fn database(&self) {
        fs::create_dir_all(self.home()).unwrap();
        fs::set_permissions(self.home(), fs::Permissions::from_mode(0o700)).unwrap();
        drop(db(self.home()));
    }

    /// The installed app: `Info.plist` reads `new app`, and its
    /// `agent-office` links to this build.
    fn test_app(&self) {
        let app = self.installed_app();
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/Info.plist"), "new app\n").unwrap();
        std::os::unix::fs::symlink(
            env!("CARGO_BIN_EXE_agent-office"),
            app.join("Contents/MacOS/agent-office"),
        )
        .unwrap();
    }

    /// The kept app: `Info.plist` reads `previous app`, and its
    /// `agent-office` appends its argv to `previous.log` in the logs.
    fn previous_app(&self) {
        let app = self.kept_app();
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/Info.plist"), "previous app\n").unwrap();
        let script = app.join("Contents/MacOS/agent-office");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\n",
                self.logs.path().join("previous.log").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn state_file(&self, state: &Value) {
        fs::create_dir_all(self.home()).unwrap();
        fs::write(self.home().join("update-state.json"), state.to_string()).unwrap();
    }

    /// The state file as it is now; `Null` when it is gone.
    fn state(&self) -> Value {
        fs::read(self.home().join("update-state.json"))
            .map(|b| serde_json::from_slice(&b).unwrap())
            .unwrap_or(Value::Null)
    }

    /// The installed app's `Info.plist`; empty when there is none.
    fn installed_info(&self) -> String {
        fs::read_to_string(self.installed_app().join("Contents/Info.plist")).unwrap_or_default()
    }

    /// The update notices posted, as `[title, body]`.
    fn notices(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.logs.path().join("posts"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str::<Vec<String>>(l).unwrap())
            .filter(|p| p[0] == "post-update")
            .map(|p| p[1..].to_vec())
            .collect()
    }

    fn launchctl_calls(&self) -> Vec<String> {
        fs::read_to_string(self.logs.path().join("launchctl.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Spawns this build on the home with the rig's variables and `more`.
    fn spawn(&self, more: &[(&str, &str)]) -> ServiceProcess {
        let mut envs = self.envs.clone();
        envs.extend(more.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
        spawn_service_from(
            std::path::Path::new(env!("CARGO_BIN_EXE_agent-office")),
            self.home(),
            &self.svc.tmp().join("service.log"),
            &envs,
        )
    }

    /// One start with `AGENT_OFFICE_TEST_FAIL_START=fail` (none when
    /// `None`) and `more`, to its exit; the exit code.
    fn start_once(&self, fail: Option<&str>, more: &[(&str, &str)]) -> Option<i32> {
        let mut vars = more.to_vec();
        if let Some(fail) = fail {
            vars.push(("AGENT_OFFICE_TEST_FAIL_START", fail));
        }
        let mut child = self.spawn(&vars);
        wait_exit(&mut child, GUARD_WAIT).code()
    }

    /// The service's log.
    fn log(&self) -> String {
        self.svc.log()
    }

    /// Waits until the state file's `starts` is `n`.
    fn wait_starts(&self, n: u64) {
        let deadline = Instant::now() + GUARD_WAIT;
        while self.state()["starts"].as_u64() != Some(n) {
            assert!(Instant::now() < deadline, "starts never reached {n}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Holds the database so no other connection can read or write it,
    /// until the connection is dropped.
    fn hold_database(&self) -> rusqlite::Connection {
        let conn = rusqlite::Connection::open(paths::db_path(self.home())).unwrap();
        conn.pragma_update(None, "locking_mode", "EXCLUSIVE")
            .unwrap();
        conn.execute_batch("BEGIN EXCLUSIVE").unwrap();
        conn
    }

    /// Asserts nothing was counted, put back or recorded: `starts` is
    /// `starts`, the test app is still installed, and the kept app still
    /// kept.
    fn assert_untouched(&self, starts: u64, why: &str) {
        let state = self.state();
        assert_eq!(state["starts"].as_u64(), Some(starts), "{why}: {state}");
        assert_eq!(state["reverted"], Value::Null, "{why}: {state}");
        assert_eq!(state["start_failed"], Value::Null, "{why}: {state}");
        assert_eq!(self.installed_info(), "new app\n", "{why}");
        assert!(self.kept_app().is_dir(), "{why}");
    }

    /// Asserts the previous app was put back: it is installed, nothing is
    /// left in the home, the failed app is gone, it was registered through
    /// the fake, and `reverted` is in the state file.
    fn assert_put_back(&self, why: &str) {
        assert_eq!(self.installed_info(), "previous app\n", "{why}");
        assert!(
            !self.home().join("updates/previous").exists(),
            "{why}: the failed app or the kept copy was left"
        );
        let apps = fs::read_dir(self.user().join("Applications"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(apps, ["Agent Office.app"], "{why}");
        assert!(
            self.launchctl_calls()
                .contains(&format!("lsregister -f {}", self.installed_app().display())),
            "{why}: {:?}",
            self.launchctl_calls()
        );
        let state = self.state();
        assert!(state["reverted"]["reason"].is_string(), "{why}: {state}");
        assert_eq!(state["start_failed"], Value::Null, "{why}: {state}");
    }
}

/// `run-open`, a run left open in the database: a start that opens the
/// store closes it.
fn leave_run_open(home: &std::path::Path) {
    db(home)
        .execute_batch(
            "INSERT INTO runs (id, session_id, started_ms) VALUES ('run-open', 'session-a', 1);",
        )
        .unwrap();
}

fn run_still_open(home: &std::path::Path) -> bool {
    db(home)
        .query_row(
            "SELECT ended_ms IS NULL FROM runs WHERE id = 'run-open'",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn third_unserved_start_reverts() {
    // Two starts already died before serving: the third puts the previous
    // app back before opening the store.
    let rig = GuardRig::new(Some(SCHEMA), 2);
    leave_run_open(rig.home());
    assert_eq!(rig.start_once(None, &[]), Some(75), "{}", rig.log());
    rig.assert_put_back("third start");
    assert_eq!(rig.state()["starts"], 3);
    assert!(run_still_open(rig.home()), "the store was opened");

    // With the schema moved, the revert is refused and the store opens as
    // usual: this start serves.
    let rig = GuardRig::new(Some(SCHEMA - 1), 2);
    leave_run_open(rig.home());
    let _child = rig.spawn(&[]);
    wait_until_serving(&rig);
    assert!(!run_still_open(rig.home()));
    assert_eq!(rig.installed_info(), "new app\n");
    assert_eq!(last_install(rig.home()).unwrap()["outcome"], "installed");
}

/// Waits until the service on the rig's home answers `/ping`.
fn wait_until_serving(rig: &GuardRig) {
    let deadline = Instant::now() + GUARD_WAIT;
    loop {
        if let Ok(token) = fs::read_to_string(paths::token_path(rig.home()))
            && let Ok(reply) = try_request(
                &paths::socket_path(rig.home()).unwrap(),
                "GET",
                "/ping",
                Some(token.trim()),
                None,
            )
            && reply.status == 200
        {
            return;
        }
        assert!(Instant::now() < deadline, "never served: {}", rig.log());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn guard_not_armed_without_previous_or_schema() {
    // No `from_schema`.
    let rig = GuardRig::new(None, 0);
    assert_eq!(rig.start_once(Some("before_open"), &[]), Some(1));
    rig.assert_untouched(0, "no from_schema");

    // No kept copy.
    let rig = GuardRig::new(Some(SCHEMA), 0);
    fs::remove_dir_all(rig.home().join("updates/previous")).unwrap();
    assert_eq!(rig.start_once(Some("before_open"), &[]), Some(1));
    let state = rig.state();
    assert_eq!(state["starts"], 0, "{state}");
    assert_eq!(state["reverted"], Value::Null);
    assert_eq!(rig.installed_info(), "new app\n");

    // Another version named as `to`.
    let rig = GuardRig::new(Some(SCHEMA), 0);
    let mut state = rig.state();
    state["to"] = json!("9.9.9");
    rig.state_file(&state);
    assert_eq!(rig.start_once(Some("before_open"), &[]), Some(1));
    rig.assert_untouched(0, "another version");
    assert!(rig.notices().is_empty());
}

#[test]
fn lock_clash_and_port_bind_never_count() {
    let rig = GuardRig::new(Some(SCHEMA), 0);

    // Another service holds the lock.
    let held = agent_office::service::lock::acquire(&paths::lock_path(rig.home())).unwrap();
    assert_eq!(rig.start_once(Some("before_open"), &[]), Some(1));
    assert!(rig.log().contains("already_running"), "{}", rig.log());
    rig.assert_untouched(0, "lock clash");
    drop(held);

    // The port is taken.
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    assert_eq!(
        rig.start_once(Some("before_open"), &[("AGENT_OFFICE_PORT", &port)]),
        Some(1)
    );
    rig.assert_untouched(0, "port bind");
    drop(taken);

    // Stopped by SIGTERM while the store waits on a held database.
    stop_before_serving(&rig, libc::SIGTERM);
    rig.assert_untouched(0, "SIGTERM before serving");
}

/// Starts the build while the database is held, waits until it has
/// counted its start, sends `signal`, and expects exit 0.
fn stop_before_serving(rig: &GuardRig, signal: i32) {
    let before = rig.state()["starts"].as_u64().unwrap();
    let hold = rig.hold_database();
    let mut child = rig.spawn(&[]);
    rig.wait_starts(before + 1);
    // SAFETY: kill has no memory preconditions; the pid is our child.
    unsafe {
        libc::kill(i32::try_from(child.id()).unwrap(), signal);
    }
    let status = wait_exit(&mut child, GUARD_WAIT);
    drop(hold);
    assert_eq!(status.code(), Some(0), "{}", rig.log());
}

#[test]
fn unarmed_start_error_never_reverts() {
    let rig = GuardRig::new(Some(SCHEMA), 0);
    // Its config: a reserved port.
    assert_eq!(
        rig.start_once(Some("before_open"), &[("AGENT_OFFICE_PORT", "4700")]),
        Some(1)
    );
    rig.assert_untouched(0, "config");

    // Its socket: the path is taken by a file.
    let socket = paths::socket_path(rig.home()).unwrap();
    fs::write(&socket, "not a socket").unwrap();
    assert_eq!(rig.start_once(Some("panic"), &[]), Some(1));
    rig.assert_untouched(0, "socket");
    fs::remove_file(&socket).unwrap();

    // The lock.
    let held = agent_office::service::lock::acquire(&paths::lock_path(rig.home())).unwrap();
    assert_eq!(rig.start_once(Some("panic"), &[]), Some(1));
    rig.assert_untouched(0, "lock");
    drop(held);
    assert!(rig.notices().is_empty());
    assert!(rig.launchctl_calls().is_empty());
}

#[test]
fn failed_open_puts_previous_back() {
    for fail in ["before_open", "panic"] {
        let rig = GuardRig::new(Some(SCHEMA), 0);
        assert_eq!(rig.start_once(Some(fail), &[]), Some(75), "{}", rig.log());
        rig.assert_put_back(fail);
        assert_eq!(rig.state()["starts"], 1);
        // The old build posts the notice when it starts; this one posts
        // none.
        assert!(rig.notices().is_empty(), "{fail}");
    }
}

#[test]
fn revert_failure_reports_once() {
    let rig = GuardRig::new(Some(SCHEMA), 0);
    let apps = rig.user().join("Applications");
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o555)).unwrap();
    let first = rig.start_once(Some("before_open"), &[]);
    let second = rig.start_once(Some("before_open"), &[]);
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(first, Some(1), "{}", rig.log());
    assert_eq!(second, Some(1), "{}", rig.log());

    let state = rig.state();
    assert_eq!(state["reverted"], Value::Null, "{state}");
    assert_eq!(state["start_failed"]["reason"], "revert_failed", "{state}");
    assert_eq!(state["start_failed"]["notified"], true, "{state}");
    assert_eq!(rig.installed_info(), "new app\n");
    let version = agent_office::version::VERSION;
    assert_eq!(
        rig.notices(),
        [vec![
            "Update couldn't start".to_owned(),
            format!(
                "Update to {version} couldn't start and can't be undone automatically. Run agent-office service install from a working release."
            ),
        ]]
    );
}

#[test]
fn busy_schema_read_decides_next_start() {
    let rig = GuardRig::new(Some(SCHEMA), 0);
    // The store can't open and the schema can't be read: nothing is put
    // back or recorded.
    let hold = rig.hold_database();
    let code = rig.start_once(None, &[]);
    drop(hold);
    assert_eq!(code, Some(1), "{}", rig.log());
    rig.assert_untouched(1, "busy");
    assert!(rig.notices().is_empty());

    // The next start decides again.
    assert_eq!(rig.start_once(Some("before_open"), &[]), Some(75));
    rig.assert_put_back("next start");
}

#[test]
fn signal_stop_before_serving_takes_count_back() {
    let rig = GuardRig::new(Some(SCHEMA), 1);
    for signal in [libc::SIGINT, libc::SIGTERM] {
        stop_before_serving(&rig, signal);
        rig.assert_untouched(1, "signal");
    }
}

#[test]
fn old_build_records_not_applied_after_revert() {
    let rig = GuardRig::bare();
    rig.database();
    let version = agent_office::version::VERSION;
    rig.state_file(&json!({
        "from": version,
        "to": "9.9.9",
        "started_ms": 5,
        "auto": false,
        "from_schema": SCHEMA,
        "starts": 1,
        "reverted": {"reason": "io"},
    }));
    let _child = rig.spawn(&[]);
    wait_until_serving(&rig);
    let recorded = last_install(rig.home()).expect("an outcome");
    assert_eq!(recorded["to"], "9.9.9");
    assert_eq!(recorded["outcome"], "not_applied");
    assert_eq!(rig.state(), Value::Null);
    let skipped: String = db(rig.home())
        .query_row(
            "SELECT skipped_json FROM update_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&skipped).unwrap(),
        json!(["9.9.9"])
    );
}

#[test]
fn moved_schema_reports_once_and_keeps_restarting() {
    // The state file says the old build ran an older schema than the one
    // this build migrates to, so the database has moved.
    let rig = GuardRig::new(Some(SCHEMA - 1), 0);
    for start in 1..=3 {
        assert_eq!(
            rig.start_once(Some("after_migrate"), &[]),
            Some(1),
            "start {start}: {}",
            rig.log()
        );
    }
    // Each start tried the store again.
    assert_eq!(
        rig.log().matches("failing the start on purpose").count(),
        3,
        "{}",
        rig.log()
    );
    let state = rig.state();
    assert_eq!(state["starts"], 3, "{state}");
    assert_eq!(state["reverted"], Value::Null, "{state}");
    assert_eq!(state["start_failed"]["schema"], SCHEMA, "{state}");
    assert!(state["start_failed"]["reason"].is_string(), "{state}");
    assert_eq!(state["start_failed"]["notified"], true, "{state}");
    assert_eq!(rig.installed_info(), "new app\n");
    assert!(rig.kept_app().is_dir());
    let version = agent_office::version::VERSION;
    assert_eq!(
        rig.notices(),
        [vec![
            "Update couldn't start".to_owned(),
            format!(
                "Update to {version} couldn't start and can't be undone automatically. Run agent-office service install from a working release."
            ),
        ]]
    );
}

/// The one "Update couldn't start" notice, for this build.
fn couldnt_start_notice() -> Vec<String> {
    let version = agent_office::version::VERSION;
    vec![
        "Update couldn't start".to_owned(),
        format!(
            "Update to {version} couldn't start and can't be undone automatically. Run agent-office service install from a working release."
        ),
    ]
}

#[test]
fn unserved_starts_with_moved_schema_report_once() {
    // Two starts died without an error (an abort or a kill) after moving
    // the schema: the 3rd and 4th record it once, then open the store.
    let rig = GuardRig::new(Some(SCHEMA - 1), 2);
    leave_run_open(rig.home());
    for start in 3..=4 {
        if start > 3 {
            db(rig.home())
                .execute_batch("UPDATE runs SET ended_ms = NULL WHERE id = 'run-open';")
                .unwrap();
        }
        assert_eq!(
            rig.start_once(Some("after_migrate"), &[]),
            Some(1),
            "start {start}: {}",
            rig.log()
        );
        assert!(
            !run_still_open(rig.home()),
            "start {start}: the store never opened"
        );
    }
    let state = rig.state();
    assert_eq!(state["starts"], 4, "{state}");
    assert_eq!(state["reverted"], Value::Null, "{state}");
    assert_eq!(
        state["start_failed"]["reason"], "unserved_starts",
        "{state}"
    );
    assert_eq!(state["start_failed"]["schema"], SCHEMA, "{state}");
    assert_eq!(state["start_failed"]["notified"], true, "{state}");
    assert_eq!(rig.installed_info(), "new app\n");
    assert_eq!(rig.notices(), [couldnt_start_notice()]);
}

#[test]
fn unserved_starts_open_store_when_start_failed_set() {
    let rig = GuardRig::new(Some(SCHEMA), 2);
    let mut state = rig.state();
    state["start_failed"] = json!({"reason": "revert_failed", "schema": SCHEMA, "notified": true});
    rig.state_file(&state);
    leave_run_open(rig.home());
    assert_eq!(
        rig.start_once(Some("after_migrate"), &[]),
        Some(1),
        "{}",
        rig.log()
    );
    assert!(
        !run_still_open(rig.home()),
        "the store never opened: {}",
        rig.log()
    );
    let state = rig.state();
    assert_eq!(state["starts"], 3, "{state}");
    assert_eq!(state["reverted"], Value::Null, "{state}");
    assert_eq!(state["start_failed"]["reason"], "revert_failed", "{state}");
    assert_eq!(rig.installed_info(), "new app\n");
    assert!(rig.kept_app().is_dir());
    assert!(rig.notices().is_empty());
}

#[test]
fn unserved_starts_open_store_when_schema_unreadable() {
    // The read-only schema read meets a locked database past its busy
    // timeout; the lock goes once it has given up, so the store, opened as
    // usual, gets in.
    let rig = GuardRig::new(Some(SCHEMA), 2);
    leave_run_open(rig.home());
    let hold = rig.hold_database();
    let _child = rig.spawn(&[]);
    let deadline = Instant::now() + GUARD_WAIT;
    while !rig.log().contains("schema_unreadable") {
        assert!(
            Instant::now() < deadline,
            "never read the schema: {}",
            rig.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(hold);
    wait_until_serving(&rig);
    assert!(!run_still_open(rig.home()));
    assert_eq!(rig.installed_info(), "new app\n");
    assert_eq!(last_install(rig.home()).unwrap()["outcome"], "installed");
    assert!(rig.notices().is_empty());
}

#[test]
fn revert_without_launchctl_fails_closed() {
    // Test hooks on and no stand-in: the guard never reaches for the real
    // `lsregister`, and so leaves the app alone.
    let no_stand_in = [("AGENT_OFFICE_TEST_LAUNCHCTL", "")];
    let rig = GuardRig::new(Some(SCHEMA), 0);
    assert_eq!(
        rig.start_once(Some("before_open"), &no_stand_in),
        Some(1),
        "{}",
        rig.log()
    );
    rig.assert_untouched(1, "error path");
    assert!(rig.log().contains("no_launchctl"), "{}", rig.log());

    let rig = GuardRig::new(Some(SCHEMA), 2);
    assert_eq!(rig.start_once(None, &no_stand_in), Some(1), "{}", rig.log());
    rig.assert_untouched(3, "counter path");
    assert!(rig.notices().is_empty());
    assert!(
        rig.launchctl_calls().is_empty(),
        "{:?}",
        rig.launchctl_calls()
    );
}

#[test]
fn clean_start_removes_previous_app() {
    let rig = GuardRig::new(Some(SCHEMA), 0);
    let _child = rig.spawn(&[]);
    wait_until_serving(&rig);
    assert_eq!(last_install(rig.home()).unwrap()["outcome"], "installed");
    assert_eq!(rig.state(), Value::Null);
    assert!(!rig.home().join("updates/previous").exists());
    assert_eq!(rig.installed_info(), "new app\n");
}

#[test]
fn start_guard_overrides_need_test_hooks() {
    for fail in ["before_open", "after_migrate", "panic"] {
        let mut svc = Service::new(&[("AGENT_OFFICE_TEST_FAIL_START", fail)]);
        svc.launch();
        assert_eq!(svc.get("/ping").status, 200, "{fail}");
    }
}

// ---- The menu's LaunchAgent at start ----

/// A test user's install for a service on `home`: the app (its main
/// executable a script that does nothing, its `agent-office` `binary`) and
/// the service's plist naming `plist_home`. Returns the menu plist's path.
fn menu_rig(
    home: &std::path::Path,
    binary: Option<&std::path::Path>,
    plist_home: &std::path::Path,
) -> PathBuf {
    let user = user_home(home);
    let t = agent_office::launchd::Targets::for_user(&user, plist_home.to_owned());
    let macos = t.app().join("Contents/MacOS");
    fs::create_dir_all(&macos).unwrap();
    fs::write(t.app_executable(), "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(t.app_executable(), fs::Permissions::from_mode(0o755)).unwrap();
    match binary {
        Some(build) => std::os::unix::fs::symlink(build, t.installed_binary()).unwrap(),
        None => {
            fs::write(t.installed_binary(), "#!/bin/sh\nexit 0\n").unwrap();
            fs::set_permissions(t.installed_binary(), fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    fs::create_dir_all(&t.launch_agents).unwrap();
    fs::write(
        t.plist(),
        agent_office::launchd::render_plist(&t, agent_office::launchd::DEFAULT_PATH),
    )
    .unwrap();
    t.menu_plist()
}

/// The variables of a test service with the fake `launchctl` logging to
/// `<logs>/launchctl.log` and the fake notifier.
fn menu_envs(logs: &std::path::Path) -> Vec<(String, String)> {
    vec![
        ("AGENT_OFFICE_TEST_HOOKS".to_owned(), "1".to_owned()),
        (
            "AGENT_OFFICE_TEST_LAUNCHCTL".to_owned(),
            FAKE_LAUNCHCTL.to_owned(),
        ),
        (
            "AO_FAKE_LAUNCHCTL_LOG".to_owned(),
            logs.join("launchctl.log").to_str().unwrap().to_owned(),
        ),
        ("AGENT_OFFICE_NOTIFIER".to_owned(), FAKE_NOTIFIER.to_owned()),
        (
            "AO_NOTIFY_LOG".to_owned(),
            logs.join("posts").to_str().unwrap().to_owned(),
        ),
    ]
}

#[test]
fn dev_service_never_touches_menu_job() {
    let logs = short_tmp();
    let envs = menu_envs(logs.path());
    let mut svc = Service::new(&env_refs(&envs));
    // An install for this home whose `agent-office` is another program:
    // this build, run from `target/`, isn't the installed binary.
    let menu_plist = menu_rig(&svc.home, None, &svc.home);
    svc.launch();
    // Past the start-up, where an installed service loads the menu.
    svc.publish("p", SESSION);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        !logs.path().join("launchctl.log").exists(),
        "{}",
        fs::read_to_string(logs.path().join("launchctl.log")).unwrap_or_default()
    );
    assert!(!menu_plist.exists());
}

#[test]
fn installed_service_loads_menu_job_only_in_its_own_home() {
    let build = PathBuf::from(env!("CARGO_BIN_EXE_agent-office"));
    let log_of =
        |logs: &std::path::Path| fs::read_to_string(logs.join("launchctl.log")).unwrap_or_default();

    // The installed binary, but the plist names another home: not this
    // home's service, so the menu is left alone.
    let logs = short_tmp();
    let envs = menu_envs(logs.path());
    let mut svc = Service::new(&env_refs(&envs));
    let other = svc.tmp().join("other-home");
    let menu_plist = menu_rig(&svc.home, Some(&build), &other);
    svc.launch();
    svc.publish("p", SESSION);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(log_of(logs.path()), "");
    assert!(!menu_plist.exists());
    drop(svc);

    // The installed binary in its own home: the menu plist is written and
    // its job bootstrapped, through the stand-in.
    let logs = short_tmp();
    let envs = menu_envs(logs.path());
    let mut svc = Service::new(&env_refs(&envs));
    let menu_plist = menu_rig(&svc.home, Some(&build), &svc.home);
    svc.launch();
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let want = format!("launchctl bootstrap gui/{uid} {}\n", menu_plist.display());
    let deadline = Instant::now() + Duration::from_secs(15);
    while log_of(logs.path()) != want {
        assert!(
            Instant::now() < deadline,
            "{:?} {}",
            log_of(logs.path()),
            svc.log()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let t = agent_office::launchd::Targets::for_user(&user_home(&svc.home), svc.home.clone());
    assert_eq!(
        fs::read_to_string(&menu_plist).unwrap(),
        agent_office::launchd::render_menu_plist(&t)
    );
}
