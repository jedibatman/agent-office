# browser-api Specification

## Purpose

The cookie-protected JSON routes the UI uses on loopback TCP: list pages with Waiting on You, read a page with its answers, submit answers, messages and comments as person-made, delete pages, and stream change events.

## Requirements

### Requirement: Browser Routes
Loopback TCP SHALL serve these JSON routes with snake_case fields, each behind the checks in `browser-access`: `POST /api/pair`, `GET /api/pages`, `GET /api/pages/{id}`, `GET /api/pages/{id}/versions/{v}`, `POST /api/pages/{id}/answers`, `DELETE /api/pages/{id}` and `GET /api/events`. An unknown `/api` route or method SHALL get 404 `not_found` after the checks. Request bodies over 64 KiB SHALL get 413 `too_large`. Errors SHALL use M1's `{code, detail}` shape and its error-to-status table.

#### Scenario: Unknown API route (`unknown_api_route_is_404_after_auth`)
- **WHEN** a request with a valid cookie asks for `GET /api/nope` and `DELETE /api/pages` (no id), and another without a cookie asks for `GET /api/nope`
- **THEN** the first two get 404 `not_found` and the last 401 `unauthorized`

#### Scenario: Update routes behind the same checks (`api_updates_routes_need_paired_session`)
- **WHEN** each route in "Update Routes" is called without the cookie
- **THEN** it gets 401 `unauthorized`, like the routes listed here

#### Scenario: One object only (`api_body_must_be_one_object`)
- **WHEN** `PUT /api/pages/{id}/pin` gets a body with bytes after the object, a second object, or an array, as `agent-socket-api`'s Error Shape refuses
- **THEN** each gets 422 `{"code": "invalid_data", "detail": "invalid_data: body"}` and nothing is pinned

#### Scenario: Big body (`api_body_over_64_kib_is_413`)
- **WHEN** a submit body is larger than 64 KiB
- **THEN** it gets 413 `too_large` and nothing is stored

### Requirement: Page List With Waiting on You
`GET /api/pages` SHALL return `{boot, seq, pages, waiting, sessions}`: M1's snapshot (position and page summaries), the ids from M1's Waiting on You query, and `sessions`, an object keyed by session id holding the owner status (`label`, `turn`, `last_hook_ms`, `run_open`, `open_label`, `not_listening_since_ms`) of every session that owns a listed page, all but `not_listening_since_ms` read in one store call. No session's folder, records folder or host reference SHALL be in the reply.

#### Scenario: List and waiting together (`api_pages_lists_summaries_and_waiting_in_one_read`)
- **WHEN** two question pages exist, one answered by a person and one not, plus a work page
- **THEN** `pages` lists all three and `waiting` holds only the unanswered question page, with one `(boot, seq)` for both

#### Scenario: Owners listed without folders (`api_pages_includes_owner_sessions`)
- **WHEN** sessions A (busy, folder `/u/repos/alpha`) and B (idle) each own a page
- **THEN** `sessions` has exactly A and B, A with `label: "alpha"` and `turn: "busy"`, B with `turn: "idle"`, and the reply contains neither folder

### Requirement: Page With Its Answers
`GET /api/pages/{id}` SHALL return M1's page view (with `boot` and `seq`) plus `answers`: every answer of the page as M1's answer view with its `client_id`, never with a claim token. For a report whose `format` is `markdown`, the reply SHALL also carry `report_html`, the body rendered by pulldown-cmark with tables and strikethrough on and task lists off; for `format: html` it SHALL carry the body unchanged as `report_html`. The service SHALL NOT sanitise; the UI does.

#### Scenario: Answers listed without secrets (`api_page_includes_answers_without_tokens`)
- **WHEN** a page has a held, a claimed and a taken answer, sent with client ids `c1`, `c2` and `c3`
- **THEN** the reply lists all three with their statuses and client ids `c1`, `c2` and `c3`, and no `token` or `claim_token`

