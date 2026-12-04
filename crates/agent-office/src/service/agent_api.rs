//! The agent API on the socket, and the health route on TCP.
//!
//! Every reply is JSON with snake_case fields. Errors are `{code, detail}`,
//! where `detail` never contains page data. Logs carry ids and error codes
//! only.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ao_core::answers::BatchResult;
use ao_core::model::{AnswerId, AnswerKind, ClaimToken, PageId, PageType, SessionId};
use ao_core::{Error, EventBus, HookEvent, PublishInput, SessionStatus, SubmitInput, shapes};
use axum::body::Bytes;
use axum::extract::rejection::{BytesRejection, PathRejection};
use axum::extract::{DefaultBodyLimit, Path, RawQuery, State};
use axum::http::StatusCode;
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router, middleware};
use futures_util::{Stream, StreamExt};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_stream::wrappers::BroadcastStream;

use super::auth::{self, Auth};
use super::store_thread::{StoreHandle, now_ms};
use super::waiters::Waiters;

/// The largest request body read. Page data and state are each limited to
/// 512 KiB by the store; this leaves room for both plus whitespace.
pub const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

/// The deepest request body read. Page data, state and answers sit one
/// object inside the body, so this is one more than the store's limit,
/// which still applies to them exactly.
pub const MAX_BODY_DEPTH: usize = shapes::MAX_DEPTH + 1;

