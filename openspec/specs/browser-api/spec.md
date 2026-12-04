# browser-api Specification

## Purpose

The cookie-protected JSON routes the UI uses on loopback TCP: list pages with Waiting on You, read a page with its answers, submit answers, messages and comments as person-made, and stream change events.

## Requirements

### Requirement: Browser Routes
Loopback TCP SHALL serve these JSON routes with snake_case fields, each behind the checks in `browser-access`: `POST /api/pair`, `GET /api/pages`, `GET /api/pages/{id}`, `POST /api/pages/{id}/answers` and `GET /api/events`. An unknown `/api` route or method SHALL get 404 `not_found` after the checks. Request bodies over 64 KiB SHALL get 413 `too_large`. Errors SHALL use M1's `{code, detail}` shape and its error-to-status table.

#### Scenario: Unknown API route (`unknown_api_route_is_404_after_auth`)
- **WHEN** a request with a valid cookie asks for `GET /api/nope`, and another without a cookie asks for the same route
- **THEN** the first gets 404 `not_found` and the second 401 `unauthorized`

#### Scenario: Big body (`api_body_over_64_kib_is_413`)
- **WHEN** a submit body is larger than 64 KiB
- **THEN** it gets 413 `too_large` and nothing is stored

### Requirement: Page List With Waiting on You
`GET /api/pages` SHALL return `{boot, seq, pages, waiting}`: M1's snapshot (position and page summaries) and the ids from M1's Waiting on You query, all read in one store call.

#### Scenario: List and waiting together (`api_pages_lists_summaries_and_waiting_in_one_read`)
- **WHEN** two question pages exist, one answered by a person and one not, plus a work page
- **THEN** `pages` lists all three and `waiting` holds only the unanswered question page, with one `(boot, seq)` for both

### Requirement: Page With Its Answers
`GET /api/pages/{id}` SHALL return M1's page view (with `boot` and `seq`) plus `answers`: every answer of the page as M1's answer view, never with a claim token or client id. For a report whose `format` is `markdown`, the reply SHALL also carry `report_html`, the body rendered by pulldown-cmark with tables and strikethrough on and task lists off; for `format: html` it SHALL carry the body unchanged as `report_html`. The service SHALL NOT sanitise; the UI does.

#### Scenario: Answers listed without secrets (`api_page_includes_answers_without_tokens`)
- **WHEN** a page has a held, a claimed and a taken answer
- **THEN** the reply lists all three with their statuses and no `token`, `claim_token` or `client_id`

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
Browser routes SHALL follow M1's log rule: route, page id once parsed, and error code; never titles, data, answer text, cookies or codes.

#### Scenario: Refused submit (`api_refused_submit_logs_no_content`)
- **WHEN** a browser submit with message text is refused
- **THEN** the log names the route, page id and code and contains none of the text
