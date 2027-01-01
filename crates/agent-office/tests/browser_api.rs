//! The browser side of the service on loopback TCP: pairing, the session
//! cookie, the Host, Origin and header guard, the response headers, the
//! app shell, and the browser API (pages, answers, events, the settings
//! and Stop). Each test spawns `agent-office service run` on a temporary
//! home with port 0. The setting and Stop tests use the fake dialog and
//! the fake `claude` from `tests/fixtures`, never the real ones.

mod common;

use std::fs::{self, File};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use agent_office::service::dialog::{MESSAGE, TITLE, UPDATE_MESSAGE, dialog_args};
use common::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue";
const MAX_AGE: &str = "Max-Age=2592000";
const DAY_MS: i64 = 24 * 60 * 60 * 1_000;

// ---- Helpers ----

/// What a request sends besides its method and path. `Opts::new` sends
/// what the app does: the right `Host` and `Origin`, and
/// `X-Agent-Office: 1`. Tests take out or change what they check.
#[derive(Clone)]
struct Opts {
    host: Option<String>,
    origin: Option<String>,
    custom: Option<String>,
    cookie: Option<String>,
    body: Option<Vec<u8>>,
}

impl Opts {
    fn new(port: u16) -> Self {
        Self {
            host: Some(format!("127.0.0.1:{port}")),
            origin: Some(format!("http://127.0.0.1:{port}")),
            custom: Some("1".into()),
            cookie: None,
            body: None,
        }
    }

    fn cookie(mut self, token: &str) -> Self {
        self.cookie = Some(format!("ao_session={token}"));
        self
    }

    fn json(mut self, body: &Value) -> Self {
        self.body = Some(serde_json::to_vec(body).unwrap());
        self
    }
}

fn send(port: u16, method: &str, path: &str, opts: &Opts) -> Raw {
    let mut headers: Vec<(&str, &str)> = Vec::new();
    if let Some(origin) = &opts.origin {
        headers.push(("Origin", origin));
    }
    if let Some(custom) = &opts.custom {
        headers.push(("X-Agent-Office", custom));
    }
    if let Some(cookie) = &opts.cookie {
        headers.push(("Cookie", cookie));
    }
    tcp_raw(
        port,
        method,
        path,
        opts.host.as_deref(),
        &headers,
        opts.body.as_deref(),
    )
}

fn port(svc: &Service) -> u16 {
    svc.info()["port"].as_u64().unwrap() as u16
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn sha256_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn is_base64url_43(s: &str) -> bool {
    s.len() == 43
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

/// A new pairing code, made over the socket.
fn new_code(svc: &Service) -> String {
    let reply = svc.post("/pair-codes", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["code"].as_str().unwrap().to_owned()
}

fn redeem(port: u16, code: &str) -> Raw {
    send(
        port,
        "POST",
        "/api/pair",
        &Opts::new(port).json(&json!({"code": code})),
    )
}

/// The token in a `Set-Cookie: ao_session=<token>; ...` value.
fn token_of(set_cookie: &str) -> String {
    let first = set_cookie.split(';').next().unwrap();
    first.strip_prefix("ao_session=").unwrap().to_owned()
}

/// Pairs a browser; returns its session token.
fn pair(svc: &Service) -> String {
    let port = port(svc);
    let reply = redeem(port, &new_code(svc));
    assert_eq!(reply.status, 204, "{}", reply.text());
    token_of(reply.header("set-cookie").unwrap())
}

fn count(svc: &Service, table: &str) -> i64 {
    db(&svc.home)
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn assert_security_headers(reply: &Raw, what: &str) {
    assert_eq!(reply.header("content-security-policy"), Some(CSP), "{what}");
    assert_eq!(
        reply.header("x-content-type-options"),
        Some("nosniff"),
        "{what}"
    );
    assert_eq!(
        reply.header("referrer-policy"),
        Some("no-referrer"),
        "{what}"
    );
    assert_eq!(reply.header("x-frame-options"), Some("DENY"), "{what}");
    assert_eq!(
        reply.header("cross-origin-opener-policy"),
        Some("same-origin"),
        "{what}"
    );
}

/// A `GET /api/pages` that got past the cookie check.
fn assert_past_cookie(reply: &Raw, what: &str) {
    assert_eq!(reply.status, 200, "{what}: {}", reply.text());
    assert!(reply.json()["pages"].is_array(), "{what}");
}

fn wait_for_log(svc: &Service, needle: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !svc.log().contains(needle) {
        assert!(
            Instant::now() < deadline,
            "{needle} never logged: {}",
            svc.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

// ---- Pairing ----

#[test]
fn pair_code_is_43_chars_and_stored_hashed() {
    let svc = Service::start();
    let before = now_ms();
    let reply = svc.post("/pair-codes", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let code = reply.body["code"].as_str().unwrap().to_owned();
    assert!(is_base64url_43(&code), "{code}");
    let expires = reply.body["expires_ms"].as_i64().unwrap();
    let ttl = 10 * 60 * 1_000;
    assert!(expires >= before + ttl && expires <= now_ms() + ttl);
    // An empty body works too, and every code is new.
    let token = svc.token();
    let empty = svc.request("POST", "/pair-codes", Some(&token), None);
    assert_eq!(empty.status, 200, "{}", empty.body);
    assert_ne!(empty.body["code"], reply.body["code"]);

    let conn = db(&svc.home);
    let hashes: Vec<String> = conn
        .prepare("SELECT code_hash FROM pair_codes")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(hashes.len(), 2);
    assert!(hashes.contains(&sha256_hex(&code)));
    assert!(!hashes.contains(&code));
}

#[test]
fn pair_codes_route_is_socket_only() {
    let svc = Service::start();
    let port = port(&svc);
    let reply = svc.post("/pair-codes", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert!(reply.body["code"].is_string());
    assert!(reply.body["expires_ms"].is_i64());
    let tcp = send(
        port,
        "POST",
        "/pair-codes",
        &Opts::new(port).json(&json!({})),
    );
    assert_eq!(tcp.status, 404);
    assert_eq!(tcp.json()["code"], "not_found");
    // The socket checks still apply.
    let refused = svc.request("POST", "/pair-codes", None, Some(&json!({})));
    assert_eq!(refused.status, 401);
    assert_eq!(count(&svc, "pair_codes"), 1);
}

#[test]
fn asset_upload_route_is_socket_only() {
    let svc = Service::start();
    let port = port(&svc);
    let png = images::png(4, 4, Some(1024));
    let mut opts = Opts::new(port).cookie(&pair(&svc));
    opts.body = Some(png.clone());
    for path in ["/assets", "/api/assets"] {
        let tcp = send(port, "POST", path, &opts);
        assert_eq!(tcp.status, 404, "{path}: {}", tcp.text());
        assert_eq!(tcp.json()["code"], "not_found", "{path}");
    }
    assert_eq!(count(&svc, "assets"), 0);
    // The same bytes are taken on the socket.
    let reply = svc.upload(Some(&svc.token()), &png);
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(count(&svc, "assets"), 1);
}

#[test]
fn pair_sets_httponly_strict_cookie_on_api_path() {
    let svc = Service::start();
    let port = port(&svc);
    let reply = redeem(port, &new_code(&svc));
    assert_eq!(reply.status, 204, "{}", reply.text());
    let cookie = reply.header("set-cookie").unwrap();
    let token = token_of(cookie);
    assert!(is_base64url_43(&token), "{token}");
    assert_eq!(
        cookie,
        format!("ao_session={token}; HttpOnly; SameSite=Strict; Path=/api; {MAX_AGE}")
    );
    let conn = db(&svc.home);
    let (hash, created, seen): (String, i64, i64) = conn
        .query_row(
            "SELECT token_hash, created_ms, last_seen_ms FROM browser_sessions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(hash, sha256_hex(&token));
    assert_eq!(created, seen);
    assert_eq!(count(&svc, "browser_sessions"), 1);
}

#[test]
fn pair_with_unknown_code_is_401() {
    let svc = Service::start();
    let port = port(&svc);
    let unknown = "A".repeat(43);
    for code in [unknown.as_str(), "short", ""] {
        let reply = redeem(port, code);
        assert_eq!(reply.status, 401, "{code:?}");
        assert_eq!(reply.json()["code"], "unauthorized");
        assert_eq!(reply.header("set-cookie"), None);
    }
    // A body with unknown fields is refused before any code is read.
    let code = new_code(&svc);
    let extra = send(
        port,
        "POST",
        "/api/pair",
        &Opts::new(port).json(&json!({"code": code, "extra": 1})),
    );
    assert_eq!(extra.status, 422, "{}", extra.text());
    assert_eq!(extra.header("set-cookie"), None);
    // A body over the 64 KiB /api limit is refused unread, code or not.
    let padding = "x".repeat(65 * 1024);
    let big = send(
        port,
        "POST",
        "/api/pair",
        &Opts::new(port).json(&json!({"code": code, "padding": padding})),
    );
    assert_eq!(big.status, 413, "{}", big.text());
    assert_eq!(big.json()["code"], "too_large");
    assert_eq!(big.header("set-cookie"), None);
    assert_eq!(count(&svc, "browser_sessions"), 0);
    // The code is still unspent.
    assert_eq!(redeem(port, &code).status, 204);
}

#[test]
fn pair_code_redeems_once_over_http() {
    let svc = Service::start();
    let port = port(&svc);
    let code = new_code(&svc);
    assert_eq!(redeem(port, &code).status, 204);
    let again = redeem(port, &code);
    assert_eq!(again.status, 401);
    assert_eq!(again.json()["code"], "unauthorized");
    assert_eq!(again.header("set-cookie"), None);
    assert_eq!(count(&svc, "browser_sessions"), 1);
}

// ---- The cookie ----

#[test]
fn api_without_cookie_is_401() {
    let svc = Service::start();
    let port = port(&svc);
    let opts = Opts::new(port);
    let none = send(port, "GET", "/api/pages", &opts);
    assert_eq!(none.status, 401);
    assert_eq!(none.json()["code"], "unauthorized");
    let unknown = send(port, "GET", "/api/pages", &opts.cookie(&"B".repeat(43)));
    assert_eq!(unknown.status, 401);
    assert_eq!(unknown.json()["code"], "unauthorized");
    // A cookie for another name is not a session.
    let mut other = Opts::new(port);
    other.cookie = Some(format!("other={}", pair(&svc)));
    assert_eq!(send(port, "GET", "/api/pages", &other).status, 401);
}

#[test]
fn shadowing_cookie_does_not_lock_out() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    // Cookies aren't port-scoped: another server on 127.0.0.1 can set an
    // `ao_session` with a longer path, which the browser sends first.
    let mut opts = Opts::new(port);
    opts.cookie = Some(format!("ao_session={}; ao_session={token}", "G".repeat(43)));
    assert_past_cookie(&send(port, "GET", "/api/pages", &opts), "shadowed");
    // Badly shaped values don't count against the cap.
    opts.cookie = Some(format!("ao_session=x; ao_session=; ao_session={token}"));
    assert_past_cookie(&send(port, "GET", "/api/pages", &opts), "junk first");
}

#[test]
fn session_cookie_values_are_capped() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let decoys: Vec<String> = (b'A'..=b'E')
        .map(|c| format!("ao_session={}", (c as char).to_string().repeat(43)))
        .collect();
    let mut opts = Opts::new(port);
    // Four tries: three decoys, then the real one.
    opts.cookie = Some(format!("{}; ao_session={token}", decoys[..3].join("; ")));
    assert_past_cookie(&send(port, "GET", "/api/pages", &opts), "fourth");
    // Four decoys first fill the cap, and so do five: the real one is never tried.
    for n in [4, 5] {
        opts.cookie = Some(format!("{}; ao_session={token}", decoys[..n].join("; ")));
        let refused = send(port, "GET", "/api/pages", &opts);
        assert_eq!(refused.status, 401, "{n} decoys: {}", refused.text());
        assert_eq!(refused.json()["code"], "unauthorized");
    }
}

#[test]
fn session_idle_30_days_is_401() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    db(&svc.home)
        .execute(
            "UPDATE browser_sessions SET last_seen_ms = ?1",
            [now_ms() - 31 * DAY_MS],
        )
        .unwrap();
    let reply = send(port, "GET", "/api/pages", &Opts::new(port).cookie(&token));
    assert_eq!(reply.status, 401);
    assert_eq!(reply.json()["code"], "unauthorized");
    assert_eq!(reply.header("set-cookie"), None);
}

#[test]
fn active_session_cookie_is_refreshed() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let opts = Opts::new(port).cookie(&token);
    // Within 60 s of pairing: no new cookie.
    let fresh = send(port, "GET", "/api/pages", &opts);
    assert_past_cookie(&fresh, "fresh");
    assert_eq!(fresh.header("set-cookie"), None);

    let back = now_ms() - 61_000;
    db(&svc.home)
        .execute("UPDATE browser_sessions SET last_seen_ms = ?1", [back])
        .unwrap();
    let refreshed = send(port, "GET", "/api/pages", &opts);
    assert_past_cookie(&refreshed, "refreshed");
    assert_eq!(
        refreshed.header("set-cookie"),
        Some(
            format!("ao_session={token}; HttpOnly; SameSite=Strict; Path=/api; {MAX_AGE}").as_str()
        )
    );
    let seen: i64 = db(&svc.home)
        .query_row("SELECT last_seen_ms FROM browser_sessions", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(seen > back + 60_000);
    // And within 60 s of that, none again.
    let next = send(port, "GET", "/api/pages", &opts);
    assert_past_cookie(&next, "next");
    assert_eq!(next.header("set-cookie"), None);
}

// ---- The guard ----

#[test]
fn wrong_host_is_421() {
    let svc = Service::start();
    let port = port(&svc);
    let code = new_code(&svc);
    let other_port = format!("127.0.0.1:{}", port.wrapping_add(1));
    let localhost = format!("localhost:{port}");
    let hosts = [
        Some("evil.example:4790"),
        Some(localhost.as_str()),
        Some("127.0.0.1"),
        Some(other_port.as_str()),
        None,
    ];
    for host in hosts {
        let mut opts = Opts::new(port).json(&json!({"code": code}));
        opts.host = host.map(str::to_owned);
        for (method, path) in [
            ("POST", "/api/pair"),
            ("GET", "/healthz"),
            ("GET", "/"),
            ("GET", "/api/pages"),
        ] {
            let reply = send(port, method, path, &opts);
            assert_eq!(reply.status, 421, "{host:?} {method} {path}");
            assert_eq!(
                reply.json(),
                json!({"code": "bad_host", "detail": "bad_host"})
            );
        }
    }
    // No route ran: the code is still unused.
    assert_eq!(redeem(port, &code).status, 204);
    // Refusals are not logged at the default level.
    assert!(!svc.log().contains("bad_host"), "{}", svc.log());
}

#[test]
fn foreign_origin_is_403() {
    let svc = Service::start();
    let port = port(&svc);
    svc.publish("p", SESSION);
    let token = pair(&svc);
    let answer =
        json!({"version": 1, "kind": "message", "client_id": "c1", "data": {"text": "hi"}});
    let path = "/api/pages/p/answers";
    let mut foreign = Opts::new(port).cookie(&token).json(&answer);
    foreign.origin = Some("http://evil.example".into());
    let mut missing = foreign.clone();
    missing.origin = None;
    let mut other_port = foreign.clone();
    other_port.origin = Some(format!("http://127.0.0.1:{}", port.wrapping_add(1)));
    let mut localhost = foreign.clone();
    localhost.origin = Some(format!("http://localhost:{port}"));
    for opts in [&foreign, &missing, &other_port, &localhost] {
        let reply = send(port, "POST", path, opts);
        assert_eq!(reply.status, 403, "{:?}", opts.origin);
        assert_eq!(
            reply.json(),
            json!({"code": "forbidden", "detail": "forbidden"})
        );
    }
    assert_eq!(count(&svc, "answers"), 0);

    // A foreign Origin is refused on any route, the shell included.
    for (method, path) in [("GET", "/"), ("GET", "/healthz"), ("GET", "/api/pages")] {
        let reply = send(port, method, path, &foreign);
        assert_eq!(reply.status, 403, "{method} {path}");
    }
    // Pairing needs the Origin too, and a refused pair spends nothing.
    let code = new_code(&svc);
    let mut pair_foreign = Opts::new(port).json(&json!({"code": code}));
    pair_foreign.origin = Some("http://evil.example".into());
    assert_eq!(send(port, "POST", "/api/pair", &pair_foreign).status, 403);
    pair_foreign.origin = None;
    assert_eq!(send(port, "POST", "/api/pair", &pair_foreign).status, 403);
    assert_eq!(redeem(port, &code).status, 204);
    assert!(!svc.log().contains("forbidden"), "{}", svc.log());
}

#[test]
fn api_without_custom_header_is_403() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let mut opts = Opts::new(port).cookie(&token);
    opts.custom = None;
    let reply = send(port, "GET", "/api/pages", &opts);
    assert_eq!(reply.status, 403);
    assert_eq!(reply.json()["code"], "forbidden");
    opts.custom = Some("2".into());
    assert_eq!(send(port, "GET", "/api/pages", &opts).status, 403);
    // Pairing is an /api route too.
    let code = new_code(&svc);
    let mut pair_opts = Opts::new(port).json(&json!({"code": code}));
    pair_opts.custom = None;
    assert_eq!(send(port, "POST", "/api/pair", &pair_opts).status, 403);
    assert_eq!(redeem(port, &code).status, 204);
    // Outside /api the header is not needed.
    let mut shell = Opts::new(port);
    shell.custom = None;
    shell.origin = None;
    assert_eq!(send(port, "GET", "/", &shell).status, 200);
}

// ---- Headers ----

#[test]
fn shell_carries_csp_and_security_headers() {
    let svc = Service::start();
    let port = port(&svc);
    let mut opts = Opts::new(port);
    opts.origin = None;
    opts.custom = None;
    let reply = send(port, "GET", "/", &opts);
    assert_eq!(reply.status, 200);
    assert_security_headers(&reply, "GET /");
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    assert_eq!(
        reply.header("content-type"),
        Some("text/html; charset=utf-8")
    );
}

#[test]
fn errors_and_api_carry_csp() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let opts = Opts::new(port);
    let mut bad_host = opts.clone();
    bad_host.host = Some("evil.example".into());
    let mut no_header = opts.clone();
    no_header.custom = None;
    let replies = [
        ("404", send(port, "GET", "/assets/nope.js", &opts), 404),
        ("401", send(port, "GET", "/api/pages", &opts), 401),
        // Past the cookie check.
        (
            "api",
            send(port, "GET", "/api/pages", &opts.clone().cookie(&token)),
            200,
        ),
        ("421", send(port, "GET", "/", &bad_host), 421),
        ("403", send(port, "GET", "/api/pages", &no_header), 403),
        ("healthz", send(port, "GET", "/healthz", &opts), 200),
    ];
    for (what, reply, status) in replies {
        assert_eq!(reply.status, status, "{what}");
        assert_security_headers(&reply, what);
        assert_eq!(reply.header("cache-control"), Some("no-store"), "{what}");
    }
}

// ---- The shell ----

#[test]
fn deep_link_serves_index_html() {
    let svc = Service::start();
    let port = port(&svc);
    let opts = Opts::new(port);
    let root = send(port, "GET", "/", &opts);
    assert_eq!(root.status, 200);
    for path in ["/pages/plan-1", "/waiting", "/pages/plan-1?x=1"] {
        let reply = send(port, "GET", path, &opts);
        assert_eq!(reply.status, 200, "{path}");
        assert_eq!(
            reply.header("content-type"),
            Some("text/html; charset=utf-8"),
            "{path}"
        );
        assert_eq!(reply.body, root.body, "{path}");
    }
    let head = send(port, "HEAD", "/pages/plan-1", &opts);
    assert_eq!(head.status, 200);
    // Other methods get the JSON 404.
    let post = send(port, "POST", "/pages/plan-1", &opts.json(&json!({})));
    assert_eq!(post.status, 404);
    assert_eq!(post.json()["code"], "not_found");
}

#[test]
fn unknown_asset_is_404() {
    let svc = Service::start();
    let port = port(&svc);
    let opts = Opts::new(port);
    for path in ["/assets/nope.js", "/assets/../index.html", "/assets/"] {
        let reply = send(port, "GET", path, &opts);
        assert_eq!(reply.status, 404, "{path}");
        assert_eq!(reply.json()["code"], "not_found", "{path}");
    }
    assert!(!svc.log().contains("not_found"), "{}", svc.log());
}

#[test]
fn healthz_needs_no_cookie() {
    let svc = Service::start();
    let port = port(&svc);
    let mut opts = Opts::new(port);
    opts.origin = None;
    opts.custom = None;
    let reply = send(port, "GET", "/healthz", &opts);
    assert_eq!(reply.status, 200);
    assert_eq!(reply.json(), json!({"ok": true}));
}

// ---- Secrets and the prune ----

#[test]
fn pairing_logs_no_codes_or_tokens() {
    let svc = Service::start();
    let port = port(&svc);
    let code = new_code(&svc);
    let reply = redeem(port, &code);
    assert_eq!(reply.status, 204);
    let token = token_of(reply.header("set-cookie").unwrap());
    // Refused: used again, and an unknown code.
    assert_eq!(redeem(port, &code).status, 401);
    assert_eq!(redeem(port, &"C".repeat(43)).status, 401);
    // The session used, and a bad one refused.
    let opts = Opts::new(port);
    assert_past_cookie(
        &send(port, "GET", "/api/pages", &opts.clone().cookie(&token)),
        "session used",
    );
    assert_eq!(
        send(port, "GET", "/api/pages", &opts.cookie(&"D".repeat(43))).status,
        401
    );
    let log = svc.log();
    assert!(!log.is_empty());
    for secret in [
        code.clone(),
        token.clone(),
        sha256_hex(&code),
        sha256_hex(&token),
        "C".repeat(43),
        "D".repeat(43),
    ] {
        assert!(!log.contains(&secret), "a secret is in the log: {log}");
    }
}

#[test]
fn prune_timer_runs_browser_prune() {
    let svc = Service::start_with(&[("AGENT_OFFICE_PRUNE_MS", "50")]);
    let code = new_code(&svc);
    let live = new_code(&svc);
    db(&svc.home)
        .execute(
            "UPDATE pair_codes SET expires_ms = 1 WHERE code_hash = ?1",
            [sha256_hex(&code)],
        )
        .unwrap();
    wait_for_log(&svc, "pruned_browser=1");
    let left: Vec<String> = db(&svc.home)
        .prepare("SELECT code_hash FROM pair_codes")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(left, vec![sha256_hex(&live)]);
    // Counts only.
    let log = svc.log();
    assert!(!log.contains(&code) && !log.contains(&sha256_hex(&code)));
}

// ---- The browser API ----

/// The `data` of one of M1's page fixtures.
fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/../ao-core/tests/fixtures/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["data"].clone()
}

/// An answer for the options fixture.
fn options_answer() -> Value {
    json!({"answers": {"secrets": "library", "order": "after"}})
}

/// Publishes `data` as a page of `page_type` for `SESSION`.
fn publish(svc: &Service, id: &str, page_type: &str, data: Value) {
    let reply = svc.publish_page(id, page_type, data, SESSION);
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// `POST /api/pages/<page>/answers` with the session cookie.
fn submit(port: u16, token: &str, page: &str, body: &Value) -> Raw {
    send(
        port,
        "POST",
        &format!("/api/pages/{page}/answers"),
        &Opts::new(port).cookie(token).json(body),
    )
}

/// An answer-kind submit to `version` with `client_id`.
fn answer(version: u32, client_id: &str, data: Value) -> Value {
    json!({"version": version, "kind": "answer", "client_id": client_id, "data": data})
}

fn get(port: u16, token: &str, path: &str) -> Raw {
    send(port, "GET", path, &Opts::new(port).cookie(token))
}

/// Runs `agent-office take` for `SESSION`; returns its lines.
fn take(svc: &Service) -> Vec<Value> {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_agent-office"))
        .arg("take")
        .current_dir(svc.tmp())
        .env("AGENT_OFFICE_HOME", &svc.home)
        .env("CLAUDE_CODE_SESSION_ID", SESSION)
        .env("CLAUDE_CONFIG_DIR", svc.tmp().join("config"))
        .env_remove("CODEX_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn unknown_api_route_is_404_after_auth() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let with = Opts::new(port).cookie(&token);
    let without = Opts::new(port);
    let routes = [
        ("GET", "/api/nope"),
        ("GET", "/api"),
        ("POST", "/api/pages"),
        ("GET", "/api/pages/p/answers"),
        ("POST", "/api/events"),
        ("DELETE", "/api/pages"),
    ];
    for (method, path) in routes {
        let body = |o: &Opts| {
            if method == "POST" {
                o.clone().json(&json!({}))
            } else {
                o.clone()
            }
        };
        let known = send(port, method, path, &body(&with));
        assert_eq!(known.status, 404, "{method} {path}: {}", known.text());
        assert_eq!(known.json()["code"], "not_found", "{method} {path}");
        let unknown = send(port, method, path, &body(&without));
        assert_eq!(unknown.status, 401, "{method} {path}");
        assert_eq!(unknown.json()["code"], "unauthorized", "{method} {path}");
    }
    // Page ids follow the socket's rules.
    let gone = get(port, &token, "/api/pages/no-such-page");
    assert_eq!(gone.status, 404);
    assert_eq!(gone.json()["code"], "not_found");
    for bad in ["/api/pages/Bad_Id", "/api/pages/%FF"] {
        let reply = get(port, &token, bad);
        assert_eq!(reply.status, 422, "{bad}");
        assert_eq!(reply.json()["code"], "invalid_data", "{bad}");
    }
    let bad_submit = submit(
        port,
        &token,
        "Bad_Id",
        &json!({"version": 1, "kind": "message", "client_id": "c", "data": {"text": "x"}}),
    );
    assert_eq!(bad_submit.status, 422);
    assert_eq!(count(&svc, "answers"), 0);
}

#[test]
fn api_body_over_64_kib_is_413() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let text = "x".repeat(65 * 1024);
    let reply = submit(
        port,
        &token,
        "p",
        &json!({"version": 1, "kind": "message", "client_id": "c1", "data": {"text": text}}),
    );
    assert_eq!(reply.status, 413, "{}", reply.text());
    assert_eq!(reply.json()["code"], "too_large");
    assert_eq!(count(&svc, "answers"), 0);
}

#[test]
fn api_pages_lists_summaries_and_waiting_in_one_read() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "answered", "options", fixture("options"));
    publish(&svc, "open-question", "options", fixture("options"));
    publish(&svc, "work", "work", fixture("work"));
    let token = pair(&svc);
    let sent = submit(port, &token, "answered", &answer(1, "c1", options_answer()));
    assert_eq!(sent.status, 200, "{}", sent.text());

    let reply = get(port, &token, "/api/pages");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let mut ids: Vec<&str> = body["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, ["answered", "open-question", "work"]);
    for p in body["pages"].as_array().unwrap() {
        assert!(p.get("data").is_none(), "summaries carry no data");
    }
    assert_eq!(body["waiting"], json!(["open-question"]));
    // One position for both, the same the socket reports.
    let socket = svc.get("/pages").body;
    assert_eq!(body["boot"], socket["boot"]);
    assert_eq!(body["seq"], socket["seq"]);
    assert_eq!(body["seq"], 4);
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["boot", "pages", "seq", "sessions", "waiting"]);
}

#[test]
fn api_page_includes_answers_without_tokens() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let mut ids = Vec::new();
    for client in ["c1", "c2", "c3"] {
        let reply = submit(
            port,
            &token,
            "p",
            &json!({"version": 1, "kind": "message", "client_id": client, "data": {"text": format!("text-{client}")}}),
        );
        assert_eq!(reply.status, 200, "{}", reply.text());
        ids.push(reply.json()["id"].as_str().unwrap().to_owned());
    }
    // The first is taken, the second claimed, the third held.
    let first = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    let first = &first.body["answers"][0];
    let acked = svc.post(
        "/answers/ack",
        &json!({"items": [{"id": first["id"], "token": first["token"]}]}),
    );
    assert_eq!(acked.body["done"], json!([first["id"]]));
    let second = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    let second = second.body["answers"][0].clone();
    let claim_token = second["token"].as_str().unwrap().to_owned();

    let reply = get(port, &token, "/api/pages/p");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    assert_eq!(body["id"], "p");
    assert_eq!(body["version"], 1);
    assert!(body["boot"].is_string());
    assert!(body["seq"].is_u64());
    assert!(body.get("report_html").is_none());
    let answers = body["answers"].as_array().unwrap();
    let statuses: Vec<&str> = answers
        .iter()
        .map(|a| a["status"].as_str().unwrap())
        .collect();
    assert_eq!(statuses, ["taken", "claimed", "held"]);
    let listed: Vec<&str> = answers.iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(listed, ids);
    let clients: Vec<&str> = answers
        .iter()
        .map(|a| a["client_id"].as_str().unwrap())
        .collect();
    assert_eq!(clients, ["c1", "c2", "c3"]);
    for a in answers {
        for key in ["token", "claim_token"] {
            assert!(a.get(key).is_none(), "{key} in {a}");
        }
        assert_eq!(a["made_by_person"], true);
    }
    let text = reply.text();
    assert!(!text.contains(&claim_token), "the claim token leaked");
    for client in ["\"c1\"", "\"c2\"", "\"c3\""] {
        // Each client id appears once, as `client_id`, never taken from the data.
        assert_eq!(text.matches(client).count(), 1, "{client}");
    }
}

#[test]
fn api_page_renders_markdown_report() {
    let svc = Service::start();
    let port = port(&svc);
    let mut data = fixture("report");
    data["body"] = json!(
        "## Findings\n\n| Lab | Rate |\n|---|---|\n| lab-02 | 10% |\n\n~~old~~ new\n\n- [x] done\n- [ ] todo\n"
    );
    publish(&svc, "r", "report", data.clone());
    let token = pair(&svc);
    let reply = get(port, &token, "/api/pages/r");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let html = body["report_html"].as_str().unwrap();
    assert!(html.contains("<h2>Findings</h2>"), "{html}");
    assert!(html.contains("<table>"), "{html}");
    assert!(html.contains("<td>lab-02</td>"), "{html}");
    assert!(html.contains("<del>old</del>"), "{html}");
    // Task lists are off, so the box stays literal text.
    assert!(html.contains("<li>[x] done</li>"), "{html}");
    assert!(!html.contains("<input"), "{html}");
    // The data is returned as stored; only report_html is rendered.
    assert_eq!(body["data"], data);
    assert_eq!(body["answers"], json!([]));
    // Nothing rendered is stored.
    let stored: String = db(&svc.home)
        .query_row("SELECT data_json FROM page_versions", [], |r| r.get(0))
        .unwrap();
    assert!(!stored.contains("<table>"));
}

#[test]
fn api_page_passes_html_report_unchanged() {
    let svc = Service::start();
    let port = port(&svc);
    let raw = "<p>Hi <script>alert(1)</script><img src=x onerror=alert(2)></p>\n\n# not markdown";
    let mut data = fixture("report");
    data["format"] = json!("html");
    data["body"] = json!(raw);
    publish(&svc, "r", "report", data);
    let token = pair(&svc);
    let reply = get(port, &token, "/api/pages/r");
    assert_eq!(reply.status, 200, "{}", reply.text());
    // The service doesn't sanitise; the UI does.
    assert_eq!(reply.json()["report_html"], raw);
}

#[test]
fn api_submit_is_person_made() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "q", "options", fixture("options"));
    let token = pair(&svc);
    let reply = submit(port, &token, "q", &answer(1, "c1", options_answer()));
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let id = body["id"].as_str().unwrap().to_owned();
    assert_eq!(body, json!({"id": id}));
    let (status, person): (String, bool) = db(&svc.home)
        .query_row(
            "SELECT status, made_by_person FROM answers WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(status, "held");
    assert!(person);
    let taken = take(&svc);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0]["id"], id);
    assert_eq!(taken[0]["kind"], "answer");
    assert_eq!(taken[0]["version"], 1);
    assert_eq!(taken[0]["data"], options_answer());
    assert_eq!(taken[0]["by_person"], true);
}

