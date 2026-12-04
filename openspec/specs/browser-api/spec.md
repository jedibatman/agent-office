# browser-api Specification

## Purpose

The cookie-protected JSON routes the UI uses on loopback TCP: list pages with Waiting on You, read a page with its answers, submit answers, messages and comments as person-made, delete pages, and stream change events.

## Requirements

### Requirement: Browser Routes
Loopback TCP SHALL serve these JSON routes with snake_case fields, each behind the checks in `browser-access`: `POST /api/pair`, `GET /api/pages`, `GET /api/pages/{id}`, `POST /api/pages/{id}/answers`, `DELETE /api/pages/{id}` and `GET /api/events`. An unknown `/api` route or method SHALL get 404 `not_found` after the checks. Request bodies over 64 KiB SHALL get 413 `too_large`. Errors SHALL use M1's `{code, detail}` shape and its error-to-status table.

#### Scenario: Unknown API route (`unknown_api_route_is_404_after_auth`)
- **WHEN** a request with a valid cookie asks for `GET /api/nope` and `DELETE /api/pages` (no id), and another without a cookie asks for `GET /api/nope`
- **THEN** the first two get 404 `not_found` and the last 401 `unauthorized`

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