/// How often `/events` sends a keep-alive comment, so a subscriber that
/// has gone is noticed (and its wait uncounted) even when nothing happens.
pub const EVENTS_KEEP_ALIVE: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct AppState {
    pub store: StoreHandle,
    pub bus: EventBus,
    pub waiters: Waiters,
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
    fn new(route: &'static str, error: Error) -> Self {
        Self {
            error,
            route,
            page: None,
        }
    }

    fn on(mut self, page: &PageId) -> Self {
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

type ApiResult<T> = Result<Json<T>, ApiError>;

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
        // `hook` is also a valid session id, so this path serves its status
        // too; the fixed route would otherwise hide it from `/sessions/{id}`.
        .route(
            "/sessions/hook",
            post(session_hook).get(hook_session_status),
        )
        .route("/sessions/{id}", get(session_status))
        .route("/events", get(events));
    #[cfg(debug_assertions)]
    let router = if state.store.hooks_enabled() {
        router
            .route("/test-hooks/hold-store", post(hold_store))
            .route(
                "/test-hooks/fail-next-store-call",
                post(fail_next_store_call),
            )
            .layer(middleware::from_fn_with_state(
                state.clone(),
                delay_requests,
            ))
            .route("/test-hooks/delay-requests", post(set_delay))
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

/// The loopback TCP router: only `/healthz` in M1.
pub fn tcp_router() -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .fallback(tcp_no_route)
        .method_not_allowed_fallback(tcp_no_route)
}

async fn no_route() -> ApiError {
    ApiError::new("unknown", Error::NotFound)
}

/// The TCP 404. Logged at debug only: any web page can send requests to
/// loopback, so these must not grow the log.
async fn tcp_no_route() -> Response {
    tracing::debug!(code = "not_found", "unknown tcp route");
    let error = Error::NotFound;
    let body = json!({"code": error.code(), "detail": error.to_string()});
    (StatusCode::NOT_FOUND, Json(body)).into_response()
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
fn parse_body<T: DeserializeOwned>(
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
fn path_page_id(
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
struct Submitted {
    id: AnswerId,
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

// ---- Sessions ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HookRequest {
    session: String,
    folder: PathBuf,
    config_dir: PathBuf,
    /// Checked with `HookEvent::parse`, so an unknown name is refused as
    /// `event` like any other bad field.
    event: String,
    #[serde(default)]
    source: Option<String>,
}

/// Records a hook event. Replies 204 with no body.
async fn session_hook(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, ApiError> {
    const ROUTE: &str = "session_hook";
    let req: HookRequest = parse_body(ROUTE, body)?;
    let fail = |e| ApiError::new(ROUTE, e);
    let session = SessionId::parse(&req.session).map_err(fail)?;
    let event = HookEvent::parse(&req.event).map_err(fail)?;
    app.store
        .call(move |s| {
            s.record_hook(
                &session,
                &req.folder,
                &req.config_dir,
                event,
                req.source.as_deref(),
                now_ms(),
            )
        })
        .await
        .map(|()| StatusCode::NO_CONTENT)
        .map_err(fail)
}

/// A session's status from the store, plus whether a wait is connected.
#[derive(Serialize)]
struct SessionReply {
    #[serde(flatten)]
    status: SessionStatus,
    waiting: bool,
}

async fn session_status(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
) -> ApiResult<SessionReply> {
    const ROUTE: &str = "session";
    let fail = |e| ApiError::new(ROUTE, e);
    let session = match path {
        Ok(Path(id)) => SessionId::parse(&id).map_err(fail)?,
        Err(_) => {
            return Err(fail(Error::InvalidData {
                path: "session".into(),
            }));
        }
    };
    status_reply(app, session).await
}

/// `GET /sessions/hook`: the status of the session whose id is `hook`.
async fn hook_session_status(State(app): State<AppState>) -> ApiResult<SessionReply> {
    status_reply(app, SessionId("hook".into())).await
}

async fn status_reply(app: AppState, session: SessionId) -> ApiResult<SessionReply> {
    let fail = |e| ApiError::new("session", e);
    let status = app
        .store
        .call(move |s| s.session_status(&session, now_ms()))
        .await
        .map_err(fail)?;
    let waiting = app.waiters.count(status.id.as_str()) > 0;
    Ok(Json(SessionReply { status, waiting }))
}

// ---- Events ----

/// Every envelope committed from the moment of the request, as server-sent
/// events. Each event's SSE id is its `seq`. A subscriber that falls more
/// than the bus buffer behind gets one `Resync` envelope and then carries
/// on from the oldest envelope still buffered; the `Resync` has no SSE id,
/// because its `seq` is never a resume point.
///
/// With `?session=<id>`, the subscriber counts as a connected wait for that
/// session for as long as the stream lives. A bad id is refused before the
/// stream starts. A keep-alive comment every 15 s makes a closed subscriber
/// show up even when no events flow.
async fn events(
    State(app): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Sse<impl Stream<Item = Result<SseEvent, Infallible>>>, ApiError> {
    const ROUTE: &str = "events";
    let session = query_param(query.as_deref(), "session")
        .and_then(|s| s.map(|s| SessionId::parse(&s)).transpose())
        .map_err(|e| ApiError::new(ROUTE, e))?;
    let guard = session.map(|s| app.waiters.join(s.as_str()));
    let bus = app.bus.clone();
    let receiver = bus.subscribe();
    let stream = BroadcastStream::new(receiver).map(move |item| {
        // The stream owns the guard, so the wait is uncounted when the
        // stream is dropped (the subscriber went away).
        let _counted = &guard;
        let event = match item {
            Ok(envelope) => SseEvent::default()
                .id(envelope.seq.to_string())
                .json_data(&envelope),
            Err(_lagged) => SseEvent::default().json_data(bus.resync()),
        };
        Ok(event.unwrap_or_else(|_| SseEvent::default().comment("unencodable event")))
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(EVENTS_KEEP_ALIVE)))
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
#[derive(Deserialize)]
struct DelayRequest {
    ms: u64,
    #[serde(default)]
    path: Option<String>,
}

/// Sets the delay that [`delay_requests`] applies; `ms: 0` clears it.
#[cfg(debug_assertions)]
async fn set_delay(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    let req: DelayRequest = parse_body("set_delay", body)?;
    app.store
        .set_delay(std::time::Duration::from_millis(req.ms), req.path);
    Ok(Json(json!({"ok": true})))
}

/// Waits out the test delay before a request is handled, so a client that
/// gives up first leaves the request unapplied.
#[cfg(debug_assertions)]
async fn delay_requests(
    State(app): State<AppState>,
    request: axum::extract::Request,
    next: middleware::Next,
) -> Response {
    let path = request.uri().path();
    if !path.starts_with("/test-hooks/")
        && let Some(delay) = app.store.delay_for(path)
    {
        tokio::time::sleep(delay).await;
    }
    next.run(request).await
}

#[cfg(debug_assertions)]
async fn fail_next_store_call(State(app): State<AppState>) -> Json<Value> {
    app.store.fail_next();
    Json(json!({"ok": true}))
}