#### Scenario: Markdown report rendered (`api_page_renders_markdown_report`)
- **WHEN** a report page with `format: markdown` and a table in its body is read
- **THEN** `report_html` holds the rendered `<table>`

### Requirement: Browser Submits Are Person-Made
`POST /api/pages/{id}/answers {version, kind, client_id, data, anchor?}` SHALL submit through M1's `submit_answer` with `made_by_person` true and return `{id}`. A body field `made_by_person` or `page` SHALL be refused as unknown. All M1 submit rules (dedupe, limits, stale version, payload checks) SHALL apply unchanged.

#### Scenario: Browser answer is person-made (`api_submit_is_person_made`)
- **WHEN** the UI submits an options answer to the current version
- **THEN** it is stored Held and person-made, and `take` prints it with `by_person` true

#### Scenario: Stale answer refused (`api_submit_to_old_version_is_409_stale_version`)
- **WHEN** the UI submits an `Answer` for version 1 after version 2 was published
- **THEN** it gets 409 `stale_version` and nothing is stored

#### Scenario: Resubmit with the same client id (`api_resubmit_same_client_id_returns_same_id`)
- **WHEN** the UI sends the same submit twice with one client id
- **THEN** both replies carry the same answer id and one answer is stored

### Requirement: Browser Events Stream
`GET /api/events` SHALL stream M1's envelopes as server-sent events exactly as the socket's `/events` does: `seq` as the event id except on `Resync`, `Resync` on lag, and a keep-alive comment every 15 s.

#### Scenario: Events reach the browser (`api_events_stream_delivers_page_changed`)
- **WHEN** a client with a valid cookie is subscribed to `GET /api/events` and an agent publishes
- **THEN** it receives a `page_changed` envelope

#### Scenario: Events need the cookie (`api_events_without_cookie_is_401`)
- **WHEN** `GET /api/events` is opened without a cookie
- **THEN** it gets 401 and no stream

### Requirement: Browser Routes Log Ids and Codes Only
Browser routes SHALL follow M1's log rule: route, page id once parsed, and error code; never titles, data, answer text, cookies or codes. A successful browser delete SHALL log one INFO line with the route, the page id and `discarded=<n>`.

#### Scenario: Refused submit (`api_refused_submit_logs_no_content`)
- **WHEN** a browser submit with message text is refused
- **THEN** the log names the route, page id and code and contains none of the text

#### Scenario: Delete logs the discard count (`api_delete_logs_ids_and_discard_count`)
- **WHEN** a browser deletes a page titled with a unique marker that has one Held message, sending `held_shown: 1`
- **THEN** the log has one INFO line naming the route, the page id and `discarded=1`, and contains neither the marker nor the message text

### Requirement: Browser Delete
`DELETE /api/pages/{id}` with the body `{held_shown}` SHALL delete the page as a person, under the `page-store` and `answers` rules, and reply `{id, last_version, discarded}`. `held_shown` is the number of Held answers the UI showed in its confirm step and SHALL be required; any other body field SHALL be refused as unknown. It SHALL pass the same Host, Origin, header and cookie checks as every `/api` route.

#### Scenario: Person deletes a page (`api_delete_page_as_person`)
- **WHEN** a paired browser deletes a page owned by a session, with one Held answer, sending `held_shown: 1`
- **THEN** it gets `{id, last_version, discarded: 1}`, and `GET /api/pages/{id}` then gets 404 `not_found`

