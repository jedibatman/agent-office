//! The agent API on the socket, and the loopback TCP router: `/healthz`,
//! the browser routes under `/api` and the app shell.
//!
//! Every reply is JSON with snake_case fields. Errors are `{code, detail}`,
//! where `detail` never contains page data. Logs carry ids and error codes
//! only.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ao_core::answers::BatchResult;
use ao_core::assets::{Added, AssetId, MAX_ASSET_BYTES};
use ao_core::hash_secret;
use ao_core::model::{
    AnswerId, AnswerKind, ClaimToken, DeleteBy, HostId, PageId, PageType, QuietSession, SessionId,
};
use ao_core::replies::{Replied, ReplyInput, ThreadRead};
use ao_core::sessions::{Inner, Signal};
use ao_core::updates::UpdateMode;
use ao_core::{Error, EventBus, PublishInput, SessionStatus, SubmitInput, shapes};
use axum::body::Bytes;
use axum::extract::path::ErrorKind;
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
use super::browser_api;
use super::browser_auth::{self, Guard};
use super::dialog::{self, Confirm};
use super::runner::RunnerHandle;
use super::shell;
use super::store_thread::{StoreHandle, now_ms};
use super::waiters::{WaitGuard, Waiters};
use crate::host::{self, Hosts, WakeBy};
use crate::update::Updates;
use crate::update::install::{self, Caller, Request};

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
    /// Stops unattended runs (the browser's Stop route).
    pub runner: RunnerHandle,
    /// Makes the link that opens a page's session (the browser's
    /// open-session route).
    pub hosts: Arc<Hosts>,
    /// The program that shows the confirm dialog; none under test hooks
    /// without a stand-in, so every confirm declines.
    pub dialog: Option<PathBuf>,
    /// Update checks and installs.
    pub updates: Arc<Updates>,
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
        | Error::RunOpen
        | Error::NotOwner
        | Error::Protected
        | Error::AnswersPending { .. }
        | Error::PageRewriting
        | Error::TypeChangeRefused { .. } => StatusCode::CONFLICT,
        Error::TooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
        Error::InvalidData { .. }
        | Error::MissingWhy { .. }
        | Error::StrayWhy { .. }
        | Error::UnclearChoice { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        Error::SocketPathTooLong { .. } | Error::AlreadyRunning | Error::Io(_) | Error::Db(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// A refused request: the error, plus the route, page id and image id to
/// log.
pub struct ApiError {
    error: Error,
    route: &'static str,
    page: Option<PageId>,
    /// Boxed to keep the error small in every handler's `Result`.
    asset: Option<Box<AssetId>>,
}

impl ApiError {
    pub(crate) fn new(route: &'static str, error: Error) -> Self {
        Self {
            error,
            route,
            page: None,
            asset: None,
        }
    }

    pub(crate) fn on(mut self, page: &PageId) -> Self {
        self.page = Some(page.clone());
        self
    }

    /// Names the image in the log line; the reply never carries it.
    pub(crate) fn about(mut self, asset: &AssetId) -> Self {
        self.asset = Some(Box::new(asset.clone()));
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = status_for(&self.error);
        let code = self.error.code();
        let page = self.page.as_ref().map(PageId::as_str).unwrap_or("-");
        // Left out of the line when there is none.
        let asset = self.asset.as_deref().map(AssetId::as_str);
        // Codes and ids only: never the detail, which can name a data path.
        if status.is_server_error() {
            tracing::error!(route = self.route, page, asset, code, "request failed");
        } else {
            tracing::warn!(route = self.route, page, asset, code, "request refused");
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
        .route("/pages/{id}", get(get_page).delete(delete_page))
        .route("/pages/{id}/state", patch(patch_state))
        .route("/pages/{id}/replies", post(reply))
        .route("/pages/{id}/threads/{answer}", get(read_thread))
        .route("/answers", post(submit))
        .route("/answers/claim", post(claim))
        .route("/answers/renew", post(renew))
        .route("/answers/ack", post(ack))
        .route("/answers/release", post(release))
        .route("/answers/held", get(held))
        .route("/signals", post(record_signal))
        .route("/sessions/{id}", get(session_status))
        .route("/inner-session", get(inner_session))
        .route("/quiet-sessions", get(quiet_sessions))
        .route("/settings", get(get_settings))
        .route("/pair-codes", post(pair_codes))
        .route(
            "/assets",
            // Inside the router's own limit, so this one holds.
            post(upload_asset).layer(DefaultBodyLimit::max(MAX_ASSET_BYTES)),
        )
        .route("/events", get(events))
        .route("/updates/check", post(update_check))
        .route("/updates/settings", post(update_settings))
        .route("/updates/mode", post(update_mode))
        .route("/updates/install", post(update_install));
    #[cfg(debug_assertions)]
    let router = if state.store.hooks_enabled() {
        router
            .route("/test-hooks/hold-store", post(hold_store))
            .route("/test-hooks/open-run", post(open_run))
            .route("/test-hooks/close-run", post(close_run))
            .route("/test-hooks/set-unattended", post(set_unattended))
            .route("/test-hooks/hold-runs", post(hold_runs))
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
    Json(json!({"ok": true, "version": crate::version::VERSION}))
}

/// Answered without the store thread.
async fn healthz() -> Json<Value> {
    Json(json!({"ok": true}))
}

/// The body's bytes. One over the route's limit is `TooLarge` naming
/// `what`; one that can't be read is `invalid_data` at `body`.
fn read_body(
    route: &'static str,
    body: Result<Bytes, BytesRejection>,
    what: &'static str,
) -> Result<Bytes, ApiError> {
    body.map_err(|rejection| {
        let error = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Error::TooLarge { what }
        } else {
            Error::InvalidData {
                path: "body".into(),
            }
        };
        ApiError::new(route, error)
    })
}

/// Parses a JSON body, which must be one object and nothing after it: a
/// body that starts with anything else, or has bytes after the object, is
/// `invalid_data` at `body`. An empty body is left to the route's type. A
/// shape error names only the path, never the parser's text, which can
/// echo values.
pub(crate) fn parse_body<T: DeserializeOwned>(
    route: &'static str,
    body: Result<Bytes, BytesRejection>,
) -> Result<T, ApiError> {
    let bytes = read_body(route, body, "bytes")?;
    shapes::check_text_depth(&bytes, MAX_BODY_DEPTH).map_err(|e| ApiError::new(route, e))?;
    let not_body = || {
        ApiError::new(
            route,
            Error::InvalidData {
                path: "body".into(),
            },
        )
    };
    if bytes
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|b| *b != b'{')
    {
        return Err(not_body());
    }
    let de = &mut serde_json::Deserializer::from_slice(&bytes);
    let value = serde_path_to_error::deserialize(&mut *de).map_err(|e| {
        let path = e.path().to_string();
        let path = if path.is_empty() || path == "." {
            "body".to_owned()
        } else {
            path
        };
        ApiError::new(route, Error::InvalidData { path })
    })?;
    de.end().map_err(|_| not_body())?;
    Ok(value)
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
    /// The agent host the session runs in; [`host::default_id`] when
    /// missing or null.
    #[serde(default)]
    host: Option<HostId>,
    folder: PathBuf,
    records_dir: PathBuf,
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
        host: req.host.unwrap_or_else(host::default_id),
        folder: req.folder,
        records_dir: req.records_dir,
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

/// The body of `DELETE /pages/{id}`. `session` is checked with
/// `SessionId::parse`, so a bad id is refused as `session`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteRequest {
    session: String,
    #[serde(default)]
    force: bool,
}

/// A socket delete's reply: no discard count, since a session's delete
/// never discards an answer.
#[derive(Serialize)]
struct DeleteReply {
    id: PageId,
    last_version: u32,
}

/// Deletes a page for the session that owns it. A work page needs
/// `force`; Held or Claimed answers refuse the delete.
async fn delete_page(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<DeleteReply> {
    const ROUTE: &str = "delete_page";
    let id = path_page_id(ROUTE, path)?;
    let fail = |e| ApiError::new(ROUTE, e).on(&id);
    let req: DeleteRequest = parse_body(ROUTE, body).map_err(|e| e.on(&id))?;
    let session = SessionId::parse(&req.session).map_err(fail)?;
    let by = DeleteBy::Session {
        session,
        force: req.force,
    };
    let key = id.clone();
    let deleted = app
        .store
        .call(move |s| s.delete_page(&key, by))
        .await
        .map_err(fail)?;
    tracing::info!(route = ROUTE, page = id.as_str(), "page deleted");
    Ok(Json(DeleteReply {
        id: deleted.id,
        last_version: deleted.last_version,
    }))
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

// ---- Replies and threads ----

/// The body of `POST /pages/{id}/replies`. `session` is checked with
/// `SessionId::parse`, so a bad id is refused as `session`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyRequest {
    session: String,
    to: String,
    client_id: String,
    text: String,
}

/// Stores the session's reply to a person's message or comment on its
/// page: `{id, thread}`. A resend with the same client id, target and text
/// gets the same reply back. The text is never logged.
async fn reply(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Replied> {
    const ROUTE: &str = "reply";
    let id = path_page_id(ROUTE, path)?;
    let fail = |e| ApiError::new(ROUTE, e).on(&id);
    let req: ReplyRequest = parse_body(ROUTE, body).map_err(|e| e.on(&id))?;
    let session = SessionId::parse(&req.session).map_err(fail)?;
    let input = ReplyInput {
        page: id.clone(),
        session,
        to: req.to,
        client_id: req.client_id,
        text: req.text,
    };
    let replied = app
        .store
        .call(move |s| s.reply(input))
        .await
        .map_err(fail)?;
    tracing::info!(
        route = ROUTE,
        page = id.as_str(),
        reply = %replied.id,
        "reply stored"
    );
    Ok(Json(replied))
}

/// The page id and answer id from `/pages/{id}/threads/{answer}`. A
/// segment axum can't decode is `InvalidData` naming the segment that
/// failed (`answer` for the second, `id` otherwise), as [`path_page_id`]
/// does for one segment.
fn path_thread(
    route: &'static str,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<(PageId, String), ApiError> {
    match path {
        Ok(Path((id, answer))) => Ok((page_id(route, &id)?, answer)),
        Err(rejection) => {
            let segment = match &rejection {
                PathRejection::FailedToDeserializePathParams(e) => match e.kind() {
                    ErrorKind::InvalidUtf8InPathParam { key } if key == "answer" => "answer",
                    _ => "id",
                },
                _ => "id",
            };
            Err(ApiError::new(
                route,
                Error::InvalidData {
                    path: segment.into(),
                },
            ))
        }
    }
}

/// The thread an answer starts or belongs to, for the session that owns
/// the page: `{thread, entries}`. Reads only; logs the entry count, never
/// the text.
async fn read_thread(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    RawQuery(query): RawQuery,
) -> ApiResult<ThreadRead> {
    const ROUTE: &str = "thread";
    let (id, answer) = path_thread(ROUTE, path)?;
    let fail = |e| ApiError::new(ROUTE, e).on(&id);
    let session = query_param(query.as_deref(), "session")
        .and_then(|s| {
            s.ok_or(Error::InvalidData {
                path: "session".into(),
            })
        })
        .and_then(|s| SessionId::parse(&s))
        .map_err(fail)?;
    let key = id.clone();
    let thread = app
        .store
        .call(move |s| s.read_thread(&key, &session, &answer))
        .await
        .map_err(fail)?;
    tracing::info!(
        route = ROUTE,
        page = id.as_str(),
        entries = thread.entries.len(),
        "thread read"
    );
    Ok(Json(thread))
}

// ---- Images ----

/// Stores an image, sent as the raw body whatever its `Content-Type`. A
/// body that is empty or no image is refused before the store thread is
/// asked. Logs the image's id, never its bytes.
async fn upload_asset(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Added> {
    const ROUTE: &str = "/assets";
    let fail = |e| ApiError::new(ROUTE, e);
    let image = read_body(ROUTE, body, "asset")?;
    ao_core::sniff(&image).map_err(fail)?;
    let added = app
        .store
        .call(move |s| s.add_asset(&image))
        .await
        .map_err(fail)?;
    tracing::info!(route = ROUTE, asset = added.asset.as_str(), "image stored");
    Ok(Json(added))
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

/// The session's Held answers and its pages being rewritten: `{count, pages, rewriting}`.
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
struct SignalRequest {
    session: String,
    /// The agent host the session runs in; [`host::default_id`] when
    /// missing or null.
    #[serde(default)]
    host: Option<HostId>,
    folder: PathBuf,
    records_dir: PathBuf,
    signal: Signal,
    /// Record the signal but leave the stored turn as it was.
    #[serde(default)]
    keep_turn: bool,
    /// The agent's `PATH`; the store keeps it only when it is at most
    /// 16 KiB.
    #[serde(default)]
    path: Option<String>,
    /// The agent host's own reference for the session; without one the
    /// stored reference stays, unless the signal changes the host.
    #[serde(default)]
    host_ref: Option<String>,
    /// The session of another agent host that the hook found in its
    /// environment. Missing means none, and clears the stored one.
    #[serde(default)]
    outer_session: Option<String>,
}

/// Records a lifecycle signal. Replies 204 with no body.
async fn record_signal(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, ApiError> {
    const ROUTE: &str = "signal";
    let req: SignalRequest = parse_body(ROUTE, body)?;
    let fail = |e| ApiError::new(ROUTE, e);
    let session = SessionId::parse(&req.session).map_err(fail)?;
    let host = req.host.unwrap_or_else(host::default_id);
    app.store
        .call(move |s| {
            s.record_signal(
                &session,
                &host,
                &req.folder,
                &req.records_dir,
                req.signal,
                req.keep_turn,
                req.path.as_deref(),
                req.host_ref.as_deref(),
                req.outer_session.map(SessionId).as_ref(),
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
    let status = app
        .store
        .call(move |s| s.session_status(&session, now_ms()))
        .await
        .map_err(fail)?;
    let waiting = app.waiters.count(status.id.as_str()) > 0;
    Ok(Json(SessionReply { status, waiting }))
}

#[derive(Serialize)]
struct InnerReply {
    inner: Option<SessionId>,
    /// Why there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

/// Which of the sessions `a` and `b` runs inside the other. Reads only.
async fn inner_session(
    State(app): State<AppState>,
    RawQuery(query): RawQuery,
) -> ApiResult<InnerReply> {
    const ROUTE: &str = "inner_session";
    let fail = |e| ApiError::new(ROUTE, e);
    let id = |name: &str| {
        let id = query_param(query.as_deref(), name)?.unwrap_or_default();
        SessionId::parse(&id).map_err(|_| Error::InvalidData { path: name.into() })
    };
    let (a, b) = (id("a").map_err(fail)?, id("b").map_err(fail)?);
    let inner = app.store.call(move |s| s.inner_session(&a, &b)).await;
    let (inner, reason) = match inner.map_err(fail)? {
        Inner::Is(id) => (Some(id), None),
        Inner::Unknown => (None, Some("unknown")),
        Inner::Contradiction => (None, Some("contradiction")),
    };
    Ok(Json(InnerReply { inner, reason }))
}

#[derive(Serialize)]
struct QuietReply {
    sessions: Vec<QuietSession>,
}

/// The sessions that need a wait and have none connected: `{sessions}`. One
/// of a host whose sessions the service wakes needs none. Reads only. The
/// waits are counted after the store read, so one that connects in between
/// takes its session off the list. Logs how many there are, and nothing
/// about them.
async fn quiet_sessions(State(app): State<AppState>) -> ApiResult<QuietReply> {
    const ROUTE: &str = "quiet_sessions";
    let mut sessions = app
        .store
        .call(|s| s.quiet_candidates(now_ms()))
        .await
        .map_err(|e| ApiError::new(ROUTE, e))?;
    let own_wait = |s: &QuietSession| {
        let host = s.host.as_ref().and_then(|id| app.hosts.get(id));
        host.is_none_or(|host| host.woken_by() == WakeBy::Agent)
    };
    sessions.retain(|s| own_wait(s) && app.waiters.count(s.id.as_str()) == 0);
    tracing::info!(
        route = ROUTE,
        sessions = sessions.len(),
        "quiet sessions read"
    );
    Ok(Json(QuietReply { sessions }))
}

// ---- Settings ----

/// `{on}`: an on or off setting.
#[derive(Serialize)]
pub(crate) struct OnReply {
    pub(crate) on: bool,
}

/// `GET /settings`.
#[derive(Serialize)]
struct SettingsReply {
    ask_on_pages: OnReply,
}

/// The owner's settings an agent host's hooks go by. Read only: no socket
/// route changes them (ask-on-pages D4).
async fn get_settings(State(app): State<AppState>) -> ApiResult<SettingsReply> {
    app.store
        .call(|s| s.ask_on_pages())
        .await
        .map(|on| {
            Json(SettingsReply {
                ask_on_pages: OnReply { on },
            })
        })
        .map_err(|e| ApiError::new("settings", e))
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

/// Every envelope sent from the moment of the request, as server-sent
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
    let guard = session.map(|s| app.waiters.join(&s, &app.bus));
    Ok(event_stream(app.bus, guard))
}

/// The event stream body shared by the socket's `/events` and the
/// browser's `/api/events`. It subscribes at once, so every envelope
/// sent after the call is in it. `guard`, when given, keeps a wait
/// counted for as long as the stream lives.
pub(crate) fn event_stream(
    bus: EventBus,
    guard: Option<WaitGuard>,
) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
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
    Sse::new(stream).keep_alive(KeepAlive::new().interval(EVENTS_KEEP_ALIVE))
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

#[cfg(debug_assertions)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenRunRequest {
    session: String,
}

/// Opens a run with no answers for the session, so tests can see how
/// hooks behave inside one: `{run}`, or 409 `run_open` if it has one.
#[cfg(debug_assertions)]
async fn open_run(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    const ROUTE: &str = "open_run";
    let req: OpenRunRequest = parse_body(ROUTE, body)?;
    let fail = |e| ApiError::new(ROUTE, e);
    let session = SessionId::parse(&req.session).map_err(fail)?;
    let run = app
        .store
        .call(move |s| s.open_bare_run(&session, now_ms()))
        .await
        .map_err(fail)?;
    Ok(Json(json!({"run": run})))
}

#[cfg(debug_assertions)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseRunRequest {
    run: ao_core::RunId,
}

/// Closes a run with outcome `done`; 404 for an unknown run.
#[cfg(debug_assertions)]
async fn close_run(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    const ROUTE: &str = "close_run";
    let req: CloseRunRequest = parse_body(ROUTE, body)?;
    app.store
        .call(move |s| s.close_run(&req.run, None, ao_core::RunOutcome::Done, now_ms()))
        .await
        .map_err(|e| ApiError::new(ROUTE, e))?;
    Ok(Json(json!({"ok": true})))
}

/// Holds new unattended runs back as an install's gate does, or clears
/// that hold: `{on}`.
#[cfg(debug_assertions)]
async fn hold_runs(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    let req: SetUnattendedRequest = parse_body("hold_runs", body)?;
    if req.on {
        app.runner.hold_new_runs();
    } else {
        app.runner.release_new_runs();
    }
    Ok(Json(json!({"on": app.runner.holding_new_runs()})))
}

#[cfg(debug_assertions)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetUnattendedRequest {
    on: bool,
}

/// Turns the unattended setting on or off without the dialog; replies
/// with the setting.
#[cfg(debug_assertions)]
async fn set_unattended(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<ao_core::UnattendedSetting> {
    const ROUTE: &str = "set_unattended";
    let req: SetUnattendedRequest = parse_body(ROUTE, body)?;
    app.store
        .call(move |s| s.set_unattended(req.on, now_ms()))
        .await
        .map(Json)
        .map_err(|e| ApiError::new(ROUTE, e))
}

// ---- Updates ----

/// `POST /updates/check`: runs a check now; `{version, latest, available,
/// mode, channel, last_error, last_install, plist_outdated}`, each shaped as
/// in `GET /api/updates`. A failed check is in `last_error`, not an error
/// here.
async fn update_check(State(app): State<AppState>) -> Result<Json<Value>, ApiError> {
    let view = app
        .updates
        .check_now()
        .await
        .map_err(|e| ApiError::new("update_check", e))?;
    Ok(Json(json!({
        "version": view.version,
        "latest": view.latest,
        "available": view.available,
        "mode": view.mode,
        "channel": view.channel,
        "last_error": view.last_error,
        "last_install": view.last_install,
        "plist_outdated": view.plist_outdated,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateSettingsRequest {
    channel: ao_core::updates::UpdateChannel,
}

/// `POST /updates/settings` `{channel}`: picks the channel. The mode has its
/// own route, `/updates/mode`, so turning on automatic installs can't skip
/// the dialog here: `mode` and any other field is `invalid_data`. Answers
/// `{mode, channel, channel_picked}`.
async fn update_settings(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    const ROUTE: &str = "update_settings";
    let req: UpdateSettingsRequest = parse_body(ROUTE, body)?;
    let prerelease_build = app.updates.installer().checker().prerelease_build();
    let setting = app
        .store
        .call(move |s| s.set_update_setting(None, Some(req.channel), now_ms(), prerelease_build))
        .await
        .map_err(|e| ApiError::new(ROUTE, e))?;
    Ok(Json(json!({
        "mode": setting.mode,
        "channel": setting.channel,
        "channel_picked": setting.channel_picked,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateModeRequest {
    mode: UpdateMode,
}

/// `POST /updates/mode` `{mode}`: sets the update mode, answering `{mode,
/// confirmed, dialog_open}` with the mode in force afterwards. `off` and
/// `notify` apply at once. `auto` from another mode shows the confirm
/// dialog and is stored only on its Turn On; anything else leaves the mode
/// as it was (`confirmed: false`, and `dialog_open: true` when another
/// dialog was already on screen). The body is checked whole before any
/// dialog shows. The store write runs here, after the dialog, so a request
/// dropped while its dialog is open stores nothing.
async fn update_mode(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    const ROUTE: &str = "update_mode";
    let UpdateModeRequest { mode: asked } = parse_body(ROUTE, body)?;
    let prerelease_build = app.updates.installer().checker().prerelease_build();
    let fail = |e| ApiError::new(ROUTE, e);
    let set = |mode| {
        app.store
            .call(move |s| s.set_update_setting(Some(mode), None, now_ms(), prerelease_build))
    };
    let read = || app.store.call(move |s| s.update_setting(prerelease_build));
    let (setting, confirmed, dialog_open) = if asked == UpdateMode::Auto {
        let current = read().await.map_err(fail)?;
        if current.mode == UpdateMode::Auto {
            (current, true, false)
        } else {
            match dialog::confirm(app.dialog.as_deref(), dialog::UPDATE_MESSAGE).await {
                Confirm::TurnOn => (set(UpdateMode::Auto).await.map_err(fail)?, true, false),
                Confirm::Declined => (read().await.map_err(fail)?, false, false),
                Confirm::Busy => (read().await.map_err(fail)?, false, true),
            }
        }
    } else {
        (set(asked).await.map_err(fail)?, true, false)
    };
    tracing::info!(
        route = ROUTE,
        asked = %asked,
        mode = %setting.mode,
        confirmed,
        "update mode"
    );
    Ok(Json(json!({
        "mode": setting.mode,
        "confirmed": confirmed,
        "dialog_open": dialog_open,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateInstallRequest {
    #[serde(default)]
    to: Option<String>,
}

/// `POST /updates/install` `{to?}`: runs the install in its own task and
/// waits for it: `{restarting: <version>}` once the new files are in place
/// (the service then restarts), or the `{code, detail}` it stopped with.
/// A `to` that isn't a semver version of at most 64 bytes is 422
/// `invalid_data` at `to`, before anything else.
async fn update_install(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    const ROUTE: &str = "update_install";
    let req: UpdateInstallRequest = match parse_body(ROUTE, body) {
        Ok(req) => req,
        Err(e) => return e.into_response(),
    };
    // Checked before the lock, so a bad version is never recorded.
    if req.to.as_deref().is_some_and(|to| !install::valid_to(to)) {
        return ApiError::new(ROUTE, Error::InvalidData { path: "to".into() }).into_response();
    }
    let ticket = app.updates.install(Request {
        to: req.to,
        caller: Caller::Asked,
    });
    match ticket.done.await {
        Ok(Ok(to)) => Json(json!({"restarting": to})).into_response(),
        Ok(Err(e)) => e.into_response(),
        Err(_) => ApiError::new(
            ROUTE,
            Error::Io(std::io::Error::other(
                "the install task ended without an answer",
            )),
        )
        .into_response(),
    }
}
