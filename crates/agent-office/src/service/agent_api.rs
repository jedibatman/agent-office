//! The agent API on the socket, and the loopback TCP router: `/healthz`,
//! the browser routes under `/api` and the app shell.
//!
//! Every reply is JSON with snake_case fields. Errors are `{code, detail}`,
//! where `detail` never contains page data. Logs carry ids and error codes
//! only.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;

use ao_core::answers::BatchResult;
use ao_core::hash_secret;
use ao_core::model::{AnswerId, AnswerKind, ClaimToken, PageId, PageType, SessionId};
use ao_core::{Error, EventBus, PublishInput, SubmitInput, shapes};
use axum::body::Bytes;
use axum::extract::rejection::{BytesRejection, PathRejection};
use axum::extract::{DefaultBodyLimit, Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::sse::{Event as SseEvent, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router, middleware};
use futures_util::{Stream, StreamExt};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_stream::wrappers::BroadcastStream;

use super::auth::{self, Auth};
use super::browser_api;
use super::browser_auth::{self, Guard};
use super::shell;
use super::store_thread::{StoreHandle, now_ms};

/// The largest request body read. Page data and state are each limited to
/// 512 KiB by the store; this leaves room for both plus whitespace.
pub const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

/// The deepest request body read. Page data, state and answers sit one
/// object inside the body, so this is one more than the store's limit,
/// which still applies to them exactly.
pub const MAX_BODY_DEPTH: usize = shapes::MAX_DEPTH + 1;

#[derive(Clone)]
pub struct AppState {
    pub store: StoreHandle,
    pub bus: EventBus,
}

/// The HTTP status for each error.
pub fn status_for(e: &Error) -> StatusCode {
    match e {
        Error::NotFound => StatusCode::NOT_FOUND,
        Error::Exists
        | Error::StaleVersion { .. }
        | Error::RevisionMismatch { .. }
        | Error::ClientIdReused
        | Error::LeaseLost
        | Error::BadTransition { .. }
        | Error::VersionGone
        | Error::RunOpen => StatusCode::CONFLICT,
        Error::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
        Error::InvalidData { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        Error::SocketPathTooLong { .. } | Error::AlreadyRunning | Error::Io(_) | Error::Db(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// A refused request: the error, plus the route and page id to log.
pub struct ApiError {
    error: Error,
    route: &'static str,
    page: Option<PageId>,
}

impl ApiError {
    pub(crate) fn new(route: &'static str, error: Error) -> Self {
        Self {
            error,
            route,
            page: None,
        }
    }

    pub(crate) fn on(mut self, page: &PageId) -> Self {
        self.page = Some(page.clone());
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = status_for(&self.error);
        let code = self.error.code();
        let page = self.page.as_ref().map(PageId::as_str).unwrap_or("-");
        // Codes and ids only: never the detail, which can name a data path.
        if status.is_server_error() {
            tracing::error!(route = self.route, page, code, "request failed");
        } else {
            tracing::warn!(route = self.route, page, code, "request refused");
        }
        let body = json!({"code": code, "detail": self.error.to_string()});
        (status, Json(body)).into_response()
    }
}

pub(crate) type ApiResult<T> = Result<Json<T>, ApiError>;

/// The socket router. Every route, and both fallbacks, require the owner.
/// An unknown route or a wrong method gets the JSON 404 `not_found`.
pub fn socket_router(state: AppState, auth: Arc<Auth>) -> Router {
    let router = Router::new()
        .route("/ping", get(ping))
        .route("/pages", post(publish).get(list_pages))
        .route("/pages/{id}", get(get_page))
        .route("/pages/{id}/state", patch(patch_state))
        .route("/answers", post(submit))
        .route("/answers/claim", post(claim))
        .route("/answers/renew", post(renew))
        .route("/answers/ack", post(ack))
        .route("/answers/release", post(release))
        .route("/answers/held", get(held))
        .route("/pair-codes", post(pair_codes))
        .route("/events", get(events));
    #[cfg(debug_assertions)]
    let router = if state.store.hooks_enabled() {
        router
            .route("/test-hooks/hold-store", post(hold_store))
            .route(
                "/test-hooks/fail-next-store-call",
                post(fail_next_store_call),
            )
    } else {
        router
    };
    router
        .fallback(no_route)
        .method_not_allowed_fallback(no_route)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(auth, auth::require_owner))
        .with_state(state)
}

/// The loopback TCP router. Outermost first: the security headers (so
/// every reply carries them), the Host, Origin and header guard, then
/// `/healthz` and `POST /api/pair` (no cookie), the rest of `/api` behind
/// the cookie check, and the app shell for everything else.
pub fn tcp_router(state: AppState, port: u16) -> Router {
    let api = browser_api::router()
        .fallback(tcp_no_route)
        .method_not_allowed_fallback(tcp_no_route)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            browser_auth::require_browser,
        ));
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/pair", post(browser_auth::pair))
        .nest("/api", api)
        .with_state(state)
        .merge(shell::router())
        .method_not_allowed_fallback(tcp_no_route)
        .layer(DefaultBodyLimit::max(browser_auth::MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            Guard { port },
            browser_auth::guard,
        ))
        .layer(middleware::from_fn(shell::headers))
}

async fn no_route() -> ApiError {
    ApiError::new("unknown", Error::NotFound)
}

async fn tcp_no_route() -> Response {
    shell::not_found()
}

/// Answered without the store thread.
async fn ping() -> Json<Value> {
    Json(json!({"ok": true}))
}

/// Answered without the store thread.
async fn healthz() -> Json<Value> {
    Json(json!({"ok": true}))
}

/// Parses a JSON body. A shape error names only the path, never the
/// parser's text, which can echo values.
pub(crate) fn parse_body<T: DeserializeOwned>(
    route: &'static str,
    body: Result<Bytes, BytesRejection>,
) -> Result<T, ApiError> {
    let bytes = body.map_err(|rejection| {
        let error = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Error::TooLarge { what: "bytes" }
        } else {
            Error::InvalidData {
                path: "body".into(),
            }
        };
        ApiError::new(route, error)
    })?;
    shapes::check_text_depth(&bytes, MAX_BODY_DEPTH).map_err(|e| ApiError::new(route, e))?;
    let de = &mut serde_json::Deserializer::from_slice(&bytes);
    serde_path_to_error::deserialize(de).map_err(|e| {
        let path = e.path().to_string();
        let path = if path.is_empty() || path == "." {
            "body".to_owned()
        } else {
            path
        };
        ApiError::new(route, Error::InvalidData { path })
    })
}

fn page_id(route: &'static str, id: &str) -> Result<PageId, ApiError> {
    PageId::parse(id).map_err(|e| ApiError::new(route, e))
}

/// The page id from the route. A segment axum can't decode (such as
/// `%FF`, which isn't UTF-8) gets the JSON `InvalidData{path:"id"}`, like
/// any other bad id, rather than axum's plain-text 400.
pub(crate) fn path_page_id(
    route: &'static str,
    path: Result<Path<String>, PathRejection>,
) -> Result<PageId, ApiError> {
    match path {
        Ok(Path(id)) => page_id(route, &id),
        Err(_) => Err(ApiError::new(
            route,
            Error::InvalidData { path: "id".into() },
        )),
    }
}

/// The value of one query parameter.
fn query_param(raw: Option<&str>, name: &str) -> Result<Option<String>, Error> {
    let pairs: Vec<(String, String)> =
        serde_urlencoded::from_str(raw.unwrap_or("")).map_err(|_| Error::InvalidData {
            path: "query".into(),
        })?;
    Ok(pairs.into_iter().find(|(k, _)| k == name).map(|(_, v)| v))
}

// ---- Pages ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublishRequest {
    id: String,
    page_type: PageType,
    title: String,
    data: Value,
    #[serde(default)]
    state: Option<Value>,
    #[serde(default)]
    create_only: bool,
    #[serde(default)]
    unattended_requested: bool,
    session: SessionId,
    folder: PathBuf,
    config_dir: PathBuf,
}

