## ADDED Requirements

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

## MODIFIED Requirements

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
