//! The browser's way in on loopback TCP.
//!
//! - `guard` runs on every TCP request, before any route: the `Host` must
//!   be `127.0.0.1:<port>`, an `Origin` (required on `/api` for anything
//!   but GET) must be `http://127.0.0.1:<port>`, and every `/api` request
//!   must carry `X-Agent-Office: 1`. Any web page can send requests to
//!   loopback, so refusals are logged at debug only.
//! - `require_browser` checks the `ao_session` cookie on `/api` routes
//!   other than pairing.
//! - `pair` spends a one-use pairing code (made over the socket) and sets
//!   the session cookie.
//!
//! Codes and tokens are never logged; the store keeps only their hashes.

use ao_core::{Error, SessionCheck, hash_secret};
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Request, State};
use axum::http::header::{COOKIE as COOKIE_HEADER, HOST, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::json;

use super::agent_api::{ApiError, AppState, parse_body};
use super::store_thread::now_ms;

/// The session cookie's name.
pub const COOKIE: &str = "ao_session";
/// The header every `/api` request carries, with the value `1`.
pub const HEADER: &str = "x-agent-office";
/// The largest `/api` request body read.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// The cookie's attributes: the browser keeps it for 30 days, sends it only
/// to `/api` on 127.0.0.1 (on any port: cookies are not port-scoped), never
/// cross-site, and never to script.
const COOKIE_ATTRS: &str = "HttpOnly; SameSite=Strict; Path=/api; Max-Age=2592000";
/// 32 bytes in unpadded base64url.
const SECRET_CHARS: usize = 43;
/// The most `ao_session` values a request's cookies are checked for.
/// Another server on 127.0.0.1 can set its own `ao_session` with a longer
/// path, which the browser sends first, so more than one is tried; the cap
/// bounds the store reads one request can cause.
const MAX_SESSION_COOKIES: usize = 4;

/// A new secret: 32 random bytes from the OS, unpadded base64url.
pub fn new_secret() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| std::io::Error::other("no system randomness"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Whether `s` has the shape of a secret from `new_secret`.
fn is_secret(s: &str) -> bool {
    s.len() == SECRET_CHARS
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

/// What the guard compares against: the bound port.
#[derive(Debug, Clone, Copy)]
pub struct Guard {
    pub port: u16,
}

/// The one value of a header, or `None` if it is missing or repeated.
fn single(headers: &HeaderMap, name: impl axum::http::header::AsHeaderName) -> Option<&[u8]> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(v), None) => Some(v.as_bytes()),
        _ => None,
    }
}

/// Host, Origin and header checks on every TCP request, before any route.
pub async fn guard(State(guard): State<Guard>, request: Request, next: Next) -> Response {
    let host = format!("127.0.0.1:{}", guard.port);
    let headers = request.headers();
    let host_ok = single(headers, HOST) == Some(host.as_bytes())
        && request.uri().authority().is_none_or(|a| a.as_str() == host);
    if !host_ok {
        tracing::debug!(code = "bad_host", "tcp request refused");
        return refusal(StatusCode::MISDIRECTED_REQUEST, "bad_host");
    }
    let origin = format!("http://{host}");
    let origin_ok = match headers.get_all(ORIGIN).iter().count() {
        0 => true,
        _ => single(headers, ORIGIN) == Some(origin.as_bytes()),
    };
    let path = request.uri().path();
    let api = path == "/api" || path.starts_with("/api/");
    let api_ok = !api
        || ((request.method() == Method::GET || headers.contains_key(ORIGIN))
            && single(headers, HEADER) == Some(b"1"));
    if !(origin_ok && api_ok) {
        tracing::debug!(code = "forbidden", "tcp request refused");
        return refusal(StatusCode::FORBIDDEN, "forbidden");
    }
    next.run(request).await
}

/// A refusal whose detail is its code.
fn refusal(status: StatusCode, code: &'static str) -> Response {
    (status, axum::Json(json!({"code": code, "detail": code}))).into_response()
}

fn unauthorized(route: &'static str) -> Response {
    tracing::warn!(route, code = "unauthorized", "request refused");
    refusal(StatusCode::UNAUTHORIZED, "unauthorized")
}