#[test]
fn browser_posts_an_ask_on_an_item() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "q", "options", fixture("options"));
    let token = pair(&svc);
    let anchor = json!({
        "item": {"kind": "option", "of": "secrets", "id": "library"},
        "part": "cost",
        "start": 0,
        "end": 9,
        "quote": "About 2 h",
    });
    let body = json!({
        "version": 1,
        "kind": "comment",
        "client_id": "c1",
        "data": {"text": "Why so long?", "ask": true},
        "anchor": anchor,
    });
    let reply = submit(port, &token, "q", &body);
    assert_eq!(reply.status, 200, "{}", reply.text());
    let id = reply.json()["id"].clone();

    // The page read gives the Ask back as it was sent.
    let page = get(port, &token, "/api/pages/q").json();
    let answers = page["answers"].as_array().unwrap();
    assert_eq!(answers.len(), 1, "{page}");
    assert_eq!(answers[0]["id"], id);
    assert_eq!(answers[0]["kind"], "comment");
    assert_eq!(answers[0]["data"], body["data"]);
    assert_eq!(answers[0]["anchor"], anchor);
    assert_eq!(answers[0]["made_by_person"], true);

    // An item the page doesn't have is refused by its field, and the log
    // holds none of the comment's words.
    let mut unknown = body.clone();
    unknown["client_id"] = json!("c2");
    unknown["anchor"]["item"]["id"] = json!("vault");
    let reply = submit(port, &token, "q", &unknown);
    assert_eq!(reply.status, 422, "{}", reply.text());
    assert_eq!(reply.json()["code"], "invalid_data");
    assert_eq!(reply.json()["detail"], "invalid_data: anchor.item");
    assert_eq!(count(&svc, "answers"), 1);

    let taken = take(&svc);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0]["data"]["ask"], true);
    assert_eq!(taken[0]["anchor"], anchor);
    let log = svc.log();
    for word in ["Why so long?", "About 2 h", "vault"] {
        assert!(!log.contains(word), "{word}");
    }
}

#[test]
fn api_submit_rejects_made_by_person_field() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "q", "options", fixture("options"));
    let token = pair(&svc);
    let mut with_person = answer(1, "c1", options_answer());
    with_person["made_by_person"] = json!(false);
    let mut with_page = answer(1, "c2", options_answer());
    with_page["page"] = json!("q");
    for body in [&with_person, &with_page] {
        let reply = submit(port, &token, "q", body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(reply.json()["code"], "invalid_data");
    }
    assert_eq!(count(&svc, "answers"), 0);
}

#[test]
fn api_submit_to_old_version_is_409_stale_version() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "q", "options", fixture("options"));
    publish(&svc, "q", "options", fixture("options"));
    let token = pair(&svc);
    let reply = submit(port, &token, "q", &answer(1, "c1", options_answer()));
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(reply.json()["code"], "stale_version");
    assert_eq!(count(&svc, "answers"), 0);
    // The current version is accepted.
    let reply = submit(port, &token, "q", &answer(2, "c2", options_answer()));
    assert_eq!(reply.status, 200, "{}", reply.text());
}

#[test]
fn api_submit_while_rewriting_is_409_page_rewriting() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "q", "options", fixture("options"));
    let token = pair(&svc);
    let patched = svc.patch("/pages/q/state", &json!({"rewriting": true}));
    assert_eq!(patched.status, 200, "{}", patched.body);
    let reply = submit(port, &token, "q", &answer(1, "c1", options_answer()));
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(
        reply.json(),
        json!({"code": "page_rewriting", "detail": "page_rewriting"})
    );
    assert_eq!(count(&svc, "answers"), 0);
}

#[test]
fn api_resubmit_same_client_id_returns_same_id() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "q", "options", fixture("options"));
    let token = pair(&svc);
    let body = answer(1, "retry-1", options_answer());
    let first = submit(port, &token, "q", &body);
    let second = submit(port, &token, "q", &body);
    assert_eq!(first.status, 200, "{}", first.text());
    assert_eq!(second.status, 200, "{}", second.text());
    assert_eq!(first.json()["id"], second.json()["id"]);
    assert_eq!(count(&svc, "answers"), 1);
}

#[test]
fn api_events_stream_delivers_page_changed() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let mut events = Events::open_tcp(port, &token);
    publish(&svc, "p", "checks", json!({}));
    let frame = events.next();
    assert_eq!(frame.id.as_deref(), Some("1"));
    assert_eq!(frame.data["seq"], 1);
    assert!(frame.data["boot"].is_string());
    assert_eq!(
        frame.data["event"],
        json!({"type": "page_changed", "page": "p", "version": 1, "revision": 1, "session": SESSION})
    );
    let sent = submit(
        port,
        &token,
        "p",
        &json!({"version": 1, "kind": "message", "client_id": "c1", "data": {"text": "hi"}}),
    );
    assert_eq!(sent.status, 200);
    let frame = events.next();
    assert_eq!(frame.id.as_deref(), Some("2"));
    assert_eq!(frame.data["event"]["type"], "answer_changed");
}

