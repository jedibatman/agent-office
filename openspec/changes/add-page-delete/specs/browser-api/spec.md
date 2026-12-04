# Spec Delta: Browser API

## ADDED Requirements

### Requirement: Browser Delete
`DELETE /api/pages/{id}` with the body `{held_shown}` SHALL delete the page as a person, under the `page-store` and `answers` rules, and reply `{id, last_version, discarded}`. `held_shown` is the number of Held answers the UI showed in its confirm step and SHALL be required; any other body field SHALL be refused as unknown. It SHALL pass the same Host, Origin, header and cookie checks as every `/api` route.

#### Scenario: Person deletes a page (`api_delete_page_as_person`)
- **WHEN** a paired browser deletes a page owned by a session, with one Held answer, sending `held_shown: 1`
- **THEN** it gets `{id, last_version, discarded: 1}`, and `GET /api/pages/{id}` then gets 404 `not_found`

#### Scenario: Count no longer matches (`api_delete_with_stale_held_count_is_409`)
- **WHEN** the browser sends `held_shown: 0` for a page with one Held answer
- **THEN** it gets 409 `answers_pending` and the page and answer remain

#### Scenario: Guards apply (`api_delete_needs_cookie_header_and_origin`)
- **WHEN** a delete is sent without a cookie, without `X-Agent-Office: 1`, or with a foreign `Origin`
- **THEN** it gets 401, 403 and 403, and the page remains

## MODIFIED Requirements

### Requirement: Browser Routes
Loopback TCP SHALL serve these JSON routes with snake_case fields, each behind the checks in `browser-access`: `POST /api/pair`, `GET /api/pages`, `GET /api/pages/{id}`, `POST /api/pages/{id}/answers`, `DELETE /api/pages/{id}` and `GET /api/events`. An unknown `/api` route or method SHALL get 404 `not_found` after the checks. Request bodies over 64 KiB SHALL get 413 `too_large`. Errors SHALL use M1's `{code, detail}` shape and its error-to-status table.

#### Scenario: Unknown API route (`unknown_api_route_is_404_after_auth`)
- **WHEN** a request with a valid cookie asks for `GET /api/nope`, and another without a cookie asks for the same route
- **THEN** the first gets 404 `not_found` and the second 401 `unauthorized`

#### Scenario: Big body (`api_body_over_64_kib_is_413`)
- **WHEN** a submit body is larger than 64 KiB
- **THEN** it gets 413 `too_large` and nothing is stored
