//! The browser side of the service on loopback TCP: pairing, the session
//! cookie, the Host, Origin and header guard, the response headers, the
//! app shell, and the browser API (pages, answers and events). Each test
//! spawns `agent-office service run` on a temporary home with port 0.

mod common;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue";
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
    assert_eq!(keys, ["boot", "pages", "seq", "waiting"]);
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
            &json!({"version": 1, "kind": "message", "client_id": client, "data": {"text": client}}),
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
    for a in answers {
        for key in ["token", "claim_token", "client_id"] {
            assert!(a.get(key).is_none(), "{key} in {a}");
        }
        assert_eq!(a["made_by_person"], true);
    }
    let text = reply.text();
    assert!(!text.contains(&claim_token), "the claim token leaked");
    for client in ["\"c1\"", "\"c2\"", "\"c3\""] {
        // Each answer's text is its client id, so it appears once, as data.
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
                "session": SESSION, "folder": "/f", "config_dir": "/c"}),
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