#[test]
fn api_events_lagged_subscriber_gets_resync() {
    // Loopback TCP buffers hold far more than the socket's, so this takes
    // many more unread events than M1's socket test (5,000 was enough
    // here; this leaves room).
    const PATCHES: u64 = 20_000;
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    // Subscribed, but not reading, until it is far behind.
    let mut events = Events::open_tcp(port, &token);
    for i in 0..PATCHES {
        let reply = svc.patch("/pages/p/state", &json!({"status": format!("step {i}")}));
        assert_eq!(reply.status, 200);
    }
    let last = PATCHES + 1;
    let mut seen_resync = false;
    loop {
        let frame = events.next();
        if frame.data["event"]["type"] == "resync" {
            // Never a resume point: no SSE id.
            assert_eq!(frame.id, None);
            seen_resync = true;
            continue;
        }
        let seq = frame.data["seq"].as_u64().unwrap();
        assert_eq!(frame.id, Some(seq.to_string()));
        if seq == last {
            break;
        }
    }
    assert!(seen_resync, "no resync after {PATCHES} unread events");
}

#[test]
fn api_events_without_cookie_is_401() {
    let svc = Service::start();
    let port = port(&svc);
    for opts in [Opts::new(port), Opts::new(port).cookie(&"E".repeat(43))] {
        let reply = send(port, "GET", "/api/events", &opts);
        assert_eq!(reply.status, 401);
        assert_eq!(reply.json()["code"], "unauthorized");
        assert_ne!(reply.header("content-type"), Some("text/event-stream"));
    }
}

#[test]
fn api_refused_submit_logs_no_content() {
    const TEXT: &str = "secret-answer-text-nobody-logs";
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "leaky-page", "checks", json!({}));
    let token = pair(&svc);
    // Too long: over 4,000 characters.
    let long = TEXT.repeat(200);
    let refused = submit(
        port,
        &token,
        "leaky-page",
        &json!({"version": 1, "kind": "message", "client_id": "c1", "data": {"text": long}}),
    );
    assert!(refused.status >= 400, "{}", refused.text());
    let code = refused.json()["code"].as_str().unwrap().to_owned();
    // A field the route doesn't take.
    let unknown = submit(
        port,
        &token,
        "leaky-page",
        &json!({"version": 1, "kind": "message", "client_id": "c2",
                "data": {"text": TEXT}, TEXT: TEXT}),
    );
    assert_eq!(unknown.status, 422);
    assert_eq!(count(&svc, "answers"), 0);

    let log = svc.log();
    assert!(log.contains("api_submit"), "{log}");
    assert!(log.contains("leaky-page"), "{log}");
    assert!(log.contains(&code), "{log}");
    assert!(log.contains("invalid_data"), "{log}");
    assert!(!log.contains(TEXT), "{log}");
    assert!(!log.contains(&token), "{log}");
}

// ---- Earlier versions ----

/// The page reads as its current type, and each answer as the type of the
/// version it was made on. `take` prints neither.
#[test]
fn api_page_answers_carry_the_type_they_were_made_on() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let mut ids = Vec::new();
    for (version, page_type, data) in [
        (1, "options", options_answer()),
        (
            2,
            "plan",
            json!({"verdict": "approve", "answers": {"gate": "ingress", "wait": "1d"}}),
        ),
    ] {
        publish(&svc, "p", page_type, fixture(page_type));
        let reply = submit(
            port,
            &token,
            "p",
            &answer(version, &format!("c{version}"), data),
        );
        assert_eq!(reply.status, 200, "{}", reply.text());
        ids.push(reply.json()["id"].clone());
    }

    let page = get(port, &token, "/api/pages/p").json();
    assert_eq!(page["page_type"], "plan");
    let answers: Vec<Value> = page["answers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| json!([a["id"], a["version"], a["page_type"]]))
        .collect();
    assert_eq!(
        answers,
        [json!([ids[0], 1, "options"]), json!([ids[1], 2, "plan"])]
    );

    let taken = take(&svc);
    assert_eq!(taken.len(), 2, "{taken:?}");
    for line in &taken {
        assert_eq!(
            keys(line),
            [
                "anchor",
                "by_person",
                "data",
                "id",
                "kind",
                "made_ms",
                "page",
                "version"
            ]
        );
    }
}

/// Publishes `p` as a checks page whose summary names the round.
fn publish_round(svc: &Service, round: u32) {
    publish(
        svc,
        "p",
        "checks",
        json!({"summary": format!("secret round {round} nobody logs")}),
    );
}

#[test]
fn api_earlier_version_returns_its_data() {
    let svc = Service::start();
    let port = port(&svc);
    publish_round(&svc, 1);
    publish_round(&svc, 2);
    let token = pair(&svc);
    let before = get(port, &token, "/api/pages/p").json();
    let listing = get(port, &token, "/api/pages").json();

    for v in [1, 2] {
        let reply = get(port, &token, &format!("/api/pages/p/versions/{v}"));
        assert_eq!(reply.status, 200, "{}", reply.text());
        assert_eq!(
            reply.json(),
            json!({"version": v, "page_type": "checks",
                   "data": {"summary": format!("secret round {v} nobody logs")}})
        );
    }

    // Read-only: the page, the listing and its position are unchanged.
    assert_eq!(get(port, &token, "/api/pages/p").json(), before);
    assert_eq!(get(port, &token, "/api/pages").json(), listing);
    assert_eq!(count(&svc, "answers"), 0);
}

#[test]
fn api_earlier_version_returns_its_type() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "options", fixture("options"));
    publish(&svc, "p", "plan", fixture("plan"));
    let token = pair(&svc);
    for (v, page_type) in [(1, "options"), (2, "plan")] {
        let reply = get(port, &token, &format!("/api/pages/p/versions/{v}"));
        assert_eq!(reply.status, 200, "{}", reply.text());
        assert_eq!(
            reply.json(),
            json!({"version": v, "page_type": page_type, "data": fixture(page_type)})
        );
    }
}

