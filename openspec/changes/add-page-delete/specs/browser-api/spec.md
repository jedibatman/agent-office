# Spec Delta: Browser API

## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Browser Routes
Loopback TCP SHALL serve these JSON routes with snake_case fields, each behind the checks in `browser-access`: `POST /api/pair`, `GET /api/pages`, `GET /api/pages/{id}`, `POST /api/pages/{id}/answers`, `DELETE /api/pages/{id}` and `GET /api/events`. An unknown `/api` route or method SHALL get 404 `not_found` after the checks. Request bodies over 64 KiB SHALL get 413 `too_large`. Errors SHALL use M1's `{code, detail}` shape and its error-to-status table.

#### Scenario: Unknown API route (`unknown_api_route_is_404_after_auth`)
- **WHEN** a request with a valid cookie asks for `GET /api/nope` and `DELETE /api/pages` (no id), and another without a cookie asks for `GET /api/nope`
- **THEN** the first two get 404 `not_found` and the last 401 `unauthorized`

#### Scenario: Big body (`api_body_over_64_kib_is_413`)
- **WHEN** a submit body is larger than 64 KiB
- **THEN** it gets 413 `too_large` and nothing is stored

### Requirement: Browser Routes Log Ids and Codes Only
Browser routes SHALL follow M1's log rule: route, page id once parsed, and error code; never titles, data, answer text, cookies or codes. A successful browser delete SHALL log one INFO line with the route, the page id and `discarded=<n>`.

#### Scenario: Refused submit (`api_refused_submit_logs_no_content`)
- **WHEN** a browser submit with message text is refused
- **THEN** the log names the route, page id and code and contains none of the text

#### Scenario: Delete logs the discard count (`api_delete_logs_ids_and_discard_count`)
- **WHEN** a browser deletes a page titled with a unique marker that has one Held message, sending `held_shown: 1`
- **THEN** the log has one INFO line naming the route, the page id and `discarded=1`, and contains neither the marker nor the message text