/// The first `MAX_SESSION_COOKIES` `ao_session` values that have the shape
/// of a token, in the order sent.
fn session_cookies(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(COOKIE_HEADER)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .filter(|(name, value)| *name == COOKIE && is_secret(value))
        .map(|(_, value)| value.to_owned())
        .take(MAX_SESSION_COOKIES)
        .collect()
}

/// The `Set-Cookie` value for a session token.
fn set_cookie(token: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(&format!("{COOKIE}={token}; {COOKIE_ATTRS}")).ok()
}

/// The cookie check on `/api` routes other than pairing. The `ao_session`
/// values are tried in order and the first valid session goes on; when its
/// `last_seen_ms` was just written, the reply sets the cookie again so the
/// browser keeps it 30 days from last use.
pub async fn require_browser(
    State(app): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    const ROUTE: &str = "session";
    for token in session_cookies(request.headers()) {
        let hash = hash_secret(&token);
        let check = app
            .store
            .call(move |s| s.check_browser_session(&hash, now_ms()))
            .await;
        match check {
            Ok(SessionCheck::Invalid) => continue,
            Ok(SessionCheck::Valid) => return next.run(request).await,
            Ok(SessionCheck::Refreshed) => {
                let mut response = next.run(request).await;
                if let Some(cookie) = set_cookie(&token) {
                    response.headers_mut().append(SET_COOKIE, cookie);
                }
                return response;
            }
            Err(e) => return ApiError::new(ROUTE, e).into_response(),
        }
    }
    unauthorized(ROUTE)
}

/// The body of `POST /api/pair`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairBody {
    code: String,
}

/// `POST /api/pair {code}`: spends the code and starts a browser session.
/// `204` with the cookie, or `401` for a code that is malformed, unknown,
/// used or expired.
pub async fn pair(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    const ROUTE: &str = "pair";
    let req: PairBody = parse_body(ROUTE, body)?;
    if !is_secret(&req.code) {
        return Ok(unauthorized(ROUTE));
    }
    let token = new_secret().map_err(|e| ApiError::new(ROUTE, Error::Io(e)))?;
    let cookie = set_cookie(&token).ok_or_else(|| {
        ApiError::new(ROUTE, Error::Io(std::io::Error::other("bad cookie value")))
    })?;
    let code = hash_secret(&req.code);
    let session = hash_secret(&token);
    let redeemed = app
        .store
        .call(move |s| s.redeem_pair_code(&code, &session, now_ms()))
        .await;
    match redeemed {
        Ok(()) => {
            tracing::info!(route = ROUTE, "browser paired");
            Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, cookie)]).into_response())
        }
        Err(Error::NotFound) => Ok(unauthorized(ROUTE)),
        Err(e) => Err(ApiError::new(ROUTE, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_fresh_base64url() {
        let a = new_secret().unwrap();
        let b = new_secret().unwrap();
        assert!(is_secret(&a), "{a}");
        assert_ne!(a, b);
    }

    #[test]
    fn secret_shape() {
        assert!(is_secret(&"a".repeat(43)));
        assert!(is_secret(
            &"-_".repeat(21).chars().chain(['Z']).collect::<String>()
        ));
        assert!(!is_secret(&"a".repeat(42)));
        assert!(!is_secret(&"a".repeat(44)));
        assert!(!is_secret(&format!("{}=", "a".repeat(42))));
        assert!(!is_secret(&format!("{}+", "a".repeat(42))));
    }

    fn cookies(value: &str) -> Vec<String> {
        let mut headers = HeaderMap::new();
        headers.insert(COOKIE_HEADER, HeaderValue::from_str(value).unwrap());
        session_cookies(&headers)
    }

    #[test]
    fn reads_only_the_session_cookie() {
        let token = "t".repeat(43);
        assert_eq!(
            cookies(&format!("a=1; ao_session={token}; b=2")),
            vec![token.clone()]
        );
        assert!(cookies(&format!("x_ao_session={token}")).is_empty());
        assert!(cookies("ao_session=short").is_empty());
    }

    #[test]
    fn reads_up_to_four_session_cookies() {
        let shaped: Vec<String> = ('a'..='e').map(|c| c.to_string().repeat(43)).collect();
        let header = shaped
            .iter()
            .map(|v| format!("ao_session={v}; ao_session=junk"))
            .collect::<Vec<_>>()
            .join("; ");
        // In the order sent, badly shaped values skipped, the fifth left out.
        assert_eq!(cookies(&header), shaped[..4].to_vec());
    }
}