#[test]
fn api_pruned_version_is_version_gone() {
    let svc = Service::start();
    let port = port(&svc);
    let kept = ao_core::pages::VERSIONS_KEPT;
    for round in 1..=kept + 1 {
        publish_round(&svc, round);
    }
    let token = pair(&svc);
    const GONE: (u16, &str, &str) = (409, "version_gone", "version_gone");
    const BAD_V: (u16, &str, &str) = (422, "invalid_data", "invalid_data: version");
    let past_u32 = u64::from(u32::MAX) + 1;
    let cases = [
        ("/api/pages/p/versions/1".to_owned(), GONE),
        (format!("/api/pages/p/versions/{}", kept + 2), GONE),
        (format!("/api/pages/p/versions/{past_u32}"), GONE),
        (
            "/api/pages/p/versions/99999999999999999999999".to_owned(),
            GONE,
        ),
        ("/api/pages/p/versions/0".to_owned(), BAD_V),
        ("/api/pages/p/versions/00".to_owned(), BAD_V),
        ("/api/pages/p/versions/x".to_owned(), BAD_V),
        ("/api/pages/p/versions/-1".to_owned(), BAD_V),
        ("/api/pages/p/versions/+1".to_owned(), BAD_V),
        ("/api/pages/p/versions/1.0".to_owned(), BAD_V),
        // The version is checked before the store: no page, still 422.
        ("/api/pages/nope/versions/0".to_owned(), BAD_V),
        (
            "/api/pages/Bad_Id/versions/2".to_owned(),
            (422, "invalid_data", "invalid_data: id"),
        ),
        (
            "/api/pages/nope/versions/1".to_owned(),
            (404, "not_found", "not_found"),
        ),
        (
            format!("/api/pages/nope/versions/{past_u32}"),
            (404, "not_found", "not_found"),
        ),
    ];
    for (path, (status, code, detail)) in &cases {
        let reply = get(port, &token, path);
        assert_eq!(reply.status, *status, "{path}: {}", reply.text());
        assert_eq!(reply.json()["code"], *code, "{path}");
        assert_eq!(reply.json()["detail"], *detail, "{path}");
    }
    let without = send(port, "GET", "/api/pages/p/versions/2", &Opts::new(port));
    assert_eq!(without.status, 401, "{}", without.text());
    assert_eq!(without.json()["code"], "unauthorized");
    // The oldest kept version still reads.
    assert_eq!(get(port, &token, "/api/pages/p/versions/2").status, 200);

    // Logs carry the route, page id and code, never the data.
    let log = svc.log();
    let refused: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("api_page_version") && l.contains("version_gone"))
        .collect();
    assert_eq!(refused.len(), 4, "{log}");
    assert!(refused.iter().all(|l| l.contains(r#"page="p""#)), "{log}");
    assert!(!log.contains("nobody logs"), "{log}");
    assert!(!log.contains(&token), "{log}");
}

// ---- A page's images ----

/// Adds an image over the socket; returns its id.
fn add_image(svc: &Service, bytes: &[u8]) -> String {
    let reply = svc.upload(Some(&svc.token()), bytes);
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["asset"].as_str().unwrap().to_owned()
}

/// Publishes `page` as a blocks page with one image block per id.
fn publish_images(svc: &Service, page: &str, assets: &[&str]) {
    let blocks: Vec<Value> = assets
        .iter()
        .map(|asset| json!({"type": "image", "images": [{"asset": asset, "alt": "Secret alt"}]}))
        .collect();
    publish(svc, page, "blocks", json!({"blocks": blocks}));
}

fn image_path(page: &str, asset: &str) -> String {
    format!("/api/pages/{page}/assets/{asset}")
}

/// A 200 with exactly this image, type and header set.
fn assert_image(reply: &Raw, bytes: &[u8], media_type: &str, what: &str) {
    assert_eq!(reply.status, 200, "{what}: {}", reply.text());
    assert!(reply.body == bytes, "{what}: other bytes");
    assert_image_headers(reply, bytes.len(), media_type, what);
}

fn assert_image_headers(reply: &Raw, len: usize, media_type: &str, what: &str) {
    assert_eq!(reply.header("content-type"), Some(media_type), "{what}");
    assert_eq!(
        reply.header("content-length"),
        Some(len.to_string().as_str()),
        "{what}"
    );
    assert_eq!(
        reply.header("cross-origin-resource-policy"),
        Some("same-origin"),
        "{what}"
    );
    assert_eq!(reply.header("cache-control"), Some("no-store"), "{what}");
    assert_security_headers(reply, what);
}

/// A refusal's body, whole.
fn refusal_body(code: &str, detail: &str) -> Value {
    json!({"code": code, "detail": detail})
}

#[test]
fn page_image_route_serves_images_the_page_uses() {
    let svc = Service::start();
    let port = port(&svc);
    let png = images::png(30, 20, Some(100_000));
    let jpeg = images::jpeg_header(30, 20, false);
    let webp = images::webp_lossy(30, 20);
    let retyped = images::png(5, 5, None);
    let current = add_image(&svc, &png);
    let earlier = add_image(&svc, &jpeg);
    let other = add_image(&svc, &webp);
    let odd = add_image(&svc, &retyped);
    let unused = add_image(&svc, &images::png(6, 6, None));
    publish_images(&svc, "a", &[&current]);
    publish_images(&svc, "a", &[&current, &earlier]);
    publish_images(&svc, "a", &[&current, &odd]);
    publish_images(&svc, "b", &[&other]);
    // The type is the stored one, not one read from the bytes again.
    db(&svc.home)
        .execute(
            "UPDATE assets SET media_type = 'image/webp' WHERE sha256 = ?1",
            [&odd],
        )
        .unwrap();
    let token = pair(&svc);
    let listing = get(port, &token, "/api/pages").json();

    for (page, asset, bytes, media_type) in [
        ("a", &current, &png, "image/png"),
        ("a", &earlier, &jpeg, "image/jpeg"),
        ("b", &other, &webp, "image/webp"),
        ("a", &odd, &retyped, "image/webp"),
    ] {
        let reply = get(port, &token, &image_path(page, asset));
        assert_image(&reply, bytes, media_type, media_type);
    }
    // HEAD answers as GET does, without the bytes.
    let opts = Opts::new(port).cookie(&token);
    let head = send(port, "HEAD", &image_path("a", &current), &opts);
    assert_eq!(head.status, 200);
    assert!(head.body.is_empty());
    assert_image_headers(&head, png.len(), "image/png", "HEAD");

    // No such page, no such image, another page's image and one no page
    // uses can't be told apart.
    let unknown = common::sha256_hex(b"never added");
    let not_found = [
        ("a", &other),
        ("b", &current),
        ("a", &unused),
        ("a", &unknown),
        ("gone", &current),
        ("gone", &unknown),
    ];
    let mut bodies = Vec::new();
    for (page, asset) in not_found {
        let reply = get(port, &token, &image_path(page, asset));
        assert_eq!(reply.status, 404, "{page} {asset}");
        assert_eq!(reply.json(), refusal_body("not_found", "not_found"));
        let mut headers = reply.headers.clone();
        headers.retain(|(name, _)| !name.eq_ignore_ascii_case("date"));
        bodies.push((headers, reply.body));
    }
    assert!(bodies.iter().all(|b| *b == bodies[0]), "{bodies:?}");

    // The id is checked before the store is asked, whatever the page.
    let upper = current.to_uppercase();
    let long = format!("{current}0");
    let bad_ids = [&current[1..], &long, &upper, "secret-name.png", "%FF"];
    for asset in bad_ids {
        for page in ["a", "gone"] {
            let reply = get(port, &token, &image_path(page, asset));
            assert_eq!(reply.status, 422, "{page} {asset}: {}", reply.text());
            assert_eq!(
                reply.json(),
                refusal_body("invalid_data", "invalid_data: asset"),
                "{page} {asset}"
            );
        }
    }
    for page in ["Bad_Id", "%FF"] {
        let reply = get(port, &token, &image_path(page, &current));
        assert_eq!(reply.status, 422, "{page}");
        assert_eq!(
            reply.json(),
            refusal_body("invalid_data", "invalid_data: id")
        );
    }

    // No route serves an image by its id alone.
    for path in ["/api/assets", "/assets", "/api/pages/assets"] {
        let reply = get(port, &token, &format!("{path}/{current}"));
        assert_eq!(reply.status, 404, "{path}");
    }
    assert_eq!(svc.get(&format!("/assets/{current}")).status, 404);

    // The reads changed nothing and sent no event.
    assert_eq!(get(port, &token, "/api/pages").json(), listing);

    // Logs hold the route, page id, image id and code, and no more.
    let log = svc.log();
    let refused: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("api_page_asset"))
        .collect();
    assert_eq!(
        refused.len(),
        not_found.len() + 2 * bad_ids.len() + 2,
        "{log}"
    );
    for (line, (page, asset)) in refused.iter().zip(not_found) {
        let want = format!(
            r#"WARN request refused route="api_page_asset" page="{page}" asset="{asset}" code="not_found""#
        );
        assert!(line.ends_with(&want), "{line}");
    }
    // A malformed id is not logged: it could be any text. A path that can't
    // be decoded names no page either.
    let malformed = bad_ids
        .iter()
        .flat_map(|asset| ["a", "gone"].map(|page| if *asset == "%FF" { "-" } else { page }))
        .chain(["-", "-"]);
    for (line, page) in refused[not_found.len()..].iter().zip(malformed) {
        let want = format!(
            r#"WARN request refused route="api_page_asset" page="{page}" code="invalid_data""#
        );
        assert!(line.ends_with(&want), "{line}");
    }
    for secret in ["secret-name", &upper, "Secret alt", token.as_str()] {
        assert!(!log.contains(secret), "{secret} in the log: {log}");
    }
}

#[test]
fn page_image_route_needs_cookie_and_header() {
    let svc = Service::start();
    let port = port(&svc);
    let asset = add_image(&svc, &images::png(30, 20, None));
    publish_images(&svc, "a", &[&asset]);
    let token = pair(&svc);
    let path = image_path("a", &asset);
    let paired = Opts::new(port).cookie(&token);
    assert_eq!(send(port, "GET", &path, &paired).status, 200);

    let no_cookie = Opts::new(port);
    let unknown = Opts::new(port).cookie(&"B".repeat(43));
    // As a plain image element on the UI's own page would ask.
    let mut no_header = paired.clone();
    no_header.custom = None;
    no_header.origin = None;
    let mut foreign = paired.clone();
    foreign.origin = Some("http://evil.example".into());
    let mut bad_host = paired.clone();
    bad_host.host = Some("evil.example".into());
    for (what, opts, status, code) in [
        ("no cookie", &no_cookie, 401, "unauthorized"),
        ("unknown cookie", &unknown, 401, "unauthorized"),
        ("no header", &no_header, 403, "forbidden"),
        ("foreign origin", &foreign, 403, "forbidden"),
        ("bad host", &bad_host, 421, "bad_host"),
    ] {
        let reply = send(port, "GET", &path, opts);
        assert_eq!(reply.status, status, "{what}");
        // The whole body, so no image bytes.
        assert_eq!(reply.json(), refusal_body(code, code), "{what}");
        assert_eq!(send(port, "HEAD", &path, opts).status, status, "{what}");
        // Refused before the id is looked at.
        let bad_id = send(port, "GET", &image_path("a", "x"), opts);
        assert_eq!(bad_id.status, status, "{what}");
    }
    assert!(!svc.log().contains("api_page_asset"), "{}", svc.log());
}

#[test]
fn page_image_route_stops_when_the_version_is_pruned() {
    let svc = Service::start();
    let port = port(&svc);
    let only = images::png(30, 20, None);
    let shared = images::webp_lossy(30, 20);
    let only_id = add_image(&svc, &only);
    let shared_id = add_image(&svc, &shared);
    let later_id = add_image(&svc, &images::png(6, 6, None));
    publish_images(&svc, "a", &[&only_id, &shared_id]);
    publish_images(&svc, "b", &[&shared_id]);
    let token = pair(&svc);
    let read = |page: &str, asset: &str| get(port, &token, &image_path(page, asset));

    // Version 1 is still kept, as the oldest.
    for _ in 1..ao_core::pages::VERSIONS_KEPT {
        publish_images(&svc, "a", &[&later_id]);
    }
    assert_image(&read("a", &only_id), &only, "image/png", "kept");
    assert_image(&read("a", &shared_id), &shared, "image/webp", "kept");

    publish_images(&svc, "a", &[&later_id]);
    for asset in [&only_id, &shared_id] {
        let reply = read("a", asset);
        assert_eq!(reply.status, 404, "{asset}");
        assert_eq!(reply.json(), refusal_body("not_found", "not_found"));
    }
    // The page that still uses the shared image still serves it.
    assert_image(&read("b", &shared_id), &shared, "image/webp", "shared");
}

// ---- Deleting pages ----

/// `DELETE /api/pages/<page>` with the session cookie and `body`.
fn delete(port: u16, token: &str, page: &str, body: &Value) -> Raw {
    send(
        port,
        "DELETE",
        &format!("/api/pages/{page}"),
        &Opts::new(port).cookie(token).json(body),
    )
}

/// A message-kind submit with `client_id` and `text`.
fn message(client_id: &str, text: &str) -> Value {
    json!({"version": 1, "kind": "message", "client_id": client_id, "data": {"text": text}})
}

#[test]
fn api_delete_page_as_person() {
    let svc = Service::start();
    let port = port(&svc);
    // Owned by a session, not the person.
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let sent = submit(port, &token, "p", &message("c1", "hi"));
    assert_eq!(sent.status, 200, "{}", sent.text());
    let mut events = Events::open_tcp(port, &token);
    let reply = delete(port, &token, "p", &json!({"held_shown": 1}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(
        reply.json(),
        json!({"id": "p", "last_version": 1, "discarded": 1})
    );
    assert_eq!(
        events.next().data["event"],
        json!({"type": "page_deleted", "page": "p", "version": 1, "session": SESSION})
    );
    let gone = get(port, &token, "/api/pages/p");
    assert_eq!(gone.status, 404);
    assert_eq!(gone.json()["code"], "not_found");
    assert_eq!(count(&svc, "answers"), 0);
    // A work page needs no force from the person.
    publish(&svc, "w", "work", json!({"summary": "s"}));
    let reply = delete(port, &token, "w", &json!({"held_shown": 0}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(
        reply.json(),
        json!({"id": "w", "last_version": 1, "discarded": 0})
    );
}

#[test]
fn api_delete_with_stale_held_count_is_409() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let sent = submit(port, &token, "p", &message("c1", "hi"));
    assert_eq!(sent.status, 200, "{}", sent.text());
    let reply = delete(port, &token, "p", &json!({"held_shown": 0}));
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(
        reply.json(),
        json!({"code": "answers_pending", "detail": "answers_pending: held=1 claimed=0"})
    );
    for (body, detail) in [
        (json!({}), "invalid_data: body"),
        (
            json!({"held_shown": 1, "extra": true}),
            "invalid_data: extra",
        ),
    ] {
        let reply = delete(port, &token, "p", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(
            reply.json(),
            json!({"code": "invalid_data", "detail": detail}),
            "{body}"
        );
    }
    assert_eq!(get(port, &token, "/api/pages/p").status, 200);
    assert_eq!(count(&svc, "answers"), 1);
}

#[test]
fn api_delete_needs_cookie_header_and_origin() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let body = json!({"held_shown": 0});
    let good = Opts::new(port).cookie(&token).json(&body);
    let no_cookie = Opts::new(port).json(&body);
    let mut no_header = good.clone();
    no_header.custom = None;
    let mut foreign = good.clone();
    foreign.origin = Some("http://evil.example".into());
    let mut no_origin = good.clone();
    no_origin.origin = None;
    for (what, opts, status) in [
        ("no cookie", &no_cookie, 401),
        ("no header", &no_header, 403),
        ("foreign origin", &foreign, 403),
        ("no origin", &no_origin, 403),
    ] {
        let reply = send(port, "DELETE", "/api/pages/p", opts);
        assert_eq!(reply.status, status, "{what}: {}", reply.text());
        assert_eq!(get(port, &token, "/api/pages/p").status, 200, "{what}");
    }
    // The same request with every guard met goes through.
    let reply = send(port, "DELETE", "/api/pages/p", &good);
    assert_eq!(reply.status, 200, "{}", reply.text());
}

#[test]
fn api_delete_logs_ids_and_discard_count() {
    const TITLE: &str = "Secret Title Nobody Logs";
    const TEXT: &str = "secret-message-nobody-logs";
    let svc = Service::start();
    let port = port(&svc);
    let reply = svc.post(
        "/pages",
        &json!({"id": "gone-page", "page_type": "checks", "title": TITLE, "data": {},
                "session": SESSION, "folder": "/f", "records_dir": "/c"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let token = pair(&svc);
    let sent = submit(port, &token, "gone-page", &message("c1", TEXT));
    assert_eq!(sent.status, 200, "{}", sent.text());
    let reply = delete(port, &token, "gone-page", &json!({"held_shown": 1}));
    assert_eq!(reply.status, 200, "{}", reply.text());

    let log = svc.log();
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("page deleted")).collect();
    assert_eq!(lines.len(), 1, "{log}");
    let line = lines[0];
    assert!(line.contains("INFO"), "{line}");
    assert!(line.contains("api_delete_page"), "{line}");
    assert!(line.contains("gone-page"), "{line}");
    assert!(line.contains("discarded=1"), "{line}");
    for secret in [TITLE, TEXT, "Secret", token.as_str()] {
        assert!(!log.contains(secret), "{secret} in the log: {log}");
    }
}

// ---- Page owners and pins ----

/// Posts a lifecycle signal for `session` over the socket, as the hook does.
fn hook(svc: &Service, session: &str, signal: &str, folder: &str, records_dir: &str) {
    let reply = svc.post(
        "/signals",
        &json!({"session": session, "folder": folder, "records_dir": records_dir,
                "signal": signal}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
}

/// Publishes an empty checks page for `session` from `folder`.
fn publish_from(svc: &Service, id: &str, session: &str, folder: &str, records_dir: &str) {
    let reply = svc.post(
        "/pages",
        &json!({"id": id, "page_type": "checks", "title": "A Page", "data": {},
                "session": session, "folder": folder, "records_dir": records_dir}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
}

/// `PUT /api/pages/<page>/pin` with the session cookie and `body`.
fn pin(port: u16, token: &str, page: &str, body: &Value) -> Raw {
    send(
        port,
        "PUT",
        &format!("/api/pages/{page}/pin"),
        &Opts::new(port).cookie(token).json(body),
    )
}

/// How many pages have a pin, read from the database.
fn pinned_count(svc: &Service) -> i64 {
    db(&svc.home)
        .query_row(
            "SELECT COUNT(*) FROM pages WHERE pinned_ms IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

/// The sorted keys of a JSON object.
fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// The listed summary of `page`.
fn summary<'a>(listing: &'a Value, page: &str) -> &'a Value {
    listing["pages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == page)
        .unwrap_or_else(|| panic!("{page} not listed: {listing}"))
}

#[test]
fn api_pages_includes_owner_sessions() {
    const ALPHA: &str = "/u/repos/alpha";
    const BETA: &str = "/u/repos/beta-folder";
    const ALPHA_CONFIG: &str = "/u/alpha-config-dir";
    const BETA_CONFIG: &str = "/u/beta-config-dir";
    let starting = now_ms();
    let svc = Service::start();
    let started = now_ms();
    let port = port(&svc);
    publish_from(&svc, "a-page", "session-a", ALPHA, ALPHA_CONFIG);
    publish_from(&svc, "b-page", "session-b", BETA, BETA_CONFIG);
    let before = now_ms();
    hook(&svc, "session-a", "prompt", ALPHA, ALPHA_CONFIG);
    let after = now_ms();
    // A session that owns no page isn't listed.
    hook(&svc, "session-c", "prompt", "/u/repos/gamma", "/u/c");
    let token = pair(&svc);

    let reply = get(port, &token, "/api/pages");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let sessions = &body["sessions"];
    assert_eq!(keys(sessions), ["session-a", "session-b"], "{body}");
    let a = &sessions["session-a"];
    assert_eq!(
        keys(a),
        [
            "label",
            "last_hook_ms",
            "not_listening_since_ms",
            "open_label",
            "run_open",
            "turn"
        ]
    );
    assert_eq!(a["label"], "alpha");
    assert_eq!(a["turn"], "busy");
    assert_eq!(a["run_open"], false);
    let hooked = a["last_hook_ms"].as_i64().unwrap();
    assert!((before..=after).contains(&hooked), "{hooked}");
    // Neither has had a wait, so both read the service's start.
    let since = a["not_listening_since_ms"].as_i64().unwrap();
    assert!((starting..=started).contains(&since), "{since}");
    assert_eq!(
        sessions["session-b"],
        json!({"label": "beta-folder", "turn": "idle", "last_hook_ms": null, "run_open": false,
               "open_label": null, "not_listening_since_ms": since})
    );
    let text = reply.text();
    for secret in [ALPHA, BETA, ALPHA_CONFIG, BETA_CONFIG, "/u/", "path_env"] {
        assert!(!text.contains(secret), "{secret} in the reply: {text}");
    }
}

#[test]
fn worktree_label_reaches_the_browser() {
    const CONFIG: &str = "/u/alpha-config-dir";
    let folder = "/u/repos/alpha/.claude/worktrees/objective-kare-432a8f";
    let svc = Service::start();
    let port = port(&svc);
    publish_from(&svc, "w-page", "session-w", folder, CONFIG);
    hook(&svc, "session-w", "stop_idle", folder, CONFIG);
    let token = pair(&svc);

    let reply = get(port, &token, "/api/pages");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    assert_eq!(body["sessions"]["session-w"]["label"], "alpha", "{body}");
}

#[test]
fn api_page_includes_owner() {
    const FOLDER: &str = "/u/repos/alpha";
    const CONFIG: &str = "/u/alpha-config-dir";
    let svc = Service::start();
    let port = port(&svc);
    publish_from(&svc, "p", SESSION, FOLDER, CONFIG);
    let before = now_ms();
    hook(&svc, SESSION, "step", FOLDER, CONFIG);
    let after = now_ms();
    let token = pair(&svc);

    let reply = get(port, &token, "/api/pages/p");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let owner = &body["owner"];
    assert_eq!(
        keys(owner),
        [
            "label",
            "last_hook_ms",
            "not_listening_since_ms",
            "open_label",
            "run_open",
            "turn"
        ]
    );
    assert_eq!(owner["label"], "alpha");
    assert_eq!(owner["turn"], "busy");
    assert_eq!(owner["run_open"], false);
    let hooked = owner["last_hook_ms"].as_i64().unwrap();
    assert!((before..=after).contains(&hooked), "{hooked}");
    let text = reply.text();
    for secret in [FOLDER, CONFIG, "/u/", "path_env"] {
        assert!(!text.contains(secret), "{secret} in the reply: {text}");
    }
}

#[test]
fn api_pin_and_unpin_page() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    publish(&svc, "other", "checks", json!({}));
    let token = pair(&svc);
    let mut events = Events::open_tcp(port, &token);

    let before = now_ms();
    let reply = pin(port, &token, "p", &json!({"pinned": true}));
    let after = now_ms();
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    assert_eq!(keys(&body), ["id", "pinned_ms"]);
    assert_eq!(body["id"], "p");
    let pinned_ms = body["pinned_ms"].as_i64().unwrap();
    assert!((before..=after).contains(&pinned_ms), "{pinned_ms}");
    assert_eq!(
        events.next().data["event"],
        json!({"type": "page_pinned", "page": "p", "pinned": true})
    );
    let listing = get(port, &token, "/api/pages").json();
    assert_eq!(summary(&listing, "p")["pinned_ms"], pinned_ms);
    assert_eq!(summary(&listing, "other")["pinned_ms"], Value::Null);
    // Pinning again changes nothing and keeps the first time.
    let again = pin(port, &token, "p", &json!({"pinned": true}));
    assert_eq!(again.status, 200, "{}", again.text());
    assert_eq!(again.json(), json!({"id": "p", "pinned_ms": pinned_ms}));

    let reply = pin(port, &token, "p", &json!({"pinned": false}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json(), json!({"id": "p", "pinned_ms": null}));
    // The repeated pin sent no event, so the next is the unpin.
    assert_eq!(
        events.next().data["event"],
        json!({"type": "page_pinned", "page": "p", "pinned": false})
    );
    let listing = get(port, &token, "/api/pages").json();
    assert_eq!(summary(&listing, "p")["pinned_ms"], Value::Null);
    assert_eq!(pinned_count(&svc), 0);
}

#[test]
fn api_pin_refuses_bad_body_and_unknown_page() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    for (body, detail) in [
        (json!({}), "invalid_data: body"),
        (json!({"pinned": true, "x": 1}), "invalid_data: x"),
        (json!({"pinned": "yes"}), "invalid_data: pinned"),
    ] {
        let reply = pin(port, &token, "p", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(
            reply.json(),
            json!({"code": "invalid_data", "detail": detail}),
            "{body}"
        );
    }
    let gone = pin(port, &token, "no-such-page", &json!({"pinned": true}));
    assert_eq!(gone.status, 404, "{}", gone.text());
    assert_eq!(gone.json()["code"], "not_found");
    let bad = pin(port, &token, "Bad_Id", &json!({"pinned": true}));
    assert_eq!(bad.status, 422, "{}", bad.text());
    assert_eq!(bad.json()["code"], "invalid_data");
    assert_eq!(pinned_count(&svc), 0);
    let listing = get(port, &token, "/api/pages").json();
    assert_eq!(summary(&listing, "p")["pinned_ms"], Value::Null);
}

#[test]
fn api_body_must_be_one_object() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    for raw in [
        &br#"{"pinned":true}x"#[..],
        br#"{"pinned":true} {}"#,
        br#"[{"pinned":true}]"#,
    ] {
        let mut opts = Opts::new(port).cookie(&token);
        opts.body = Some(raw.to_vec());
        let reply = send(port, "PUT", "/api/pages/p/pin", &opts);
        assert_eq!(reply.status, 422, "{}", reply.text());
        assert_eq!(
            reply.json(),
            json!({"code": "invalid_data", "detail": "invalid_data: body"})
        );
    }
    assert_eq!(pinned_count(&svc), 0);
}

#[test]
fn api_pin_needs_cookie_header_and_origin() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let body = json!({"pinned": true});
    let good = Opts::new(port).cookie(&token).json(&body);
    let no_cookie = Opts::new(port).json(&body);
    let mut no_header = good.clone();
    no_header.custom = None;
    let mut foreign = good.clone();
    foreign.origin = Some("http://evil.example".into());
    let mut no_origin = good.clone();
    no_origin.origin = None;
    for (what, opts, status) in [
        ("no cookie", &no_cookie, 401),
        ("no header", &no_header, 403),
        ("foreign origin", &foreign, 403),
        ("no origin", &no_origin, 403),
    ] {
        let reply = send(port, "PUT", "/api/pages/p/pin", opts);
        assert_eq!(reply.status, status, "{what}: {}", reply.text());
        assert_eq!(pinned_count(&svc), 0, "{what}");
    }
    // The same request with every guard met goes through.
    let reply = send(port, "PUT", "/api/pages/p/pin", &good);
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(pinned_count(&svc), 1);
}

#[test]
fn api_pin_logs_route_and_page_only() {
    const TITLE: &str = "Secret Pin Title Nobody Logs";
    let svc = Service::start();
    let port = port(&svc);
    let reply = svc.post(
        "/pages",
        &json!({"id": "pinned-page", "page_type": "checks", "title": TITLE, "data": {},
                "session": SESSION, "folder": "/f", "records_dir": "/c"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let token = pair(&svc);
    let reply = pin(port, &token, "pinned-page", &json!({"pinned": true}));
    assert_eq!(reply.status, 200, "{}", reply.text());

    let log = svc.log();
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("page pin set")).collect();
    assert_eq!(lines.len(), 1, "{log}");
    let line = lines[0];
    assert!(line.contains("INFO"), "{line}");
    assert!(line.contains("api_pin_page"), "{line}");
    assert!(line.contains("pinned-page"), "{line}");
    assert!(line.contains("pinned=true"), "{line}");
    for secret in [TITLE, "Secret", token.as_str()] {
        assert!(!log.contains(secret), "{secret} in the log: {log}");
    }
}

// ---- Opening a session ----

/// A desktop app session id, as the hook sends it.
const HOST_REF: &str = "local_0f1e2d3c";
#[cfg(debug_assertions)]
const SESSION_URL: &str = "claude://claude.ai/epitaxy/local_0f1e2d3c";

/// Posts a signal for `session` that carries `host_ref`.
fn hook_from(svc: &Service, session: &str, host_ref: &str) {
    let reply = svc.post(
        "/signals",
        &json!({"session": session, "folder": "/u/repos/alpha", "records_dir": "/u/c",
                "signal": "stop_idle", "host_ref": host_ref}),
    );
    assert_eq!(reply.status, 204, "{}", reply.body);
}

/// The stand-in for the platform's opener, in a folder of its own: it adds
/// its arguments and its stdin to files there, repeats its stdin on both
/// outputs (so a leak would show), then does what `mode` says.
#[cfg(debug_assertions)]
struct Opener {
    dir: tempfile::TempDir,
}

#[cfg(debug_assertions)]
impl Opener {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = short_tmp();
        let script = format!(
            "#!/bin/sh\ncd '{}' || exit 9\necho \"$$\" > pid\nprintf '%s\\n' \"$@\" >> args\n\
             cat > last\ncat last >> stdin\ncat last\ncat last >&2\n\
             case \"$(cat mode 2>/dev/null)\" in\n\
             fail) exit 3 ;;\nslow) sleep 1 ;;\nhang) exec sleep 30 ;;\nesac\n",
            dir.path().display()
        );
        let program = dir.path().join("opener.sh");
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Self { dir }
    }

    /// A service that opens with this stand-in, plus `more`.
    fn service(&self, more: &[(&str, &str)]) -> Service {
        let program = self.dir.path().join("opener.sh");
        let mut envs = vec![("AGENT_OFFICE_TEST_OPENER", program.to_str().unwrap())];
        envs.extend_from_slice(more);
        Service::start_with(&envs)
    }

    /// Sets what the next opener does: `fail`, `slow` (works after 1 s) or
    /// `hang`; anything else works at once.
    fn mode(&self, mode: &str) {
        fs::write(self.dir.path().join("mode"), mode).unwrap();
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    /// Everything the openers were given on stdin; empty when none ran.
    fn stdin(&self) -> String {
        self.file("stdin")
    }

    /// Whether no opener has started.
    fn never_ran(&self) -> bool {
        !self.dir.path().join("pid").exists()
    }
}

/// `POST /api/pages/<page>/open-session` with the session cookie and `{}`.
#[cfg(debug_assertions)]
fn open_session(port: u16, token: &str, page: &str) -> Raw {
    let path = format!("/api/pages/{page}/open-session");
    post(port, token, &path, &json!({}))
}

#[cfg(debug_assertions)]
#[test]
fn api_open_session_launches_the_owners_link() {
    let opener = Opener::new();
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    // Another session's reference is never the one opened.
    hook_from(&svc, "session-b", "local_b");
    let token = pair(&svc);
    let before = get(port, &token, "/api/pages").json();

    let reply = open_session(port, &token, "p");
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json(), json!({"opened": true}));
    assert_eq!(opener.stdin(), format!("open location \"{SESSION_URL}\"\n"));
    assert_eq!(opener.file("args"), "-\n");
    // Nothing was stored and no event was sent.
    assert_eq!(get(port, &token, "/api/pages").json(), before);
}

#[cfg(debug_assertions)]
#[test]
fn api_open_session_without_link_is_409() {
    let opener = Opener::new();
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);

    let reply = open_session(port, &token, "p");
    assert_eq!(reply.status, 409, "{}", reply.text());
    let body = reply.json();
    assert_eq!(keys(&body), ["code", "detail"]);
    assert_eq!(body["code"], "no_session_link");

    let reply = open_session(port, &token, "missing");
    assert_eq!(reply.status, 404, "{}", reply.text());
    assert_eq!(reply.json()["code"], "not_found");

    // With a link to open, a body that names an address is still refused.
    hook_from(&svc, SESSION, HOST_REF);
    let reply = post(
        port,
        &token,
        "/api/pages/p/open-session",
        &json!({"url": "http://evil.example/"}),
    );
    assert_eq!(reply.status, 422, "{}", reply.text());
    assert_eq!(reply.json()["code"], "invalid_data");
    assert!(opener.never_ran());
}

/// A session of a host this build doesn't have opens nothing, though its
/// reference is in the form of one it does have.
#[cfg(debug_assertions)]
#[test]
fn api_open_session_unknown_host_is_409() {
    let opener = Opener::new();
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let changed = db(&svc.home)
        .execute("UPDATE sessions SET host = 'gone' WHERE id = ?1", [SESSION])
        .unwrap();
    assert_eq!(changed, 1);
    let token = pair(&svc);

    let opened = open_session(port, &token, "p");
    assert_eq!(opened.status, 409, "{}", opened.text());
    assert_eq!(opened.json()["code"], "no_session_link");
    assert!(opener.never_ran());

    let page = get(port, &token, "/api/pages/p");
    let list = get(port, &token, "/api/pages");
    let preview = previews(port, &token, &json!({"ids": ["p"]}));
    assert_eq!(page.json()["owner"]["open_label"], Value::Null);
    for reply in [&opened, &page, &list, &preview] {
        assert!(!reply.text().contains("gone"), "{}", reply.text());
    }
}

#[cfg(debug_assertions)]
#[test]
fn api_open_session_never_launches_a_malformed_reference() {
    let opener = Opener::new();
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let token = pair(&svc);
    // The first can't come through a signal; the second can, but isn't in
    // the host's form.
    for bad in ["x\" & quit & \"", "other_1"] {
        let changed = db(&svc.home)
            .execute(
                "UPDATE sessions SET host_ref = ?1 WHERE id = ?2",
                [bad, SESSION],
            )
            .unwrap();
        assert_eq!(changed, 1);
        let reply = open_session(port, &token, "p");
        assert_eq!(reply.status, 409, "{bad}: {}", reply.text());
        assert_eq!(reply.json()["code"], "no_session_link", "{bad}");
        assert!(!reply.text().contains(bad), "{}", reply.text());
        let page = get(port, &token, "/api/pages/p").json();
        assert_eq!(page["owner"]["open_label"], Value::Null, "{bad}");
    }
    assert!(opener.never_ran());
}

#[cfg(debug_assertions)]
#[test]
fn api_open_session_reports_a_failed_launch() {
    let assert_failed = |reply: &Raw| {
        assert_eq!(reply.status, 500, "{}", reply.text());
        let body = reply.json();
        assert_eq!(keys(&body), ["code", "detail"]);
        assert_eq!(body["code"], "open_failed");
        for secret in [HOST_REF, "claude://"] {
            assert!(!reply.text().contains(secret), "{}", reply.text());
        }
    };
    let opener = Opener::new();
    opener.mode("fail");
    let svc = opener.service(&[]);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    assert_failed(&open_session(port(&svc), &pair(&svc), "p"));
    assert!(!opener.never_ran());

    let opener = Opener::new();
    opener.mode("hang");
    let svc = opener.service(&[("AGENT_OFFICE_TEST_LAUNCH_TIMEOUT_MS", "1500")]);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let token = pair(&svc);
    let started = Instant::now();
    assert_failed(&open_session(port(&svc), &token, "p"));
    assert!(started.elapsed() < Duration::from_secs(20));
    // `exec` kept the script's pid, and the service reaped it.
    let pid: i32 = opener.file("pid").trim().parse().unwrap();
    // SAFETY: signal 0 only asks whether the process exists.
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1, "opener {pid} still runs");
}

#[cfg(debug_assertions)]
#[test]
fn api_open_session_needs_paired_session_and_origin() {
    let opener = Opener::new();
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let token = pair(&svc);
    let good = Opts::new(port).cookie(&token).json(&json!({}));
    let mut no_cookie = good.clone();
    no_cookie.cookie = None;
    let mut no_header = good.clone();
    no_header.custom = None;
    let mut no_origin = good.clone();
    no_origin.origin = None;
    let mut foreign = good.clone();
    foreign.origin = Some("http://evil.example".into());
    for (what, opts, status, code) in [
        ("no cookie", &no_cookie, 401, "unauthorized"),
        ("no header", &no_header, 403, "forbidden"),
        ("no origin", &no_origin, 403, "forbidden"),
        ("foreign origin", &foreign, 403, "forbidden"),
    ] {
        let reply = send(port, "POST", "/api/pages/p/open-session", opts);
        assert_eq!(reply.status, status, "{what}: {}", reply.text());
        assert_eq!(reply.json()["code"], code, "{what}");
        assert!(opener.never_ran(), "{what}");
    }
    // The same request with every check met goes through.
    let reply = send(port, "POST", "/api/pages/p/open-session", &good);
    assert_eq!(reply.status, 200, "{}", reply.text());
}

#[cfg(debug_assertions)]
#[test]
fn api_open_session_logs_page_id_only() {
    let opener = Opener::new();
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "logged-page", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let token = pair(&svc);
    assert_eq!(open_session(port, &token, "logged-page").status, 200);
    opener.mode("fail");
    assert_eq!(open_session(port, &token, "logged-page").status, 500);

    let log = svc.log();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("api_open_session"))
        .collect();
    assert_eq!(lines.len(), 2, "{log}");
    for line in &lines {
        assert!(line.contains("logged-page"), "{line}");
    }
    assert!(lines[0].contains("INFO"), "{}", lines[0]);
    assert!(lines[1].contains("ERROR"), "{}", lines[1]);
    assert!(lines[1].contains("open_failed"), "{}", lines[1]);
    for secret in [HOST_REF, "claude://", "epitaxy", SESSION, token.as_str()] {
        assert!(!log.contains(secret), "{secret} in the log: {log}");
    }
}

/// A launch goes on when the browser goes away, and its outcome is logged.
#[cfg(debug_assertions)]
#[test]
fn api_open_session_logs_after_a_disconnect() {
    let opener = Opener::new();
    opener.mode("slow");
    let svc = opener.service(&[]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let opts = Opts::new(port).cookie(&pair(&svc)).json(&json!({}));
    send_and_close(
        port,
        "POST",
        "/api/pages/p/open-session",
        &opts,
        Duration::from_millis(300),
    );
    assert!(!svc.log().contains("session opened"), "{}", svc.log());
    wait_for_log(&svc, "session opened");
}

#[test]
fn api_owner_status_has_label_and_no_reference() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    hook_from(&svc, SESSION, HOST_REF);
    let token = pair(&svc);
    let page = get(port, &token, "/api/pages/p");
    let list = get(port, &token, "/api/pages");
    let preview = previews(port, &token, &json!({"ids": ["p"]}));
    for (what, reply, owner) in [
        ("page", &page, page.json()["owner"].clone()),
        ("list", &list, list.json()["sessions"][SESSION].clone()),
        (
            "preview",
            &preview,
            preview.json()["pages"][0]["owner"].clone(),
        ),
    ] {
        assert_eq!(reply.status, 200, "{what}: {}", reply.text());
        assert_eq!(owner["open_label"], "Open in Claude", "{what}: {owner}");
        for secret in [HOST_REF, "claude://"] {
            assert!(!reply.text().contains(secret), "{what}: {}", reply.text());
        }
    }
}

/// `not_listening_since_ms` of [`SESSION`] in the page list.
fn listed_since(port: u16, token: &str) -> Value {
    listed_since_of(port, token, SESSION)
}

fn listed_since_of(port: u16, token: &str, session: &str) -> Value {
    let list = get(port, token, "/api/pages");
    assert_eq!(list.status, 200, "{}", list.text());
    let owner = &list.json()["sessions"][session];
    assert!(owner.get("not_listening_since_ms").is_some(), "{owner}");
    owner["not_listening_since_ms"].clone()
}

/// The same field in the page list, the page and its preview, which must
/// agree.
fn since_in_each_read(port: u16, token: &str) -> Value {
    since_in_each_read_of(port, token, SESSION)
}

/// The same for the session that owns page `p`.
fn since_in_each_read_of(port: u16, token: &str, session: &str) -> Value {
    let list = listed_since_of(port, token, session);
    let page = get(port, token, "/api/pages/p").json()["owner"].clone();
    let preview = previews(port, token, &json!({"ids": ["p"]})).json()["pages"][0]["owner"].clone();
    for (what, owner) in [("page", page), ("preview", preview)] {
        assert_eq!(owner["not_listening_since_ms"], list, "{what}: {owner}");
        assert!(owner.get("not_listening_since_ms").is_some(), "{what}");
    }
    list
}

/// Reads frames until a `listening_changed` for [`SESSION`].
fn wait_listening_changed(events: &mut Events) {
    wait_event(events, |e| {
        e["type"] == "listening_changed" && e["session"] == SESSION
    });
}

#[test]
fn api_owner_reads_carry_not_listening_since() {
    let starting = now_ms();
    let svc = Service::start();
    let started = now_ms();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let mut events = Events::open_tcp(port, &token);

    let since = since_in_each_read(port, &token).as_i64().unwrap();
    assert!((starting..=started).contains(&since), "{since}");

    let wait = svc.events_for(SESSION);
    wait_listening_changed(&mut events);
    assert_eq!(since_in_each_read(port, &token), Value::Null);

    let dropping = now_ms();
    drop(wait);
    wait_listening_changed(&mut events);
    let dropped = now_ms();
    let since = since_in_each_read(port, &token).as_i64().unwrap();
    assert!((dropping..=dropped).contains(&since), "{since}");
}

#[cfg(debug_assertions)]
const FAKE_CODEX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-codex.sh");

/// A service with one Codex session, which owns page `p`, and the folder of
/// its records. The only `codex` a wake can find is the fake one, so what
/// holds a wake back is the session and not a missing program.
#[cfg(debug_assertions)]
struct CodexRig {
    svc: Service,
    _programs: tempfile::TempDir,
    records: PathBuf,
    port: u16,
    token: String,
}

#[cfg(debug_assertions)]
impl CodexRig {
    const SESSION: &str = "01a2cdd4-fc70-7993-a345-ce9c25805c5d";

    fn start(more: &[(&str, &str)]) -> Self {
        let programs = tempfile::tempdir().unwrap();
        // `copy` keeps the fixture's mode, which lets it run.
        fs::copy(FAKE_CODEX, programs.path().join("codex")).unwrap();
        let folder = programs.path().to_str().unwrap();
        let mut envs = vec![
            ("AGENT_OFFICE_TEST_HOOKS", "1"),
            ("AGENT_OFFICE_WAKE_FOLDER", folder),
            ("AO_FAKE_DIR", folder),
        ];
        envs.extend_from_slice(more);
        let svc = Service::start_with(&envs);
        let records = user_home(&svc.home).join(".codex");
        fs::create_dir_all(records.join("thread-writer-locks")).unwrap();
        let (port, token) = (port(&svc), pair(&svc));
        Self {
            svc,
            _programs: programs,
            records,
            port,
            token,
        }
    }

    fn publish(&self) {
        let reply = self.svc.post(
            "/pages",
            &json!({"id": "p", "page_type": "checks", "title": "A Page", "data": {},
                    "session": Self::SESSION, "host": "codex", "folder": "/u/repos/alpha",
                    "records_dir": self.records}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    /// Records a signal; returns its time.
    fn signal(&self, signal: &str) -> i64 {
        let reply = self.svc.post(
            "/signals",
            &json!({"session": Self::SESSION, "host": "codex", "folder": "/u/repos/alpha",
                    "records_dir": self.records, "signal": signal}),
        );
        assert_eq!(reply.status, 204, "{}", reply.body);
        db(&self.svc.home)
            .query_row("SELECT last_hook_ms FROM sessions", [], |r| r.get(0))
            .unwrap()
    }

    /// Opens the session, as Codex does, until the lock is dropped.
    fn open(&self) -> File {
        let locks = self.records.join("thread-writer-locks");
        let lock = File::create(locks.join(format!("{}.lock", Self::SESSION))).unwrap();
        assert!(fs4::fs_std::FileExt::try_lock_exclusive(&lock).unwrap());
        lock
    }

    fn since(&self) -> Value {
        since_in_each_read_of(self.port, &self.token, Self::SESSION)
    }

    /// Waits for the log to say that a wake was held back for `reason`, and
    /// checks that it gives no other.
    fn held_back(&self, reason: &str) {
        let line = |reason: &str| {
            let session = Self::SESSION;
            format!("wake held back session={session} reason=\"{reason}")
        };
        wait_for_log(&self.svc, &line(&format!("{reason}\"")));
        let log = self.svc.log();
        let all = log.matches(&line("")).count();
        assert_eq!(all, log.matches(&line(reason)).count(), "{log}");
    }
}

#[cfg(debug_assertions)]
#[test]
fn api_owner_codex_session_follows_its_lock() {
    let rig = CodexRig::start(&[]);
    let lock = rig.open();
    let heard = rig.signal("stop_idle");
    rig.publish();
    assert_eq!(rig.since(), Value::Null);
    drop(lock);
    assert_eq!(rig.since(), heard);
    // Its own `wait` would change nothing, connected or not.
    let _wait = rig.svc.events_for(CodexRig::SESSION);
    assert_eq!(rig.since(), heard);

    let records = rig.records.to_str().unwrap();
    for reply in [
        get(rig.port, &rig.token, "/api/pages"),
        get(rig.port, &rig.token, "/api/pages/p"),
        previews(rig.port, &rig.token, &json!({"ids": ["p"]})),
    ] {
        assert_eq!(reply.status, 200);
        for private in ["codex", records] {
            assert!(!reply.text().contains(private), "{private}");
        }
    }
}

#[cfg(debug_assertions)]
#[test]
fn api_owner_interrupted_session_is_not_listening() {
    let rig = CodexRig::start(&[]);
    let _lock = rig.open();
    rig.signal("prompt");
    rig.publish();
    assert_eq!(rig.since(), Value::Null);
    let interrupted = rig.signal("interrupt");
    assert_eq!(rig.since(), interrupted);
    rig.signal("prompt");
    assert_eq!(rig.since(), Value::Null);
    rig.signal("stop_idle");
    assert_eq!(rig.since(), Value::Null);
}

#[cfg(debug_assertions)]
#[test]
fn api_owner_unheard_codex_session_is_not_listening() {
    let starting = now_ms();
    let rig = CodexRig::start(&[]);
    let started = now_ms();
    let _lock = rig.open();
    rig.publish();
    let since = rig.since().as_i64().expect("nothing reaches it");
    assert!((starting..=started).contains(&since), "{since}");
    // Its first hook is enough.
    rig.signal("step");
    assert_eq!(rig.since(), Value::Null);
}

#[cfg(debug_assertions)]
#[test]
fn closed_session_with_an_answer_sends_listening_changed() {
    let rig = CodexRig::start(&[
        ("AGENT_OFFICE_WAKE_SETTLE_MS", "1"),
        ("AGENT_OFFICE_WAKE_RECHECK_MS", "100"),
    ]);
    let heard = rig.signal("stop_idle");
    rig.publish();
    let mut events = Events::open_tcp(rig.port, &rig.token);
    rig.svc.message("p", "c1");
    wait_event(&mut events, |e| e["type"] == "answer_changed");
    wait_event(&mut events, |e| {
        e["type"] == "listening_changed" && e["session"] == CodexRig::SESSION
    });
    rig.held_back("closed");
    assert_eq!(rig.since(), heard);

    // Later looks find it closed still, and don't say so again.
    thread::sleep(Duration::from_millis(500));
    let _wait = rig.svc.events_for(SESSION);
    let next = wait_event(&mut events, |e| e["type"] == "listening_changed");
    assert_eq!(next["session"], SESSION);
}

/// A session whose records are elsewhere is never woken, so its page doesn't
/// say that anything is listening, though it is open.
#[cfg(debug_assertions)]
#[test]
fn session_with_another_codex_home_is_not_listening() {
    let mut rig = CodexRig::start(&[
        ("AGENT_OFFICE_WAKE_SETTLE_MS", "1"),
        ("AGENT_OFFICE_WAKE_RECHECK_MS", "100"),
    ]);
    let usual = rig.records.clone();
    rig.records = usual.with_file_name("other");
    fs::create_dir_all(rig.records.join("thread-writer-locks")).unwrap();
    let _lock = rig.open();
    let heard = rig.signal("stop_idle");
    rig.publish();
    assert_eq!(rig.since(), heard);
    let mut events = Events::open_tcp(rig.port, &rig.token);
    rig.svc.message("p", "c1");
    wait_event(&mut events, |e| {
        e["type"] == "listening_changed" && e["session"] == CodexRig::SESSION
    });
    rig.held_back("other_codex_home");
    assert_eq!(rig.since(), heard);
}

/// Without the folder of locks nobody can tell whether the session is open,
/// so nothing wakes it, and the page is told to look again.
#[cfg(debug_assertions)]
#[test]
fn missing_lock_folder_sends_listening_changed() {
    let rig = CodexRig::start(&[
        ("AGENT_OFFICE_WAKE_SETTLE_MS", "1"),
        ("AGENT_OFFICE_WAKE_RECHECK_MS", "100"),
    ]);
    fs::remove_dir(rig.records.join("thread-writer-locks")).unwrap();
    let heard = rig.signal("stop_idle");
    rig.publish();
    let mut events = Events::open_tcp(rig.port, &rig.token);
    rig.svc.message("p", "c1");
    wait_event(&mut events, |e| {
        e["type"] == "listening_changed" && e["session"] == CodexRig::SESSION
    });
    rig.held_back("no_session_records");
    assert_eq!(rig.since(), heard);
}

#[test]
fn read_after_listening_event_shows_the_change() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let mut events = Events::open_tcp(port, &token);
    // Each read finishes before the wait changes again.
    for round in 0..50 {
        let wait = svc.events_for(SESSION);
        wait_listening_changed(&mut events);
        assert_eq!(listed_since(port, &token), Value::Null, "round {round}");
        drop(wait);
        wait_listening_changed(&mut events);
        assert!(listed_since(port, &token).is_i64(), "round {round}");
    }
}

/// Waits are counted after each read's position: one that connects while
/// the reads' store calls are held up counts.
#[cfg(debug_assertions)]
#[test]
fn owner_reads_count_waits_after_the_read() {
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let hold = |ms: u64| {
        let held = svc.post("/test-hooks/hold-store", &json!({"ms": ms}));
        assert_eq!(held.status, 200, "{}", held.body);
    };
    // The first hold keeps the reads' cookie checks queued until the second
    // is queued behind them, so only their own store calls wait for that.
    hold(600);
    thread::scope(|scope| {
        let list =
            scope.spawn(|| get(port, &token, "/api/pages").json()["sessions"][SESSION].clone());
        let page = scope.spawn(|| get(port, &token, "/api/pages/p").json()["owner"].clone());
        let preview = scope.spawn(|| {
            previews(port, &token, &json!({"ids": ["p"]})).json()["pages"][0]["owner"].clone()
        });
        thread::sleep(Duration::from_millis(250));
        hold(2000);
        // Past the first hold, and well inside the second.
        thread::sleep(Duration::from_millis(700));
        let _wait = svc.events_for(SESSION);
        let reads = [("list", list), ("page", page), ("preview", preview)];
        for (what, read) in &reads {
            assert!(!read.is_finished(), "the {what} read wasn't held up");
        }
        for (what, read) in reads {
            let owner = read.join().unwrap();
            assert_eq!(
                owner.get("not_listening_since_ms"),
                Some(&Value::Null),
                "{what}: {owner}"
            );
        }
    });
}

// ---- The unattended setting, Stop and page status ----

const FAKE_CLAUDE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-claude.sh");
/// The session the runner reopens in the Stop tests.
const RUN_SID: &str = "run-session-1";
const RUN_PAGE: &str = "run-page";

/// A paired browser on a service with test hooks on, the fake dialog in
/// place of `osascript` (so no dialog ever shows) and the fake `claude`
/// in place of the real one, with short runner timings and a long cap.
/// `dir` holds the dialog's mode file and log and the fake's records.
struct Rig {
    svc: Service,
    dir: tempfile::TempDir,
    port: u16,
    token: String,
}

impl Rig {
    fn new(extra: &[(&str, &str)]) -> Self {
        let dir = short_tmp();
        let fake = dir.path().join("fake");
        fs::create_dir_all(&fake).unwrap();
        let text = |p: PathBuf| p.to_str().unwrap().to_owned();
        let log = text(dir.path().join("dialog.log"));
        let mode = text(dir.path().join("dialog.mode"));
        let fake = text(fake);
        let mut envs: Vec<(&str, &str)> = vec![
            ("AGENT_OFFICE_TEST_HOOKS", "1"),
            ("AGENT_OFFICE_OSASCRIPT", FAKE_DIALOG),
            ("AO_DIALOG_LOG", &log),
            ("AO_DIALOG_MODE", &mode),
            ("AGENT_OFFICE_RESUME_PROGRAM", FAKE_CLAUDE),
            ("AO_FAKE_DIR", &fake),
            ("AGENT_OFFICE_RUN_QUIET_MS", "300"),
            ("AGENT_OFFICE_RUN_SETTLE_MS", "100"),
            ("AGENT_OFFICE_RUN_GAP_MS", "2000"),
            ("AGENT_OFFICE_RUN_CAP_MS", "60000"),
            ("AGENT_OFFICE_RUN_GRACE_MS", "500"),
            ("AGENT_OFFICE_RUN_RENEW_MS", "1000"),
            // So nothing a run's hooks read comes from this process.
            ("CLAUDE_PROJECT_DIR", ""),
            ("CLAUDE_CODE_SESSION_ID", ""),
            ("CLAUDE_CONFIG_DIR", ""),
        ];
        envs.extend_from_slice(extra);
        let svc = Service::start_with(&envs);
        let port = port(&svc);
        let token = pair(&svc);
        Self {
            svc,
            dir,
            port,
            token,
        }
    }

    /// Sets what the fake dialog does next (see `fake-osascript.sh`).
    fn dialog(&self, mode: &str) {
        fs::write(self.dir.path().join("dialog.mode"), mode).unwrap();
    }

    /// The argv of each dialog the service ran, in order.
    fn dialogs(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.dir.path().join("dialog.log"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn opts(&self) -> Opts {
        Opts::new(self.port).cookie(&self.token)
    }

    fn post(&self, path: &str, body: &Value) -> Raw {
        send(self.port, "POST", path, &self.opts().json(body))
    }

    fn get(&self, path: &str) -> Raw {
        get(self.port, &self.token, path)
    }

    fn set_on(&self, on: bool) {
        let reply = self
            .svc
            .post("/test-hooks/set-unattended", &json!({"on": on}));
        assert_eq!(reply.status, 200, "{}", reply.body);
    }

    fn settings(&self) -> Value {
        let reply = self.get("/api/settings");
        assert_eq!(reply.status, 200, "{}", reply.text());
        reply.json()
    }

    /// Registers `RUN_SID` through a hook with a quiet transcript and an
    /// empty `sessions` folder, turns the setting on and publishes a
    /// requested page for each id.
    fn hooked_session(&self, pages: &[&str]) {
        let project = self.dir.path().join("proj");
        let config = self.dir.path().join("config");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(config.join("projects/p")).unwrap();
        fs::create_dir_all(config.join("sessions")).unwrap();
        let transcript = config.join(format!("projects/p/{RUN_SID}.jsonl"));
        fs::write(&transcript, "{}\n").unwrap();
        File::options()
            .write(true)
            .open(&transcript)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(60))
            .unwrap();
        let reply = self.svc.post(
            "/signals",
            &json!({"session": RUN_SID, "folder": project, "records_dir": config,
                    "signal": "stop_idle", "path": "/usr/bin:/bin"}),
        );
        assert_eq!(reply.status, 204, "{}", reply.body);
        self.set_on(true);
        // Answers count only when made after the setting's on time.
        thread::sleep(Duration::from_millis(5));
        for id in pages {
            let reply = self.svc.post(
                "/pages",
                &json!({"id": id, "page_type": "checks", "title": "A Page", "data": {},
                        "unattended_requested": true, "session": RUN_SID,
                        "folder": project, "records_dir": config}),
            );
            assert_eq!(reply.status, 200, "{}", reply.body);
        }
    }

    fn fake_mode(&self, mode: &str) {
        fs::write(self.dir.path().join("fake/mode"), mode).unwrap();
    }

    fn fake_file(&self, ext: &str) -> Option<String> {
        fs::read_to_string(self.dir.path().join(format!("fake/{RUN_SID}.{ext}"))).ok()
    }

    /// The pid (and process group) of the first run the fake recorded.
    fn wait_started(&self) -> i32 {
        wait_for(Duration::from_secs(30), "the run to start", || {
            self.fake_file("started")?
                .lines()
                .next()?
                .trim()
                .parse()
                .ok()
        })
    }

    /// Every run as `(id, ended_ms, outcome)`, oldest first.
    fn runs(&self) -> Vec<(String, Option<i64>, Option<String>)> {
        let db = db(&self.svc.home);
        let mut stmt = db
            .prepare("SELECT id, ended_ms, outcome FROM runs ORDER BY started_ms, id")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn wait_run_open(&self) -> String {
        wait_for(Duration::from_secs(30), "a run to open", || {
            let runs = self.runs();
            runs.into_iter().find(|r| r.1.is_none()).map(|r| r.0)
        })
    }

    fn wait_run_closed(&self) -> String {
        wait_for(Duration::from_secs(30), "the run to close", || {
            let runs = self.runs();
            let (_, ended, outcome) = runs.into_iter().next()?;
            ended.and(outcome)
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

    /// Every page's `last_stop_ms`, by id.
    fn last_stops(&self) -> Vec<(String, Option<i64>)> {
        let db = db(&self.svc.home);
        let mut stmt = db
            .prepare("SELECT id, last_stop_ms FROM pages ORDER BY id")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        // The service first, so it starts no more runs; then every group
        // the fake recorded.
        self.svc.stop();
        let pgids = self.fake_file("pgids").unwrap_or_default();
        for pid in pgids.lines().filter_map(|l| l.trim().parse::<i32>().ok()) {
            if pid > 1 {
                // SAFETY: kill has no memory preconditions; a negative pid
                // names the fake's own process group.
                unsafe {
                    libc::kill(-pid, libc::SIGKILL);
                }
            }
        }
    }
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

/// Sends one request over loopback TCP, waits `linger`, then closes the
/// connection without reading the reply, as a browser that reloads does.
fn send_and_close(port: u16, method: &str, path: &str, opts: &Opts, linger: Duration) {
    use std::io::Write;
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let body = opts.body.clone().unwrap_or_default();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in [
        ("Origin", &opts.origin),
        ("X-Agent-Office", &opts.custom),
        ("Cookie", &opts.cookie),
    ] {
        if let Some(value) = value {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(&body).unwrap();
    stream.flush().unwrap();
    thread::sleep(linger);
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// Whether any process is left in the group `pgid`.
fn group_alive(pgid: i32) -> bool {
    // SAFETY: signal 0 only checks that the group has a member.
    let r = unsafe { libc::kill(-pgid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Reads frames until one whose event matches `want`.
fn wait_event(events: &mut Events, want: impl Fn(&Value) -> bool) -> Value {
    loop {
        let frame = events.next();
        if want(&frame.data["event"]) {
            return frame.data["event"].clone();
        }
    }
}

#[test]
fn settings_turn_on_after_dialog_confirms() {
    let rig = Rig::new(&[]);
    assert_eq!(
        rig.settings(),
        json!({"unattended": {"on": false, "on_ms": null}, "ask_on_pages": {"on": false}})
    );
    let mut events = Events::open_tcp(rig.port, &rig.token);

    rig.dialog("slow 3");
    let first = {
        let (port, opts) = (rig.port, rig.opts().json(&json!({"on": true})));
        thread::spawn(move || send(port, "POST", "/api/settings/unattended", &opts))
    };
    wait_for(Duration::from_secs(10), "the dialog to open", || {
        (!rig.dialogs().is_empty()).then_some(())
    });
    // A second request while the dialog is open gets the current value at
    // once, without a second dialog.
    let started = Instant::now();
    let second = rig.post("/api/settings/unattended", &json!({"on": true}));
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(second.status, 200, "{}", second.text());
    assert_eq!(second.json(), json!({"on": false, "confirmed": false}));

    let first = first.join().unwrap();
    assert_eq!(first.status, 200, "{}", first.text());
    assert_eq!(first.json(), json!({"on": true, "confirmed": true}));
    assert_eq!(rig.dialogs(), vec![dialog_args(MESSAGE, TITLE)]);
    let settings = rig.settings();
    assert_eq!(settings["unattended"]["on"], true, "{settings}");
    assert!(
        settings["unattended"]["on_ms"].as_i64().is_some(),
        "{settings}"
    );
    let event = wait_event(&mut events, |e| e["type"] == "setting_changed");
    assert_eq!(
        event,
        json!({"type": "setting_changed", "unattended": true})
    );

    // Already on: confirmed with no dialog.
    let again = rig.post("/api/settings/unattended", &json!({"on": true}));
    assert_eq!(again.json(), json!({"on": true, "confirmed": true}));
    assert_eq!(rig.dialogs().len(), 1);
    assert_eq!(rig.settings(), settings);

    for body in [
        json!({"on": true, "force": true}),
        json!({}),
        json!({"on": 1}),
    ] {
        let reply = rig.post("/api/settings/unattended", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(reply.json()["code"], "invalid_data", "{body}");
    }
    assert_eq!(rig.dialogs().len(), 1);
}

#[test]
fn settings_stay_off_when_dialog_cancelled() {
    let rig = Rig::new(&[]);
    rig.dialog("cancel");
    let reply = rig.post("/api/settings/unattended", &json!({"on": true}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json(), json!({"on": false, "confirmed": false}));
    assert_eq!(rig.dialogs().len(), 1);
    assert_eq!(
        rig.settings(),
        json!({"unattended": {"on": false, "on_ms": null}, "ask_on_pages": {"on": false}})
    );
}

#[test]
fn settings_turn_off_without_dialog() {
    let rig = Rig::new(&[]);
    rig.dialog("turn-on");
    rig.set_on(true);
    let on = rig.settings();
    assert_eq!(on["unattended"]["on"], true, "{on}");
    let on_ms = on["unattended"]["on_ms"].clone();
    assert!(on_ms.is_i64(), "{on}");
    for _ in 0..2 {
        let reply = rig.post("/api/settings/unattended", &json!({"on": false}));
        assert_eq!(reply.status, 200, "{}", reply.text());
        assert_eq!(reply.json(), json!({"on": false, "confirmed": true}));
    }
    assert!(rig.dialogs().is_empty(), "{:?}", rig.dialogs());
    // The on time is kept until the next turn-on.
    assert_eq!(
        rig.settings(),
        json!({"unattended": {"on": false, "on_ms": on_ms}, "ask_on_pages": {"on": false}})
    );
}

#[test]
fn settings_routes_need_cookie_and_header() {
    let rig = Rig::new(&[]);
    rig.dialog("turn-on");
    let port = rig.port;
    publish(&rig.svc, "p", "checks", json!({}));
    // An open run, so a Stop that got through would show in last_stop_ms.
    let reply = rig
        .svc
        .post("/test-hooks/open-run", &json!({"session": SESSION}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    for (method, path, body) in [
        (
            "POST",
            "/api/settings/unattended",
            Some(json!({"on": true})),
        ),
        ("GET", "/api/settings", None),
        ("POST", "/api/pages/p/stop", Some(json!({}))),
    ] {
        let mut good = rig.opts();
        if let Some(body) = &body {
            good = good.json(body);
        }
        let mut no_cookie = good.clone();
        no_cookie.cookie = None;
        let mut no_header = good.clone();
        no_header.custom = None;
        let mut foreign = good.clone();
        foreign.origin = Some("http://evil.example".into());
        let mut cases = vec![
            ("no cookie", no_cookie, 401),
            ("no header", no_header, 403),
            ("foreign origin", foreign, 403),
        ];
        if method == "POST" {
            let mut no_origin = good.clone();
            no_origin.origin = None;
            cases.push(("no origin", no_origin, 403));
        }
        for (what, opts, status) in cases {
            let reply = send(port, method, path, &opts);
            assert_eq!(reply.status, status, "{path} {what}: {}", reply.text());
        }
    }
    assert!(rig.dialogs().is_empty(), "{:?}", rig.dialogs());
    assert_eq!(
        rig.settings(),
        json!({"unattended": {"on": false, "on_ms": null}, "ask_on_pages": {"on": false}})
    );
    assert_eq!(rig.last_stops(), vec![("p".to_owned(), None)]);
}

const ASK_ON_PAGES: &str = "/api/settings/ask-on-pages";

#[test]
fn ask_on_pages_route_turns_on_and_off() {
    let rig = Rig::new(&[]);
    rig.dialog("cancel");
    let mut events = Events::open_tcp(rig.port, &rig.token);
    let before = rig.settings();
    assert_eq!(before["ask_on_pages"], json!({"on": false}), "{before}");

    for on in [true, false] {
        // The second time changes nothing and sends no event.
        for _ in 0..2 {
            let reply = rig.post(ASK_ON_PAGES, &json!({"on": on}));
            assert_eq!(reply.status, 200, "{}", reply.text());
            assert_eq!(reply.json(), json!({"on": on}));
        }
        let settings = rig.settings();
        assert_eq!(settings["ask_on_pages"], json!({"on": on}), "{settings}");
        assert_eq!(settings["unattended"], before["unattended"]);
        assert_eq!(
            rig.svc.get("/settings").body,
            json!({"ask_on_pages": {"on": on}})
        );
        assert_eq!(
            events.next().data["event"],
            json!({"type": "ask_on_pages_changed", "on": on})
        );
    }

    for body in [
        json!({"on": true, "force": true}),
        json!({}),
        json!({"on": 1}),
    ] {
        let reply = rig.post(ASK_ON_PAGES, &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(reply.json()["code"], "invalid_data", "{body}");
    }
    assert_eq!(rig.settings(), before);
    // The next event is the page's, so nothing else was sent.
    publish(&rig.svc, "p", "checks", json!({}));
    assert_eq!(events.next().data["event"]["type"], "page_changed");
    assert!(rig.dialogs().is_empty(), "{:?}", rig.dialogs());

    let log = rig.svc.log();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("api_set_ask_on_pages") && l.contains("INFO"))
        .collect();
    assert_eq!(lines.len(), 4, "{log}");
    assert!(lines[0].contains("on=true"), "{}", lines[0]);
    assert!(lines[3].contains("on=false"), "{}", lines[3]);
}

#[test]
fn ask_on_pages_route_needs_cookie_and_header() {
    let rig = Rig::new(&[]);
    for on in [false, true] {
        let reply = rig.post(ASK_ON_PAGES, &json!({"on": on}));
        assert_eq!(reply.status, 200, "{}", reply.text());
        let before = rig.settings();
        assert_eq!(before["ask_on_pages"], json!({"on": on}), "{before}");

        let good = rig.opts().json(&json!({"on": !on}));
        let mut no_cookie = good.clone();
        no_cookie.cookie = None;
        let mut no_header = good.clone();
        no_header.custom = None;
        let mut foreign = good.clone();
        foreign.origin = Some("http://evil.example".into());
        let mut no_origin = good.clone();
        no_origin.origin = None;
        for (what, opts, status) in [
            ("no cookie", no_cookie, 401),
            ("no header", no_header, 403),
            ("foreign origin", foreign, 403),
            ("no origin", no_origin, 403),
        ] {
            let reply = send(rig.port, "POST", ASK_ON_PAGES, &opts);
            assert_eq!(reply.status, status, "{what}: {}", reply.text());
        }
        assert_eq!(rig.settings(), before);
    }
}

#[test]
fn api_stop_ends_run_and_reports_set_aside() {
    let rig = Rig::new(&[]);
    rig.hooked_session(&[RUN_PAGE]);
    rig.fake_mode("sleep 60");
    let a1 = rig.svc.person_message(&rig.token, RUN_PAGE, 1, "c1");
    let a2 = rig.svc.person_message(&rig.token, RUN_PAGE, 1, "c2");
    rig.wait_started();

    let path = format!("/api/pages/{RUN_PAGE}/stop");
    let reply = rig.post(&path, &json!({"x": 1}));
    assert_eq!(reply.status, 422, "{}", reply.text());
    let reply = rig.post(&path, &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    let run = rig.runs()[0].0.clone();
    assert_eq!(
        reply.json(),
        json!({"stopped": true, "set_aside": 2, "run": run})
    );
    for id in [&a1, &a2] {
        assert_eq!(rig.status(id), ("set_aside".into(), Some("stopped".into())));
    }
    assert_eq!(rig.wait_run_closed(), "stopped");

    let missing = rig.post("/api/pages/no-such-page/stop", &json!({}));
    assert_eq!(missing.status, 404, "{}", missing.text());
    assert_eq!(missing.json()["code"], "not_found");
}

#[test]
fn api_stop_without_run_changes_nothing() {
    let rig = Rig::new(&[]);
    publish(&rig.svc, "p", "checks", json!({}));
    publish(&rig.svc, "q", "checks", json!({}));
    let held = rig.svc.person_message(&rig.token, "p", 1, "c1");
    let reply = rig.post("/api/pages/p/stop", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(
        reply.json(),
        json!({"stopped": false, "set_aside": 0, "run": null})
    );
    assert_eq!(
        rig.last_stops(),
        vec![("p".to_owned(), None), ("q".to_owned(), None)]
    );
    assert_eq!(rig.status(&held), ("held".into(), None));
    assert!(rig.runs().is_empty());

    let missing = rig.post("/api/pages/no-such-page/stop", &json!({}));
    assert_eq!(missing.status, 404, "{}", missing.text());
    assert_eq!(missing.json()["code"], "not_found");
}

#[test]
fn api_page_reports_unattended_status() {
    let rig = Rig::new(&[]);
    let publish_requested = |id: &str, requested: bool| {
        let reply = rig.svc.post(
            "/pages",
            &json!({"id": id, "page_type": "checks", "title": "T", "data": {},
                    "unattended_requested": requested, "session": SESSION,
                    "folder": "/f", "records_dir": "/c"}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    };
    publish_requested("p", true);
    publish_requested("q", false);
    let unattended = |id: &str| {
        let reply = rig.get(&format!("/api/pages/{id}"));
        assert_eq!(reply.status, 200, "{}", reply.text());
        reply.json()["unattended"].clone()
    };
    assert_eq!(
        unattended("p"),
        json!({"requested": true, "setting_on": false, "run": null})
    );

    rig.set_on(true);
    // Another session's run is not this page's.
    let reply = rig.svc.post(
        "/pages",
        &json!({"id": "o", "page_type": "checks", "title": "T", "data": {},
                "session": "other-session", "folder": "/f", "records_dir": "/c"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = rig
        .svc
        .post("/test-hooks/open-run", &json!({"session": "other-session"}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        unattended("p"),
        json!({"requested": true, "setting_on": true, "run": null})
    );
    let reply = rig
        .svc
        .post("/test-hooks/open-run", &json!({"session": SESSION}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let run = reply.body["run"].as_str().unwrap().to_owned();
    let started_ms: i64 = db(&rig.svc.home)
        .query_row("SELECT started_ms FROM runs WHERE id = ?1", [&run], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        unattended("p"),
        json!({"requested": true, "setting_on": true,
               "run": {"id": run, "started_ms": started_ms, "stopped": false}})
    );
    assert_eq!(
        unattended("q"),
        json!({"requested": false, "setting_on": true,
               "run": {"id": run, "started_ms": started_ms, "stopped": false}})
    );

    // Once a Stop lands, the run reads stopped while it waits out the kill
    // grace, so a reload or another tab offers no second Stop.
    let reply = rig.post("/api/pages/q/stop", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["run"], json!(run));
    for page in ["p", "q"] {
        assert_eq!(
            unattended(page)["run"],
            json!({"id": run, "started_ms": started_ms, "stopped": true})
        );
    }

    let reply = rig.svc.post("/test-hooks/close-run", &json!({"run": run}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    assert_eq!(
        unattended("p"),
        json!({"requested": true, "setting_on": true, "run": null})
    );
}

#[test]
fn stop_ends_the_run() {
    let rig = Rig::new(&[]);
    rig.hooked_session(&[RUN_PAGE]);
    rig.fake_mode("sleep 60");
    let answer = rig.svc.person_message(&rig.token, RUN_PAGE, 1, "c1");
    let pgid = rig.wait_started();
    assert!(group_alive(pgid));
    let mut events = Events::open_tcp(rig.port, &rig.token);

    let pressed = Instant::now();
    let reply = rig.post(&format!("/api/pages/{RUN_PAGE}/stop"), &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["stopped"], json!(true));
    assert_eq!(reply.json()["set_aside"], json!(1));
    wait_for(Duration::from_secs(6), "the run's group to end", || {
        (!group_alive(pgid)).then_some(())
    });
    assert!(pressed.elapsed() < Duration::from_secs(6));
    assert_eq!(rig.wait_run_closed(), "stopped");
    assert_eq!(
        rig.status(&answer),
        ("set_aside".into(), Some("stopped".into()))
    );
    // The browser hears the run close.
    let run = rig.runs()[0].0.clone();
    let event = wait_event(&mut events, |e| {
        e["type"] == "run_changed" && e["open"] == false
    });
    assert_eq!(
        event,
        json!({"type": "run_changed", "session": RUN_SID, "run": run, "open": false})
    );
}

#[test]
fn stop_finishes_when_the_browser_goes_away() {
    let rig = Rig::new(&[]);
    rig.hooked_session(&[RUN_PAGE]);
    rig.fake_mode("sleep 60");
    let answer = rig.svc.person_message(&rig.token, RUN_PAGE, 1, "c1");
    let pgid = rig.wait_started();

    // The store runs one job at a time, in order. Three holds put the
    // Stop's own `stop_session` behind the third: hold A; the cookie check
    // queues behind A; hold B; the page lookup queues behind B; hold C;
    // `stop_session` queues behind C. The browser goes away during C.
    let hold_ms = 3_000;
    let hold = |label: &str| {
        let reply = rig
            .svc
            .post("/test-hooks/hold-store", &json!({"ms": hold_ms}));
        assert_eq!(reply.status, 200, "hold {label}: {}", reply.body);
    };
    let t0 = Instant::now();
    let at = |ms: u64| {
        if let Some(left) = Duration::from_millis(ms).checked_sub(t0.elapsed()) {
            thread::sleep(left);
        }
    };
    hold("A"); // the store is busy until 3.0 s
    let closer = {
        let (port, opts) = (rig.port, rig.opts().json(&json!({})));
        thread::spawn(move || {
            // Sent at once; closed at 7.5 s, during hold C.
            send_and_close(
                port,
                "POST",
                &format!("/api/pages/{RUN_PAGE}/stop"),
                &opts,
                Duration::from_millis(7_500),
            )
        })
    };
    at(600);
    hold("B"); // runs 3.0 to 6.0 s
    at(4_500);
    hold("C"); // runs 6.0 to 9.0 s
    closer.join().unwrap();
    at(9_000);
    wait_for(Duration::from_secs(6), "the run's group to end", || {
        (!group_alive(pgid)).then_some(())
    });
    assert_eq!(rig.wait_run_closed(), "stopped");
    assert_eq!(
        rig.status(&answer),
        ("set_aside".into(), Some("stopped".into()))
    );
}

#[test]
fn dropped_dialog_request_leaves_setting_off() {
    let rig = Rig::new(&[]);
    let mut events = Events::open_tcp(rig.port, &rig.token);
    rig.dialog("slow 3");
    let opts = rig.opts().json(&json!({"on": true}));
    let closer = {
        let (port, opts) = (rig.port, opts.clone());
        thread::spawn(move || {
            send_and_close(
                port,
                "POST",
                "/api/settings/unattended",
                &opts,
                Duration::from_millis(1_000),
            )
        })
    };
    wait_for(Duration::from_secs(10), "the dialog to open", || {
        (!rig.dialogs().is_empty()).then_some(())
    });
    // Past the fake reading its mode; later dialogs are cancelled.
    thread::sleep(Duration::from_millis(300));
    rig.dialog("cancel");
    closer.join().unwrap();

    // Once the dropped request's dialog has printed Turn On and exited,
    // the next request gets a dialog of its own.
    wait_for(Duration::from_secs(15), "the first dialog to exit", || {
        let reply = rig.post("/api/settings/unattended", &json!({"on": true}));
        assert_eq!(reply.json(), json!({"on": false, "confirmed": false}));
        (rig.dialogs().len() == 2).then_some(())
    });
    assert_eq!(
        rig.settings(),
        json!({"unattended": {"on": false, "on_ms": null}, "ask_on_pages": {"on": false}})
    );
    // No setting change reached the browser before this page did.
    publish(&rig.svc, "p", "checks", json!({}));
    let event = wait_event(&mut events, |e| e["type"] != "answer_changed");
    assert_eq!(event["type"], "page_changed", "{event}");
}

#[test]
fn stop_before_spawn_never_starts_the_process() {
    let rig = Rig::new(&[("AGENT_OFFICE_RUN_SPAWN_DELAY_MS", "3000")]);
    rig.hooked_session(&[RUN_PAGE, "other-page"]);
    rig.fake_mode("sleep 60");
    let answer = rig.svc.person_message(&rig.token, RUN_PAGE, 1, "c1");
    rig.wait_run_open();

    let pressed = Instant::now();
    let reply = rig.post(&format!("/api/pages/{RUN_PAGE}/stop"), &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["stopped"], json!(true));
    assert_eq!(reply.json()["set_aside"], json!(1));
    assert_eq!(rig.wait_run_closed(), "stopped");
    // Past the spawn delay, with room to spare: still nothing started.
    let past = Duration::from_millis(4_500);
    if let Some(left) = past.checked_sub(pressed.elapsed()) {
        thread::sleep(left);
    }
    assert_eq!(rig.fake_file("pgids"), None);
    assert_eq!(rig.fake_file("started"), None);
    assert_eq!(
        rig.status(&answer),
        ("set_aside".into(), Some("stopped".into()))
    );
    let stops = rig.last_stops();
    assert_eq!(stops.len(), 2, "{stops:?}");
    assert!(stops.iter().all(|(_, ms)| ms.is_some()), "{stops:?}");
    assert_eq!(rig.runs().len(), 1);
}

// ---- Page previews ----

/// `POST /api/page-previews` with the session cookie and `body`.
fn previews(port: u16, token: &str, body: &Value) -> Raw {
    send(
        port,
        "POST",
        "/api/page-previews",
        &Opts::new(port).cookie(token).json(body),
    )
}

/// The fields every preview carries; a report adds `report_html`.
const PREVIEW_FIELDS: [&str; 16] = [
    "claimed",
    "closed",
    "created_ms",
    "data",
    "held",
    "id",
    "owner",
    "page_type",
    "pinned_ms",
    "revision",
    "rewriting",
    "session",
    "state",
    "title",
    "updated_ms",
    "version",
];

#[test]
fn api_page_previews_reads_many_in_one_reply() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "a", "checks", json!({}));
    publish(&svc, "b", "options", fixture("options"));
    publish(&svc, "c", "work", fixture("work"));
    let token = pair(&svc);
    let sent = submit(port, &token, "b", &answer(1, "c1", options_answer()));
    assert_eq!(sent.status, 200, "{}", sent.text());
    assert_eq!(pin(port, &token, "c", &json!({"pinned": true})).status, 200);

    let reply = previews(
        port,
        &token,
        &json!({"ids": ["b", "a", "no-such-page", "b", "c"]}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    assert_eq!(keys(&body), ["boot", "missing", "pages", "seq"]);
    let pages = body["pages"].as_array().unwrap();
    let order: Vec<&str> = pages.iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(order, ["b", "a", "c"]);
    assert_eq!(body["missing"], json!(["no-such-page"]));
    // One position, the same the listing reports.
    let listing = get(port, &token, "/api/pages").json();
    assert_eq!(body["boot"], listing["boot"]);
    assert_eq!(body["seq"], listing["seq"]);
    for preview in pages {
        let page = preview["id"].as_str().unwrap();
        assert_eq!(keys(preview), PREVIEW_FIELDS, "{page}");
        let view = get(port, &token, &format!("/api/pages/{page}")).json();
        for key in [
            "id",
            "page_type",
            "title",
            "session",
            "version",
            "data",
            "state",
            "revision",
            "created_ms",
            "updated_ms",
            "owner",
        ] {
            assert_eq!(preview[key], view[key], "{page}: {key}");
        }
        let listed = summary(&listing, page);
        for key in ["closed", "rewriting", "pinned_ms", "held", "claimed"] {
            assert_eq!(preview[key], listed[key], "{page}: {key}");
        }
    }
    assert_eq!(pages[0]["held"], 1);
    assert!(pages[2]["pinned_ms"].is_i64());
}

#[test]
fn api_page_previews_render_report_like_get_page() {
    let svc = Service::start();
    let port = port(&svc);
    let mut data = fixture("report");
    data["body"] = json!(
        "## Findings\n\n| Lab | Rate |\n|---|---|\n| lab-02 | 10% |\n\n~~old~~ new\n\n- [x] done\n<b>raw</b>\n"
    );
    publish(&svc, "r", "report", data.clone());
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);

    let reply = previews(port, &token, &json!({"ids": ["r", "p"]}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let report = &body["pages"][0];
    let view = get(port, &token, "/api/pages/r").json();
    let html = report["report_html"].as_str().unwrap();
    assert!(html.contains("<table>"), "{html}");
    assert_eq!(report["report_html"], view["report_html"]);
    assert_eq!(report["data"], data);
    // Only reports carry it.
    assert!(body["pages"][1].get("report_html").is_none());
}

#[test]
fn api_page_previews_has_no_answers_tokens_or_folders() {
    const FOLDER: &str = "/u/repos/alpha";
    const CONFIG: &str = "/u/alpha-config-dir";
    const TEXT: &str = "secret-answer-text";
    let svc = Service::start();
    let port = port(&svc);
    publish_from(&svc, "p", SESSION, FOLDER, CONFIG);
    hook(&svc, SESSION, "step", FOLDER, CONFIG);
    let token = pair(&svc);
    for client in ["client-id-one", "client-id-two", "client-id-three"] {
        let sent = submit(port, &token, "p", &message(client, TEXT));
        assert_eq!(sent.status, 200, "{}", sent.text());
    }
    let claimed = svc.post("/answers/claim", &json!({"session": SESSION, "max": 1}));
    let claim_token = claimed.body["answers"][0]["token"]
        .as_str()
        .unwrap()
        .to_owned();

    let reply = previews(port, &token, &json!({"ids": ["p"]}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let page = &body["pages"][0];
    assert_eq!(
        (page["held"].as_u64(), page["claimed"].as_u64()),
        (Some(2), Some(1))
    );
    assert_eq!(page["owner"]["label"], "alpha");
    assert_eq!(page["owner"]["turn"], "busy");
    let mut owner_keys: Vec<&str> = page["owner"]
        .as_object()
        .expect("owner is an object")
        .keys()
        .map(String::as_str)
        .collect();
    owner_keys.sort_unstable();
    assert_eq!(
        owner_keys,
        [
            "label",
            "last_hook_ms",
            "not_listening_since_ms",
            "open_label",
            "run_open",
            "turn"
        ]
    );
    for key in [
        "answers",
        "token",
        "claim_token",
        "client_id",
        "folder",
        "config_dir",
        "records_dir",
    ] {
        assert!(page.get(key).is_none(), "{key} in {page}");
        assert!(page["owner"].get(key).is_none(), "{key} in the owner");
    }
    let text = reply.text();
    for secret in [
        claim_token.as_str(),
        token.as_str(),
        TEXT,
        "client-id-",
        FOLDER,
        CONFIG,
        "/u/",
        "path_env",
        "unattended",
    ] {
        assert!(!text.contains(secret), "{secret} in the reply: {text}");
    }
}

#[test]
fn api_page_previews_refuses_bad_bodies() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let fifty: Vec<String> = (0..50).map(|i| format!("page-{i}")).collect();
    let mut fifty_one = fifty.clone();
    fifty_one.push("page-50".into());
    for (body, detail) in [
        (json!({"ids": []}), "invalid_data: ids"),
        (json!({"ids": fifty_one}), "invalid_data: ids"),
        (json!({"ids": ["p", "Bad_Id"]}), "invalid_data: ids"),
        (json!({"ids": ["p", ""]}), "invalid_data: ids"),
        (json!({"ids": ["p"], "x": 1}), "invalid_data: x"),
        (json!({}), "invalid_data: body"),
        (json!({"ids": "p"}), "invalid_data: ids"),
    ] {
        let reply = previews(port, &token, &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(
            reply.json(),
            json!({"code": "invalid_data", "detail": detail}),
            "{body}"
        );
    }
    // Fifty is allowed.
    let reply = previews(port, &token, &json!({"ids": fifty}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["missing"].as_array().unwrap().len(), 50);
}

#[test]
fn api_page_previews_needs_cookie_header_and_origin() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let body = json!({"ids": ["p"]});
    let good = Opts::new(port).cookie(&token).json(&body);
    let no_cookie = Opts::new(port).json(&body);
    let mut no_header = good.clone();
    no_header.custom = None;
    let mut foreign = good.clone();
    foreign.origin = Some("http://evil.example".into());
    let mut no_origin = good.clone();
    no_origin.origin = None;
    for (what, opts, status) in [
        ("no cookie", &no_cookie, 401),
        ("no header", &no_header, 403),
        ("foreign origin", &foreign, 403),
        ("no origin", &no_origin, 403),
    ] {
        let reply = send(port, "POST", "/api/page-previews", opts);
        assert_eq!(reply.status, status, "{what}: {}", reply.text());
        assert!(!reply.text().contains("\"pages\""), "{what}");
    }
    // The same request with every guard met goes through.
    let reply = send(port, "POST", "/api/page-previews", &good);
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["pages"][0]["id"], "p");
}

#[test]
fn api_page_previews_logs_count_only() {
    const FIRST: &str = "Unique Preview Marker One";
    const SECOND: &str = "Unique Preview Marker Two";
    let svc = Service::start();
    let port = port(&svc);
    for (id, title) in [("first-page", FIRST), ("second-page", SECOND)] {
        let reply = svc.post(
            "/pages",
            &json!({"id": id, "page_type": "checks", "title": title, "data": {},
                    "session": SESSION, "folder": "/f", "records_dir": "/c"}),
        );
        assert_eq!(reply.status, 200, "{}", reply.body);
    }
    let token = pair(&svc);
    let reply = previews(port, &token, &json!({"ids": ["first-page", "second-page"]}));
    assert_eq!(reply.status, 200, "{}", reply.text());

    // A preview read logs only its count, at DEBUG: like every other read
    // route, it leaves no line at the service's INFO level.
    let log = svc.log();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("api_page_previews") || l.contains("page previews"))
        .collect();
    assert!(lines.is_empty(), "{log}");
    for secret in [
        "first-page",
        "second-page",
        FIRST,
        SECOND,
        "Unique Preview",
        token.as_str(),
    ] {
        assert!(!log.contains(secret), "{secret} in the log: {log}");
    }
}

#[test]
fn api_page_previews_changes_nothing() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "options", fixture("options"));
    publish(&svc, "q", "checks", json!({}));
    let token = pair(&svc);
    let sent = submit(port, &token, "p", &answer(1, "c1", options_answer()));
    assert_eq!(sent.status, 200, "{}", sent.text());
    let mut events = Events::open_tcp(port, &token);
    let before = get(port, &token, "/api/pages").json();
    let seq = before["seq"].as_u64().unwrap();
    let answers = count(&svc, "answers");

    for _ in 0..3 {
        let reply = previews(port, &token, &json!({"ids": ["p", "q", "gone"]}));
        assert_eq!(reply.status, 200, "{}", reply.text());
        assert_eq!(reply.json()["seq"], seq);
    }

    assert_eq!(get(port, &token, "/api/pages").json(), before);
    assert_eq!(count(&svc, "answers"), answers);
    assert_eq!(pinned_count(&svc), 0);
    // The reads sent nothing: the next event is this pin, one after the last.
    assert_eq!(pin(port, &token, "q", &json!({"pinned": true})).status, 200);
    let frame = events.next();
    assert_eq!(frame.data["seq"], seq + 1);
    assert_eq!(
        frame.data["event"],
        json!({"type": "page_pinned", "page": "q", "pinned": true})
    );
}

// ---- Replies ----

/// The owning session's reply to `to` on `page`, through the socket; returns
/// its id.
fn agent_reply(svc: &Service, page: &str, to: &str, client_id: &str, text: &str) -> String {
    let reply = svc.post(
        &format!("/pages/{page}/replies"),
        &json!({"session": SESSION, "to": to, "client_id": client_id, "text": text}),
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

#[test]
fn api_page_lists_replies() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    publish(&svc, "quiet", "checks", json!({}));
    let token = pair(&svc);
    let sent = submit(port, &token, "p", &message("m1", "a question"));
    assert_eq!(sent.status, 200, "{}", sent.text());
    let to = sent.json()["id"].as_str().unwrap().to_owned();
    let first = agent_reply(&svc, "p", &to, "r1", "first answer");
    let second = agent_reply(&svc, "p", &to, "r2", "second answer");

    let reply = get(port, &token, "/api/pages/p");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let replies = body["replies"].as_array().unwrap();
    let made: Vec<i64> = replies
        .iter()
        .map(|r| r["made_ms"].as_i64().unwrap())
        .collect();
    assert_eq!(made.len(), 2, "{replies:?}");
    assert!(made.iter().all(|&ms| ms > 0), "{made:?}");
    assert_eq!(
        body["replies"],
        json!([
            {"id": first, "to": to, "thread": to, "text": "first answer", "made_ms": made[0]},
            {"id": second, "to": to, "thread": to, "text": "second answer", "made_ms": made[1]},
        ])
    );
    // No client id and no session id in any reply.
    for r in replies {
        for value in r.as_object().unwrap().values() {
            assert_ne!(value, SESSION, "{r}");
        }
    }
    let text = reply.text();
    for client in ["\"r1\"", "\"r2\""] {
        assert!(!text.contains(client), "{client} leaked");
    }

    // A page with no replies lists none.
    let quiet = get(port, &token, "/api/pages/quiet");
    assert_eq!(quiet.status, 200, "{}", quiet.text());
    assert_eq!(quiet.json()["replies"], json!([]));
}

#[test]
fn api_reply_back_message_is_person_made() {
    let svc = Service::start();
    let port = port(&svc);
    publish(&svc, "p", "checks", json!({}));
    let token = pair(&svc);
    let replied = submit(port, &token, "p", &message("m1", "a question"));
    let replied = replied.json()["id"].as_str().unwrap().to_owned();
    let unreplied = submit(port, &token, "p", &message("m2", "another"));
    let unreplied = unreplied.json()["id"].as_str().unwrap().to_owned();
    agent_reply(&svc, "p", &replied, "r1", "an answer");

    let back = |client_id: &str, thread: &str| {
        submit(
            port,
            &token,
            "p",
            &json!({"version": 1, "kind": "message", "client_id": client_id,
                    "data": {"text": "thanks", "thread": thread}}),
        )
    };
    let sent = back("rb1", &replied);
    assert_eq!(sent.status, 200, "{}", sent.text());
    let id = sent.json()["id"].as_str().unwrap().to_owned();
    let (status, person): (String, bool) = db(&svc.home)
        .query_row(
            "SELECT status, made_by_person FROM answers WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((status.as_str(), person), ("held", true));
    let taken = take(&svc);
    let line = taken
        .iter()
        .find(|l| l["id"] == id.as_str())
        .unwrap_or_else(|| panic!("not taken: {taken:?}"));
    assert_eq!(line["kind"], "message");
    assert_eq!(line["by_person"], true);
    assert_eq!(line["data"], json!({"text": "thanks", "thread": replied}));

    // A message nobody has replied to is no thread yet.
    let refused = back("rb2", &unreplied);
    assert_eq!(refused.status, 422, "{}", refused.text());
    assert_eq!(refused.json()["detail"], "invalid_data: thread");
}

// ---- Updates ----

#[test]
fn api_updates_reports_state() {
    let server = feed_server(&feed_fixtures().join("available"));
    let envs = update_envs(&server, &[]);
    let svc = Service::start_with(&env_refs(&envs));
    let reply = svc.post("/updates/check", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.body);

    let token = pair(&svc);
    let reply = get(port(&svc), &token, "/api/updates");
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    let mut fields: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "available",
            "channel",
            "channel_picked",
            "dev",
            "installing",
            "last_check_ms",
            "last_error",
            "last_install",
            "latest",
            "mode",
            "plist_outdated",
            "version",
        ]
    );
    assert_eq!(body["version"], agent_office::version::VERSION);
    assert_eq!(body["dev"], true);
    assert_eq!(body["mode"], "notify");
    assert_eq!(body["channel"], "prerelease");
    assert_eq!(body["channel_picked"], false);
    assert!(body["last_check_ms"].as_i64().unwrap() > 0);
    assert_eq!(body["last_error"], Value::Null);
    assert_eq!(
        body["latest"],
        json!({
            "version": "0.1.1-pre.2",
            "url": agent_office::update::release_page("v0.1.1-pre.2"),
        })
    );
    assert_eq!(body["available"], true);
    assert_eq!(body["installing"], Value::Null);
    assert_eq!(body["last_install"], Value::Null);
    assert_eq!(body["plist_outdated"], false);
}

/// `POST <path>` with the session cookie and `body`.
fn post(port: u16, token: &str, path: &str, body: &Value) -> Raw {
    send(
        port,
        "POST",
        path,
        &Opts::new(port).cookie(token).json(body),
    )
}

/// The update state as the browser reads it.
fn updates(port: u16, token: &str) -> Value {
    let reply = get(port, token, "/api/updates");
    assert_eq!(reply.status, 200, "{}", reply.text());
    reply.json()
}

/// A service whose test feed serves the fixture `name`, and the feed.
fn updates_service(name: &str) -> (Service, FeedServer) {
    let server = feed_server(&feed_fixtures().join(name));
    let envs = update_envs(&server, &[]);
    let svc = Service::start_with(&env_refs(&envs));
    (svc, server)
}

/// Whether the feed was asked for a release archive.
fn downloaded(server: &FeedServer) -> bool {
    server.requests().iter().any(|r| r.ends_with(".tar.gz"))
}

#[test]
fn api_updates_settings_sets_mode_and_channel() {
    let rig = Rig::new(&[]);
    let (port, token) = (rig.port, rig.token.as_str());
    rig.dialog("turn-on");
    let reply = post(
        port,
        token,
        "/api/updates/settings",
        &json!({"mode": "auto", "channel": "stable"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["mode"], "auto");
    let stored = updates(port, token);
    assert_eq!(stored["mode"], "auto");
    assert_eq!(stored["channel"], "stable");
    assert_eq!(stored["channel_picked"], true);
    assert_eq!(reply.json(), stored, "the reply is the state as stored");
    assert_eq!(rig.dialogs(), vec![dialog_args(UPDATE_MESSAGE, TITLE)]);

    // Either field alone changes only that one.
    let reply = post(
        port,
        token,
        "/api/updates/settings",
        &json!({"mode": "off"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    let stored = updates(port, token);
    assert_eq!(stored["mode"], "off");
    assert_eq!(stored["channel"], "stable");

    for (body, path) in [
        (json!({"mode": "sometimes"}), "mode"),
        (json!({"channel": "nightly"}), "channel"),
        (json!({"color": "red"}), "color"),
        (json!({"mode": "auto", "to": "0.2.0"}), "to"),
        (json!("auto"), "body"),
    ] {
        let reply = post(port, token, "/api/updates/settings", &body);
        assert_eq!(reply.status, 422, "{body}: {}", reply.text());
        assert_eq!(reply.json()["code"], "invalid_data", "{body}");
        assert!(
            reply.json()["detail"].as_str().unwrap().contains(path),
            "{body}: {}",
            reply.text()
        );
    }
    let after = updates(port, token);
    assert_eq!(after["mode"], "off");
    assert_eq!(after["channel"], "stable");
    // `off` and the refused bodies showed no dialog.
    assert_eq!(rig.dialogs().len(), 1);
}

#[test]
fn api_updates_settings_auto_needs_dialog() {
    let rig = Rig::new(&[]);
    let (port, token) = (rig.port, rig.token.as_str());
    let mut events = Events::open_tcp(port, token);

    // Cancel: the mode stays, the channel in the same body is stored.
    rig.dialog("cancel");
    let reply = post(
        port,
        token,
        "/api/updates/settings",
        &json!({"mode": "auto", "channel": "stable"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    let stored = updates(port, token);
    assert_eq!(reply.json(), stored, "the GET's shape");
    assert_eq!(stored["mode"], "notify");
    assert_eq!(stored["channel"], "stable");
    assert_eq!(stored["channel_picked"], true);
    assert_eq!(rig.dialogs(), vec![dialog_args(UPDATE_MESSAGE, TITLE)]);
    // One event, for the channel.
    wait_event(&mut events, |e| e["type"] == "update_changed");

    // Turn On: `auto` is stored.
    rig.dialog("turn-on");
    let reply = post(
        port,
        token,
        "/api/updates/settings",
        &json!({"mode": "auto"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["mode"], "auto");
    assert_eq!(updates(port, token)["mode"], "auto");
    assert_eq!(rig.dialogs().len(), 2);
    wait_event(&mut events, |e| e["type"] == "update_changed");

    // Already `auto`: no dialog. `notify` needs none either.
    rig.dialog("cancel");
    let reply = post(
        port,
        token,
        "/api/updates/settings",
        &json!({"mode": "auto"}),
    );
    assert_eq!(reply.json()["mode"], "auto");
    let reply = post(
        port,
        token,
        "/api/updates/settings",
        &json!({"mode": "notify"}),
    );
    assert_eq!(reply.json()["mode"], "notify");
    assert_eq!(rig.dialogs().len(), 2);
}

#[test]
fn api_updates_settings_auto_while_dialog_open_keeps_mode() {
    let rig = Rig::new(&[]);
    rig.dialog("slow 2");
    let first = {
        let (port, opts) = (rig.port, rig.opts().json(&json!({"mode": "auto"})));
        thread::spawn(move || send(port, "POST", "/api/updates/settings", &opts))
    };
    wait_for(Duration::from_secs(10), "the dialog to open", || {
        (!rig.dialogs().is_empty()).then_some(())
    });
    // Another dialog is up: the mode is left as it was, with no second
    // dialog, and the channel in the same body still applies.
    let started = Instant::now();
    let second = rig.post(
        "/api/updates/settings",
        &json!({"mode": "auto", "channel": "stable"}),
    );
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(second.status, 200, "{}", second.text());
    assert_eq!(second.json()["mode"], "notify");
    assert_eq!(second.json()["channel"], "stable");

    let first = first.join().unwrap();
    assert_eq!(first.status, 200, "{}", first.text());
    assert_eq!(first.json()["mode"], "auto");
    assert_eq!(rig.dialogs().len(), 1);
}

#[test]
fn api_updates_check_answers_the_state() {
    let (svc, server) = updates_service("available");
    let port = port(&svc);
    let token = pair(&svc);
    let reply = post(port, &token, "/api/updates/check", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    let body = reply.json();
    assert_eq!(body["latest"]["version"], "0.1.1-pre.2");
    assert_eq!(body["available"], true);
    assert_eq!(body, updates(port, &token), "the GET's shape");
    assert!(!downloaded(&server), "{:?}", server.requests());

    // A failed check is in the state, not an error.
    let (svc, _server) = updates_service("bad");
    let port = crate::port(&svc);
    let token = pair(&svc);
    let reply = post(port, &token, "/api/updates/check", &json!({}));
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["last_error"]["code"], "bad_response");

    // No body at all is the same as `{}`.
    let reply = send(
        port,
        "POST",
        "/api/updates/check",
        &Opts::new(port).cookie(&token),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(reply.json()["last_error"]["code"], "bad_response");

    let reply = post(port, &token, "/api/updates/check", &json!({"now": true}));
    assert_eq!(reply.status, 422, "{}", reply.text());
    assert_eq!(reply.json()["code"], "invalid_data");
}

#[cfg(debug_assertions)]
#[test]
fn api_updates_install_refuses_while_run_open() {
    let (svc, server) = updates_service("available");
    let port = port(&svc);
    let token = pair(&svc);
    let reply = svc.post("/test-hooks/open-run", &json!({"session": SESSION}));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let reply = post(port, &token, "/api/updates/install", &json!({}));
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(reply.json()["code"], "run_open");
    // Refused before the check: nothing was fetched.
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    let state = updates(port, &token);
    assert_eq!(state["installing"], Value::Null);
    assert_eq!(state["last_install"]["outcome"], "run_open");
}

#[test]
fn api_updates_install_refuses_update_running() {
    let (svc, server) = updates_service("available");
    let port = port(&svc);
    let token = pair(&svc);
    let _held = agent_office::service::lock::acquire(&svc.home.join("update.lock")).unwrap();
    let reply = post(port, &token, "/api/updates/install", &json!({}));
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(reply.json()["code"], "update_running");
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    // `update_running` records nothing.
    let state = updates(port, &token);
    assert_eq!(state["installing"], Value::Null);
    assert_eq!(state["last_install"], Value::Null);
}

#[test]
fn api_updates_install_refuses_nothing_to_install() {
    let (svc, server) = updates_service("none");
    let port = port(&svc);
    let token = pair(&svc);
    let reply = post(port, &token, "/api/updates/install", &json!({}));
    assert_eq!(reply.status, 409, "{}", reply.text());
    assert_eq!(reply.json()["code"], "nothing_to_install");
    assert!(!downloaded(&server), "{:?}", server.requests());
    assert_eq!(updates(port, &token)["installing"], Value::Null);
}

#[test]
fn api_updates_install_reports_the_checks_refusal() {
    for (fixture, status, code) in [
        ("bad", 422, "bad_response"),
        ("bad-signature", 422, "bad_signature"),
    ] {
        let (svc, server) = updates_service(fixture);
        let port = port(&svc);
        let token = pair(&svc);
        let reply = post(port, &token, "/api/updates/install", &json!({}));
        assert_eq!(reply.status, status, "{fixture}: {}", reply.text());
        assert_eq!(reply.json()["code"], code, "{fixture}");
        assert!(!downloaded(&server), "{fixture}: {:?}", server.requests());
    }
    // No feed under test hooks: the check can't fetch.
    let svc = Service::start_with(&[("AGENT_OFFICE_TEST_HOOKS", "1")]);
    let port = port(&svc);
    let token = pair(&svc);
    let reply = post(port, &token, "/api/updates/install", &json!({}));
    assert_eq!(reply.status, 500, "{}", reply.text());
    assert_eq!(reply.json()["code"], "fetch_failed");

    // The browser asks for no version: a body with fields is refused
    // before anything runs.
    let reply = post(
        port,
        &token,
        "/api/updates/install",
        &json!({"to": "0.1.1-pre.2"}),
    );
    assert_eq!(reply.status, 422, "{}", reply.text());
    assert_eq!(reply.json()["code"], "invalid_data");
}

#[test]
fn api_updates_install_answers_202_and_the_state_follows() {
    let (svc, server) = updates_service("available");
    let port = port(&svc);
    let token = pair(&svc);
    let mut events = Events::open_tcp(port, &token);
    // A slow download keeps the install running while the state is read.
    server.slow(
        "/v0.1.1-pre.2/agent-office-0.1.1-pre.2-aarch64-apple-darwin.tar.gz",
        Duration::from_secs(1),
    );
    let reply = post(port, &token, "/api/updates/install", &json!({}));
    assert_eq!(reply.status, 202, "{}", reply.text());
    assert_eq!(reply.json(), json!({"to": "0.1.1-pre.2"}));
    // `installing` is set by the time the 202 arrives.
    let state = updates(port, &token);
    assert_eq!(state["installing"]["to"], "0.1.1-pre.2", "{state}");
    assert!(state["installing"]["started_ms"].as_i64().unwrap() > 0);
    assert_eq!(state["last_install"], Value::Null);
    // No `launchctl` stand-in, so the swap stops before replacing
    // anything; the service keeps running and records the end.
    let deadline = Instant::now() + Duration::from_secs(30);
    let state = loop {
        wait_event(&mut events, |e| e["type"] == "update_changed");
        let state = updates(port, &token);
        if state["last_install"].is_object() {
            break state;
        }
        assert!(Instant::now() < deadline, "{state}");
    };
    assert!(downloaded(&server), "{:?}", server.requests());
    assert_eq!(state["installing"], Value::Null);
    assert_eq!(state["last_install"]["to"], "0.1.1-pre.2");
    assert_eq!(state["last_install"]["outcome"], "swap_failed");
    assert!(!common::installed_binary(&svc.home).exists());
}

#[test]
fn api_updates_routes_need_paired_session() {
    let (svc, server) = updates_service("available");
    let port = port(&svc);
    let token = pair(&svc);
    for (method, path, body) in [
        ("GET", "/api/updates", None),
        (
            "POST",
            "/api/updates/settings",
            Some(json!({"mode": "auto"})),
        ),
        ("POST", "/api/updates/check", Some(json!({}))),
        ("POST", "/api/updates/install", Some(json!({}))),
    ] {
        let mut good = Opts::new(port).cookie(&token);
        if let Some(body) = &body {
            good = good.json(body);
        }
        let mut no_cookie = good.clone();
        no_cookie.cookie = None;
        let mut no_header = good.clone();
        no_header.custom = None;
        for (what, opts, status, code) in [
            ("no cookie", no_cookie, 401, "unauthorized"),
            ("no header", no_header, 403, "forbidden"),
        ] {
            let reply = send(port, method, path, &opts);
            assert_eq!(reply.status, status, "{path} {what}: {}", reply.text());
            assert_eq!(reply.json()["code"], code, "{path} {what}");
        }
    }
    // Nothing got through: no check ran and the mode is as it was.
    assert!(server.requests().is_empty(), "{:?}", server.requests());
    let state = updates(port, &token);
    assert_eq!(state["mode"], "notify");
    assert_eq!(state["last_check_ms"], Value::Null);
}

#[test]
fn api_update_changed_event_is_sent() {
    let svc = Service::start();
    let port = port(&svc);
    let token = pair(&svc);
    let mut events = Events::open_tcp(port, &token);
    let reply = post(
        port,
        &token,
        "/api/updates/settings",
        &json!({"mode": "off"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    assert_eq!(
        events.next().data["event"],
        json!({"type": "update_changed"})
    );

    // Asking for the mode it already has changes nothing and sends
    // nothing: the next event is the page's.
    let reply = post(
        port,
        &token,
        "/api/updates/settings",
        &json!({"mode": "off"}),
    );
    assert_eq!(reply.status, 200, "{}", reply.text());
    publish(&svc, "p", "checks", json!({}));
    assert_eq!(events.next().data["event"]["type"], "page_changed");
}
