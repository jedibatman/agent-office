# Spec Delta: Browser API

## ADDED Requirements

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
`GET /api/pages/{id}` SHALL also return `unattended: {requested, setting_on, run}`, where `run` is `{id, started_ms, stopped}` for the owner session's open run, else null; `stopped` SHALL be true once a Stop has landed on the run (a page of the session has `last_stop_ms` at or after its start).

#### Scenario: Status with a run (`api_page_reports_unattended_status`)
- **WHEN** a requested page's session has an open run and the setting is on
- **THEN** the reply has `unattended: {requested: true, setting_on: true, run: {id, started_ms, stopped: false}}`, and after a Stop on any of the session's pages, `stopped: true` until the run closes
