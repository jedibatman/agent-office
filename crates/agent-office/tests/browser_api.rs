//! The browser side of the service on loopback TCP: pairing, the session
//! cookie, the Host, Origin and header guard, the response headers and the
//! app shell. Each test spawns `agent-office service run` on a temporary
//! home with port 0.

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

/// A request past the cookie check. No `/api` route exists yet, so it
/// gets the JSON 404; group 3 adds `GET /api/pages` and changes these to
/// 200.
fn assert_past_cookie(reply: &Raw, what: &str) {
    assert_eq!(reply.status, 404, "{what}");
    assert_eq!(reply.json()["code"], "not_found", "{what}");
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
        // Past the cookie check: 404 until group 3 adds the route (then 200).
        (
            "api",
            send(port, "GET", "/api/pages", &opts.clone().cookie(&token)),
            404,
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