async fn publish(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<ao_core::Published> {
    const ROUTE: &str = "publish";
    let req: PublishRequest = parse_body(ROUTE, body)?;
    let id = page_id(ROUTE, &req.id)?;
    let input = PublishInput {
        id: id.clone(),
        page_type: req.page_type,
        title: req.title,
        data: req.data,
        state: req.state,
        create_only: req.create_only,
        unattended_requested: req.unattended_requested,
        session: req.session,
        folder: req.folder,
        config_dir: req.config_dir,
    };
    app.store
        .call(move |s| s.publish(input))
        .await
        .map(Json)
        .map_err(|e| ApiError::new(ROUTE, e).on(&id))
}

/// Every page, with the position read in the same store call.
async fn list_pages(State(app): State<AppState>) -> ApiResult<ao_core::model::Snapshot> {
    app.store
        .call(|s| s.snapshot())
        .await
        .map(Json)
        .map_err(|e| ApiError::new("pages", e))
}

async fn get_page(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
) -> ApiResult<ao_core::model::PageView> {
    const ROUTE: &str = "page";
    let id = path_page_id(ROUTE, path)?;
    let key = id.clone();
    app.store
        .call(move |s| s.page(&key))
        .await
        .map(Json)
        .map_err(|e| ApiError::new(ROUTE, e).on(&id))
}

#[derive(Serialize)]
struct Revision {
    revision: u64,
}

async fn patch_state(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    RawQuery(query): RawQuery,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Revision> {
    const ROUTE: &str = "patch_state";
    let id = path_page_id(ROUTE, path)?;
    let fail = |e| ApiError::new(ROUTE, e).on(&id);
    let if_revision = query_param(query.as_deref(), "if_revision")
        .and_then(|v| {
            v.map(|v| {
                v.parse::<u64>().map_err(|_| Error::InvalidData {
                    path: "if_revision".into(),
                })
            })
            .transpose()
        })
        .map_err(fail)?;
    let patch: Value = parse_body(ROUTE, body).map_err(|e| e.on(&id))?;
    let key = id.clone();
    app.store
        .call(move |s| s.patch_state(&key, patch, if_revision))
        .await
        .map(|revision| Json(Revision { revision }))
        .map_err(fail)
}

// ---- Answers ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitRequest {
    page: String,
    version: u32,
    kind: AnswerKind,
    client_id: String,
    data: Value,
    #[serde(default)]
    anchor: Option<Value>,
    /// Accepted and ignored: socket submits are never person-made.
    #[serde(default, rename = "made_by_person")]
    _made_by_person: Option<IgnoredAny>,
}

#[derive(Serialize)]
pub(crate) struct Submitted {
    pub(crate) id: AnswerId,
}

async fn submit(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Submitted> {
    const ROUTE: &str = "submit";
    let req: SubmitRequest = parse_body(ROUTE, body)?;
    let page = page_id(ROUTE, &req.page)?;
    let input = SubmitInput {
        page: page.clone(),
        version: req.version,
        kind: req.kind,
        client_id: req.client_id,
        data: req.data,
        anchor: req.anchor,
        made_by_person: false,
    };
    app.store
        .call(move |s| s.submit_answer(input))
        .await
        .map(|id| Json(Submitted { id }))
        .map_err(|e| ApiError::new(ROUTE, e).on(&page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimRequest {
    session: SessionId,
    max: usize,
}

#[derive(Serialize)]
struct ClaimReply {
    answers: Vec<ao_core::Claimed>,
}

async fn claim(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<ClaimReply> {
    const ROUTE: &str = "claim";
    let req: ClaimRequest = parse_body(ROUTE, body)?;
    app.store
        .call(move |s| s.claim(&req.session, req.max, now_ms()))
        .await
        .map(|answers| Json(ClaimReply { answers }))
        .map_err(|e| ApiError::new(ROUTE, e))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    id: AnswerId,
    token: ClaimToken,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemsRequest {
    items: Vec<Item>,
}

#[derive(Serialize)]
struct Lost {
    id: AnswerId,
    code: &'static str,
}

/// A batch reply: the ids that succeeded, and each refused id with its code.
#[derive(Serialize)]
struct BatchReply {
    done: Vec<AnswerId>,
    lost: Vec<Lost>,
}

impl From<BatchResult> for BatchReply {
    fn from(results: BatchResult) -> Self {
        let mut reply = BatchReply {
            done: Vec::new(),
            lost: Vec::new(),
        };
        for (id, result) in results {
            match result {
                Ok(()) => reply.done.push(id),
                Err(e) => reply.lost.push(Lost { id, code: e.code() }),
            }
        }
        reply
    }
}

#[derive(Clone, Copy)]
enum Fenced {
    Renew,
    Ack,
    Release,
}

async fn fenced(
    app: AppState,
    op: Fenced,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<BatchReply> {
    let route = match op {
        Fenced::Renew => "renew",
        Fenced::Ack => "ack",
        Fenced::Release => "release",
    };
    let req: ItemsRequest = parse_body(route, body)?;
    let items: Vec<(AnswerId, ClaimToken)> =
        req.items.into_iter().map(|i| (i.id, i.token)).collect();
    app.store
        .call(move |s| match op {
            Fenced::Renew => s.renew(&items, now_ms()),
            Fenced::Ack => s.ack(&items),
            Fenced::Release => s.release(&items),
        })
        .await
        .map(|r| Json(r.into()))
        .map_err(|e| ApiError::new(route, e))
}

async fn renew(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<BatchReply> {
    fenced(app, Fenced::Renew, body).await
}

async fn ack(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<BatchReply> {
    fenced(app, Fenced::Ack, body).await
}

async fn release(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<BatchReply> {
    fenced(app, Fenced::Release, body).await
}

/// The session's Held answers: `{count, pages}`.
async fn held(
    State(app): State<AppState>,
    RawQuery(query): RawQuery,
) -> ApiResult<ao_core::model::HeldSummary> {
    const ROUTE: &str = "held";
    let session = query_param(query.as_deref(), "session")
        .and_then(|s| {
            s.filter(|s| !s.is_empty()).ok_or(Error::InvalidData {
                path: "session".into(),
            })
        })
        .map_err(|e| ApiError::new(ROUTE, e))?;
    let session = SessionId(session);
    app.store
        .call(move |s| s.held_summary(&session))
        .await
        .map(Json)
        .map_err(|e| ApiError::new(ROUTE, e))
}

// ---- Pairing ----

/// The body of `POST /pair-codes`: empty, or `{}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairCodeRequest {}

#[derive(Serialize)]
struct PairCode {
    code: String,
    expires_ms: i64,
}

/// A new one-use pairing code for a browser. Only its hash is stored, and
/// this reply is the only place the code appears.
async fn pair_codes(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<PairCode> {
    const ROUTE: &str = "pair_codes";
    if !matches!(&body, Ok(bytes) if bytes.is_empty()) {
        let PairCodeRequest {} = parse_body(ROUTE, body)?;
    }
    let code = browser_auth::new_secret().map_err(|e| ApiError::new(ROUTE, Error::Io(e)))?;
    let hash = hash_secret(&code);
    let expires_ms = app
        .store
        .call(move |s| s.add_pair_code(&hash, now_ms()))
        .await
        .map_err(|e| ApiError::new(ROUTE, e))?;
    Ok(Json(PairCode { code, expires_ms }))
}

// ---- Events ----

/// Every envelope committed from the moment of the request, as server-sent
/// events. Each event's SSE id is its `seq`. A subscriber that falls more
/// than the bus buffer behind gets one `Resync` envelope and then carries
/// on from the oldest envelope still buffered; the `Resync` has no SSE id,
/// because its `seq` is never a resume point.
async fn events(
    State(app): State<AppState>,
) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    event_stream(app.bus)
}

/// The event stream body shared by the socket's `/events` and the
/// browser's `/api/events`. It subscribes at once, so every envelope
/// committed after the call is in it.
pub(crate) fn event_stream(bus: EventBus) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    let receiver = bus.subscribe();
    let stream = BroadcastStream::new(receiver).map(move |item| {
        let event = match item {
            Ok(envelope) => SseEvent::default()
                .id(envelope.seq.to_string())
                .json_data(&envelope),
            Err(_lagged) => SseEvent::default().json_data(bus.resync()),
        };
        Ok(event.unwrap_or_else(|_| SseEvent::default().comment("unencodable event")))
    });
    Sse::new(stream)
}

// ---- Test hooks (debug builds only) ----

#[cfg(debug_assertions)]
#[derive(Deserialize)]
struct HoldRequest {
    ms: u64,
}

#[cfg(debug_assertions)]
async fn hold_store(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    let req: HoldRequest = parse_body("hold_store", body)?;
    app.store.hold(std::time::Duration::from_millis(req.ms));
    Ok(Json(json!({"ok": true})))
}

#[cfg(debug_assertions)]
async fn fail_next_store_call(State(app): State<AppState>) -> Json<Value> {
    app.store.fail_next();
    Json(json!({"ok": true}))
}
