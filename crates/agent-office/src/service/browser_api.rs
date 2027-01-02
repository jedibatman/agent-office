//! The browser API under `/api` on loopback TCP, behind the guard and the
//! cookie check (see `browser_auth`):
//!
//! - `GET /api/pages`: every page summary, the Waiting on You ids and the
//!   owner status of each listed page's session, with the position they
//!   were read at.
//! - `GET /api/pages/{id}`: the page view, its answers, its owner status,
//!   its unattended status and, for a report, `report_html`.
//! - `GET /api/pages/{id}/versions/{v}`: `{version, page_type, data}` for
//!   a version the store still keeps. Read-only.
//! - `GET /api/pages/{id}/assets/{asset}`: the bytes of an image a kept
//!   version of the page uses. Read-only.
//! - `POST /api/pages/{id}/answers`: a submit, always person-made.
//! - `DELETE /api/pages/{id}`: a delete as the person, discarding the Held
//!   answers only when the count shown still matches.
//! - `PUT /api/pages/{id}/pin`: pins or unpins the page.
//! - `POST /api/page-previews`: up to 50 pages at once for previews, each
//!   with its owner, counts and pin, and no answers. Read-only.
//! - `POST /api/pages/{id}/stop`: Stop for the open run of the page's
//!   owner session.
//! - `POST /api/pages/{id}/open-session`: opens the page's session in its
//!   agent host's app. The address is in neither the request nor the reply.
//! - `GET /api/settings`: the unattended setting and Keep Questions on
//!   Pages.
//! - `POST /api/settings/unattended`: turning it on takes the native
//!   dialog's Turn On; this route is the only way to turn it on.
//! - `POST /api/settings/ask-on-pages`: Keep Questions on Pages, with no
//!   dialog. The socket can only read it.
//! - `GET /api/updates`, `POST /api/updates/settings`, `POST
//!   /api/updates/check` and `POST /api/updates/install`: self-update's
//!   state, the mode and channel (turning on automatic installs takes the
//!   native dialog's Turn On, as on the socket's `/updates/mode`), Check
//!   Now and Install Now.
//! - `GET /api/events`: the event stream, as on the socket.
//!
//! Errors and logs follow the socket's rules: `{code, detail}` and M1's
//! status table, and logs carry the route, the page id, the image id and
//! the code only.
//! An owner status carries the label made from the session's folder, never
//! the folder or the records folder.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use ao_core::model::{
    AnswerKind, AnswerView, DeleteBy, Deleted, OwnerStatus, PageId, PagePreview, PageType,
    PageView, ReplyView, SessionId, Snapshot,
};
use ao_core::{AssetId, Error, RunId, SubmitInput};
use axum::body::Bytes;
use axum::extract::path::ErrorKind;
use axum::extract::rejection::{BytesRejection, PathRejection};
use axum::extract::{Path, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderName, StatusCode};
use axum::response::sse::{Event as SseEvent, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::Stream;
use pulldown_cmark::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::agent_api::{
    ApiError, ApiResult, AppState, OnReply, Submitted, event_stream, parse_body, path_page_id,
};
use super::dialog::{self, Confirm, DialogResult};
use super::store_thread::now_ms;
use crate::launcher;
use crate::update::UpdatesView;
use crate::update::install::{Caller, Request};

/// The browser routes, relative to `/api`. The TCP router nests them
/// behind the cookie check and adds the JSON 404 fallbacks.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/pages", get(list_pages))
        .route("/pages/{id}", get(get_page).delete(delete_page))
        .route("/pages/{id}/versions/{v}", get(get_version))
        .route("/pages/{id}/assets/{asset}", get(get_asset))
        .route("/pages/{id}/answers", post(submit))
        .route("/pages/{id}/pin", put(pin))
        .route("/pages/{id}/stop", post(stop))
        .route("/pages/{id}/open-session", post(open_session))
        .route("/page-previews", post(page_previews))
        .route("/settings", get(get_settings))
        .route("/settings/unattended", post(set_unattended))
        .route("/settings/ask-on-pages", post(set_ask_on_pages))
        .route("/updates", get(get_updates))
        .route("/updates/settings", post(update_settings))
        .route("/updates/check", post(update_check))
        .route("/updates/install", post(update_install))
        .route("/events", get(events))
}

