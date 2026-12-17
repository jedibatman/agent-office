//! The app shell on loopback TCP: the built UI embedded in the binary, and
//! the security headers on every TCP reply.
//!
//! With `cfg(ao_ui)` (set by `build.rs` when `web/dist/index.html` exists)
//! the shell serves `web/dist`; otherwise it serves a one-line notice page
//! in place of `index.html` and has no assets.

use axum::Router;
use axum::extract::Request;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
    X_FRAME_OPTIONS,
};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// The Content-Security-Policy on every TCP reply. `'wasm-unsafe-eval'` lets
/// the page compile the code highlighter's bundled WebAssembly; JavaScript
/// `eval` and `new Function` stay refused.
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue";

/// Hashed assets never change under the same name.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
const NO_STORE: &str = "no-store";
const HTML: &str = "text/html; charset=utf-8";
const CROSS_ORIGIN_OPENER_POLICY: HeaderName =
    HeaderName::from_static("cross-origin-opener-policy");

#[cfg(ao_ui)]
static DIST: include_dir::Dir<'static> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/../../web/dist");

#[cfg(ao_ui)]
fn index() -> &'static [u8] {
    // build.rs sets `ao_ui` only when index.html exists.
    DIST.get_file("index.html")
        .map_or(&[][..], include_dir::File::contents)
}

#[cfg(ao_ui)]
fn asset(name: &str) -> Option<&'static [u8]> {
    DIST.get_file(format!("assets/{name}"))
        .map(include_dir::File::contents)
}

#[cfg(not(ao_ui))]
const NOTICE: &str = "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>Agent Office</title></head><body><p>The UI is not built: run pnpm --dir web install --frozen-lockfile &amp;&amp; pnpm --dir web build, then cargo build.</p></body></html>\n";

#[cfg(not(ao_ui))]
fn index() -> &'static [u8] {
    NOTICE.as_bytes()
}

#[cfg(not(ao_ui))]
fn asset(_name: &str) -> Option<&'static [u8]> {
    None
}

/// The shell: `/assets/<file>`, and `index.html` for every other GET or
/// HEAD path. The TCP router sends here whatever `/healthz` and `/api`
/// don't take.
pub fn router() -> Router {
    Router::new().fallback(serve)
}

async fn serve(method: Method, uri: Uri) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return not_found();
    }
    match uri.path().strip_prefix("/assets/") {
        Some(name) => serve_asset(name),
        None => ([(CONTENT_TYPE, HTML)], index()).into_response(),
    }
}

/// One embedded file from `assets/`, by a name with a known extension.
fn serve_asset(name: &str) -> Response {
    let plain = !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\']);
    let found = plain.then(|| content_type(name).zip(asset(name))).flatten();
    match found {
        Some((content_type, bytes)) => (
            [(CONTENT_TYPE, content_type), (CACHE_CONTROL, IMMUTABLE)],
            bytes,
        )
            .into_response(),
        None => not_found(),
    }
}

fn content_type(name: &str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    Some(match ext {
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

/// The TCP 404. Logged at debug only: any web page can send requests to
/// loopback, so these must not grow the log.
pub fn not_found() -> Response {
    tracing::debug!(code = "not_found", "unknown tcp route");
    let error = ao_core::Error::NotFound;
    let body = json!({"code": error.code(), "detail": error.to_string()});
    (StatusCode::NOT_FOUND, axum::Json(body)).into_response()
}

/// Sets the CSP and the other security headers on every TCP reply,
/// refusals included. Every reply is `Cache-Control: no-store` except an
/// asset, which keeps its own.
pub async fn headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        CROSS_ORIGIN_OPENER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    if headers.get(CACHE_CONTROL).map(HeaderValue::as_bytes) != Some(IMMUTABLE.as_bytes()) {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_types_by_extension() {
        assert_eq!(content_type("index-abc.js"), Some("text/javascript"));
        assert_eq!(content_type("a.css"), Some("text/css"));
        assert_eq!(content_type("a.svg"), Some("image/svg+xml"));
        assert_eq!(content_type("a.png"), Some("image/png"));
        assert_eq!(content_type("a.woff2"), Some("font/woff2"));
        assert_eq!(content_type("a.html"), None);
        assert_eq!(content_type("js"), None);
    }

    /// Runs `headers` over a one-route router whose handler sets
    /// `cache_control` (if any), and returns the reply.
    async fn through_headers(cache_control: Option<&'static str>) -> Response {
        use axum::body::Body;
        use axum::routing::get;
        use tower::ServiceExt as _;

        let app = Router::new()
            .route(
                "/x",
                get(move || async move {
                    match cache_control {
                        Some(value) => ([(CACHE_CONTROL, value)], "x").into_response(),
                        None => "x".into_response(),
                    }
                }),
            )
            .layer(axum::middleware::from_fn(headers));
        let request = Request::builder().uri("/x").body(Body::empty()).unwrap();
        app.oneshot(request).await.unwrap()
    }

    #[tokio::test]
    async fn headers_keep_the_asset_cache_header() {
        let reply = through_headers(Some(IMMUTABLE)).await;
        assert_eq!(reply.headers()[CACHE_CONTROL], IMMUTABLE);
        assert_eq!(reply.headers()[CONTENT_SECURITY_POLICY], CSP);
        assert_eq!(reply.headers()[X_CONTENT_TYPE_OPTIONS], "nosniff");
    }

    #[tokio::test]
    async fn headers_replace_any_other_cache_header() {
        for cache_control in [None, Some("no-cache")] {
            let reply = through_headers(cache_control).await;
            assert_eq!(
                reply.headers()[CACHE_CONTROL],
                NO_STORE,
                "{cache_control:?}"
            );
            assert_eq!(reply.headers()[CONTENT_SECURITY_POLICY], CSP);
        }
    }
}