#### Scenario: Count no longer matches (`api_delete_with_stale_held_count_is_409`)
- **WHEN** the browser sends `held_shown: 0` for a page with one Held answer, then a body without `held_shown`, then one with an extra field
- **THEN** it gets 409 `answers_pending`, then 422 with detail `invalid_data: body`, then 422 with detail `invalid_data: extra` (the unknown field's name), and the page and answer remain

#### Scenario: Guards apply (`api_delete_needs_cookie_header_and_origin`)
- **WHEN** a delete is sent without a cookie, without `X-Agent-Office: 1`, with a foreign `Origin`, or with no `Origin`
- **THEN** it gets 401, 403, 403 and 403, and the page remains

### Requirement: Unattended Setting Routes
Loopback TCP SHALL serve `GET /api/settings`, returning `{unattended: {on, on_ms}}`, and `POST /api/settings/unattended` with `{on: bool}`, returning `{on, confirmed}`, both behind the `browser-access` checks; unknown body fields SHALL get 422. Turning it on while off SHALL run the native dialog; on while on SHALL return `{on: true, confirmed: true}` and off SHALL turn it off, both with no dialog. A request while a dialog is open SHALL return the current value with `confirmed: false` at once.

#### Scenario: Confirmed (`settings_turn_on_after_dialog_confirms`)
- **WHEN** the fake dialog prints `button returned:Turn On, gave up:false` and the browser posts `{on: true}`
- **THEN** the reply is `{on: true, confirmed: true}` and `GET /api/settings` reads on

#### Scenario: Cancelled (`settings_stay_off_when_dialog_cancelled`)
- **WHEN** the fake dialog exits 1 and the browser posts `{on: true}`
- **THEN** the reply is `{on: false, confirmed: false}` and the setting is still off

#### Scenario: Off needs no dialog (`settings_turn_off_without_dialog`)
- **WHEN** the setting is on and the browser posts `{on: false}` with a fake dialog that records its calls
- **THEN** the setting is off and the dialog was not run

#### Scenario: Behind the checks (`settings_routes_need_cookie_and_header`)
- **WHEN** `POST /api/settings/unattended` is sent without the cookie, or without `X-Agent-Office`
- **THEN** it is refused as other browser routes are, and the dialog is not run

### Requirement: Stop Route
`POST /api/pages/{id}/stop` with `{}` SHALL stop the open run of the page's owner session and return `{stopped: true, set_aside, run}` with the run's id; with no open run it SHALL return `{stopped: false, set_aside: 0, run: null}` and change nothing. An unknown page SHALL get 404 `not_found`.

#### Scenario: Stop over the browser API (`api_stop_ends_run_and_reports_set_aside`)
- **WHEN** a run is open for a page's session with 2 answers and the browser posts `/api/pages/{id}/stop`
- **THEN** the reply is `{stopped: true, set_aside: 2, run}` with the run's id

#### Scenario: Nothing to stop (`api_stop_without_run_changes_nothing`)
- **WHEN** no run is open and the browser posts the stop route
- **THEN** the reply is `{stopped: false, set_aside: 0, run: null}` and no page's `last_stop_ms` changed

### Requirement: Page Unattended Status
`GET /api/pages/{id}` SHALL also return `unattended: {requested, setting_on, run}`, where `run` is `{id, started_ms, stopped}` for the owner session's open run, else null; `stopped` SHALL be true once a Stop has landed on the run (the run has a recorded Stop time).

#### Scenario: Status with a run (`api_page_reports_unattended_status`)
- **WHEN** a requested page's session has an open run and the setting is on
- **THEN** the reply has `unattended: {requested: true, setting_on: true, run: {id, started_ms, stopped: false}}`, and after a Stop on any of the session's pages, `stopped: true` until the run closes

### Requirement: Page Owner Status
`GET /api/pages/{id}` SHALL also return `owner`: the owner status of the page's session as in `GET /api/pages`, read in the same store call as the page except for `not_listening_since_ms`. No folder, records folder, host reference or session link SHALL be in the reply.

#### Scenario: Owner on the page (`api_page_includes_owner`)
- **WHEN** a page whose session is busy, with folder `/u/repos/alpha`, is read
- **THEN** `owner` is `{label: "alpha", turn: "busy", last_hook_ms, run_open: false, open_label: null, not_listening_since_ms}` and the reply doesn't contain the folder

#### Scenario: Label without the reference (`api_owner_status_has_label_and_no_reference`)
- **WHEN** a page's session has the host reference `local_0f1e2d3c`, and the page, the page list and the page's preview are read
- **THEN** each owner status has `open_label: "Open in Claude"`, and no reply contains `local_0f1e2d3c` or `claude://`

### Requirement: Pin Route
`PUT /api/pages/{id}/pin` with `{pinned: bool}` SHALL pin or unpin the page under the `page-store` "Pins" rule and reply `{id, pinned_ms}`, behind the same Host, Origin, header and cookie checks as every `/api` route. A missing `pinned` or any other body field SHALL get 422 `invalid_data`; an unknown page SHALL get 404 `not_found`. A pin SHALL log the route, the page id and whether it pinned, and nothing of the page's content.

#### Scenario: Pin and unpin (`api_pin_and_unpin_page`)
- **WHEN** a paired browser sends `{pinned: true}`, then `{pinned: false}`
- **THEN** the first reply has a `pinned_ms` and the second `pinned_ms: null`, and `GET /api/pages` follows each

#### Scenario: Bad requests (`api_pin_refuses_bad_body_and_unknown_page`)
- **WHEN** a pin is sent with `{}`, with `{pinned: true, x: 1}`, and for an id with no page
- **THEN** they get 422, 422 and 404 `not_found`, and nothing is pinned

#### Scenario: Log holds no content (`api_pin_logs_route_and_page_only`)
- **WHEN** a page titled with a unique marker is pinned
- **THEN** the log has one INFO line naming the route, the page id and `pinned=true`, and doesn't contain the marker

#### Scenario: Guards apply (`api_pin_needs_cookie_header_and_origin`)
- **WHEN** a pin is sent without a cookie, without `X-Agent-Office: 1`, or with a foreign `Origin`
- **THEN** it gets 401, 403 and 403, and the page is not pinned

### Requirement: Page Previews Route
`POST /api/page-previews` with `{ids}` (1 to 50 valid page ids, no other field; a repeated id is answered once, at its first position) SHALL return `{boot, seq, pages, missing}`, all but `not_listening_since_ms` in each `owner` from one store read: for each listed page in the order asked, its page view plus `closed`, `rewriting`, `pinned_ms`, `held`, `claimed`, `owner` and, for a report, `report_html` rendered as `GET /api/pages/{id}` renders it; `missing` SHALL list ids with no page.

#### Scenario: Many in one reply (`api_page_previews_reads_many_in_one_reply`)
- **WHEN** a paired browser asks for three pages, one of them twice, and one unknown id
- **THEN** the reply lists the three once each in order of first appearance with one `boot` and `seq`, and `missing` holds the unknown id

#### Scenario: Reports render as the page read does (`api_page_previews_render_report_like_get_page`)
- **WHEN** a Markdown report is previewed
- **THEN** its `report_html` equals the `report_html` of `GET /api/pages/{id}`

### Requirement: Page Previews Request Checks
The page previews route SHALL refuse a bad body (no ids, more than 50, an invalid id, any other field) with 422 `invalid_data`, and SHALL pass the same Host, Origin, header and cookie checks as every `/api` route.

#### Scenario: Bad bodies (`api_page_previews_refuses_bad_bodies`)
- **WHEN** previews are asked with no ids, 51 ids, an invalid id, and an extra field
- **THEN** each gets 422 `invalid_data`

#### Scenario: Guards apply (`api_page_previews_needs_cookie_header_and_origin`)
- **WHEN** it is sent without a cookie, without `X-Agent-Office: 1`, or with a foreign `Origin`
- **THEN** it gets 401, 403 and 403

### Requirement: Page Previews Are Private and Read-Only
The page previews reply SHALL carry no answers, claim tokens, client ids, folders or records folders. The route SHALL change nothing and send no event, and SHALL log the route and the number of ids only.

#### Scenario: Nothing private (`api_page_previews_has_no_answers_tokens_or_folders`)
- **WHEN** a page with held and claimed answers, owned by a session with a folder, is previewed
- **THEN** the reply has its counts and owner label but no `answers`, `token`, `claim_token`, `client_id`, folder or records folder

#### Scenario: Count only in the log (`api_page_previews_logs_count_only`)
- **WHEN** two pages titled with unique markers are previewed
- **THEN** the route logs only at DEBUG (the route and `ids=2`), so the service's INFO log has no line for it, and the log holds neither marker, either id, nor the token

#### Scenario: Read-only (`api_page_previews_changes_nothing`)
- **WHEN** previews are read while an event stream is open
- **THEN** no event arrives and `GET /api/pages` is unchanged

### Requirement: Earlier Version Route
`GET /api/pages/{id}/versions/{v}` SHALL return `{version, page_type, data}`, with the type that version was published as, for a version of the page the store still keeps, behind the `browser-access` checks. A page that doesn't exist SHALL get 404 `not_found`; a version pruned or never published SHALL get 409 `version_gone`, and a `v` that isn't a whole number from 1 up SHALL get 422 `invalid_data`. It SHALL change nothing and log only the route, page id and error code.

#### Scenario: Earlier version read (`api_earlier_version_returns_its_data`)
- **WHEN** a page has versions 1 and 2 and the browser asks for version 1
- **THEN** it gets version 1's data and nothing about the page changes

#### Scenario: Pruned or missing version (`api_pruned_version_is_version_gone`)
- **WHEN** the browser asks for a pruned version, a version not yet published, version `0`, version `x`, a page that doesn't exist, and a version without a cookie
- **THEN** the first two get 409 `version_gone`, the next two 422 `invalid_data`, then 404 `not_found` and 401 `unauthorized`

#### Scenario: Earlier type (`api_earlier_version_returns_its_type`)
- **WHEN** an options page has become a plan and the browser asks for version 1
- **THEN** it gets `page_type` `options` with version 1's data

### Requirement: Client Ids Only in the Page Read
Answers' client ids SHALL reach only the paired browser, through `GET /api/pages/{id}`. The `take` and hook lines, the socket API and the page previews SHALL NOT carry them.

#### Scenario: Agents get no client id (`answer_then_take_prints_and_acks`, `post_tool_use_delivers_held_as_context`)
- **WHEN** an answer is taken with `take` or handed over by a hook
- **THEN** its line holds exactly `id`, `page`, `version`, `kind`, `data`, `anchor`, `made_ms` and `by_person`

### Requirement: Page Read Lists Replies
`GET /api/pages/{id}` SHALL also return `replies`: every reply on the page in the order stored, each `{id, to, thread, text, made_ms}`, read in the same store call as the page and its answers. A reply SHALL never carry its client id or the replying session's id.

#### Scenario: Replies listed (`api_page_lists_replies`)
- **WHEN** a page has a message with two agent replies, sent with client ids `r1` and `r2`
- **THEN** `replies` lists both in order with their `id`, `to`, `thread`, `text` and `made_ms`, the reply holds neither `r1` nor `r2` nor the replying session's id, and a page with no replies has `replies: []`

### Requirement: Browser Reply-Backs
A message the browser sends with `data.thread` SHALL be stored as a person-made reply-back under the `answers` rules, through the same `POST /api/pages/{id}/answers` route, with no new route.

#### Scenario: Reply-back from the browser (`api_reply_back_message_is_person_made`)
- **WHEN** the browser sends a message whose `thread` names a message with an agent reply, and then one naming a message with none
- **THEN** the first is stored Held and person-made and `take` prints it with its `thread`, and the second gets 422 with detail `invalid_data: thread`

### Requirement: Update Routes
Behind the `browser-access` checks, loopback TCP SHALL serve `GET /api/updates` (the update setting and state), `POST /api/updates/settings` with `{mode?, channel?}`, `POST /api/updates/check` (answers with the state, error included) and `POST /api/updates/install`. Unknown fields or values SHALL get 422 `invalid_data`. Each real change SHALL send `update_changed`. `mode: "auto"` SHALL take the owner's confirm as `self-update` requires.

#### Scenario: State read (`api_updates_reports_state`)
- **WHEN** the test feed's signed manifest names `0.1.1-pre.2` and a check has run on a dev build
- **THEN** `GET /api/updates` returns exactly the fields `version`, `dev`, `mode`, `channel`, `channel_picked`, `last_check_ms`, `last_error`, `latest`, `available`, `installing`, `last_install` and `plist_outdated`, with `dev: true`, `mode: "notify"`, `channel_picked: false`, `latest.version: "0.1.1-pre.2"`, `available: true`, `installing: null` and `plist_outdated: false`

#### Scenario: Settings (`api_updates_settings_sets_mode_and_channel`)
- **WHEN** the fake dialog answers Turn On and the browser posts `{mode: "auto", channel: "stable"}`, then `{mode: "sometimes"}`, then `{color: "red"}`
- **THEN** the first is stored and read back with `channel_picked: true`, and the other two get 422 `invalid_data` and change nothing

#### Scenario: Auto declined (`api_updates_settings_auto_needs_dialog`)
- **WHEN** the mode is `notify`, the fake dialog answers Cancel, and the browser posts `{mode: "auto", channel: "stable"}`
- **THEN** the mode stays `notify`, the channel is stored as `stable`, and the answer has the shape of `GET /api/updates`

#### Scenario: Paired session needed (`api_updates_routes_need_paired_session`)
- **WHEN** each update route is called without the cookie, and again without the `X-Agent-Office` header
- **THEN** they get 401 and 403

#### Scenario: Event (`api_update_changed_event_is_sent`)
- **WHEN** a client is subscribed to `GET /api/events` and the browser changes the mode
- **THEN** it receives an `update_changed` envelope

### Requirement: Update Install Route
`POST /api/updates/install` SHALL answer 202 once the early refusals in `self-update` pass and `installing` is set. Before that it SHALL answer with the first refusal's code and status: 409 `update_running`, 409 `run_open`, the install's check as 500 `fetch_failed`, 422 `bad_signature` or 422 `bad_response`, then 409 `nothing_to_install`.

#### Scenario: Run open (`api_updates_install_refuses_while_run_open`)
- **WHEN** an update is available, a test hook opens an unattended run, and the browser posts Install
- **THEN** it gets 409 `run_open` and nothing is downloaded

#### Scenario: Another install running (`api_updates_install_refuses_update_running`)
- **WHEN** the test holds `<home>/update.lock` and the browser posts Install
- **THEN** it gets 409 `update_running`

#### Scenario: Nothing to install (`api_updates_install_refuses_nothing_to_install`)
- **WHEN** the test feed has no manifest for the channel and the browser posts Install
- **THEN** it gets 409 `nothing_to_install`

### Requirement: Open Session Route
`POST /api/pages/{id}/open-session` with the body `{}` SHALL open the link the agent-host binding makes for the page's session, through the platform's opener, and reply `{"opened": true}` once the opener accepts it. It SHALL take no address or reference from the request, change no stored data and send no event.

#### Scenario: Opened (`api_open_session_launches_the_owners_link`)
- **WHEN** a paired browser posts `{}` for a page whose session has the host reference `local_0f1e2d3c`
- **THEN** the opener is given `claude://claude.ai/epitaxy/local_0f1e2d3c` once, on its stdin and not in its arguments, and the reply is `{"opened": true}`

### Requirement: Open Session Refusals
The open session route SHALL answer 404 `not_found` for a page that doesn't exist, 409 `no_session_link` when the binding gives no link for the page's session, and 500 `open_failed` when the opener fails or runs over its time. It SHALL be behind the checks in `browser-access`, and SHALL log the route, page id and code only.

#### Scenario: Nothing to open (`api_open_session_without_link_is_409`)
- **WHEN** it is posted for a page whose session has no host reference, for a missing page, and with a body naming a `url`
- **THEN** the replies are 409 `no_session_link`, 404 `not_found` and 422 `invalid_data`, and the opener never runs

#### Scenario: A stored reference in another form (`api_open_session_never_launches_a_malformed_reference`)
- **WHEN** the database holds the reference `x" & quit & "` for the page's session, written directly
- **THEN** the reply is 409 `no_session_link` and the opener never runs

#### Scenario: Opener fails (`api_open_session_reports_a_failed_launch`)
- **WHEN** the opener exits non-zero, and in another run doesn't finish within its time
- **THEN** both replies are 500 `open_failed`, and the second opener has been killed

#### Scenario: Same checks (`api_open_session_needs_paired_session_and_origin`)
- **WHEN** it is posted without the cookie, without `X-Agent-Office`, and without an `Origin`
- **THEN** the first gets 401 `unauthorized` and the others 403 `forbidden`, and the opener never runs

#### Scenario: Log (`api_open_session_logs_page_id_only`)
- **WHEN** one open succeeds and one fails
- **THEN** the log names the route and page id for each and the code for the failure, and contains neither the reference nor the link

### Requirement: Tests Never Open a Real App
In a debug build with test hooks on and no test opener set, opening a session or a page SHALL fail without starting a program. The web test harness SHALL give every service it starts a stand-in opener.

#### Scenario: No stand-in (`test_hooks_without_opener_start_nothing`)
- **WHEN** the launcher runs with test hooks on and `AGENT_OFFICE_TEST_OPENER` unset
- **THEN** it returns an error and no program is started

### Requirement: Page Image Route
`GET /api/pages/{id}/assets/{asset}` SHALL answer 200 with an image's bytes only when the page exists and one of its kept versions uses that image, with `Content-Type` exactly the type found at upload, `Content-Length`, `Cross-Origin-Resource-Policy: same-origin`, and the CSP, security and `Cache-Control: no-store` headers of every `/api` reply. It SHALL change nothing and send no event.

#### Scenario: Serves what the page uses (`page_image_route_serves_images_the_page_uses`)
- **WHEN** a paired browser reads, with the header, an image page A's current version uses, one only A's version 2 of 3 uses, one only page B uses, an unknown id, an id of 63 characters and an image of a page that doesn't exist
- **THEN** the first two are 200 with their bytes, their exact type, `nosniff`, `no-store` and `Cross-Origin-Resource-Policy: same-origin`, the next two and the last 404 `not_found`, and the short id 422 `invalid_data: asset`

### Requirement: Page Image Route Refusals
A page that doesn't exist, or an image its kept versions don't use (another page's, a pruned version's, or none), SHALL get 404 `not_found` alike; an `asset` that isn't 64 lowercase hexadecimal characters SHALL get 422 `invalid_data: asset`. The route SHALL need the cookie and the `X-Agent-Office: 1` header as every `/api` route does. Its logs SHALL hold the route, page id, asset id and code only.

#### Scenario: Behind the browser checks (`page_image_route_needs_cookie_and_header`)
- **WHEN** the route is read with the header but no cookie, and with the cookie but without `X-Agent-Office: 1` (as a plain image element would)
- **THEN** the first gets 401 `unauthorized` and the second 403 `forbidden`, and neither carries image bytes

#### Scenario: Gone with its version (`page_image_route_stops_when_the_version_is_pruned`)
- **WHEN** the only version that used an image is pruned by a publish
- **THEN** the route answers 404 `not_found` for it

### Requirement: Owner Status Says Since When Nobody Listens
Each owner status in `GET /api/pages`, `GET /api/pages/{id}` and `POST /api/page-previews` SHALL carry `not_listening_since_ms`: null while something can reach the session, else the time in milliseconds since when nothing can. The session's host SHALL give the answer: for one whose agents keep a wait, whether one is connected; for one the service wakes, see When a Session Can't Be Reached. It SHALL be read after the reply's position. It is the raw time: the service applies no delay to it.

#### Scenario: The three reads agree (`api_owner_reads_carry_not_listening_since`)
- **WHEN** a session that owns a page has no wait, then one connects, then it disconnects, and the page list, the page and its preview are read each time
- **THEN** all three carry the service's start time, then null, then one and the same time no earlier than the disconnect

### Requirement: A Submit on a Page Being Rewritten
`POST /api/pages/{id}/answers` SHALL answer a `PageRewriting` refusal with 409 `page_rewriting`.

#### Scenario: Refused (`api_submit_while_rewriting_is_409_page_rewriting`)
- **WHEN** a paired browser submits an answer to a page whose state has `rewriting: true`
- **THEN** it gets 409 `page_rewriting` and nothing is stored

### Requirement: A Session Opens in Its Own Host
The open session route SHALL ask the binding of the page session's own host for the link. When that host isn't built in, the reply SHALL be 409 `no_session_link`. No browser reply SHALL hold a session's host id.

#### Scenario: Unknown host (`api_open_session_unknown_host_is_409`)
- **WHEN** the database holds the host `gone` and the reference `local_0f1e2d3c` for a page's session, and the open session route is posted for it
- **THEN** the reply is 409 `no_session_link`, the opener never runs, and the page's `owner` has a null `open_label` and no reply names `gone`

### Requirement: Answers Carry the Type They Were Made On
Each answer in a page read SHALL carry the `page_type` of the version it was made on. The answers that `take`, the hook lines and the socket API give SHALL keep their shape.

#### Scenario: Answers from before a change (`api_page_answers_carry_the_type_they_were_made_on`)
- **WHEN** an options page with an answer has become a plan with an answer
- **THEN** the page reads as a plan, and its answers carry `options` and `plan`

### Requirement: Question Setting Route
Loopback TCP SHALL serve `POST /api/settings/ask-on-pages` with `{on: bool}`, returning `{on}`, behind the `browser-access` checks and with no dialog; unknown body fields SHALL get 422. `GET /api/settings` SHALL also return `ask_on_pages: {on}`.

#### Scenario: On and off (`ask_on_pages_route_turns_on_and_off`)
- **WHEN** a paired browser posts `{on: true}` and then `{on: false}`
- **THEN** `GET /api/settings` reads on, then off, and no dialog is run

#### Scenario: Behind the checks (`ask_on_pages_route_needs_cookie_and_header`)
- **WHEN** it is posted to without the cookie, or without `X-Agent-Office`
- **THEN** it is refused as other browser routes are and the setting is unchanged

### Requirement: When a Session Can't Be Reached
For a session whose host the service wakes, `not_listening_since_ms` SHALL be null while the session has sent a signal, its last turn wasn't interrupted, its host would wake it from its records folder and says it is open, and it has no stuck answer (`session-wake`, A Stuck Answer Shows). Otherwise it SHALL be the time that answer has been stuck since, else the time of the last signal, else the service's start. Connected waits SHALL NOT count. No reply SHALL hold the host or the records folder.

#### Scenario: Open and closed (`api_owner_codex_session_follows_its_lock`)
- **WHEN** the page of an idle Codex session is read while its lock is held, and after the lock is released
- **THEN** `not_listening_since_ms` is null, then the time of its last signal, and no reply names `codex` or the records folder

#### Scenario: Interrupted (`api_owner_interrupted_session_is_not_listening`)
- **WHEN** an open Codex session with nothing held is interrupted, and its next turn then starts and ends
- **THEN** `not_listening_since_ms` is the time of the interruption's signal, then null

#### Scenario: Hooks never heard (`api_owner_unheard_codex_session_is_not_listening`)
- **WHEN** a Codex session that never sent a signal owns a page, with its lock held
- **THEN** `not_listening_since_ms` is the service's start

#### Scenario: Another records folder (`session_with_another_codex_home_is_not_listening`)
- **WHEN** an open Codex session has its records in a folder other than `~/.codex`, and an answer is then held
- **THEN** `not_listening_since_ms` is the time of its last signal, before the answer and after it, and one `ListeningChanged` is sent

#### Scenario: Told to look again (`closed_session_with_an_answer_sends_listening_changed`)
- **WHEN** an answer is held for an idle Codex session found closed
- **THEN** one `ListeningChanged` is sent for the session, and an open page shows "Not listening, answer not delivered" without a reload