/// `GET /api/updates`: the update state (add-self-update D6).
async fn get_updates(State(app): State<AppState>) -> ApiResult<UpdatesView> {
    app.updates
        .view()
        .await
        .map(Json)
        .map_err(|e| ApiError::new("api_updates", e))
}

/// The body of `POST /api/updates/settings`: either field or both.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateSettingsBody {
    #[serde(default)]
    mode: Option<ao_core::updates::UpdateMode>,
    #[serde(default)]
    channel: Option<ao_core::updates::UpdateChannel>,
}

/// Sets the update mode, the channel or both, and answers the state as
/// `GET /api/updates` does, so the caller sees whether the mode changed.
/// `auto` while the mode is something else first stores any `channel`,
/// then shows the native dialog and stores `auto` only on its Turn On;
/// otherwise the mode is left as it was. Other values need no dialog. A
/// change sends `update_changed` after it commits; asking for what is
/// already set changes nothing and sends nothing.
async fn update_settings(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<UpdatesView> {
    const ROUTE: &str = "api_update_settings";
    let UpdateSettingsBody { mode, channel } = parse_body(ROUTE, body)?;
    let prerelease_build = app.updates.installer().checker().prerelease_build();
    let fail = |e| ApiError::new(ROUTE, e);
    let store = |mode, channel| {
        app.store
            .call(move |s| s.set_update_setting(mode, channel, now_ms(), prerelease_build))
    };
    let auto = Some(ao_core::updates::UpdateMode::Auto);
    let (setting, confirmed) = if mode == auto {
        // The channel first, so it applies whatever the dialog does.
        let before = store(None, channel).await.map_err(fail)?;
        if before.mode == ao_core::updates::UpdateMode::Auto {
            (before, true)
        } else {
            match dialog::confirm(app.dialog.as_deref(), dialog::UPDATE_MESSAGE).await {
                Confirm::TurnOn => (store(auto, None).await.map_err(fail)?, true),
                Confirm::Declined | Confirm::Busy => (before, false),
            }
        }
    } else {
        (store(mode, channel).await.map_err(fail)?, true)
    };
    tracing::info!(
        route = ROUTE,
        mode = %setting.mode,
        channel = %setting.channel,
        confirmed,
        "update setting"
    );
    app.updates
        .view()
        .await
        .map(Json)
        .map_err(|e| ApiError::new(ROUTE, e))
}

/// The body of the update routes that take nothing: `{}`, or no body.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoFields {}

/// Refuses a body with anything in it; an empty body is `{}`.
fn no_fields(route: &'static str, body: Result<Bytes, BytesRejection>) -> Result<(), ApiError> {
    if matches!(&body, Ok(bytes) if bytes.is_empty()) {
        return Ok(());
    }
    let NoFields {} = parse_body(route, body)?;
    Ok(())
}

/// Check Now: runs a check and answers the state as `GET /api/updates`
/// does. A failed check is in `last_error`, never an error here.
async fn update_check(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<UpdatesView> {
    const ROUTE: &str = "api_update_check";
    no_fields(ROUTE, body)?;
    app.updates
        .check_now()
        .await
        .map(Json)
        .map_err(|e| ApiError::new(ROUTE, e))
}

/// `{to}`: the version an accepted install is putting in.
#[derive(Serialize)]
struct InstallStarted {
    to: String,
}

/// Install Now: starts an install of the release the channel offers, in a
/// task of its own, so it runs on whether or not the browser waits. 202
/// with `{to}` once the early refusals have passed and `installing` is
/// set; how it ends shows in `GET /api/updates` (`installing`, then
/// `last_install`, or the service restarts). Before that, the first
/// refusal: `update_running`, `run_open`, the install's check
/// (`fetch_failed`, `bad_signature`, `bad_response`), then
/// `nothing_to_install`, each as `{code, detail}`.
async fn update_install(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    const ROUTE: &str = "api_update_install";
    if let Err(e) = no_fields(ROUTE, body) {
        return e.into_response();
    }
    let ticket = app.updates.install(Request {
        to: None,
        caller: Caller::Asked,
    });
    if let Ok(to) = ticket.started.await {
        tracing::info!(route = ROUTE, to = %to, "install started");
        return (StatusCode::ACCEPTED, Json(InstallStarted { to })).into_response();
    }
    // `started` closed empty: the install stopped before `installing`
    // was set, and `done` says why. An install never succeeds without
    // sending `started`, so anything else is a task that ended unanswered.
    match ticket.done.await {
        Ok(Err(e)) => e.into_response(),
        _ => ApiError::new(
            ROUTE,
            Error::Io(std::io::Error::other(
                "the install task ended without an answer",
            )),
        )
        .into_response(),
    }
}

/// A report body as HTML. `markdown` is rendered by pulldown-cmark with
/// `ao_core::shapes::REPORT_MARKDOWN_OPTIONS`, the options the chart block
/// check parses with: tables and strikethrough on and task lists off (the
/// UI's sanitiser allows no `input`, so `[x]` stays text); `html` (the only other format
/// the store accepts) is returned unchanged. Nothing is sanitised here:
/// the UI sanitises every report before drawing it.
pub fn render_report(format: &str, body: &str) -> String {
    if format != "markdown" {
        return body.to_owned();
    }
    let mut html = String::with_capacity(body.len() + body.len() / 2);
    pulldown_cmark::html::push_html(
        &mut html,
        Parser::new_ext(body, ao_core::shapes::REPORT_MARKDOWN_OPTIONS),
    );
    html
}

/// A page's `report_html`: for a report, its body rendered by
/// [`render_report`]; `None` for any other page.
fn report_html(page_type: PageType, data: &Value) -> Option<String> {
    if page_type != PageType::Report {
        return None;
    }
    let format = data.get("format")?.as_str()?;
    let body = data.get("body")?.as_str()?;
    Some(render_report(format, body))
}

/// `GET /api/pages`: M1's snapshot plus the Waiting on You ids and the
/// owner status of every session that owns a listed page.
#[derive(Serialize)]
struct Listing {
    #[serde(flatten)]
    snapshot: Snapshot,
    waiting: Vec<PageId>,
    sessions: BTreeMap<SessionId, OwnerStatus>,
}

/// The snapshot, Waiting on You and the owners, read in one store call so
/// all match one position, except each owner's `not_listening_since_ms`:
/// whether anything reaches a session isn't stored, so [`Reach::fill`] adds
/// it after the call.
///
/// [`Reach::fill`]: super::reach::Reach::fill
async fn list_pages(State(app): State<AppState>) -> ApiResult<Listing> {
    let mut listing = app
        .store
        .call(|s| {
            let snapshot = s.snapshot()?;
            let waiting = s.waiting_on_you()?.into_iter().map(|p| p.id).collect();
            let owners: Vec<SessionId> = snapshot
                .pages
                .iter()
                .map(|p| p.session.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let sessions = s.owner_statuses(&owners, now_ms())?;
            Ok(Listing {
                snapshot,
                waiting,
                sessions,
            })
        })
        .await
        .map_err(|e| ApiError::new("api_pages", e))?;
    for (session, owner) in &mut listing.sessions {
        app.reach.fill(session, owner);
    }
    Ok(Json(listing))
}

/// `GET /api/pages/{id}`: M1's page view plus its answers (as M1's answer
/// view, with each answer's client id and the type of the version it was
/// made on, and no claim token), the agent's replies in stored order (no
/// client id or session id), its owner status, its unattended status and,
/// for a report, the body as HTML.
#[derive(Serialize)]
struct PageWithAnswers {
    #[serde(flatten)]
    page: PageView,
    answers: Vec<AnswerView>,
    replies: Vec<ReplyView>,
    owner: OwnerStatus,
    unattended: PageUnattended,
    #[serde(skip_serializing_if = "Option::is_none")]
    report_html: Option<String>,
}

/// A page's unattended status: whether its current version asked for
/// unattended reopen, whether the setting is on, and the open run of its
/// owner session, if any.
#[derive(Serialize)]
struct PageUnattended {
    requested: bool,
    setting_on: bool,
    run: Option<RunBrief>,
}

/// The owner session's open run. `stopped` once a Stop has landed on it:
/// it is waiting out the kill grace, and the page offers no second Stop.
#[derive(Serialize)]
struct RunBrief {
    id: RunId,
    started_ms: i64,
    stopped: bool,
}

/// The page, its answers and replies, its owner, the setting and the
/// owner's open run are read in one store call, so all match the page's
/// position, except the owner's `not_listening_since_ms`, which is added
/// after the call as in [`list_pages`]. A report is rendered afterwards, on
/// this task rather than the store thread, and nothing rendered is stored.
async fn get_page(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
) -> ApiResult<PageWithAnswers> {
    const ROUTE: &str = "api_page";
    let id = path_page_id(ROUTE, path)?;
    let key = id.clone();
    let (page, answers, replies, mut owner, unattended) = app
        .store
        .call(move |s| {
            let page = s.page(&key)?;
            let answers = s.answers_for_page(&key)?;
            let replies = s.replies_for_page(&key)?;
            // `owner_statuses` has an entry for every id it is given.
            let owner = s
                .owner_statuses(std::slice::from_ref(&page.session), now_ms())?
                .remove(&page.session)
                .ok_or(Error::NotFound)?;
            let unattended = PageUnattended {
                requested: page.unattended_requested,
                setting_on: s.unattended_setting()?.on,
                run: s.open_run_for(&page.session)?.map(|run| RunBrief {
                    id: run.run,
                    started_ms: run.started_ms,
                    stopped: run.stopped,
                }),
            };
            Ok((page, answers, replies, owner, unattended))
        })
        .await
        .map_err(|e| ApiError::new(ROUTE, e).on(&id))?;
    app.reach.fill(&page.session, &mut owner);
    let report_html = report_html(page.page_type, &page.data);
    Ok(Json(PageWithAnswers {
        page,
        answers,
        replies,
        owner,
        unattended,
        report_html,
    }))
}

/// `GET /api/pages/{id}/versions/{v}`: one version's data and type, as
/// published. The type may not be the page's type now.
#[derive(Serialize)]
struct VersionReply {
    version: u32,
    page_type: PageType,
    data: Value,
}

/// A version number from the path: whole digits only, from 1 up, else
/// `None`. `Some(None)` is a whole number past `u32::MAX`, which no page
/// can have.
fn path_version(v: &str) -> Option<Option<u32>> {
    if !v.bytes().all(|b| b.is_ascii_digit()) || v.bytes().all(|b| b == b'0') {
        return None;
    }
    Some(v.parse().ok())
}

/// Reads a version the store still keeps. A page that doesn't exist is
/// `not_found`; a version pruned, never published or past `u32::MAX` is
/// `version_gone`; a `v` that isn't a whole number from 1 up is
/// `invalid_data: version`, checked before the store is read. Changes
/// nothing and sends no event.
async fn get_version(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
) -> ApiResult<VersionReply> {
    const ROUTE: &str = "api_page_version";
    // A segment axum can't decode is a bad id, as in `path_page_id`.
    let Ok(Path((id, v))) = path else {
        return Err(ApiError::new(
            ROUTE,
            Error::InvalidData { path: "id".into() },
        ));
    };
    let id = PageId::parse(&id).map_err(|e| ApiError::new(ROUTE, e))?;
    let version = path_version(&v).ok_or_else(|| {
        ApiError::new(
            ROUTE,
            Error::InvalidData {
                path: "version".into(),
            },
        )
        .on(&id)
    })?;
    let key = id.clone();
    let (version, (page_type, data)) = app
        .store
        .call(move |s| match version {
            Some(v) => Ok((v, s.version_data(&key, v)?)),
            // The page must still exist, so a missing one stays `not_found`.
            None => s.page(&key).and(Err(Error::VersionGone)),
        })
        .await
        .map_err(|e| ApiError::new(ROUTE, e).on(&id))?;
    Ok(Json(VersionReply {
        version,
        page_type,
        data,
    }))
}

const CROSS_ORIGIN_RESOURCE_POLICY: HeaderName =
    HeaderName::from_static("cross-origin-resource-policy");

/// The page and image ids from the route. A segment axum can't decode is a
/// bad id, as in `path_page_id`, and the refusal names which one.
fn path_asset(
    route: &'static str,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<(PageId, AssetId), ApiError> {
    let (id, asset) = match path {
        Ok(Path(ids)) => ids,
        Err(e) => {
            let bad_asset = matches!(
                &e,
                PathRejection::FailedToDeserializePathParams(e)
                    if matches!(e.kind(), ErrorKind::InvalidUtf8InPathParam { key } if key == "asset")
            );
            let path = if bad_asset { "asset" } else { "id" };
            return Err(ApiError::new(
                route,
                Error::InvalidData { path: path.into() },
            ));
        }
    };
    let id = PageId::parse(&id).map_err(|e| ApiError::new(route, e))?;
    let asset = AssetId::parse(&asset).map_err(|e| ApiError::new(route, e).on(&id))?;
    Ok((id, asset))
}

/// Reads an image a kept version of the page uses, with the type found at
/// upload. A page that doesn't exist and an image its kept versions don't
/// use are `not_found` alike, so ids can't be probed across pages; an
/// `asset` that isn't an image id is `invalid_data: asset`, checked before
/// the store is read. `shell::headers` adds `nosniff`, `no-store` and the
/// CSP. Changes nothing and sends no event.
async fn get_asset(
    State(app): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, ApiError> {
    const ROUTE: &str = "api_page_asset";
    let (id, asset) = path_asset(ROUTE, path)?;
    let key = (id.clone(), asset.clone());
    let (media_type, bytes) = app
        .store
        .call(move |s| s.page_asset(&key.0, &key.1))
        .await
        .map_err(|e| ApiError::new(ROUTE, e).on(&id).about(&asset))?;
    let headers = [
        (CONTENT_TYPE, media_type.as_str()),
        (CROSS_ORIGIN_RESOURCE_POLICY, "same-origin"),
    ];
    Ok((headers, bytes).into_response())
}

/// The most ids one `POST /api/page-previews` may ask for.
pub const MAX_PREVIEW_IDS: usize = 50;

/// The body of `POST /api/page-previews`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewsBody {
    ids: Vec<String>,
}

/// `{boot, seq, pages, missing}`: the pages in the order asked, each id
/// once, and the ids with no page.
#[derive(Serialize)]
struct PreviewsReply {
    boot: ulid::Ulid,
    seq: u64,
    pages: Vec<PreviewWithReport>,
    missing: Vec<PageId>,
}

/// A preview plus, for a report only, `report_html` as `GET
/// /api/pages/{id}` renders it; other pages have no such field.
#[derive(Serialize)]
struct PreviewWithReport {
    #[serde(flatten)]
    page: PagePreview,
    #[serde(skip_serializing_if = "Option::is_none")]
    report_html: Option<String>,
}

/// Reads up to [`MAX_PREVIEW_IDS`] pages in one store call, then adds each
/// owner's `not_listening_since_ms` as in [`list_pages`]. 1 to 50
/// valid ids, else `invalid_data: ids`; a repeated id is answered once.
/// Changes nothing and sends no event. Logs the route and the number of
/// ids only.
async fn page_previews(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<PreviewsReply> {
    const ROUTE: &str = "api_page_previews";
    let PreviewsBody { ids } = parse_body(ROUTE, body)?;
    let bad_ids = || ApiError::new(ROUTE, Error::InvalidData { path: "ids".into() });
    if ids.is_empty() || ids.len() > MAX_PREVIEW_IDS {
        return Err(bad_ids());
    }
    let ids = ids
        .iter()
        .map(|id| PageId::parse(id))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| bad_ids())?;
    let asked = ids.len();
    let previews = app
        .store
        .call(move |s| s.previews(&ids))
        .await
        .map_err(|e| ApiError::new(ROUTE, e))?;
    let pages = previews
        .pages
        .into_iter()
        .map(|mut page| {
            app.reach.fill(&page.session, &mut page.owner);
            PreviewWithReport {
                report_html: report_html(page.page_type, &page.data),
                page,
            }
        })
        .collect();
    tracing::debug!(route = ROUTE, ids = asked, "page previews read");
    Ok(Json(PreviewsReply {
        boot: previews.boot,
        seq: previews.seq,
        pages,
        missing: previews.missing,
    }))
}

/// The body of `POST /api/pages/{id}/answers`. The page comes from the
/// path and the browser is always a person, so `page` and
/// `made_by_person` are refused as unknown fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitBody {
    version: u32,
    kind: AnswerKind,
    client_id: String,
    data: Value,
    #[serde(default)]
    anchor: Option<Value>,
}

/// A submit from the browser: M1's `submit_answer` with every rule
/// unchanged, and `made_by_person` true. This route is the only way to
/// make a person-made answer.
async fn submit(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Submitted> {
    const ROUTE: &str = "api_submit";
    let page = path_page_id(ROUTE, path)?;
    let req: SubmitBody = parse_body(ROUTE, body).map_err(|e| e.on(&page))?;
    let input = SubmitInput {
        page: page.clone(),
        version: req.version,
        kind: req.kind,
        client_id: req.client_id,
        data: req.data,
        anchor: req.anchor,
        made_by_person: true,
    };
    app.store
        .call(move |s| s.submit_answer(input))
        .await
        .map(|id| Json(Submitted { id }))
        .map_err(|e| ApiError::new(ROUTE, e).on(&page))
}

/// The body of `DELETE /api/pages/{id}`: how many Held answers the confirm
/// step showed. Required, so a delete can't discard answers it never
/// counted.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteBody {
    held_shown: u32,
}

/// A delete as the person: any page, a work page included. The store
/// refuses while an answer is Claimed, or when `held_shown` is not the
/// number of Held answers, which it then discards with the page.
async fn delete_page(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Deleted> {
    const ROUTE: &str = "api_delete_page";
    let id = path_page_id(ROUTE, path)?;
    let req: DeleteBody = parse_body(ROUTE, body).map_err(|e| e.on(&id))?;
    let by = DeleteBy::Person {
        held_shown: req.held_shown,
    };
    let key = id.clone();
    let deleted = app
        .store
        .call(move |s| s.delete_page(&key, by))
        .await
        .map_err(|e| ApiError::new(ROUTE, e).on(&id))?;
    tracing::info!(
        route = ROUTE,
        page = id.as_str(),
        discarded = deleted.discarded,
        "page deleted"
    );
    Ok(Json(deleted))
}

/// The body of `PUT /api/pages/{id}/pin`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PinBody {
    pinned: bool,
}

/// `{id, pinned_ms}`: the page and when it was pinned, null when it isn't.
#[derive(Serialize)]
struct PinReply {
    id: PageId,
    pinned_ms: Option<i64>,
}

/// Pins or unpins the page. Pinning a pinned page keeps its first pin
/// time; either way the reply has the pin as it now stands.
async fn pin(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<PinReply> {
    const ROUTE: &str = "api_pin_page";
    let id = path_page_id(ROUTE, path)?;
    let PinBody { pinned } = parse_body(ROUTE, body).map_err(|e| e.on(&id))?;
    let key = id.clone();
    let pinned_ms = app
        .store
        .call(move |s| s.set_pinned(&key, pinned))
        .await
        .map_err(|e| ApiError::new(ROUTE, e).on(&id))?;
    tracing::info!(route = ROUTE, page = id.as_str(), pinned, "page pin set");
    Ok(Json(PinReply { id, pinned_ms }))
}

/// The body of `POST /api/pages/{id}/stop`: an empty object.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopBody {}

/// `{stopped, set_aside, run}`: whether a run was open, how many answers
/// the Stop set aside, and the stopped run's id (null with none).
#[derive(Serialize)]
struct Stopped {
    stopped: bool,
    set_aside: usize,
    run: Option<RunId>,
}

/// Stop for the open run of the page's owner session, through the runner,
/// which ends the run's process. With no open run (checked inside the
/// store's Stop transaction) nothing changes and `stopped` is false.
///
/// The lookup and the Stop run in a task of their own, so a Stop the
/// browser sent finishes even if the browser goes away before the reply.
async fn stop(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<Stopped> {
    const ROUTE: &str = "api_stop";
    let id = path_page_id(ROUTE, path)?;
    let StopBody {} = parse_body(ROUTE, body).map_err(|e| e.on(&id))?;
    let page = id.clone();
    let result = tokio::spawn(async move {
        let session = app.store.call(move |s| Ok(s.page(&page)?.session)).await?;
        app.runner.stop(&session).await
    })
    .await
    .unwrap_or_else(|_| Err(Error::Io(std::io::Error::other("the stop task failed"))))
    .map_err(|e| ApiError::new(ROUTE, e).on(&id))?;
    tracing::info!(
        route = ROUTE,
        page = id.as_str(),
        run = result.run.as_ref().map_or("-", |r| r.0.as_str()),
        set_aside = result.set_aside,
        "stop requested"
    );
    Ok(Json(Stopped {
        stopped: result.run.is_some(),
        set_aside: result.set_aside,
        run: result.run,
    }))
}

const OPEN_SESSION: &str = "api_open_session";

/// The body of `POST /api/pages/{id}/open-session`: an empty object.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenSessionBody {}

/// `{opened}`: always true. The platform took the link; whether the app
/// then found the session can't be told.
#[derive(Serialize)]
struct Opened {
    opened: bool,
}

/// Why no session was opened. The last two belong to this route alone, so
/// they aren't among the store's errors.
enum OpenSessionError {
    Store(Error),
    /// The host makes no link for the page's session.
    NoSessionLink,
    /// The opener failed or ran over its time.
    OpenFailed,
}

impl OpenSessionError {
    /// The reply as `{code, detail}`, logged like any refusal: the route,
    /// the page id and the code only.
    fn on(self, page: &PageId) -> Response {
        let (status, code, detail) = match self {
            Self::Store(e) => return ApiError::new(OPEN_SESSION, e).on(page).into_response(),
            Self::NoSessionLink => (
                StatusCode::CONFLICT,
                "no_session_link",
                "the page's session has no link to open",
            ),
            Self::OpenFailed => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "open_failed",
                "the session's link couldn't be opened",
            ),
        };
        let page = page.as_str();
        if status.is_server_error() {
            tracing::error!(route = OPEN_SESSION, page, code, "request failed");
        } else {
            tracing::warn!(route = OPEN_SESSION, page, code, "request refused");
        }
        (status, Json(json!({"code": code, "detail": detail}))).into_response()
    }
}

/// Opens the page's session in its host's app, with the link the host
/// makes for the session's stored reference. A reference that isn't in the
/// host's form gives no link, so it never reaches the launcher. Changes
/// nothing and sends no event.
///
/// The launch and the logging of its outcome run in a task of their own, so
/// the log gets its line even if the browser goes away before the reply.
async fn open_session(
    State(app): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let id = match path_page_id(OPEN_SESSION, path) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };
    if let Err(e) = parse_body::<OpenSessionBody>(OPEN_SESSION, body) {
        return e.on(&id).into_response();
    }
    let page = id.clone();
    tokio::spawn(async move {
        match launch_session(&app, &page).await {
            Ok(()) => {
                tracing::info!(route = OPEN_SESSION, page = page.as_str(), "session opened");
                Json(Opened { opened: true }).into_response()
            }
            Err(e) => e.on(&page),
        }
    })
    .await
    .unwrap_or_else(|_| OpenSessionError::OpenFailed.on(&id))
}

async fn launch_session(app: &AppState, id: &PageId) -> Result<(), OpenSessionError> {
    let key = id.clone();
    let owner = app
        .store
        .call(move |s| s.page_host(&key))
        .await
        .map_err(OpenSessionError::Store)?;
    // Only the owner session's own host can read its reference.
    let link = owner
        .host
        .zip(owner.host_ref)
        .and_then(|(host, host_ref)| app.hosts.get(&host)?.session_link(&host_ref))
        .ok_or(OpenSessionError::NoSessionLink)?;
    // The launcher waits for its program, up to 30 s.
    match tokio::task::spawn_blocking(move || launcher::launch(&link.url)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(OpenSessionError::OpenFailed),
    }
}

/// `GET /api/settings`.
#[derive(Serialize)]
struct Settings {
    unattended: SettingView,
    ask_on_pages: OnReply,
}

#[derive(Serialize)]
struct SettingView {
    on: bool,
    on_ms: Option<i64>,
}

async fn get_settings(State(app): State<AppState>) -> ApiResult<Settings> {
    app.store
        .call(|s| {
            let unattended = s.unattended_setting()?;
            Ok(Settings {
                unattended: SettingView {
                    on: unattended.on,
                    on_ms: unattended.on_ms,
                },
                ask_on_pages: OnReply {
                    on: s.ask_on_pages()?,
                },
            })
        })
        .await
        .map(Json)
        .map_err(|e| ApiError::new("api_settings", e))
}

/// The body of each `POST` under `/api/settings/`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OnBody {
    on: bool,
}

/// `{on, confirmed}`: the setting after the request, and whether the
/// request was carried out.
#[derive(Serialize)]
struct UnattendedReply {
    on: bool,
    confirmed: bool,
}

/// Turns the unattended setting on or off. Off is immediate. On, while
/// off, shows the native dialog and turns the setting on only for its
/// Turn On; anything else (Cancel, giving up, a dialog already open)
/// leaves it as it is and replies with the current value and
/// `confirmed: false`. On while already on shows no dialog.
async fn set_unattended(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<UnattendedReply> {
    const ROUTE: &str = "api_set_unattended";
    let req: OnBody = parse_body(ROUTE, body)?;
    let fail = |e| ApiError::new(ROUTE, e);
    let (setting, confirmed) = if req.on {
        let current = app
            .store
            .call(|s| s.unattended_setting())
            .await
            .map_err(fail)?;
        if current.on {
            return Ok(Json(UnattendedReply {
                on: true,
                confirmed: true,
            }));
        }
        match dialog::confirm_unattended(app.dialog.as_deref()).await {
            DialogResult::TurnOn => (
                app.store
                    .call(|s| s.set_unattended(true, now_ms()))
                    .await
                    .map_err(fail)?,
                true,
            ),
            DialogResult::Declined => (
                app.store
                    .call(|s| s.unattended_setting())
                    .await
                    .map_err(fail)?,
                false,
            ),
        }
    } else {
        let setting = app
            .store
            .call(|s| s.set_unattended(false, now_ms()))
            .await
            .map_err(fail)?;
        (setting, true)
    };
    tracing::info!(
        route = ROUTE,
        asked_on = req.on,
        on = setting.on,
        confirmed,
        "unattended setting"
    );
    Ok(Json(UnattendedReply {
        on: setting.on,
        confirmed,
    }))
}

/// Turns Keep Questions on Pages on or off, at once and with no dialog:
/// turning it on gives an agent no new power (ask-on-pages D3). Replies
/// with the setting. A change sends `ask_on_pages_changed` after it
/// commits; asking for the state it is already in sends nothing.
async fn set_ask_on_pages(
    State(app): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<OnReply> {
    const ROUTE: &str = "api_set_ask_on_pages";
    let OnBody { on } = parse_body(ROUTE, body)?;
    let on = app
        .store
        .call(move |s| s.set_ask_on_pages(on, now_ms()))
        .await
        .map_err(|e| ApiError::new(ROUTE, e))?;
    tracing::info!(route = ROUTE, on, "ask on pages setting");
    Ok(Json(OnReply { on }))
}

/// `GET /api/events`: the socket's event stream, unchanged.
async fn events(
    State(app): State<AppState>,
) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    event_stream(app.bus, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_has_tables_and_strikethrough_but_no_task_lists() {
        let html = render_report(
            "markdown",
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n~~x~~\n\n- [x] done\n",
        );
        assert!(html.contains("<table>"), "{html}");
        assert!(html.contains("<del>x</del>"), "{html}");
        // Task lists are off: the UI's sanitiser allows no `input`.
        assert!(html.contains("<li>[x] done</li>"), "{html}");
        assert!(!html.contains("<input"), "{html}");
    }

    #[test]
    fn html_is_unchanged() {
        let body = "<p onclick=\"x()\">*not markdown*</p>";
        assert_eq!(render_report("html", body), body);
    }

    #[test]
    fn markdown_raw_html_is_left_for_the_ui_to_sanitise() {
        let html = render_report("markdown", "<script>x()</script>\n");
        assert!(html.contains("<script>"), "{html}");
    }
}
